use std::time::Duration;

use nessa_product_values::TimeLimit;
use nessa_protocol::product::generated::ProductMethod;
use serde_json::Value;

pub fn surface_call_wait(method: &str, params: &Value) -> Duration {
    let own =
        ProductMethod::parse(method).map_or(TimeLimit::Ordinary, ProductMethod::answered_within);
    own.wait_for(params).max(
        ProductMethod::McpCallTool
            .answered_within()
            .wait_for(params),
    )
}
