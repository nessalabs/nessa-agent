use super::{
    conversation_tools::{code, identity},
    owner_ask::parse,
};
use crate::application::{
    transcript::{ATTACHMENT, READ, SEARCH, WHOAMI},
    AgentToolRequest, ConversationService,
};
use nessa_conversation_core::ConversationId;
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

pub(super) enum TranscriptArgs {
    Whoami,
    Read(ConversationReadTranscriptParams),
    Search(ConversationSearchTranscriptParams),
    Attachment(ConversationReadAttachmentParams),
}

pub(super) fn parse_args(
    tool: &str,
    source: &ConversationId,
    mut arguments: Value,
) -> Result<TranscriptArgs, String> {
    let args = arguments.as_object_mut().ok_or("invalid_request")?;
    if args.contains_key("conversationId") || args.values().any(Value::is_null) {
        return Err("invalid_request".into());
    }
    if tool == WHOAMI && !args.is_empty() {
        return Err("invalid_request".into());
    }
    args.insert("conversationId".into(), json!(source.to_string()));
    match tool {
        WHOAMI => Ok(TranscriptArgs::Whoami),
        READ => Ok(TranscriptArgs::Read(parse(arguments)?)),
        SEARCH => Ok(TranscriptArgs::Search(parse(arguments)?)),
        ATTACHMENT => Ok(TranscriptArgs::Attachment(parse(arguments)?)),
        _ => Err("invalid_request".into()),
    }
}

pub(super) async fn run(
    service: ConversationService,
    source: ConversationId,
    call: String,
    tool: String,
    arguments: Value,
    stop: watch::Receiver<bool>,
) -> Result<Value, String> {
    let parsed = parse_args(&tool, &source, arguments)?;
    let command = identity(&source, &call, &tool);
    let admitted = service
        .admit_agent_tool(
            source,
            call.clone(),
            tool,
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
    let result = match parsed {
        TranscriptArgs::Whoami => {
            let identity = service.whoami(id, &caller).await.map_err(code)?;
            if identity.active_execution_id.as_deref() != Some(admitted.execution()) {
                return Err("temporarily_unavailable".into());
            }
            serde_json::to_value(identity)
        }
        TranscriptArgs::Read(p) => serde_json::to_value(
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
        ),
        TranscriptArgs::Search(p) => serde_json::to_value(
            service
                .read_transcript(id, &caller, p.before, p.limit, true, Some(&p.query))
                .await
                .map_err(code)?,
        ),
        TranscriptArgs::Attachment(p) => {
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
                && nessa_agent_domain::common::value_objects::ImageMediaType::parse(
                    &range.mime_type,
                )
                .is_ok()
                && range.next_offset.is_none()
            {
                return Ok(
                    json!({"content":[{"type":"image","mimeType":range.mime_type,"data":range.data}],"structuredContent":{"attachmentId":range.attachment_id,"mimeType":range.mime_type,"size":range.size},"isError":false}),
                );
            }
            serde_json::to_value(range)
        }
    };
    result
        .map(super::conversation_tools::answer)
        .map_err(|_| "temporarily_unavailable".into())
}
