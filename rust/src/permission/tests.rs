/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

#![cfg(test)]

use super::*;

fn data() -> PermissionRequestData {
    PermissionRequestData {
        extra: serde_json::json!({ "tool": "shell" }),
        ..Default::default()
    }
}

#[tokio::test]
async fn approve_all_fails_when_managed_settings_enabled() {
    let h = approve_all();
    let mut request = data();
    request.managed_settings_enabled = true;
    assert!(matches!(
        h.handle(SessionId::from("s"), RequestId::new("1"), request)
            .await,
        PermissionResult::Decision {
            decision: crate::types::PermissionDecision::UserNotAvailable(_),
            ..
        }
    ));
}

#[tokio::test]
async fn approve_if_leaves_managed_approval_pending_unless_denied() {
    for approved in [true, false] {
        let h = approve_if(move |_| approved);
        let mut request = data();
        request.managed_approval_required = Some(true);
        let result = h
            .handle(SessionId::from("s"), RequestId::new("1"), request)
            .await;
        assert!(matches!(
            (approved, result),
            (true, PermissionResult::NoResult)
                | (
                    false,
                    PermissionResult::Decision {
                        decision: crate::types::PermissionDecision::Reject(_),
                        ..
                    }
                )
        ));
    }
}

#[test]
fn resolve_handler_with_neither_returns_none() {
    assert!(resolve_handler(None, None).is_none());
}
