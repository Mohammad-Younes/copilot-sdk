/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

#![cfg(test)]

use std::sync::atomic::AtomicUsize;
use std::sync::mpsc as std_mpsc;
use std::time::Duration;

use super::*;

#[derive(Debug, PartialEq)]
enum Event {
    Started,
    FileLoggingGrant { connection: u32, path: String },
    Shutdown,
}

struct State {
    events: mpsc::UnboundedSender<Event>,
    start_gate: parking_lot::Mutex<Option<std_mpsc::Receiver<()>>>,
    allow_close: AtomicBool,
    allow_open: AtomicBool,
    allow_start: AtomicBool,
    allow_file_logging: AtomicBool,
    close_attempted: tokio::sync::Notify,
    close_calls: AtomicUsize,
    starts: AtomicUsize,
    shutdown_complete: AtomicBool,
    /// Delivered from inside `open`, followed by the end of stream, as a
    /// runtime does for a connection that ends while its open is published.
    ended_at_open: parking_lot::Mutex<Option<Vec<u8>>>,
}

fn states() -> &'static parking_lot::Mutex<HashMap<u32, Arc<State>>> {
    static STATES: OnceLock<parking_lot::Mutex<HashMap<u32, Arc<State>>>> = OnceLock::new();
    STATES.get_or_init(Default::default)
}

fn state(id: u32) -> Arc<State> {
    Arc::clone(&states().lock()[&id])
}

struct Fixture {
    id: u32,
    state: Arc<State>,
    events: mpsc::UnboundedReceiver<Event>,
}

impl Fixture {
    fn new() -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(1);
        let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
        let (events, receiver) = mpsc::unbounded_channel();
        let state = Arc::new(State {
            events,
            start_gate: parking_lot::Mutex::new(None),
            allow_close: AtomicBool::new(true),
            allow_open: AtomicBool::new(true),
            allow_start: AtomicBool::new(true),
            allow_file_logging: AtomicBool::new(true),
            close_attempted: tokio::sync::Notify::new(),
            close_calls: AtomicUsize::new(0),
            starts: AtomicUsize::new(0),
            shutdown_complete: AtomicBool::new(false),
            ended_at_open: parking_lot::Mutex::new(None),
        });
        states().lock().insert(id, Arc::clone(&state));
        Self {
            id,
            state,
            events: receiver,
        }
    }

    fn host(&self) -> FfiHost {
        FfiHost {
            #[cfg(copilot_cli_host)]
            library: super::tests::library_without_private_admission(),
            session_binding: None,
            session_connection_open: None,
            file_logging_path: None,
            file_logging_connection_admit: None,
            library_path: PathBuf::from("controlled-runtime"),
            cli_entrypoint: None,
            integration_id: None,
            environment: Vec::new(),
            args: vec![self.id.to_string()],
            attached_server_id: None,
            host_start: start,
            host_shutdown: shutdown,
            connection_open: open,
            connection_write: write,
            connection_close: close,
            connection_set_ui_thread_handler: configure_ui,
            connection_run_ui_action: run_ui,
        }
    }

    async fn expect(&mut self, expected: Event) {
        let actual = tokio::time::timeout(Duration::from_secs(5), self.events.recv())
            .await
            .expect("the controlled native operation did not finish");
        assert_eq!(actual, Some(expected));
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        states().lock().remove(&self.id);
    }
}

unsafe fn argv_id(bytes: *const u8, len: usize) -> u32 {
    let argv: Vec<String> =
        serde_json::from_slice(unsafe { std::slice::from_raw_parts(bytes, len) }).unwrap();
    argv[0].parse().unwrap()
}

unsafe extern "C" fn start(argv: *const u8, len: usize, _env: *const u8, _env_len: usize) -> u32 {
    let id = unsafe { argv_id(argv, len) };
    let state = state(id);
    state.starts.fetch_add(1, Ordering::SeqCst);
    state.events.send(Event::Started).unwrap();
    if let Some(gate) = state.start_gate.lock().take() {
        let _ = gate.recv();
    }
    if state.allow_start.load(Ordering::SeqCst) {
        id
    } else {
        0
    }
}

unsafe extern "C" fn shutdown(id: u32) -> bool {
    let state = state(id);
    state.shutdown_complete.store(true, Ordering::SeqCst);
    state.events.send(Event::Shutdown).unwrap();
    true
}

unsafe extern "C" fn open(
    id: u32,
    callback: OutboundCallback,
    data: *mut c_void,
    _token: *const u8,
    _token_len: usize,
    _host: *const u8,
    _host_len: usize,
    _agent: *const u8,
    _agent_len: usize,
) -> u32 {
    let state = state(id);
    if state.allow_open.load(Ordering::SeqCst) {
        if let Some(frame) = state.ended_at_open.lock().take() {
            static END_OF_STREAM: u8 = 0;
            unsafe { callback(data, frame.as_ptr(), frame.len()) };
            unsafe { callback(data, &raw const END_OF_STREAM, 0) };
        }
        id
    } else {
        0
    }
}

unsafe extern "C" fn close(id: u32) -> bool {
    let state = state(id);
    state.close_calls.fetch_add(1, Ordering::SeqCst);
    state.close_attempted.notify_one();
    state.allow_close.load(Ordering::SeqCst)
}

unsafe extern "C" fn admit_file_logging(id: u32, path: *const u8, len: usize) -> bool {
    let state = state(id);
    let bytes = unsafe { std::slice::from_raw_parts(path, len) };
    state
        .events
        .send(Event::FileLoggingGrant {
            connection: id,
            path: String::from_utf8_lossy(bytes).into_owned(),
        })
        .unwrap();
    state.allow_file_logging.load(Ordering::SeqCst)
}

unsafe extern "C" fn write(_id: u32, _bytes: *const u8, _len: usize) -> bool {
    true
}

unsafe extern "C" fn configure_ui(_id: u32, _enabled: bool) -> bool {
    true
}

unsafe extern "C" fn run_ui(_id: u32, _action: u32) -> bool {
    true
}

#[test]
fn client_stop_waits_for_deferred_native_cleanup() {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .max_blocking_threads(1)
        .build()
        .unwrap()
        .block_on(async {
            let mut fixture = Fixture::new();
            fixture.state.allow_close.store(false, Ordering::SeqCst);
            let directory = tempfile::tempdir().unwrap();
            let transport = fixture.host().start().await.unwrap();
            let client = crate::Client::from_streams(
                crate::ClientMode::CodingAgent,
                tokio::io::empty(),
                tokio::io::sink(),
                directory.path().to_owned(),
            )
            .unwrap();
            *client.inner.ffi_host.lock() = Some(Arc::clone(&transport.1));
            fixture.expect(Event::Started).await;
            drop(transport);
            client.inner.rpc.force_close();

            let mut stop = Box::pin(client.stop());
            let initial = stop
                .as_mut()
                .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()));
            fixture.state.close_attempted.notified().await;
            // The only blocking worker must finish native close before this barrier.
            tokio::task::spawn_blocking(|| ()).await.unwrap();
            let before_cleanup = match initial {
                std::task::Poll::Ready(result) => std::task::Poll::Ready(result),
                std::task::Poll::Pending => stop
                    .as_mut()
                    .poll(&mut std::task::Context::from_waker(std::task::Waker::noop())),
            };
            let stopped_before_cleanup = before_cleanup.is_ready();
            fixture.state.allow_close.store(true, Ordering::SeqCst);
            let result = match before_cleanup {
                std::task::Poll::Ready(result) => result,
                std::task::Poll::Pending => stop.await,
            };
            let errors = result.expect_err("the RPC is deliberately closed");
            let shutdown = fixture.events.try_recv();

            assert_eq!(errors.0.len(), 1, "{errors:?}");
            assert!(errors.0[0].is_transport_failure(), "{errors:?}");
            assert!(
                !stopped_before_cleanup,
                "Client::stop returned before its deferred native cleanup"
            );
            assert_eq!(shutdown, Ok(Event::Shutdown));
            assert!(fixture.state.shutdown_complete.load(Ordering::SeqCst));
        });
}

#[tokio::test]
async fn close_protocol_peers_awaits_other_receipts_after_failure() {
    let mut parent = Fixture::new();
    let mut failed = Fixture::new();
    let mut deferred = Fixture::new();
    let parent_host = parent.host().start().await.unwrap();
    let failed_peer = failed.host().start().await.unwrap();
    let deferred_peer = deferred.host().start().await.unwrap();
    parent.expect(Event::Started).await;
    failed.expect(Event::Started).await;
    deferred.expect(Event::Started).await;
    // Inject the failure receipt after safe cleanup rather than exhausting OS threads.
    failed_peer.1.close();
    failed_peer
        .1
        .cleanup_done
        .send_replace(CleanupStatus::Failed(Arc::new(std::io::Error::other(
            "cleanup worker could not start",
        ))));
    deferred.state.allow_close.store(false, Ordering::SeqCst);
    *parent_host.1.protocol_peers.lock() = Some(vec![
        Arc::downgrade(&failed_peer.1),
        Arc::downgrade(&deferred_peer.1),
    ]);

    let mut close = Box::pin(parent_host.1.close_protocol_peers());
    let first_poll = close
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()));
    deferred.state.allow_close.store(true, Ordering::SeqCst);
    let returned_early = first_poll.is_ready();
    let result = match first_poll {
        std::task::Poll::Ready(result) => result,
        std::task::Poll::Pending => close.await,
    };
    let shutdown_at_return = deferred.events.try_recv();
    deferred_peer.1.wait_for_cleanup().await.unwrap();

    assert!(
        !returned_early,
        "peer cleanup returned with a pending receipt"
    );
    assert_eq!(shutdown_at_return, Ok(Event::Shutdown));
    let error = result.expect_err("the first peer's cleanup failed");
    assert!(
        error.to_string().contains("cleanup worker could not start"),
        "{error}"
    );
}

#[tokio::test]
async fn cancelled_start_cleans_up_after_synchronous_host_start_returns() {
    let mut fixture = Fixture::new();
    let (release, gate) = std_mpsc::channel();
    *fixture.state.start_gate.lock() = Some(gate);
    let startup = tokio::spawn(fixture.host().start());
    fixture.expect(Event::Started).await;
    startup.abort();
    assert!(startup.await.err().unwrap().is_cancelled());
    assert!(fixture.events.try_recv().is_err());
    release.send(()).unwrap();
    fixture.expect(Event::Shutdown).await;
    assert!(fixture.state.shutdown_complete.load(Ordering::SeqCst));
}

#[tokio::test]
async fn failed_host_start_does_not_open_a_connection() {
    let mut fixture = Fixture::new();
    fixture.state.allow_start.store(false, Ordering::SeqCst);
    let error = fixture.host().start().await.err().unwrap();
    assert!(
        error
            .to_string()
            .contains("copilot_runtime_host_start failed"),
        "{error}"
    );
    fixture.expect(Event::Started).await;
    assert!(fixture.events.try_recv().is_err());
    assert!(!fixture.state.shutdown_complete.load(Ordering::SeqCst));
}

#[tokio::test]
async fn failed_connection_open_shuts_down_the_host() {
    let mut fixture = Fixture::new();
    fixture.state.allow_open.store(false, Ordering::SeqCst);
    let error = fixture.host().start().await.err().unwrap();
    assert!(
        error
            .to_string()
            .contains("copilot_runtime_connection_open failed"),
        "{error}"
    );
    fixture.expect(Event::Started).await;
    fixture.expect(Event::Shutdown).await;
    assert!(fixture.state.shutdown_complete.load(Ordering::SeqCst));
}

#[tokio::test]
async fn file_logging_grant_uses_exact_path_on_attached_connection() {
    let mut fixture = Fixture::new();
    let mut host = fixture.host();
    host.attached_server_id = Some(fixture.id);
    host.file_logging_path = Some(PathBuf::from("relay/../connection.log"));
    host.file_logging_connection_admit = Some(admit_file_logging);
    let transport = host.start().await.unwrap();
    fixture
        .expect(Event::FileLoggingGrant {
            connection: fixture.id,
            path: "relay/../connection.log".to_owned(),
        })
        .await;
    assert_eq!(fixture.state.starts.load(Ordering::SeqCst), 0);
    drop(transport);
    assert_eq!(fixture.state.close_calls.load(Ordering::SeqCst), 1);
    assert!(!fixture.state.shutdown_complete.load(Ordering::SeqCst));
    assert!(fixture.events.try_recv().is_err());
}

#[tokio::test]
async fn file_logging_grant_requires_an_explicit_path() {
    let mut fixture = Fixture::new();
    let mut host = fixture.host();
    host.file_logging_connection_admit = Some(admit_file_logging);
    let transport = host.start().await.unwrap();
    fixture.expect(Event::Started).await;
    assert!(fixture.events.try_recv().is_err());
    drop(transport);
    fixture.expect(Event::Shutdown).await;
    assert!(fixture.events.try_recv().is_err());
}

#[tokio::test]
async fn file_logging_grant_rejection_closes_the_connection() {
    for attached in [false, true] {
        let mut fixture = Fixture::new();
        fixture
            .state
            .allow_file_logging
            .store(false, Ordering::SeqCst);
        let mut host = fixture.host();
        host.attached_server_id = attached.then_some(fixture.id);
        host.file_logging_path = Some(PathBuf::from("connection.log"));
        host.file_logging_connection_admit = Some(admit_file_logging);
        let error = host.start().await.err().unwrap();
        assert!(
            error
                .to_string()
                .contains("the runtime rejected the explicit file logging grant"),
            "{error}"
        );
        if !attached {
            fixture.expect(Event::Started).await;
        }
        fixture
            .expect(Event::FileLoggingGrant {
                connection: fixture.id,
                path: "connection.log".to_owned(),
            })
            .await;
        assert_eq!(fixture.state.close_calls.load(Ordering::SeqCst), 1);
        if attached {
            assert!(!fixture.state.shutdown_complete.load(Ordering::SeqCst));
        } else {
            fixture.expect(Event::Shutdown).await;
            assert!(fixture.state.shutdown_complete.load(Ordering::SeqCst));
        }
        assert!(fixture.events.try_recv().is_err());
    }
}

#[cfg(any(unix, windows))]
#[tokio::test]
async fn file_logging_grant_rejects_non_utf8_path_and_cleans_up() {
    #[cfg(unix)]
    let path = {
        use std::os::unix::ffi::OsStringExt;
        std::ffi::OsString::from_vec(vec![0xff])
    };
    #[cfg(windows)]
    let path = {
        use std::os::windows::ffi::OsStringExt;
        std::ffi::OsString::from_wide(&[0xd800])
    };
    let mut fixture = Fixture::new();
    let mut host = fixture.host();
    host.file_logging_path = Some(PathBuf::from(path));
    host.file_logging_connection_admit = Some(admit_file_logging);
    let error = host.start().await.err().unwrap();
    assert!(
        error
            .to_string()
            .contains("in_process_file_logging_path must contain valid UTF-8"),
        "{error}"
    );
    fixture.expect(Event::Started).await;
    fixture.expect(Event::Shutdown).await;
    assert_eq!(fixture.state.close_calls.load(Ordering::SeqCst), 1);
    assert!(fixture.events.try_recv().is_err());
}

#[tokio::test]
async fn simultaneous_hosts_stay_independent() {
    let mut first = Fixture::new();
    let mut second = Fixture::new();
    let (first_host, second_host) = tokio::join!(first.host().start(), second.host().start());
    let first_host = first_host.unwrap();
    let second_host = second_host.unwrap();
    first.expect(Event::Started).await;
    second.expect(Event::Started).await;
    assert_ne!(first_host.1.server_id(), second_host.1.server_id());
    drop(first_host);
    first.expect(Event::Shutdown).await;
    assert_eq!(second_host.1.server_id(), Some(second.id));
    assert!(second.events.try_recv().is_err());
    drop(second_host);
    second.expect(Event::Shutdown).await;
}

#[test]
fn an_optional_export_is_required_only_when_enabled() {
    #[cfg(unix)]
    let library: Library = libloading::os::unix::Library::this().into();
    #[cfg(windows)]
    let library: Library = libloading::os::windows::Library::this().unwrap().into();
    let symbol = b"copilot_runtime_file_logging_connection_admit\0";
    let path = Path::new("runtime-without-file-logging-export");
    assert!(
        bind_optional::<FileLoggingConnectionAdmitFn>(&library, symbol, path, false)
            .unwrap()
            .is_none()
    );
    let error =
        bind_optional::<FileLoggingConnectionAdmitFn>(&library, symbol, path, true).unwrap_err();
    assert!(
        error.to_string().contains(
            "is missing an expected export (copilot_runtime_file_logging_connection_admit)"
        ),
        "{error}"
    );
}

#[tokio::test]
async fn a_connection_that_ended_at_open_reads_as_ended() {
    let mut fixture = Fixture::new();
    let frame = b"Content-Length: 2\r\n\r\n{}";
    *fixture.state.ended_at_open.lock() = Some(frame.to_vec());
    let (mut reader, shared) = fixture.host().start().await.unwrap();

    let mut bytes = Vec::new();
    let read = tokio::time::timeout(
        Duration::from_secs(5),
        tokio::io::AsyncReadExt::read_to_end(&mut reader, &mut bytes),
    )
    .await
    .expect("the reader did not reach end of stream")
    .unwrap();
    assert_eq!(read, frame.len());
    assert_eq!(bytes, frame);

    drop((reader, shared));
    fixture.expect(Event::Started).await;
    fixture.expect(Event::Shutdown).await;
}
