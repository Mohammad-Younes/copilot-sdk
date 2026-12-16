/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

#![cfg(test)]

use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};

use super::{cache_install_dir, private_temporary_cache, runtime_install_dir};

#[test]
fn build_and_runtime_share_versioned_cache_paths() {
    let version = "1.2.3/test";
    let cache = Path::new("cache");
    let runtime_dir =
        runtime_install_dir(None, || Ok(cache.into()), version).expect("available cache");
    assert_eq!(
        runtime_dir,
        cache.join("copilot-sdk").join("runtime").join("1.2.3_test")
    );
    // Stale-runtime cleanup removes this directory, so it must not hold the same-version bundled CLI.
    assert_ne!(runtime_dir, cache_install_dir(cache, "cli", version));
}

#[test]
fn unsafe_default_cache_error_is_propagated() {
    let error = runtime_install_dir(
        None,
        || {
            Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "unsafe cache",
            ))
        },
        "1.2.3",
    )
    .expect_err("unsafe default must not produce an executable path");
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    assert_eq!(error.to_string(), "unsafe cache");
}

#[test]
fn temporary_cache_must_be_an_owner_only_directory() {
    for (owner, mode, directory, expected) in [
        (1001, 0o700, true, true),
        (1001, 0o755, true, false),
        (1001, 0o770, true, false),
        (1002, 0o700, true, false),
        (0, 0o700, true, false),
        (1001, 0o700, false, false),
    ] {
        assert_eq!(
            private_temporary_cache(owner, mode, directory, 1001),
            expected,
            "owner={owner} mode={mode:#o} directory={directory}"
        );
    }
}

#[test]
fn empty_custom_directory_is_not_replaced_with_a_default() {
    assert_eq!(
        runtime_install_dir(
            Some(OsStr::new("")),
            || panic!("must not discover cache"),
            "1.2.3"
        )
        .expect("explicit empty path is preserved"),
        PathBuf::new()
    );
}
