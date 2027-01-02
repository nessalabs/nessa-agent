use super::{
    conversation_tools::{code, identity, MAX_ANSWER_BYTES},
    owner_ask::parse,
};
use nessa_contract_sessions::shapes::{
    AttachmentsReadParams, SessionsGetTranscriptParams, SessionsSearchTranscriptParams,
};
use nessa_conversation::application::{
    transcript::{ATTACHMENT, OTHER_CHAT, READ, SEARCH, WHOAMI},
    AgentToolRequest, ConversationError, ConversationService,
};
use nessa_conversation_core::ConversationId;
use serde_json::{json, Value};
use tokio::sync::watch;

pub(super) fn handles(tool: &str) -> bool {
    matches!(tool, WHOAMI | READ | SEARCH | ATTACHMENT)
}

pub(super) fn definitions() -> Vec<Value> {
    let schema: Value = serde_json::from_str(nessa_contract_sessions::schema::SCHEMA_JSON)
        .expect("valid sessions schema");
    let tools = [
        (
            WHOAMI,
            "SessionsGetIdentityParams",
            "Show this session’s title, selected model and access, fork ancestry, visible child agents, delegating chat and suggested tools. project names the project this chat is in, if any, leadThreadId the chat that leads it, and leads whether that is this one. ownerStartedTurn is false in a turn a report or another person started: create_thread, subscribe, stop_thread and close_thread are refused in it, and so is send_message, except from the chat that leads the project in a turn a report or a project notice started.",
        ),
        (
            READ,
            "SessionsGetTranscriptParams",
            "Read this chat newest first, or, from the chat that leads a project, another chat of that project by its threadId from list_threads. Copied fork text is included. Set includeTools for reported tool inputs and results. Pass next as before for older turns. A clipped turn has shortened text or tool activity. A turn's link opens its reply for the person, or what was said where nothing was answered: to point the person at it, make words of your reply a Markdown link to it, copied exactly, such as [what we decided](link).",
        ),
        (
            SEARCH,
            "SessionsSearchTranscriptParams",
            "Find literal text in this chat's messages and tool activity, ignoring case, or in those of another chat of the project this one leads, by its threadId. Set before to the current turn index to exclude the search itself. Pass next as before even on empty pages until absent. Use a turn's link as read_transcript says.",
        ),
        (
            ATTACHMENT,
            "AttachmentsReadParams",
            "Read an upload by attachmentId from read_transcript. Omit offset for a native image when it fits. Otherwise decode base64 data and continue at nextOffset until absent.",
        ),
    ];
    tools
        .into_iter()
        .map(|(name, params, description)| {
            let mut input = schema["$defs"][params].clone();
            input["properties"]
                .as_object_mut()
                .expect("object params")
                .remove("sessionId");
            if matches!(name, READ | SEARCH) {
                input["properties"][OTHER_CHAT] = json!({"type": "string", "description": "Another chat of the project this chat leads. Leave it out for this chat."});
            }
            input["required"]
                .as_array_mut()
                .expect("required fields")
                .retain(|key| key != "sessionId");
            json!({"name":name,"description":description,"inputSchema":input,
                "annotations":{"readOnlyHint":true,"destructiveHint":false,"openWorldHint":false}})
        })
        .collect()
}

const NOT_IN_YOUR_PROJECT: &str = "not_in_your_project: only the chat that leads a project reads another chat, and only one of that project";

pub(super) fn thread_named(tool: &str, arguments: &mut Value) -> Result<Option<String>, String> {
    if !matches!(tool, READ | SEARCH) {
        return Ok(None);
    }
    match arguments
        .as_object_mut()
        .and_then(|fields| fields.remove(OTHER_CHAT))
    {
        None => Ok(None),
        Some(Value::String(named)) => Ok(Some(named)),
        Some(_) => Err("invalid_request".into()),
    }
}

fn with_links(id: &ConversationId, mut page: Value) -> Value {
    let mut size = page.to_string().len();
    for item in page["items"].as_array_mut().into_iter().flatten() {
        let Some(turn) = item["turnId"].as_str() else {
            continue;
        };
        let replied = item["reply"]
            .as_str()
            .is_some_and(|reply| !reply.is_empty());
        let link = id.turn_address(turn, replied);
        size += link.len() + r#","link":"""#.len();
        if size > MAX_ANSWER_BYTES {
            break;
        }
        item["link"] = link.into();
    }
    page
}

pub(super) enum TranscriptArgs {
    Whoami,
    Read(SessionsGetTranscriptParams),
    Search(SessionsSearchTranscriptParams),
    Attachment(AttachmentsReadParams),
}

pub(super) fn parse_args(
    tool: &str,
    source: &ConversationId,
    mut arguments: Value,
) -> Result<TranscriptArgs, String> {
    let args = arguments.as_object_mut().ok_or("invalid_request")?;
    if args.contains_key("sessionId") || args.values().any(Value::is_null) {
        return Err("invalid_request".into());
    }
    if tool == WHOAMI && !args.is_empty() {
        return Err("invalid_request".into());
    }
    args.insert("sessionId".into(), json!(source.to_string()));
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
    mut arguments: Value,
    stop: watch::Receiver<bool>,
) -> Result<Value, String> {
    let other = thread_named(&tool, &mut arguments)?
        .map(|named| ConversationId::new(&named).map_err(|_| "invalid_request".to_owned()))
        .transpose()?
        .filter(|named| named != &source);
    let parsed = parse_args(&tool, &source, arguments)?;
    let command = identity(&source, &call, &tool);
    let refused = |error| match error {
        ConversationError::NotFound if other.is_some() => NOT_IN_YOUR_PROJECT.to_owned(),
        error => code(error),
    };
    let admitted = service
        .admit_agent_tool(
            source,
            call.clone(),
            tool,
            other.clone(),
            AgentToolRequest {
                logical: call,
                command,
            },
            stop,
        )
        .await
        .map_err(refused)?;
    let id = other.as_ref().unwrap_or(admitted.conversation());
    let caller = admitted.caller();
    let result = match parsed {
        TranscriptArgs::Whoami => {
            let identity = service.whoami(id, &caller).await.map_err(code)?;
            if identity.active_turn_id.as_deref() != Some(admitted.execution()) {
                return Err("busy".into());
            }
            let project = service.project_told(id, &caller).await.map_err(code)?;
            serde_json::to_value(identity).map(|mut answer| {
                answer["ownerStartedTurn"] = admitted.owner_initiated().into();
                if let Some(project) = project {
                    answer["project"] = json!({
                        "projectId": project.id,
                        "name": project.name,
                        "leads": project.lead.as_ref() == Some(id),
                    });
                    if let Some(lead) = project.lead {
                        answer["project"]["leadThreadId"] = lead.to_string().into();
                    }
                }
                answer
            })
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
        )
        .map(|page| with_links(id, page)),
        TranscriptArgs::Search(p) => serde_json::to_value(
            service
                .read_transcript(id, &caller, p.before, p.limit, true, Some(&p.query))
                .await
                .map_err(code)?,
        )
        .map(|page| with_links(id, page)),
        TranscriptArgs::Attachment(p) => {
            let image_budget = if p.offset.is_none() {
                (nessa_mcp_servers::application::MAX_BUILT_IN_LINE_BYTES - 4096) / 4 * 3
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
                    &range.media_type,
                )
                .is_ok()
                && range.next_offset.is_none()
            {
                return Ok(
                    json!({"content":[{"type":"image","mimeType":range.media_type,"data":range.data}],"structuredContent":{"attachmentId":range.attachment_id,"mimeType":range.media_type,"size":range.size},"isError":false}),
                );
            }
            serde_json::to_value(range)
        }
    };
    if let Some(other) = &other {
        service
            .check_project_read(&admitted, other)
            .await
            .map_err(refused)?;
    }
    result
        .map(super::conversation_tools::answer)
        .map_err(|_| "busy".into())
}

#[cfg(test)]
mod tests {
    use super::{definitions, with_links, ATTACHMENT, MAX_ANSWER_BYTES, OTHER_CHAT, READ, SEARCH};
    use nessa_conversation_core::ConversationId;
    use serde_json::{json, Value};

    fn page(turns: usize, said: usize) -> Value {
        let item = |turn: usize| json!({"turn": turn, "turnId": "(".repeat(256), "said": "a".repeat(said), "reply": "b"});
        json!({"items": (0..turns).map(item).collect::<Vec<_>>()})
    }

    #[test]
    fn spec_review_011_only_one_argument_names_another_chat() {
        for tool in definitions() {
            let name = tool["name"].as_str().unwrap();
            let mut takes: Vec<_> = tool["inputSchema"]["properties"]
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            takes.sort_unstable();
            let expected: &[&str] = match name {
                READ => &["before", "includeTools", "limit", OTHER_CHAT],
                SEARCH => &["before", "limit", "query", OTHER_CHAT],
                ATTACHMENT => &["attachmentId", "offset"],
                _ => continue,
            };
            assert_eq!(takes, expected, "{name}");
        }
    }

    #[test]
    fn spec_thread_017_links_never_push_an_answer_past_its_bound() {
        let id = ConversationId::new("fcd9bdb0-1111-4222-8333-444455556666").unwrap();
        let linked = with_links(&id, page(50, 280));
        assert!(linked.to_string().len() <= MAX_ANSWER_BYTES);
        assert_eq!(
            linked["items"][0]["link"],
            id.turn_address(&"(".repeat(256), true)
        );
        assert!(linked["items"][49]["link"].is_null());
        let copied = json!({"items": [{"turn": 0, "said": "copied", "reply": ""}]});
        assert_eq!(with_links(&id, copied.clone()), copied);
    }
}
