use nessa_conversation::mcp_apps_wire::named_app;

use super::conversation::conversation_id;

pub(super) fn counted_mount(params: &serde_json::Value) -> Option<CountedMount> {
    let object = params.as_object()?;
    let conversation = object.get("conversationId")?.as_str()?;
    let reference = serde_json::from_value(object.get("app")?.clone()).ok()?;
    let conversation = conversation_id(conversation).ok()?;
    let reference = named_app(reference)?;
    Some(CountedMount {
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
