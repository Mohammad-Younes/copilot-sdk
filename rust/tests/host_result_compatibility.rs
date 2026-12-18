#![cfg(test)]

use copilot_sdk::rpc::{HostReadyRequest, HostStartResult};

#[test]
fn host_start_result_preserves_existing_construction_and_patterns() {
    let result = HostStartResult {
        environment_id: None,
        host_id: "host".into(),
        pid: None,
        token: Some("secret".into()),
        url: Some("ws://127.0.0.1:12345".into()),
    };
    let HostStartResult {
        environment_id,
        host_id,
        pid,
        token,
        url,
    } = result;
    assert_eq!(host_id, "host");
    assert_eq!(token.as_deref(), Some("secret"));
    assert_eq!(url.as_deref(), Some("ws://127.0.0.1:12345"));
    assert!(environment_id.is_none());
    assert!(pid.is_none());
}

#[test]
fn host_ready_request_preserves_existing_construction_and_patterns() {
    let request = HostReadyRequest {
        address: Some("ws://127.0.0.1:12345".into()),
        environment_id: Some("environment".into()),
        token: Some("secret".into()),
    };
    let HostReadyRequest {
        address,
        environment_id,
        token,
    } = request;
    assert_eq!(address.as_deref(), Some("ws://127.0.0.1:12345"));
    assert_eq!(environment_id.as_deref(), Some("environment"));
    assert_eq!(token.as_deref(), Some("secret"));
}
