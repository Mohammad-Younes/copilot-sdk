/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

#![cfg(test)]

use super::*;

#[test]
fn custom_agents_local_only_respects_mode_and_caller_value() {
    assert_eq!(
        resolve_custom_agents_local_only(ClientMode::Empty, None),
        Some(true)
    );
    assert_eq!(
        resolve_custom_agents_local_only(ClientMode::Empty, Some(false)),
        Some(false)
    );
    assert_eq!(
        resolve_custom_agents_local_only(ClientMode::CodingAgent, None),
        None
    );
}

#[test]
fn tool_set_emits_source_qualified_patterns() {
    let v = ToolSet::new()
        .add_builtin("bash")
        .unwrap()
        .add_builtin("*")
        .unwrap()
        .add_custom("A_b-9")
        .unwrap()
        .add_custom("*")
        .unwrap()
        .add_mcp("github-list_issues")
        .unwrap()
        .add_mcp("*")
        .unwrap()
        .to_vec();
    assert_eq!(
        v,
        vec![
            "builtin:bash",
            "builtin:*",
            "custom:A_b-9",
            "custom:*",
            "mcp:github-list_issues",
            "mcp:*",
        ]
    );
}

#[test]
fn tool_set_rejects_invalid_names() {
    for bad in ["bash!", "with space", "colon:name", "", "wild*card"] {
        assert!(
            ToolSet::new().add_builtin(bad).is_err(),
            "expected '{bad}' to be rejected"
        );
        assert!(ToolSet::new().add_custom(bad).is_err());
        assert!(ToolSet::new().add_mcp(bad).is_err());
    }
}

#[test]
fn validate_tool_filter_list_accepts_only_qualified_wildcards() {
    assert!(validate_tool_filter_list("availableTools", None).is_ok());
    for (list, valid) in [
        (vec!["*".to_string()], false),
        (vec!["builtin:*".to_string(), "mcp:*".to_string()], true),
    ] {
        assert_eq!(
            validate_tool_filter_list("availableTools", Some(&list)).is_ok(),
            valid,
            "{list:?}"
        );
    }
}

#[test]
fn system_message_strips_environment_context_only_in_empty_mode_unless_caller_owns_it() {
    use serde_json::json;
    let strip = json!({ "action": "remove" });
    for (mode, supplied, expected) in [
        (
            ClientMode::CodingAgent,
            Some(json!({ "mode": "append", "content": "hello" })),
            Some(json!({ "mode": "append", "content": "hello" })),
        ),
        (
            ClientMode::Empty,
            None,
            Some(json!({ "mode": "customize", "sections": { "environment_context": strip } })),
        ),
        (
            ClientMode::Empty,
            Some(json!({ "mode": "append", "content": "hi" })),
            Some(json!({
                "mode": "customize", "content": "hi",
                "sections": { "environment_context": strip }
            })),
        ),
        (
            ClientMode::Empty,
            Some(json!({ "mode": "replace", "content": "verbatim" })),
            Some(json!({ "mode": "replace", "content": "verbatim" })),
        ),
        (
            ClientMode::Empty,
            Some(json!({
                "mode": "customize",
                "sections": { "environment_context": { "action": "replace", "content": "custom env" } }
            })),
            Some(json!({
                "mode": "customize",
                "sections": { "environment_context": { "action": "replace", "content": "custom env" } }
            })),
        ),
        (
            ClientMode::Empty,
            Some(json!({
                "mode": "customize",
                "sections": { "other_section": { "action": "replace", "content": "body" } }
            })),
            Some(json!({
                "mode": "customize",
                "sections": {
                    "other_section": { "action": "replace", "content": "body" },
                    "environment_context": strip
                }
            })),
        ),
    ] {
        let supplied: Option<SystemMessageConfig> =
            supplied.map(|v| serde_json::from_value(v).unwrap());
        let actual = system_message_for_mode(mode, supplied)
            .map(|config| serde_json::to_value(config).unwrap());
        assert_eq!(actual, expected, "{mode:?}");
    }
}

#[test]
fn memory_defaults_follow_mode_and_preserve_explicit_values() {
    for mode in [ClientMode::CodingAgent, ClientMode::Empty] {
        assert_eq!(
            memory_for_mode(mode, None),
            (mode == ClientMode::Empty).then(MemoryConfiguration::disabled),
            "{mode:?}"
        );
        assert_eq!(
            memory_for_mode(mode, Some(MemoryConfiguration::enabled())),
            Some(MemoryConfiguration::enabled()),
            "{mode:?}"
        );
    }
}

#[test]
fn experimental_mode_defaults_follow_mode_and_preserve_opt_in() {
    for (mode, supplied, expected) in [
        (ClientMode::Empty, None, Some(false)),
        (ClientMode::Empty, Some(true), Some(true)),
        (ClientMode::CodingAgent, None, None),
    ] {
        assert_eq!(
            experimental_mode_for_mode(mode, supplied),
            expected,
            "{mode:?}, {supplied:?}"
        );
    }
}
