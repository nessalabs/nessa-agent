use super::{
    conversation_tools::{code, identity},
    owner_ask::parse,
};
use crate::application::{
    transcript::{ATTACHMENT, READ, SEARCH, WHOAMI},
    AgentToolRequest, ConversationService,
};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::product::generated::{
    ConversationReadAttachmentParams, ConversationReadTranscriptParams,
    ConversationSearchTranscriptParams,
};
use serde_json::{json, Value};
use tokio::sync::watch;

pub(super) fn handles(tool: &str) -> bool {
    matches!(tool, WHOAMI | READ | SEARCH | ATTACHMENT)
}

pub(super) fn definitions() -> Vec<Value> {
    let schema: Value = serde_json::from_str(include_str!("../../../../protocol/product/v1.json"))
        .expect("valid product schema");
    let tools = [
            (WHOAMI, "ConversationWhoamiParams", "Show this session’s title, selected model and access, fork ancestry, visible child agents, delegating chat and suggested tools."),
            (READ, "ConversationReadTranscriptParams", "Read this chat newest first, including copied fork text. Set includeTools for reported tool inputs and results. Pass next as before for older turns. A clipped turn has shortened text or tool activity."),
            (SEARCH, "ConversationSearchTranscriptParams", "Find literal text in this chat's messages and tool activity, ignoring case. Set before to the current turn index to exclude the search itself. Pass next as before even on empty pages until absent."),
            (ATTACHMENT, "ConversationReadAttachmentParams", "Read an upload by attachmentId from read_transcript. Omit offset for a native image when it fits. Otherwise decode base64 data and continue at nextOffset until absent."),
        ];
    tools
        .into_iter()
        .map(|(name, params, description)| {
            let mut input = schema["$defs"][params].clone();
            input["properties"]
                .as_object_mut()
                .expect("object params")
                .remove("conversationId");
            input["required"]
                .as_array_mut()
                .expect("required fields")
                .retain(|key| key != "conversationId");
            json!({"name":name,"description":description,"inputSchema":input,
                "annotations":{"readOnlyHint":true,"destructiveHint":false,"openWorldHint":false}})
        })
        .collect()
}

#[cfg(test)]
pub(super) fn checked(tool: &str, mut arguments: Value) -> Result<(), String> {
    let args = arguments.as_object_mut().ok_or("invalid_request")?;
    if args.contains_key("conversationId") || args.values().any(Value::is_null) {
        return Err("invalid_request".into());
    }
    if tool == WHOAMI {
        return if args.is_empty() {
            Ok(())
        } else {
            Err("invalid_request".into())
        };
    }
    args.insert(
        "conversationId".into(),
        json!("00000000-0000-4000-8000-000000000001"),
    );
    match tool {
        READ => parse::<ConversationReadTranscriptParams>(arguments).map(|_| ()),
        SEARCH => parse::<ConversationSearchTranscriptParams>(arguments).map(|_| ()),
        ATTACHMENT => parse::<ConversationReadAttachmentParams>(arguments).map(|_| ()),
        _ => Err("invalid_request".into()),
    }
}

pub(super) async fn run(
    service: ConversationService,
    source: ConversationId,
    call: String,
    tool: String,
    mut arguments: Value,
    stop: watch::Receiver<bool>,
) -> Result<Value, String> {
    let args = arguments.as_object_mut().ok_or("invalid_request")?;
    if args.contains_key("conversationId") || args.values().any(Value::is_null) {
        return Err("invalid_request".into());
    }
    if tool == WHOAMI && !args.is_empty() {
        return Err("invalid_request".into());
    }
    args.insert("conversationId".into(), json!(source.to_string()));
    let command = identity(&source, &call, &tool);
    let admitted = service
        .admit_agent_tool(
            source,
            call.clone(),
            tool.clone(),
            None,
            AgentToolRequest {
                logical: call,
                command,
            },
            stop,
        )
        .await
        .map_err(code)?;
    let id = admitted.conversation();
    let caller = admitted.caller();
    let result = match tool.as_str() {
        WHOAMI => {
            let identity = service.whoami(id, &caller).await.map_err(code)?;
            if identity.active_execution_id.as_deref() != Some(admitted.execution()) {
                return Err("temporarily_unavailable".into());
            }
            serde_json::to_value(identity)
        }
        READ => {
            let p: ConversationReadTranscriptParams = parse(arguments)?;
            serde_json::to_value(
                service
                    .read_transcript(
                        id,
                        &caller,
                        p.before,
                        p.limit,
                        p.include_tools.unwrap_or(false),
                        None,
                    )
                    .await
                    .map_err(code)?,
            )
        }
        SEARCH => {
            let p: ConversationSearchTranscriptParams = parse(arguments)?;
            serde_json::to_value(
                service
                    .read_transcript(id, &caller, p.before, p.limit, true, Some(&p.query))
                    .await
                    .map_err(code)?,
            )
        }
        ATTACHMENT => {
            let p: ConversationReadAttachmentParams = parse(arguments)?;
            let image_budget = if p.offset.is_none() {
                (super::infrastructure::MAX_BUILT_IN_LINE_BYTES - 4096) / 4 * 3
            } else {
                0
            };
            let range = service
                .attachment_range(
                    id,
                    &caller,
                    &p.attachment_id,
                    p.offset.unwrap_or_default(),
                    image_budget,
                )
                .await
                .map_err(code)?;
            if p.offset.is_none()
                && nessa_sdk::domain::common::value_objects::ImageMediaType::parse(&range.mime_type)
                    .is_ok()
                && range.next_offset.is_none()
            {
                return Ok(
                    json!({"content":[{"type":"image","mimeType":range.mime_type,"data":range.data}],"structuredContent":{"attachmentId":range.attachment_id,"mimeType":range.mime_type,"size":range.size},"isError":false}),
                );
            }
            serde_json::to_value(range)
        }
        _ => return Err("invalid_request".into()),
    };
    result
        .map(super::conversation_tools::answer)
        .map_err(|_| "temporarily_unavailable".into())
}
