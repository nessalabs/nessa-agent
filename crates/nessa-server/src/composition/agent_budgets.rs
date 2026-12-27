use crate::conversation::application::ConversationDeletionBudgets;
use serde::Deserialize;
use std::{sync::LazyLock, time::Duration};

const BUDGETS_JSON: &str = include_str!("../../../../protocol/defaults/agent-startup-budgets.json");

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AgentBudgets {
    launch_ms: u64,
    startup_ms: u64,
    shutdown_grace_ms: u64,
    kill_timeout_ms: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeletionBudgets {
    stop_ms: u64,
    history_lease_ms: u64,
}

#[derive(Debug, Deserialize)]
struct Budgets {
    agent: AgentBudgets,
    deletion: DeletionBudgets,
}

static BUDGETS: LazyLock<Budgets> = LazyLock::new(|| {
    serde_json::from_str(BUDGETS_JSON)
        .expect("protocol/defaults/agent-startup-budgets.json must parse")
});

pub(super) fn launch_timeout() -> Duration {
    Duration::from_millis(BUDGETS.agent.launch_ms)
}

pub(super) fn startup_timeout() -> Duration {
    Duration::from_millis(BUDGETS.agent.startup_ms)
}

pub(super) fn shutdown_grace() -> Duration {
    Duration::from_millis(BUDGETS.agent.shutdown_grace_ms)
}

pub(super) fn kill_timeout() -> Duration {
    Duration::from_millis(BUDGETS.agent.kill_timeout_ms)
}

pub(super) fn deletion() -> ConversationDeletionBudgets {
    ConversationDeletionBudgets {
        stop: Duration::from_millis(BUDGETS.deletion.stop_ms),
        history_lease: Duration::from_millis(BUDGETS.deletion.history_lease_ms),
    }
}
