use std::time::Duration;

use serde::Deserialize;

const BUDGETS: &str = include_str!("../../../../protocol/defaults/agent-startup-budgets.json");

#[derive(Deserialize)]
struct Budgets {
    deletion: Deletion,
    client: Client,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Deletion {
    worst_case_ms: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Client {
    margin_ms: u64,
}

pub(super) fn of_a_deletion() -> Duration {
    let budgets: Budgets = serde_json::from_str(BUDGETS).expect("agent startup budgets must parse");
    Duration::from_millis(budgets.deletion.worst_case_ms)
        .saturating_add(Duration::from_millis(budgets.client.margin_ms / 2))
}
