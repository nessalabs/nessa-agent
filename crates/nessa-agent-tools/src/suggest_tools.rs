use super::conversation_tools::{code, identity};
use super::owner_ask::parse;
use nessa_conversation::application::{
    AgentToolRequest, ConversationService, SuggestError, SUGGEST_TOOLS_TOOL,
};
use nessa_conversation::domain::ProjectTool;
use nessa_conversation_core::ConversationId;
use nessa_session_view::agent_view::MAX_VIEW_LINE_CHARS;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::watch;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Suggestion {
    tools: Vec<String>,
    why: String,
}

fn what_it_shows(tool: ProjectTool) -> &'static str {
    match tool {
        ProjectTool::Services => {
            "services: programs that keep running, such as a web server, with their logs"
        }
        ProjectTool::Keys => {
            "keys: which API keys and passwords the project uses, never what they are"
        }
        ProjectTool::Database => {
            "database: the tables of the project's Postgres or SQLite database"
        }
        ProjectTool::Api => "api: the requests in the project's .http files, to send and read",
    }
}

pub(super) fn is_suggest_tool(tool: &str) -> bool {
    tool == SUGGEST_TOOLS_TOOL
}

pub(super) fn definition(to_suggest: &[ProjectTool]) -> Option<Value> {
    if to_suggest.is_empty() {
        return None;
    }
    let names: Vec<_> = to_suggest.iter().map(|tool| tool.as_str()).collect();
    let shown: Vec<_> = to_suggest.iter().map(|tool| what_it_shows(*tool)).collect();
    Some(json!({
        "name": SUGGEST_TOOLS_TOOL,
        "description": format!("Suggest pages Nessa can keep beside every chat of this project, once you have seen that the project needs them: {}. The person gets one card in this chat where they add the ones they want or say not now, and is never asked again for this project, so name every one that would help and no other. It is for the person: you need none of these pages for your own work. You don't hear what they chose, so go on with your work and don't ask in words too.", shown.join("; ")),
        "inputSchema": {
            "type": "object",
            "properties": {
                "tools": {"type": "array", "minItems": 1, "maxItems": names.len(), "uniqueItems": true, "items": {"type": "string", "enum": names}},
                "why": {"type": "string", "minLength": 1, "maxLength": MAX_VIEW_LINE_CHARS, "description": "What in this project needs them, in a few plain words: It has a web server and a Postgres database."},
            },
            "required": ["tools", "why"],
            "additionalProperties": false,
        },
        "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": false},
    }))
}

fn refused(why: &SuggestError) -> String {
    match why {
        SuggestError::NotHere => {
            "not_here: only a chat in a person's own project can suggest tools".into()
        }
        SuggestError::NotThePerson => {
            "not_the_person: suggest tools only in a turn the person started".into()
        }
        SuggestError::TurnedOff => "turned_off: the person wants no suggestions of tools".into(),
        SuggestError::AskedAlready => {
            "asked_already: the person was asked for this project, so don't ask again".into()
        }
        SuggestError::NotNeeded(tool) => format!(
            "not_needed: the person already chose what to do with {}",
            tool.as_str()
        ),
        SuggestError::Invalid => "invalid_request".into(),
        SuggestError::View(why) => why.code().into(),
        SuggestError::Unavailable => "tools_unavailable".into(),
    }
}

pub(super) async fn run(
    service: ConversationService,
    source: ConversationId,
    call: String,
    arguments: Value,
    stop: watch::Receiver<bool>,
) -> Result<Value, String> {
    let Suggestion { tools, why } = parse(arguments)?;
    let tools: Option<Vec<_>> = tools.iter().map(|name| ProjectTool::parse(name)).collect();
    let tools = tools.ok_or("invalid_request")?;
    let names = AgentToolRequest {
        logical: call.clone(),
        command: identity(&source, &call, SUGGEST_TOOLS_TOOL),
    };
    let tool = SUGGEST_TOOLS_TOOL.to_owned();
    let admitted = service
        .admit_agent_tool(source, call.clone(), tool, None, names, stop)
        .await
        .map_err(code)?;
    service
        .suggest_tools(&admitted, &call, tools, &why)
        .await
        .map_err(|why| refused(&why))?;
    Ok(json!({ "state": "shown" }))
}

#[cfg(test)]
#[path = "../tests/conversation/suggest_tools.rs"]
mod tests;
