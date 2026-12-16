/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

#![cfg(test)]

use std::path::PathBuf;

use serde_json::{Value, json};

use super::{
    Attachment, AttachmentSelectionPosition, AttachmentSelectionRange, CreateSessionOptions,
    DeferMode, GitHubReferenceType, McpHttpServerConfig, McpServerConfig, McpStdioServerConfig,
    PermissionRequestData, PermissionRequestKind, ProviderConfig, ResumeSessionOptions, SessionId,
    Tool, ensure_attachment_display_names,
};
use crate::generated::session_events::{
    AssistedApprovalAssessment, AssistedApprovalCompletedRecommendation,
};
use crate::rpc::SandboxConfig;

#[test]
fn local_model_configuration_survives_public_type_serialization() {
    let provider = json!({
        "name": "local", "type": "winml", "baseUrl": "model.gguf",
        "localModel": { "device": "gpu", "future": [1, true] },
    });
    let model = json!({
        "id": "model", "provider": "local",
        "autoLocal": { "source": "azureml", "future": [1, true] },
        "metadata": { "autoLocal": { "source": "azureml" }, "future": [1, true] },
    });
    let decoded: super::NamedProviderConfig = serde_json::from_value(provider.clone()).unwrap();
    assert_eq!(serde_json::to_value(decoded).unwrap(), provider);
    let decoded: super::ProviderModelConfig = serde_json::from_value(model.clone()).unwrap();
    assert_eq!(serde_json::to_value(decoded).unwrap(), model);
}

#[test]
fn permission_request_conversion_preserves_original_json_and_borrowed_data() {
    for original in [
        json!({
            "kind": "future-permission",
            "path": "/workspace/report.txt",
            "managedApprovalRequired": null,
            "permissionRequest": {"nested": "request-specific field"},
            "future": {"nullable": null, "values": [false, 0, {"key": "value"}]},
        }),
        json!(null),
        json!([null, {"future": ["nested"]}]),
    ] {
        let data = PermissionRequestData {
            extra: json!({
                "requestId": "permission-1",
                "permissionRequest": original,
                "futureEnvelopeField": "not part of the original request",
            }),
            ..Default::default()
        };
        let before = serde_json::to_value(&data).unwrap();
        assert_eq!(Value::from(&data), original);
        assert_eq!(serde_json::to_value(&data).unwrap(), before);
        assert_eq!(Value::from(data), original);
    }
}

#[test]
fn permission_request_conversion_preserves_legacy_direct_json() {
    for original in [
        json!({
            "kind": "write",
            "path": "/workspace/report.txt",
            "future": {"nullable": null, "values": [false, 0, {"key": "value"}]},
        }),
        json!(null),
        json!([null, {"future": ["nested"]}]),
    ] {
        let data = PermissionRequestData {
            extra: original.clone(),
            ..Default::default()
        };
        assert_eq!(Value::from(&data), original);
        assert_eq!(Value::from(data), original);
    }
}

#[test]
fn permission_request_recognizes_extension_launch() {
    let data: PermissionRequestData = serde_json::from_value(json!({
        "kind": "extension-launch",
        "requestId": "permission-1",
        "permissionRequest": {
            "kind": "extension-launch",
            "extensionName": "plugin:demo:hooks",
        },
    }))
    .unwrap();

    assert_eq!(data.kind, Some(PermissionRequestKind::ExtensionLaunch));
}

#[test]
fn permission_request_exposes_envelope_metadata() {
    let data = PermissionRequestData {
        extra: json!({
            "requestId": "permission-1",
            "programToolCallId": "program-1",
            "commandSummary": "Runs 2 steps: rm, curl.",
            "permissionRequest": {"kind": "shell", "fullCommandText": "rm -rf dist && curl https://example.com"},
        }),
        ..Default::default()
    };
    assert_eq!(data.program_tool_call_id(), Some("program-1"));
    assert_eq!(data.command_summary(), Some("Runs 2 steps: rm, curl."));
    let empty = PermissionRequestData::default();
    assert_eq!(empty.program_tool_call_id(), None);
    assert_eq!(empty.command_summary(), None);
}

#[test]
fn permission_request_exposes_assisted_approval_assessment() {
    let data = PermissionRequestData {
        extra: json!({
            "assistedApprovalAssessment": {
                "status": "completed",
                "recommendation": "requireApproval",
                "rationale": "The command modifies protected files."
            }
        }),
        ..Default::default()
    };

    let assessment = data
        .assisted_approval_assessment()
        .unwrap()
        .expect("assessment");
    let AssistedApprovalAssessment::Completed(completed) = assessment else {
        panic!("expected completed assessment");
    };
    assert_eq!(
        completed.recommendation,
        AssistedApprovalCompletedRecommendation::RequireApproval
    );
    assert_eq!(
        completed.rationale.as_deref(),
        Some("The command modifies protected files.")
    );
}

#[test]
fn programmatic_event_provenance_preserves_legacy_payloads() {
    use serde::Serialize;
    use serde::de::DeserializeOwned;

    use super::ProgrammaticToolCallData;
    use crate::session_events::{
        PermissionRequestedData, ToolExecutionCompleteData, ToolExecutionStartData,
    };

    fn assert_round_trip<T: DeserializeOwned + Serialize>(data: serde_json::Value) {
        for parent_id in [None, Some("program-root")] {
            let mut wire = data.clone();
            if let Some(parent_id) = parent_id {
                wire["programToolCallId"] = json!(parent_id);
            }
            let legacy: T = serde_json::from_value(wire.clone()).unwrap();
            assert_eq!(serde_json::to_value(legacy).unwrap(), data);
            let enriched: ProgrammaticToolCallData<T> =
                serde_json::from_value(wire.clone()).unwrap();
            assert_eq!(enriched.program_tool_call_id.as_deref(), parent_id);
            assert_eq!(serde_json::to_value(&enriched.data).unwrap(), data);
            assert_eq!(serde_json::to_value(enriched).unwrap(), wire);
        }
    }

    assert_round_trip::<PermissionRequestedData>(json!({
        "requestId": "permission-1",
        "permissionRequest": {
            "kind": "read",
            "path": "fixture.rs",
            "intention": "inspect"
        }
    }));
    assert_round_trip::<ToolExecutionStartData>(json!({
        "toolCallId": "child-1",
        "toolName": "view"
    }));
    assert_round_trip::<ToolExecutionCompleteData>(json!({
        "toolCallId": "child-1",
        "success": true
    }));
}

#[test]
fn programmatic_typed_events_preserve_parent_ownership() {
    use super::{ProgrammaticToolCallEvent, SessionEventWithMetadata};

    for (event_type, data) in [
        (
            "tool.execution_start",
            json!({
                "toolCallId": "child-1",
                "toolName": "view",
                "arguments": {"programToolCallId": "ordinary-argument"}
            }),
        ),
        (
            "tool.execution_complete",
            json!({"toolCallId": "child-1", "success": true}),
        ),
        (
            "permission.requested",
            json!({
                "requestId": "permission-1",
                "permissionRequest": {
                    "kind": "read",
                    "path": "fixture.rs",
                    "intention": "inspect"
                }
            }),
        ),
    ] {
        let plain_wire = json!({
            "id": "event-1",
            "timestamp": "2026-11-05T00:00:00Z",
            "parentId": "event-0",
            "ephemeral": false,
            "agentId": "agent-1",
            "type": event_type,
            "data": data
        });
        for parent_id in [None, Some("program-root")] {
            let mut wire = plain_wire.clone();
            if let Some(parent_id) = parent_id {
                wire["data"]["programToolCallId"] = json!(parent_id);
            }
            let typed: ProgrammaticToolCallEvent = serde_json::from_value(wire.clone()).unwrap();
            assert_eq!(typed.program_tool_call_id.as_deref(), parent_id);
            assert_eq!(serde_json::to_value(typed).unwrap(), wire, "{event_type}");

            wire["checkpoint"] = json!(true);
            let checkpointed: SessionEventWithMetadata<ProgrammaticToolCallEvent> =
                serde_json::from_value(wire.clone()).unwrap();
            assert_eq!(checkpointed.checkpoint, Some(true));
            assert_eq!(
                checkpointed.event.program_tool_call_id.as_deref(),
                parent_id
            );
            assert_eq!(
                serde_json::to_value(checkpointed).unwrap(),
                wire,
                "{event_type} checkpoint"
            );
        }
        for invalid in [json!(42), json!(false), json!([]), json!({})] {
            let mut wire = plain_wire.clone();
            wire["data"]["programToolCallId"] = invalid;
            assert!(
                serde_json::from_value::<ProgrammaticToolCallEvent>(wire.clone()).is_err(),
                "invalid ownership accepted: {wire}"
            );
        }
    }
}

#[test]
fn builtin_agent_allowlist_preserves_omission_empty_and_subset_on_create_and_resume() {
    for agents in [
        None,
        Some(Vec::<String>::new()),
        Some(vec!["explore".into()]),
    ] {
        let mut create = CreateSessionOptions::default();
        let mut resume = ResumeSessionOptions::new(SessionId::new("allowlist-session"));
        if let Some(ref agents) = agents {
            create = create.with_agents(|group| group.with_included_builtin_agents(agents.clone()));
            resume = resume.with_agents(|group| group.with_included_builtin_agents(agents.clone()));
        }
        let create = serde_json::to_value(create.into_wire(None).unwrap().0).unwrap();
        let resume = serde_json::to_value(resume.into_wire().unwrap().0).unwrap();
        for payload in [create, resume] {
            match &agents {
                None => assert!(
                    payload["agents"].get("includedBuiltinAgents").is_none(),
                    "{payload}"
                ),
                Some(agents) => {
                    assert_eq!(payload["agents"]["includedBuiltinAgents"], json!(agents))
                }
            }
        }
    }
}

#[test]
fn grouped_credentials_preserve_empty_token_byok_semantics() {
    for token in ["", "session-token"] {
        let provider: super::NamedProviderConfig = serde_json::from_value(json!({
            "name": "gateway", "type": "openai", "baseUrl": "https://provider.example",
        }))
        .unwrap();
        let create = CreateSessionOptions::default()
            .with_inference(|group| group.with_providers(vec![provider.clone()]))
            .with_github(|group| group.with_token(token))
            .into_wire(None)
            .map(|(wire, _)| serde_json::to_value(wire).unwrap());
        let resume = ResumeSessionOptions::new(SessionId::from("credentials"))
            .with_inference(|group| group.with_providers(vec![provider]))
            .with_github(|group| group.with_token(token))
            .into_wire()
            .map(|(wire, _)| serde_json::to_value(wire).unwrap());
        for result in [create, resume] {
            let payload = result.unwrap();
            assert_eq!(payload["github"]["token"], token);
            assert_eq!(payload["inference"]["providers"][0]["type"], "openai");
            assert!(payload["inference"].get("provider").is_none());
        }
    }
}

#[test]
fn default_provider_preserves_omitted_and_null_on_create_and_resume() {
    for default in [None, Some(None), Some(Some("gateway".to_string()))] {
        let mut inference = super::SessionInferenceOptions::new().with_providers(vec![
            super::NamedProviderConfig::new("gateway", "https://provider.example")
                .with_wire_api("responses")
                .with_transport("websockets")
                .with_api_key_command("credential-helper"),
        ]);
        inference.default_provider = default.clone();
        let capi = super::CapiSessionOptions::new().with_enabled(false);
        let create = CreateSessionOptions::default()
            .with_inference(|_| inference.clone())
            .with_github(|group| group.with_capi(capi.clone()));
        let resume = ResumeSessionOptions::new(SessionId::from("routing"))
            .with_inference(|_| inference)
            .with_github(|group| group.with_capi(capi));
        for payload in [
            serde_json::to_value(create.into_wire(None).unwrap().0).unwrap(),
            serde_json::to_value(resume.into_wire().unwrap().0).unwrap(),
        ] {
            match &default {
                None => assert!(payload["inference"].get("defaultProvider").is_none()),
                Some(value) => assert_eq!(payload["inference"]["defaultProvider"], json!(value)),
            }
            assert_eq!(payload["github"]["capi"]["enabled"], false);
            assert_eq!(
                payload["inference"]["providers"][0]["transport"],
                "websockets"
            );
            assert_eq!(
                payload["inference"]["providers"][0]["apiKeyCommand"],
                "credential-helper"
            );
        }
    }
}

#[test]
fn service_tier_is_forwarded_on_create_and_resume_and_omitted_when_unset() {
    use super::{ServiceTier, ServiceTierOptions};

    let flex = ServiceTierOptions {
        tier: ServiceTier::Flex,
        timeout_seconds: Some(120),
        fallback_tier: Some(ServiceTier::Default),
    };
    let create = CreateSessionOptions::default()
        .with_inference(|group| group.with_service_tier(flex))
        .into_wire(None)
        .map(|(wire, _)| serde_json::to_value(wire).unwrap())
        .unwrap();
    assert_eq!(
        create["inference"]["serviceTier"],
        json!({ "tier": "flex", "timeoutSeconds": 120, "fallbackTier": "default" })
    );

    let off = ServiceTierOptions {
        tier: ServiceTier::Default,
        timeout_seconds: None,
        fallback_tier: None,
    };
    let resume = ResumeSessionOptions::new(SessionId::from("tier"))
        .with_inference(|group| group.with_service_tier(off))
        .into_wire()
        .map(|(wire, _)| serde_json::to_value(wire).unwrap())
        .unwrap();
    assert_eq!(
        resume["inference"]["serviceTier"],
        json!({ "tier": "default" })
    );

    let unset = ResumeSessionOptions::new(SessionId::from("tier"))
        .into_wire()
        .map(|(wire, _)| serde_json::to_value(wire).unwrap())
        .unwrap();
    assert!(
        unset
            .get("inference")
            .and_then(|inference| inference.get("serviceTier"))
            .is_none(),
        "{unset}"
    );
}

#[test]
fn programmatic_typed_first_event_preserves_null_parent() {
    use super::{ProgrammaticToolCallEvent, SessionEventWithMetadata};

    let mut wire = json!({
        "id": "event-0",
        "timestamp": "2026-11-06T00:00:00Z",
        "parentId": null,
        "type": "session.info",
        "data": {"infoType": "status", "message": "Initial event"}
    });
    let typed: ProgrammaticToolCallEvent = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(typed.event.parent_id, None);
    assert_eq!(typed.program_tool_call_id, None);
    assert_eq!(serde_json::to_value(&typed).unwrap(), wire);

    wire["checkpoint"] = json!(true);
    let checkpointed = SessionEventWithMetadata {
        event: typed,
        checkpoint: Some(true),
    };
    assert_eq!(serde_json::to_value(checkpointed).unwrap(), wire);
}

#[test]
#[should_panic(expected = "tool parameter schema must be a JSON object")]
fn tool_with_parameters_panics_on_non_object_value() {
    let _ = Tool::new("noop").with_parameters(json!(null));
}

#[test]
fn mcp_servers_serialize_in_insertion_order() {
    use indexmap::IndexMap;

    // Regression: `mcp_servers` was a `HashMap`, so the server keys (and
    // thus the `session.create` payload) serialized in a per-process
    // random order; `IndexMap` pins them to insertion order. The long
    // sequence makes a `HashMap` regression reproduce this exact order by
    // chance only 1/N!, avoiding a flaky false pass.
    let order = [
        "zebra", "quartz", "delta", "ivy", "mango", "bravo", "xenon", "amber", "falcon", "ceres",
        "nova", "kelp", "otter", "yodel", "plum", "garnet",
    ];
    let mut servers = IndexMap::new();
    for name in order {
        servers.insert(
            name.to_string(),
            McpServerConfig::Stdio(McpStdioServerConfig {
                command: "run".to_string(),
                ..Default::default()
            }),
        );
    }

    let (wire, _runtime) = CreateSessionOptions::default()
        .with_mcp(|group| group.with_servers(servers))
        .into_wire(None)
        .expect("into_wire should succeed");
    let json = serde_json::to_string(&wire).expect("serialize wire");

    let positions: Vec<usize> = order
        .iter()
        .map(|name| {
            json.find(&format!("\"{name}\""))
                .unwrap_or_else(|| panic!("server {name} missing from wire JSON"))
        })
        .collect();
    let mut ascending = positions.clone();
    ascending.sort_unstable();
    assert_eq!(
        positions, ascending,
        "mcp server keys must serialize in insertion order: {json}"
    );
}

#[test]
fn mcp_servers_serialize_defer_tools() {
    use indexmap::IndexMap;

    let mut servers = IndexMap::new();
    servers.insert(
        "local".to_string(),
        McpServerConfig::Stdio(McpStdioServerConfig {
            command: "run".to_string(),
            defer_tools: Some(DeferMode::Never),
            ..Default::default()
        }),
    );
    servers.insert(
        "remote".to_string(),
        McpServerConfig::Http(McpHttpServerConfig {
            url: "https://example.com/mcp".to_string(),
            defer_tools: Some(DeferMode::Auto),
            ..Default::default()
        }),
    );
    servers.insert(
        "plain".to_string(),
        McpServerConfig::Stdio(McpStdioServerConfig {
            command: "run".to_string(),
            ..Default::default()
        }),
    );

    let (wire, _runtime) = CreateSessionOptions::default()
        .with_mcp(|group| group.with_servers(servers))
        .into_wire(None)
        .expect("into_wire should succeed");
    let json = serde_json::to_value(&wire).expect("serialize wire");
    let servers = &json["mcp"]["servers"];
    assert_eq!(servers["local"]["deferTools"], json!("never"));
    assert_eq!(servers["remote"]["deferTools"], json!("auto"));
    assert!(servers["plain"].get("deferTools").is_none());

    let parsed: McpServerConfig = serde_json::from_value(servers["local"].clone()).unwrap();
    match parsed {
        McpServerConfig::Stdio(config) => assert_eq!(config.defer_tools, Some(DeferMode::Never)),
        other => panic!("expected stdio config, got {other:?}"),
    }
}

#[test]
fn custom_agent_serializes_typed_mcp_and_parsed_hooks_on_create_and_resume() {
    let hooks = std::collections::HashMap::from([(
        "postToolUse".into(),
        vec![std::collections::HashMap::from([(
            "revision".into(),
            json!(9007199254740993_u64),
        )])],
    )]);
    let agent = super::CustomAgentConfig::new("authored", "Review")
        .with_parsed_hooks(Some(hooks))
        .with_mcp_servers(
            [(
                "typed".into(),
                McpServerConfig::Stdio(McpStdioServerConfig {
                    command: "node".into(),
                    tools: Some(vec![]),
                    ..Default::default()
                }),
            )]
            .into_iter()
            .collect(),
        );
    let create = CreateSessionOptions::default()
        .with_agents(|group| group.with_definitions([agent.clone()]))
        .into_wire(None)
        .unwrap()
        .0;
    let resume = ResumeSessionOptions::new(SessionId::new("authored"))
        .with_agents(|group| group.with_definitions([agent]))
        .into_wire()
        .unwrap()
        .0;
    for payload in [
        serde_json::to_value(create).unwrap(),
        serde_json::to_value(resume).unwrap(),
    ] {
        let servers = &payload["agents"]["definitions"][0]["mcpServers"];
        assert_eq!(
            payload["agents"]["definitions"][0]["hooks"]["postToolUse"][0]["revision"],
            json!(9007199254740993_u64)
        );
        assert_eq!(
            servers,
            &json!({ "typed": { "type": "stdio", "command": "node", "tools": [] } })
        );
    }
}

#[test]
fn provider_config_api_key_command_round_trips_and_is_optional() {
    let command = "credential-helper --profile sdk";
    let provider = ProviderConfig::new("https://models.example.test").with_api_key_command(command);
    let wire = serde_json::to_value(&provider).unwrap();
    assert_eq!(wire["apiKeyCommand"], command);
    let round_trip: ProviderConfig = serde_json::from_value(wire).unwrap();
    assert_eq!(round_trip.api_key_command.as_deref(), Some(command));
    assert!(!format!("{provider:?}").contains(command));
    let omitted = serde_json::to_value(ProviderConfig::new("https://models.example.test")).unwrap();
    assert!(omitted.get("apiKeyCommand").is_none());
}

#[test]
fn ensures_display_names_for_variants_that_support_them() {
    let mut attachments = vec![
        Attachment::File {
            path: PathBuf::from("/tmp/file.rs"),
            display_name: None,
            line_range: None,
        },
        Attachment::Selection {
            file_path: PathBuf::from("/tmp/src/lib.rs"),
            display_name: None,
            text: "fn main() {}".to_string(),
            selection: AttachmentSelectionRange {
                start: AttachmentSelectionPosition {
                    line: 0,
                    character: 0,
                },
                end: AttachmentSelectionPosition {
                    line: 0,
                    character: 10,
                },
            },
        },
        Attachment::Blob {
            data: "Zm9v".to_string(),
            mime_type: "image/png".to_string(),
            display_name: None,
        },
        Attachment::GitHubReference {
            number: 7,
            title: "Track regressions".to_string(),
            reference_type: GitHubReferenceType::Issue,
            state: "open".to_string(),
            url: "https://example.com/issues/7".to_string(),
        },
        Attachment::File {
            path: PathBuf::from("/tmp/notes.md"),
            display_name: Some("Release notes".to_string()),
            line_range: None,
        },
        Attachment::File {
            path: PathBuf::from("/tmp/blank.md"),
            display_name: Some("  ".to_string()),
            line_range: None,
        },
    ];

    ensure_attachment_display_names(&mut attachments);

    assert_eq!(attachments[0].display_name(), Some("file.rs"));
    assert_eq!(attachments[1].display_name(), Some("lib.rs"));
    assert_eq!(attachments[2].display_name(), Some("attachment"));
    assert_eq!(attachments[3].display_name(), None);
    assert_eq!(
        attachments[3].label(),
        Some("Track regressions".to_string())
    );
    // A caller's label is kept; only a blank one is replaced.
    assert_eq!(attachments[4].display_name(), Some("Release notes"));
    assert_eq!(attachments[5].display_name(), Some("blank.md"));
}

#[test]
fn github_anchored_attachment_variants_round_trip() {
    let cases = vec![
        (
            "github_commit",
            json!({
                "type": "github_commit",
                "message": "Fix the thing",
                "oid": "abc123",
                "repo": { "id": 1, "name": "repo", "owner": "octocat" },
                "url": "https://github.com/octocat/repo/commit/abc123"
            }),
        ),
        (
            "github_release",
            json!({
                "type": "github_release",
                "name": "v1.2.3",
                "repo": { "name": "repo", "owner": "octocat" },
                "tagName": "v1.2.3",
                "url": "https://github.com/octocat/repo/releases/tag/v1.2.3"
            }),
        ),
        (
            "github_actions_job",
            json!({
                "type": "github_actions_job",
                "conclusion": "failure",
                "jobId": 99,
                "jobName": "build",
                "repo": { "name": "repo", "owner": "octocat" },
                "url": "https://github.com/octocat/repo/actions/runs/1/job/99",
                "workflowName": "CI"
            }),
        ),
        (
            "github_repository",
            json!({
                "type": "github_repository",
                "description": "An example repository",
                "ref": "main",
                "repo": { "name": "repo", "owner": "octocat" },
                "url": "https://github.com/octocat/repo"
            }),
        ),
        (
            "github_file_diff",
            json!({
                "type": "github_file_diff",
                "base": {
                    "path": "src/lib.rs",
                    "ref": "main",
                    "repo": { "name": "repo", "owner": "octocat" }
                },
                "head": {
                    "path": "src/lib.rs",
                    "ref": "feature",
                    "repo": { "name": "repo", "owner": "octocat" }
                },
                "url": "https://github.com/octocat/repo/compare/main...feature"
            }),
        ),
        (
            "github_tree_comparison",
            json!({
                "type": "github_tree_comparison",
                "base": {
                    "repo": { "name": "repo", "owner": "octocat" },
                    "revision": "main"
                },
                "head": {
                    "repo": { "name": "repo", "owner": "octocat" },
                    "revision": "feature"
                },
                "url": "https://github.com/octocat/repo/compare/main...feature"
            }),
        ),
        (
            "github_url",
            json!({
                "type": "github_url",
                "url": "https://github.com/octocat/repo/wiki"
            }),
        ),
        (
            "github_file",
            json!({
                "type": "github_file",
                "path": "src/main.rs",
                "ref": "main",
                "repo": { "name": "repo", "owner": "octocat" },
                "url": "https://github.com/octocat/repo/blob/main/src/main.rs"
            }),
        ),
        (
            "github_snippet",
            json!({
                "type": "github_snippet",
                "lineRange": { "start": 10, "end": 20 },
                "path": "src/main.rs",
                "ref": "main",
                "repo": { "name": "repo", "owner": "octocat" },
                "url": "https://github.com/octocat/repo/blob/main/src/main.rs#L10-L20"
            }),
        ),
    ];

    for (expected_type, input) in cases {
        let attachment: Attachment = serde_json::from_value(input.clone())
            .unwrap_or_else(|err| panic!("{expected_type} should deserialize: {err}"));

        // Serialize to a string first: parsing into `serde_json::Value` would
        // silently dedupe a duplicate `type` key, hiding the exact regression
        // this test guards against (e.g. a wrapped generated struct emitting its
        // own `type` alongside the enum tag).
        let serialized_string = serde_json::to_string(&attachment)
            .unwrap_or_else(|err| panic!("{expected_type} should serialize: {err}"));

        // Exactly one `type` key, carrying the expected discriminator.
        assert_eq!(
            serialized_string.matches("\"type\":").count(),
            1,
            "{expected_type} must serialize a single `type` key"
        );

        let serialized: serde_json::Value = serde_json::from_str(&serialized_string)
            .unwrap_or_else(|err| panic!("{expected_type} should reparse: {err}"));
        assert_eq!(
            serialized.get("type").and_then(|value| value.as_str()),
            Some(expected_type),
            "{expected_type} must serialize the correct discriminator"
        );

        // Round-trips without dropping fields.
        assert_eq!(
            serialized, input,
            "{expected_type} should round-trip without data loss"
        );
        let reparsed: Attachment = serde_json::from_value(serialized)
            .unwrap_or_else(|err| panic!("{expected_type} should re-deserialize: {err}"));
        assert_eq!(
            reparsed, attachment,
            "{expected_type} should re-deserialize to the same value"
        );
    }
}

#[test]
fn session_configs_redact_sandbox_config_in_debug() {
    let sandbox: SandboxConfig = serde_json::from_value(json!({
        "enabled": true,
        "userPolicy": {
            "network": {
                "proxy": { "url": "http://proxy.example", "password": "proxy-secret" }
            }
        }
    }))
    .unwrap();
    let create = CreateSessionOptions::default()
        .with_permissions(|group| group.with_sandbox(sandbox.clone()));
    let resume = ResumeSessionOptions::new(SessionId::from("resume-sandbox"))
        .with_permissions(|group| group.with_sandbox(sandbox));
    for debug in [format!("{create:?}"), format!("{resume:?}")] {
        assert!(!debug.contains("proxy-secret"), "{debug}");
    }
}

#[test]
fn elicitation_companions_redact_form_and_image_content_in_debug() {
    let metadata = json!({
        "github.com/copilot/ask-user-images": {
            "version": 1,
            "attachments": {"screenshot": [{
                "type": "image", "data": "private-image-bytes", "mimeType": "image/png",
            }]},
        },
    });
    let request: super::ElicitationRequestWithMetadata = serde_json::from_value(json!({
        "message": "private-question", "_meta": metadata,
    }))
    .unwrap();
    let result: super::ElicitationResultWithMetadata = serde_json::from_value(json!({
        "action": "accept", "content": {"screenshot": "private-answer"}, "_meta": metadata,
    }))
    .unwrap();
    for debug in [format!("{request:?}"), format!("{result:?}")] {
        for secret in ["private-question", "private-answer", "private-image-bytes"] {
            assert!(!debug.contains(secret), "{debug}");
        }
    }
}

#[test]
fn permission_request_data_approval_policy_prefers_runtime_and_fails_closed_on_older_runtimes() {
    let runtime_assisted = PermissionRequestData {
        managed_approval_required: Some(true),
        extra: json!({
            "permissionRequest": { "kind": "mcp", "managedApprovalRequired": true },
            "approvalPolicy": {
                "hostAutoApprovalAllowed": false,
                "canAcceptAssistedApproval": true,
            },
        }),
        ..Default::default()
    };
    let policy = runtime_assisted.approval_policy();
    assert!(!policy.host_auto_approval_allowed);
    assert!(policy.can_accept_assisted_approval);
    assert!(!runtime_assisted.host_auto_approval_allowed());
    assert!(runtime_assisted.can_accept_assisted_approval());
    assert!(!runtime_assisted.requires_human_approval());

    // Older runtime without approvalPolicy: unmanaged non-bypass allows host auto-approval
    // (including explicit JSON null flags); managed or sandbox-bypass fails closed.
    let older_plain = PermissionRequestData {
        extra: json!({
            "permissionRequest": { "kind": "shell", "managedApprovalRequired": null },
            "promptRequest": {
                "kind": "commands",
                "assistedApproval": { "recommendation": "approve" },
            },
        }),
        ..Default::default()
    };
    let older_plain_policy = older_plain.approval_policy();
    assert!(older_plain_policy.host_auto_approval_allowed);
    assert!(!older_plain_policy.can_accept_assisted_approval);
    assert!(older_plain.host_auto_approval_allowed());
    assert!(!older_plain.can_accept_assisted_approval());
    assert!(!older_plain.requires_human_approval());

    let older_managed = PermissionRequestData {
        managed_approval_required: Some(true),
        extra: json!({
            "permissionRequest": { "kind": "shell", "managedApprovalRequired": true },
            "promptRequest": {
                "kind": "commands",
                "assistedApproval": { "recommendation": "approve" },
            },
        }),
        ..Default::default()
    };
    assert!(!older_managed.host_auto_approval_allowed());
    assert!(!older_managed.can_accept_assisted_approval());
    assert!(older_managed.requires_human_approval());

    let sandbox_bypass = PermissionRequestData {
        extra: json!({
            "permissionRequest": { "kind": "shell", "requestSandboxBypass": true },
            "promptRequest": {
                "kind": "commands",
                "assistedApproval": { "recommendation": "approve" },
            },
        }),
        ..Default::default()
    };
    assert!(!sandbox_bypass.host_auto_approval_allowed());
    assert!(!sandbox_bypass.can_accept_assisted_approval());
    assert!(sandbox_bypass.requires_human_approval());

    // Default/empty and malformed payloads fail closed to human approval.
    let empty = PermissionRequestData::default();
    assert!(!empty.host_auto_approval_allowed());
    assert!(!empty.can_accept_assisted_approval());
    assert!(empty.requires_human_approval());

    let malformed = PermissionRequestData {
        extra: json!({ "permissionRequest": "not-an-object" }),
        ..Default::default()
    };
    assert!(!malformed.host_auto_approval_allowed());
    assert!(!malformed.can_accept_assisted_approval());
    assert!(malformed.requires_human_approval());
}
