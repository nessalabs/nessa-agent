use crate::owner_ask::{parse, supplied};
use nessa_agent_ports::agent_execution::sessions::{ArtifactId, ArtifactName};
use nessa_chat_artifacts::investigation::{
    EvidenceKind, Given, Helps, Part, State, Tie, Touches, Unseen, Went, MAX_CELLS, MAX_CLAIMS,
    MAX_CLAIM_ID, MAX_EVIDENCE, MAX_ITEMS, MAX_LABEL, MAX_LINE, MAX_PATH, MAX_QUOTE, MAX_ROWS,
    MAX_TEXT, MAX_URL,
};
use nessa_chat_artifacts::{
    ChatArtifacts, InvestigationError, InvestigationTarget, MAX_FILES_LOOKED_UP,
};
use nessa_chat_ports::INVESTIGATION_SUFFIX;
use nessa_conversation::application::{
    AgentToolRequest, ConversationService, SHOW_INVESTIGATION_TOOL,
};
use nessa_conversation_core::ConversationId;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::sync::Arc;
use tokio::sync::watch;

const MAX_NAME: usize = (ArtifactName::MAX_BYTES - INVESTIGATION_SUFFIX.len()) / 4;

pub(super) fn is_investigation_tool(tool: &str) -> bool {
    tool == SHOW_INVESTIGATION_TOOL
}

fn text(most: usize, description: &str) -> Value {
    json!({"type": "string", "minLength": 1, "maxLength": most, "description": description})
}

fn list(most: usize, items: Value, description: &str) -> Value {
    json!({"type": "array", "maxItems": most, "items": items, "description": description})
}

fn object(properties: Value, required: &[&str]) -> Value {
    json!({"type": "object", "properties": properties, "required": required, "additionalProperties": false})
}

fn evidence() -> Value {
    list(
        MAX_EVIDENCE,
        object(
            json!({
                "kind": {"type": "string", "enum": EvidenceKind::ALL, "description": "quote: words copied exactly from one line. absent: words you looked for in a file that are not in it. said: your own count or working, which the page shows as yours."},
                "text": text(MAX_QUOTE, "The words, or the count or working."),
                "path": text(MAX_PATH, "The file in this conversation's folder the words are in, or are not in. Nessa reads it and keeps the line. Save a log or a tool's answer to a file first, so that it can be looked up. Without a path a quote is shown as copied by you."),
                "url": text(MAX_URL, "Where the person can open the source."),
                "shows": text(MAX_TEXT, "What this tells us, in one plain sentence."),
            }),
            &["kind", "text"],
        ),
        "What it rests on.",
    )
}

fn properties() -> Map<String, Value> {
    let line = |description: &str| text(MAX_LINE, description);
    let fields = json!({
        "artifactId": {"type": "string", "minLength": ArtifactId::TEXT_BYTES, "maxLength": ArtifactId::TEXT_BYTES, "pattern": "^[0-9a-f]{32}$", "description": "The investigation to update, as the first call answered it. Leave it out to start one."},
        "name": text(MAX_NAME, "What to call a new one, in three to six words."),
        "question": line("What you were asked to find out, in the person's words. Needed to start."),
        "state": {"type": "string", "enum": State::ALL, "description": "looking: still at it. found: the cause was tested, or a log states it outright. likely: you read it in the code or the logs, nothing was tested. several: it takes more than one cause. not_found: you stop without one, which is a good result when you say what it could be."},
        "now": line("What you are looking at this moment, in a few words. Only while looking."),
        "answer": line("The cause in about eight plain words. With found, likely and several."),
        "summary": text(MAX_TEXT, "At most two plain sentences for someone who has one minute."),
        "since": text(MAX_LABEL, "Since when it happens, such as a time and a commit."),
        "history": object(json!({
            "title": text(MAX_LABEL, "What the picture shows."),
            "rows": {"type": "array", "minItems": 1, "maxItems": MAX_ROWS, "items": object(json!({
                "name": text(MAX_LABEL, "What this row follows."),
                "cells": {"type": "array", "minItems": 1, "maxItems": MAX_CELLS, "items": object(json!({
                    "went": {"type": "string", "enum": Went::ALL, "description": "none: it did not run or has no result."},
                    "label": text(MAX_LABEL, "When, and what happened."),
                    "url": text(MAX_URL, "The run."),
                }), &["went", "label"])},
            }), &["name", "cells"])},
        }), &["title", "rows"]),
        "claims": list(MAX_CLAIMS, object(json!({
            "id": text(MAX_CLAIM_ID, "A short name you choose, such as c1."),
            "say": line("One plain sentence that is true by itself."),
            "becauseOf": list(MAX_CLAIMS, text(MAX_CLAIM_ID, "A claim's id."), "The claims that cause this one. A last cause has none."),
            "tie": {"type": "string", "enum": Tie::ALL, "description": "How you know that those cause this."},
            "tieNote": text(MAX_TEXT, "What ties them, in one short sentence."),
            "evidence": evidence(),
        }), &["id"]), "From what people see down to its causes. A new one needs say and evidence. To correct one that is there already, give its id and only what was wrong: the rest of it and the other claims stay. Evidence you give takes the place of all the evidence it had. When you change say, check that the evidence it keeps still bears it out. When the sentence, the causes or a cause's sentence changes under a tie, say again how you know it, on the claim that has the tie (tie_needed); a tie you give takes the old tieNote with it."),
        "dropClaims": list(MAX_CLAIMS, text(MAX_CLAIM_ID, "A claim's id."), "Claims that turned out not to be so. A claim that named one as its cause needs another becauseOf in the same call."),
        "clear": list(Part::ALL.len(), json!({"type": "string", "enum": Part::ALL}), "Parts that were wrong and that nothing takes the place of. To empty a list, give it as []."),
        "ruledOut": list(MAX_ITEMS, object(json!({
            "say": line("What a careful reader would otherwise believe."),
            "why": text(MAX_TEXT, "Why it is not that."),
            "evidence": evidence(),
        }), &["say", "why"]), "Other explanations that are out."),
        "ideas": list(MAX_ITEMS, object(json!({
            "say": line("What it could be."),
            "wouldSettle": text(MAX_TEXT, "What would prove it or rule it out."),
            "evidence": evidence(),
        }), &["say"]), "Still open, best first."),
        "notSeen": list(MAX_ITEMS, object(json!({
            "what": line("What you could not look at."),
            "why": {"type": "string", "enum": Unseen::ALL},
            "matters": text(MAX_TEXT, "What it could change."),
        }), &["what", "why"]), "What you did not see."),
        "looseEnds": list(MAX_ITEMS, text(MAX_TEXT, "One fact."), "What the answer does not explain."),
        "next": object(json!({
            "do": text(MAX_TEXT, "One concrete step."),
            "touches": {"type": "string", "enum": Touches::ALL, "description": "What the step changes."},
        }), &["do", "touches"]),
        "tried": object(json!({
            "say": text(MAX_TEXT, "What you changed or ran, and what happened."),
            "held": {"type": "boolean", "description": "Whether the answer held."},
        }), &["say", "held"]),
        "secondLook": object(json!({
            "corrections": list(MAX_ITEMS, object(json!({
                "before": text(MAX_TEXT, "What it said before."),
                "why": text(MAX_TEXT, "Why that was wrong."),
                "claim": text(MAX_CLAIM_ID, "The claim that was corrected. Leave it out for the answer."),
            }), &["before", "why"]), "Empty when nothing had to change."),
        }), &["corrections"]),
        "improve": list(MAX_ITEMS, object(json!({
            "say": text(MAX_TEXT, "A log line, a number or a note that would have made this quicker."),
            "helps": {"type": "string", "enum": Helps::ALL},
        }), &["say", "helps"]), "What would make the next one quicker."),
    });
    match fields {
        Value::Object(fields) => fields,
        _ => Map::new(),
    }
}

pub(super) fn definition() -> Value {
    json!({
        "name": SHOW_INVESTIGATION_TOOL,
        "description": format!("Show the person an investigation as you do it: why something broke, is slow or is wrong. A page opens beside the chat with what you look at now, the answer, and the chain from what people see down to its causes, where every line opens to its evidence. Start it with a name and the question as soon as you begin, then call it again with its artifactId whenever you learn something; a handful of well chosen updates is enough. Each call changes only the fields it gives, so you can correct anything on the page at any time, also in a later turn: when you find a mistake, or the person says something is not right, check it, read the page with read_artifact (list_artifacts has its artifactId) and change just that, never start a second one. Nessa looks up every quote that has a path in this conversation's folder and refuses one that is not there (quote_not_found), or words said to be absent that are there (not_absent), or a file that is not text (not_text), so copy exactly; at most {MAX_FILES_LOOKED_UP} files a call. Write every sentence for someone who has not seen the problem. When an answer matters, have a second agent try to prove it wrong and give what it corrected as secondLook; a new answer clears summary and next, and a new answer or other claims clear tried and secondLook, so give them again when they still hold. Answers artifactId and version. A refusal writes nothing and names the place in at, such as claims.c1.evidence.0. Also refused: name_taken (artifactId has it), version_cap, lease_ended (your turn ended)."),
        "inputSchema": {
            "type": "object",
            "properties": properties(),
            "additionalProperties": false,
        },
        "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": false},
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Target {
    #[serde(default, deserialize_with = "supplied")]
    artifact_id: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    name: Option<String>,
}

pub(super) struct Call {
    target: Option<InvestigationTarget>,
    given: Given,
}

pub(super) fn checked(arguments: Value) -> Result<Call, String> {
    let Value::Object(mut fields) = arguments else {
        return Err("invalid_request".to_owned());
    };
    let mut target = Map::new();
    for field in ["artifactId", "name"] {
        if let Some(value) = fields.remove(field) {
            target.insert(field.to_owned(), value);
        }
    }
    let target: Target = parse(Value::Object(target))?;
    let artifact = target
        .artifact_id
        .map(|id| ArtifactId::parse(&id).map_err(|_| "invalid_request".to_owned()))
        .transpose()?;
    Ok(Call {
        target: match (artifact, target.name) {
            (Some(_), Some(_)) => return Err("invalid_request".to_owned()),
            (Some(artifact), None) => Some(InvestigationTarget::Update { artifact }),
            (None, Some(name)) => Some(InvestigationTarget::Start { name }),
            (None, None) => None,
        },
        given: parse(Value::Object(fields))?,
    })
}

fn refused(error: &InvestigationError) -> Value {
    let mut value = json!({"error": error.code()});
    if let Some(at) = error.at() {
        value["at"] = json!(at);
    }
    if let Some(artifact) = error.taken_by() {
        value["artifactId"] = json!(artifact.to_string());
    }
    value
}

pub(super) async fn run(
    service: ConversationService,
    artifacts: Option<Arc<ChatArtifacts>>,
    source: ConversationId,
    call: String,
    arguments: Value,
    stop: watch::Receiver<bool>,
) -> Result<Value, Value> {
    let code = |code: String| json!({"error": code});
    let asked = arguments.clone();
    let Call { target, given } = checked(arguments).map_err(code)?;
    let target = target.ok_or_else(|| json!({"error": "name_needed", "at": "name"}))?;
    let artifacts = artifacts.ok_or_else(|| json!({"error": "publish_unavailable"}))?;
    let command = super::conversation_tools::identity(&source, &call, SHOW_INVESTIGATION_TOOL);
    let admitted = service
        .admit_agent_tool(
            source,
            call.clone(),
            SHOW_INVESTIGATION_TOOL.to_owned(),
            None,
            AgentToolRequest {
                logical: call,
                command,
            },
            stop,
        )
        .await
        .map_err(|error| code(super::conversation_tools::code(error)))?;
    let written = artifacts
        .show_investigation(
            super::artifact_tools::agent_source(&admitted),
            target,
            given,
            &asked,
        )
        .await
        .map_err(|error| refused(&error))?;
    Ok(json!({
        "artifactId": written.id.to_string(),
        "version": written.version,
    }))
}
