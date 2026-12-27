use std::time::Duration;

use nessa_gateway::product::method_list::ProductMethod;
use nessa_product_values::TimeLimit;
use serde_json::Value;

pub fn surface_call_wait(method: &str, params: &Value) -> Duration {
    let own =
        ProductMethod::parse(method).map_or(TimeLimit::Ordinary, ProductMethod::answered_within);
    own.wait_for(params).max(
        ProductMethod::McpAppsCallTool
            .answered_within()
            .wait_for(params),
    )
}
