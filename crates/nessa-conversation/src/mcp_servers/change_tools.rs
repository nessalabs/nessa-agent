//! `read_changes` and `set_change_guide`: the agent's side of change review
//! (#1568, `docs/design/change-review.md`), bound to the conversation its
//! turn runs in and admitted under Cedar `changes.read` and
//! `changes.guide_write`.
use crate::application::{
    AgentToolRequest, ChangesFailure, ConversationChanges, ConversationService, READ_CHANGES_TOOL,
    SET_CHANGE_GUIDE_TOOL,
};
use crate::mcp_servers::owner_ask::parse;
use nessa_changes::application::{wire, ChangesError, ChangesRead};
use nessa_protocol::conversation::domain::ConversationId;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::watch;

pub(super) fn is_change_tool(tool: &str) -> bool {
    tool == READ_CHANGES_TOOL || tool == SET_CHANGE_GUIDE_TOOL
}

pub(super) fn definitions() -> Vec<Value> {
    vec![
        json!({
            "name": READ_CHANGES_TOOL,
            "description": "Read what changed in the git repository that holds this conversation's folder: every file changed against the base branch (commits on this branch, staged and unstaged edits, untracked files), with its status and line counts, and the listing's version. Nothing is written to the repository. A long list comes in pages: pass the answer's next as from to read the rest; every page of one version lists the same files. state is ready, notRepository, elsewhere or folderMissing; only ready has files.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "from": {"type": "integer", "minimum": 0, "description": "The first file to list, from a previous answer's next."},
                },
                "additionalProperties": false,
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": false},
        }),
        json!({
            "name": SET_CHANGE_GUIDE_TOOL,
            "description": "Write the guide a reviewer reads for this change: an overview (title, summary, 3 to 5 points, the flow before and after as sequence diagrams, or why the flow did not change), 1 to 6 core parts in reading order each with the files that do it, and smaller changes in labelled groups. Every changed file must be in a part or a group. version is the version read_changes answered; if anything changed since, this answers guide_stale with the current version: read the changes again and write the guide for it. Lines are 1-based and inclusive, on the new side (the old side for a deleted file). Refusals name what to fix.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "version": {"type": "string", "description": "The version read_changes answered."},
                    "guide": nessa_changes::infrastructure::guide_input_schema(),
                },
                "required": ["version", "guide"],
                "additionalProperties": false,
            },
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
        }),
    ]
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ReadChanges {
    #[serde(default, deserialize_with = "crate::mcp_servers::owner_ask::supplied")]
    from: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct SetGuide {
    version: String,
    guide: Box<nessa_protocol::product::generated::ChangeGuide>,
}

/// How the server shapes an answer, a refusal, and what fits one answer.
pub(super) struct Replies {
    pub(super) answer: fn(Value) -> Value,
    pub(super) failed: fn(&str) -> Value,
    pub(super) fits: fn(&Value) -> bool,
}

/// Runs one change tool to its final answer.
pub(super) async fn run(
    service: ConversationService,
    source: ConversationId,
    call: String,
    tool: String,
    arguments: Value,
    stop: watch::Receiver<bool>,
    replies: Replies,
) -> Value {
    let Replies {
        answer,
        failed,
        fits,
    } = replies;
    let request = match tool.as_str() {
        READ_CHANGES_TOOL => parse::<ReadChanges>(arguments).map(Request::Read),
        _ => parse::<SetGuide>(arguments).map(Request::Set),
    };
    let request = match request {
        Ok(request) => request,
        Err(code) => return failed(&code),
    };
    let command = super::conversation_tools::identity(&source, &call, &tool);
    let admitted = match service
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
    {
        Ok(admitted) => admitted,
        Err(error) => return failed(&super::conversation_tools::code(error)),
    };
    match request {
        Request::Read(read) => match service.agent_read_changes(&admitted).await {
            Ok(changes) => answer(page(&changes, read.from.unwrap_or(0), fits)),
            Err(failure) => refused(&failure, failed),
        },
        Request::Set(set) => {
            let guide = serde_json::to_value(&set.guide).unwrap_or(Value::Null);
            match service
                .agent_set_change_guide(&admitted, &set.version, guide)
                .await
            {
                Ok((root, version)) => answer(json!({
                    "stored": true,
                    "version": version.to_string(),
                    "root": root.to_string_lossy(),
                })),
                Err(failure) => refused(&failure, failed),
            }
        }
    }
}

enum Request {
    Read(ReadChanges),
    Set(SetGuide),
}

/// One page of `changes`, from file `from`, as many files as fit one answer.
fn page(changes: &ConversationChanges, from: u64, fits: fn(&Value) -> bool) -> Value {
    let read = match changes {
        ConversationChanges::Elsewhere => None,
        ConversationChanges::Read(read) => Some(read),
    };
    let Some(ChangesRead::Ready(ready)) = read else {
        return json!({"state": wire::read_result(read).state});
    };
    let totals = ready.listing.totals();
    let mut page = json!({
        "state": "ready",
        "version": ready.listing.version().to_string(),
        "root": ready.root.to_string_lossy(),
        "repository": {
            "name": ready.repository.name,
            "branch": ready.repository.branch,
            "base": ready.repository.base_ref,
        },
        "totals": {"files": totals.files, "additions": totals.additions, "deletions": totals.deletions},
        "truncated": ready.listing.truncated(),
        "files": [],
    });
    let files = ready.listing.files();
    let start = usize::try_from(from).unwrap_or(usize::MAX).min(files.len());
    let mut next = files.len();
    for (at, file) in files.iter().enumerate().skip(start) {
        let mut entry = json!({
            "path": file.path.as_str(),
            "status": file.status.as_str(),
            "additions": file.additions,
            "deletions": file.deletions,
        });
        if let Some(old) = &file.old_path {
            entry["oldPath"] = json!(old.as_str());
        }
        if file.binary {
            entry["binary"] = json!(true);
        }
        page["files"]
            .as_array_mut()
            .expect("files is a list")
            .push(entry);
        page["next"] = json!(at + 1);
        if !fits(&page) {
            page["files"].as_array_mut().expect("files is a list").pop();
            next = at;
            break;
        }
    }
    if next < files.len() {
        page["next"] = json!(next);
    } else if let Some(fields) = page.as_object_mut() {
        fields.remove("next");
    }
    page
}

fn refused(failure: &ChangesFailure, failed: fn(&str) -> Value) -> Value {
    let error = match failure {
        ChangesFailure::NotFound => return failed("conversation_not_found"),
        ChangesFailure::Unavailable => return failed("agent_tools_unavailable"),
        ChangesFailure::Changes(error) => error,
    };
    let Some(code) = wire::error_code(error) else {
        return failed("temporarily_unavailable");
    };
    let mut value = json!({"error": code.as_str(), "message": wire::error_message(error)});
    if let ChangesError::Guide(nessa_changes::domain::GuideRefusal::Stale { current }) = error {
        value["currentVersion"] = json!(current.as_str());
    }
    json!({"content":[{"type":"text","text":value.to_string()}],"structuredContent":value,"isError":true})
}

#[cfg(test)]
#[path = "../../tests/conversation/change_tools.rs"]
mod tests;
