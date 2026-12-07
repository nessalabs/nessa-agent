//! AGENT-003 (d): every recorded error frame keeps the answer each agent's
//! error reader gives it today.
use super::usage_limit::ObservedRateLimit;
use super::worker::provider_failure_with;
use crate::application::agent_execution::agents::{AgentError, UsageLimitProvider};
use crate::infrastructure::acp::profile::ErrorWire;
use crate::infrastructure::json_rpc::RpcError;
use serde_json::{json, Map, Value};

#[path = "../../../../../../verification/agents/golden.rs"]
mod golden;

const AGENTS: &[(&str, Option<ErrorWire>)] = &[
    ("claude", Some(ErrorWire::Claude)),
    ("codex", Some(ErrorWire::Codex)),
    ("opencode", None),
    ("kiro", None),
];

fn answer(error: &AgentError) -> Value {
    match error {
        AgentError::AuthenticationRequired { diagnostic } => json!({
            "signIn": true,
            "diagnostic": diagnostic.as_ref().map(|text| text.as_str()),
        }),
        AgentError::UsageLimitReached(limit) => json!({
            "usageLimit": {
                "provider": match limit.provider() {
                    UsageLimitProvider::Claude => "claude",
                    UsageLimitProvider::Codex => "codex",
                },
                "kind": format!("{:?}", limit.kind()),
                "recovery": format!("{:?}", limit.recovery()),
                "resetsAtMs": limit.resets_at_ms(),
                "diagnostic": limit.diagnostic().map(|text| text.as_str()),
            },
            "leavesWorkOwed": error.leaves_work_owed(),
        }),
        other => {
            json!({ "other": format!("{other:?}"), "leavesWorkOwed": other.leaves_work_owed() })
        }
    }
}

#[test]
fn spec_agent_003_golden_unchanged_error_classification() {
    let frames = golden::golden_input("error-frames.json");
    let mut by_agent = Map::new();
    for (agent, wire) in AGENTS {
        let mut answers = Map::new();
        for frame in frames.as_array().unwrap() {
            let observed = frame
                .get("observed")
                .filter(|value| !value.is_null())
                .map(|meta| ObservedRateLimit {
                    claude: Some(meta.clone()),
                });
            let error = provider_failure_with(
                "prompt",
                RpcError {
                    code: frame["code"].as_i64().unwrap(),
                    message: frame["message"].as_str().map(str::to_owned),
                    data: frame.get("data").filter(|value| !value.is_null()).cloned(),
                },
                observed.as_ref(),
                *wire,
            );
            answers.insert(frame["name"].as_str().unwrap().to_owned(), answer(&error));
        }
        by_agent.insert((*agent).to_owned(), Value::Object(answers));
    }
    golden::assert_golden("error-classification.json", &Value::Object(by_agent));
}
