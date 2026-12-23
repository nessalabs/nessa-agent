use nessa_contract_work::shapes::McpAppReference;
use nessa_product_codecs::mcp_apps::names_an_app;

use super::conversation::conversation_id;

pub(super) fn counted_mount(params: &serde_json::Value) -> Option<CountedMount> {
    let object = params.as_object()?;
    let conversation = object.get("conversationId")?.as_str()?;
    let reference: McpAppReference = serde_json::from_value(object.get("app")?.clone()).ok()?;
    let conversation = conversation_id(conversation).ok()?;
    names_an_app(&reference).then(|| CountedMount {
        conversation_id: conversation.to_string(),
        execution_id: reference.execution_id,
        tool_id: reference.tool_id,
        instance_id: reference.instance_id,
    })
}

pub(super) struct CountedMount {
    pub conversation_id: String,
    pub execution_id: String,
    pub tool_id: String,
    pub instance_id: String,
}

#[cfg(test)]
#[path = "../../tests/product/mcp_apps.rs"]
mod tests;
