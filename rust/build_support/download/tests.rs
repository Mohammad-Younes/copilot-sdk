// Copyright (c) Microsoft Corporation. All rights reserved.

use super as download;

#[test]
fn retries_only_server_and_connection_failures() {
    for (error, transient) in [
        (ureq::Error::StatusCode(503), true),
        (ureq::Error::Io(std::io::Error::other("disconnected")), true),
        (ureq::Error::HostNotFound, true),
        (ureq::Error::BodyStalled, true),
        (ureq::Error::StatusCode(407), false),
        (ureq::Error::BadUri("invalid".into()), false),
        (ureq::Error::InvalidProxyUrl, false),
        (ureq::Error::TooManyRedirects, false),
        (ureq::Error::TlsRequired, false),
    ] {
        assert_eq!(download::is_transient(&error), transient, "{error}");
    }
}

#[cfg(not(target_os = "macos"))]
#[test]
fn native_tls_configuration_failures_remain_terminal() {
    let error = native_tls::Certificate::from_der(b"invalid certificate")
        .err()
        .expect("invalid DER must be rejected");
    let error: ureq::Error = error.into();
    assert!(matches!(&error, ureq::Error::NativeTls(_)));
    assert!(!download::is_transient(&error));
}

#[test]
fn builds_platform_tls_agent() {
    let agent = download::agent();
    #[cfg(target_os = "macos")]
    assert_eq!(
        agent.config().tls_config().provider(),
        ureq::tls::TlsProvider::Rustls
    );
    #[cfg(not(target_os = "macos"))]
    assert_eq!(
        agent.config().tls_config().provider(),
        ureq::tls::TlsProvider::NativeTls
    );
    assert!(matches!(
        agent.config().tls_config().root_certs(),
        ureq::tls::RootCerts::PlatformVerifier
    ));
}
