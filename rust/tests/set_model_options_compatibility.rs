#![cfg(test)]

use copilot_sdk::session::Session;
use copilot_sdk::{Error, SetModelOptions};

// `SetModelOptions` is an exhaustive public struct, so callers may build and
// match it with struct literals naming its five fields. The compaction
// decision is a separate `switch_model` argument for that reason.
fn legacy_options() -> SetModelOptions {
    SetModelOptions {
        reasoning_effort: Some("high".into()),
        reasoning_summary: None,
        context_tier: None,
        model_capabilities: None,
        auto_tier: None,
    }
}

async fn _legacy_set_model_literal(session: &Session) -> Result<(), Error> {
    session
        .set_model(
            "gpt-4.1",
            Some(SetModelOptions {
                reasoning_effort: None,
                reasoning_summary: None,
                context_tier: None,
                model_capabilities: None,
                auto_tier: None,
            }),
        )
        .await
}

#[test]
fn set_model_options_preserves_exhaustive_literals_and_patterns() {
    let SetModelOptions {
        reasoning_effort,
        reasoning_summary: _,
        context_tier: _,
        model_capabilities: _,
        auto_tier: _,
    } = legacy_options();
    assert_eq!(reasoning_effort.as_deref(), Some("high"));
}
