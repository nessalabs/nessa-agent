//! `read_changes` and `set_change_guide`: the agent's side of change review
//! (#1568, `docs/design/change-review.md`), bound to the conversation its
//! turn runs in and admitted under Cedar `changes.read` and
//! `changes.guide_write`.
use crate::application::{
    AgentToolRequest, ChangesFailure, ConversationChanges, ConversationService, READ_CHANGES_TOOL,
    SET_CHANGE_GUIDE_TOOL,
};
use crate::mcp_servers::owner_ask::parse;
use nessa_changes::application::{ChangesError, ChangesRead};
use nessa_changes::infrastructure::wire;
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
            "description": "Read what changed in the git repository that holds this conversation's folder: every file changed against the base (commits on this branch, staged and unstaged edits, untracked files) with its status and line counts, the repository's base commit, and the listing's version. Nothing is written to the repository. Use repository.baseCommit for git diff <baseCommit> -- <path> rather than working out the base yourself. An answer holds at most 100 files: when it has next, call again with page {version, offset: next} for the rest of the same listing. state is ready, moved (that listing is no longer kept: read again without page), notRepository, elsewhere or folderMissing; only ready has files.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "page": {
                        "type": "object",
                        "properties": {
                            "version": {"type": "string", "description": "The version an earlier answer named."},
                            "offset": {"type": "integer", "minimum": 0, "description": "The next an earlier answer named."},
                        },
                        "required": ["version", "offset"],
                        "additionalProperties": false,
                    },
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
#[serde(deny_unknown_fields)]
pub(super) struct ReadChanges {
    #[serde(default, deserialize_with = "crate::mcp_servers::owner_ask::supplied")]
    page: Option<Page>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    version: String,
    offset: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct SetGuide {
    version: String,
    guide: Box<nessa_protocol::product::generated::ChangeGuide>,
}

fn answer(value: Value, failed: fn(&str) -> Value) -> Value {
    let text = value.to_string();
    if text.len() > MAX_TOOL_PAGE_BYTES {
        return failed("tool_result_too_large");
    }
    json!({"content":[{"type":"text","text":text}],"structuredContent":value,"isError":false})
}

/// Runs one change tool to its final answer.
pub(super) async fn run(
    service: ConversationService,
    source: ConversationId,
    call: String,
    tool: String,
    arguments: Value,
    stop: watch::Receiver<bool>,
    failed: fn(&str) -> Value,
) -> Value {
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
        Request::Read(ReadChanges { page }) => match service
            .agent_read_changes(&admitted, page.as_ref().map(|page| page.version.as_str()))
            .await
        {
            Ok(changes) => match listing(&changes, page.map_or(0, |page| page.offset)) {
                Some(value) => answer(value, failed),
                None => failed("invalid_request"),
            },
            Err(failure) => refused(&failure, failed),
        },
        Request::Set(set) => {
            let guide = serde_json::to_value(&set.guide).unwrap_or(Value::Null);
            match service
                .agent_set_change_guide(&admitted, &set.version, guide)
                .await
            {
                Ok((root, version)) => answer(
                    json!({
                        "stored": true,
                        "version": version.to_string(),
                        "root": root.to_string_lossy(),
                    }),
                    failed,
                ),
                Err(failure) => refused(&failure, failed),
            }
        }
    }
}

enum Request {
    Read(ReadChanges),
    Set(SetGuide),
}

/// The most files one `read_changes` answer holds.
const MAX_TOOL_ROWS: usize = 100;
/// The most bytes of JSON one `read_changes` answer takes.
const MAX_TOOL_PAGE_BYTES: usize = 16 * 1024;

/// One page of `changes` from row `offset`, without blobs: at most
/// [`MAX_TOOL_ROWS`] rows and [`MAX_TOOL_PAGE_BYTES`], and at least one row
/// unless the listing is empty. `None` when `offset` is past the last row.
fn listing(changes: &ConversationChanges, offset: u64) -> Option<Value> {
    let read = match changes {
        ConversationChanges::Elsewhere => None,
        ConversationChanges::Read(read) => Some(read),
    };
    let Some(ChangesRead::Ready(ready)) = read else {
        let state = wire::read_result(read, 0).map(|result| result.state);
        return Some(json!({"state": state}));
    };
    let rows = ready.listing.files();
    let start = usize::try_from(offset).ok()?;
    if start > rows.len() || (start == rows.len() && !rows.is_empty()) {
        return None;
    }
    let totals = ready.listing.totals();
    let mut page = json!({
        "state": "ready",
        "version": ready.listing.version().to_string(),
        "root": ready.root.to_string_lossy(),
        "repository": {
            "name": ready.repository.name,
            "branch": ready.repository.branch,
            "baseRef": ready.repository.base_ref,
            "baseCommit": ready.repository.base_commit.as_ref().map(ToString::to_string),
        },
        "totals": {"files": totals.files, "additions": totals.additions, "deletions": totals.deletions},
        "truncated": ready.listing.truncated(),
        "offset": offset,
        "next": rows.len(),
        "files": [],
    });
    let mut bytes = page.to_string().len();
    let mut taken = Vec::new();
    for file in rows.iter().skip(start).take(MAX_TOOL_ROWS) {
        let row = json!({
            "path": file.path.as_str(),
            "oldPath": file.old_path.as_ref().map(|old| old.as_str()),
            "status": file.status.as_str(),
            "additions": file.additions,
            "deletions": file.deletions,
            "binary": file.binary,
        });
        let cost = row.to_string().len() + 1;
        if !taken.is_empty() && bytes + cost > MAX_TOOL_PAGE_BYTES {
            break;
        }
        bytes += cost;
        taken.push(row);
    }
    let end = start + taken.len();
    page["files"] = Value::Array(taken);
    if end < rows.len() {
        page["next"] = json!(end);
    } else if let Some(fields) = page.as_object_mut() {
        fields.remove("next");
    }
    Some(page)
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
