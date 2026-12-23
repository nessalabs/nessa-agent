use std::time::Duration;

use nessa_product_values::TimeLimit;
use nessa_protocol::product::generated::{product_method, ProductMethod};
use serde_json::Value;

/// How long `nessa call` and `nessa mcp` wait for one call. It is never less
/// than the wait for an app's call: the gateway holds only the methods that
/// come through its one way in to their own limit.
pub fn surface_call_wait(method: &str, params: &Value) -> Duration {
    let own = product_method(method).map_or(TimeLimit::Ordinary, ProductMethod::answered_within);
    own.wait_for(params).max(
        ProductMethod::McpCallTool
            .answered_within()
            .wait_for(params),
    )
}
