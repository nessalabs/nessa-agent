use crate::conversation::application::{AgentToolRequest, ConversationService, ASK_OWNER_TOOL};
use crate::mcp_servers::application::{BuiltInFuture, BuiltInServer};
use crate::mcp_servers::owner_ask::{owner_ask, owner_ask_input_schema};
use crate::product::{issue_entry_preview, issue_error_code};
use nessa_issues::application::{IssueError, IssueRef, IssuesService};
use nessa_issues::domain::{
    AgentMove, CommentBody, Description, Entry, EntryId, Intent, Issue, IssueId, Priority, Role,
    ThreadId, Title,
};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::conversation::view::OwnerAsk;
use nessa_sdk::domain::agent_execution::sessions::SessionId;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::{Arc, OnceLock};
use tokio::sync::watch;

const SERVER_NAME: &str = "nessa-issues";
const MAX_RESULT_BYTES: usize =
    nessa_sdk::domain::agent_execution::tools::MAX_STRUCTURED_RESULT_BYTES;
const READ_ENTRIES: usize = 20;
const DESCRIPTION_PREVIEW_BYTES: usize = 2 * 1024;
const READ_ENTRY_BUDGET_BYTES: usize = 20 * 1024;
const LIST_ISSUES: usize = 20;
const LIST_DESCRIPTION_BYTES: usize = 280;

pub(super) struct IssueTools {
    conversations: OnceLock<ConversationService>,
    issues: Arc<IssuesService>,
}

impl IssueTools {
    pub(super) fn new(issues: Arc<IssuesService>) -> Arc<Self> {
        Arc::new(Self {
            conversations: OnceLock::new(),
            issues,
        })
    }

    pub(super) fn attach(&self, service: ConversationService) {
        let _ = self.conversations.set(service);
    }
}

#[derive(Debug, PartialEq)]
enum Request {
    Mine,
    Read {
        issue: IssueId,
        before: Option<EntryId>,
    },
    Text {
        issue: IssueId,
        entry: Option<EntryId>,
    },
    Post {
        issue: IssueId,
        body: CommentBody,
        intent: Intent,
    },
    Ask {
        issue: IssueId,
        ask: Box<OwnerAsk>,
    },
    Move {
        issue: IssueId,
        version: u64,
        to: AgentMove,
    },
    Split {
        issue: IssueId,
        version: u64,
        title: Title,
        description: Description,
        priority: Priority,
    },
}

impl Request {
    fn issue(&self) -> Option<&IssueId> {
        match self {
            Self::Mine => None,
            Self::Read { issue, .. }
            | Self::Text { issue, .. }
            | Self::Post { issue, .. }
            | Self::Ask { issue, .. }
            | Self::Move { issue, .. }
            | Self::Split { issue, .. } => Some(issue),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoArguments {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ReadArguments {
    issue_id: String,
    before: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TextArguments {
    issue_id: String,
    entry_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct PostArguments {
    issue_id: String,
    body: String,
    intent: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct MoveArguments {
    issue_id: String,
    version: u64,
    to: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SplitArguments {
    issue_id: String,
    version: u64,
    title: String,
    description: Option<String>,
    priority: Option<String>,
}

const INVALID: &str = "invalid_request";

fn arguments<T: for<'de> Deserialize<'de>>(value: Value) -> Result<T, &'static str> {
    if !value.is_object() {
        return Err(INVALID);
    }
    serde_json::from_value(value).map_err(|_| INVALID)
}

fn entry_id(entry: &str) -> Result<EntryId, &'static str> {
    if !entry.starts_with("ent_") {
        return Err(INVALID);
    }
    EntryId::new(entry).map_err(|_| INVALID)
}

fn issue_id(value: &str) -> Result<IssueId, &'static str> {
    if !value.starts_with("iss_") {
        return Err(INVALID);
    }
    IssueId::new(value).map_err(|_| INVALID)
}

fn request(tool: &str, value: Value) -> Result<Request, &'static str> {
    Ok(match tool {
        "my_issues" => {
            let NoArguments {} = arguments(value)?;
            Request::Mine
        }
        "read_issue" => {
            let read: ReadArguments = arguments(value)?;
            Request::Read {
                issue: issue_id(&read.issue_id)?,
                before: read.before.as_deref().map(entry_id).transpose()?,
            }
        }
        "read_text" => {
            let text: TextArguments = arguments(value)?;
            Request::Text {
                issue: issue_id(&text.issue_id)?,
                entry: text.entry_id.as_deref().map(entry_id).transpose()?,
            }
        }
        "post_to_issue" => {
            let post: PostArguments = arguments(value)?;
            let intent = match post.intent.as_deref() {
                None => Intent::Update,
                Some(intent) => Intent::parse(intent).ok_or(INVALID)?,
            };
            if intent == Intent::Question {
                return Err(INVALID);
            }
            Request::Post {
                issue: issue_id(&post.issue_id)?,
                body: CommentBody::new(&post.body).map_err(|_| INVALID)?,
                intent,
            }
        }
        "ask_on_issue" => {
            let Value::Object(mut fields) = value else {
                return Err(INVALID);
            };
            let issue = match fields.remove("issueId") {
                Some(Value::String(issue)) => issue_id(&issue)?,
                _ => return Err(INVALID),
            };
            Request::Ask {
                issue,
                ask: Box::new(owner_ask(Value::Object(fields)).map_err(ask_refusal)?),
            }
        }
        "move_issue" => {
            let moved: MoveArguments = arguments(value)?;
            let to = match moved.to.as_str() {
                "review" => AgentMove::Submit,
                "working" => AgentMove::Rework,
                "done" => AgentMove::Finish,
                _ => return Err(INVALID),
            };
            Request::Move {
                issue: issue_id(&moved.issue_id)?,
                version: moved.version,
                to,
            }
        }
        "split_issue" => {
            let split: SplitArguments = arguments(value)?;
            Request::Split {
                issue: issue_id(&split.issue_id)?,
                version: split.version,
                title: Title::new(&split.title).map_err(|_| INVALID)?,
                description: Description::new(split.description.as_deref().unwrap_or(""))
                    .map_err(|_| INVALID)?,
                priority: match split.priority.as_deref() {
                    None => Priority::None,
                    Some(priority) => Priority::parse(priority).ok_or(INVALID)?,
                },
            }
        }
        _ => return Err(INVALID),
    })
}

fn ask_refusal(code: String) -> &'static str {
    ASK_CODES
        .iter()
        .find(|known| **known == code)
        .copied()
        .unwrap_or(INVALID)
}

const ASK_CODES: &[&str] = &[
    "ask_question_too_long",
    "ask_line_too_long",
    "ask_choices",
    "ask_recommended",
    "ask_not_one_line",
    "ask_details",
    "ask_auto_pick",
];

fn code(error: &IssueError) -> &'static str {
    issue_error_code(error).as_str()
}

fn failed(code: &str) -> Value {
    refused(json!({"error": code}))
}

fn refused(value: Value) -> Value {
    json!({"content":[{"type":"text","text":value.to_string()}],"isError":true})
}

fn answer(value: Value) -> Value {
    let text = value.to_string();
    if text.len() > MAX_RESULT_BYTES {
        return failed("issue_answer_too_large");
    }
    json!({"content":[{"type":"text","text":text}],"isError":false})
}

fn preview(text: &str, max: usize) -> (String, bool) {
    if text.len() <= max {
        return (text.to_owned(), false);
    }
    let mut cut = max;
    while !text.is_char_boundary(cut) {
        cut -= 1;
    }
    (format!("{}…", &text[..cut]), true)
}

fn summary(issue: &Issue, thread: &ThreadId) -> Value {
    summary_within(issue, thread, DESCRIPTION_PREVIEW_BYTES)
}

fn summary_within(issue: &Issue, thread: &ThreadId, description_bytes: usize) -> Value {
    let role = match issue.role_of(thread) {
        Some(Role::Lead) => "lead",
        Some(Role::Helper) => "helper",
        None => "none",
    };
    let (description, cut) = preview(issue.description.as_str(), description_bytes);
    let mut value = json!({
        "issueId": issue.id.as_str(),
        "number": issue.number.get(),
        "title": issue.title.as_str(),
        "status": issue.status.as_str(),
        "priority": issue.priority.as_str(),
        "version": issue.version,
        "yourRole": role,
        "description": description,
    });
    if cut {
        value["descriptionBytes"] = json!(issue.description.as_str().len());
    }
    value
}

fn entry_preview(entry: &Entry) -> Value {
    serde_json::to_value(issue_entry_preview(entry)).unwrap_or(Value::Null)
}

async fn ask(
    issues: &IssuesService,
    conversations: &ConversationService,
    source: &crate::conversation::application::AgentToolSource,
    thread: ThreadId,
    issue: IssueId,
    ask: OwnerAsk,
) -> Value {
    if let Err(error) = issues
        .thread_read(thread.clone(), IssueRef::Id(issue.clone()), None, 0)
        .await
    {
        return failed(code(&error));
    }
    let ask_id = ask.ask_id.clone();
    let body = match CommentBody::new(&ask.question) {
        Ok(body) => body,
        Err(_) => return failed(INVALID),
    };
    if let Err(error) = conversations
        .ask_owner(source.conversation(), source.asked_of(), ask)
        .await
    {
        return match error {
            crate::conversation::application::ConversationError::StaleRuleBasis(refusal) => {
                refused(crate::conversation::application::format_stale_rule_basis(
                    &refusal,
                ))
            }
            other => failed(crate::conversation::application::error_code(&other).as_str()),
        };
    }
    match issues
        .thread_post(
            thread,
            IssueRef::Id(issue),
            body,
            Intent::Question,
            Some(ask_id.clone()),
        )
        .await
    {
        Ok(entry) => answer(json!({
            "askId": ask_id,
            "entryId": entry.id.as_str(),
            "next": "The person's answer arrives as their next message in this conversation. End your turn now.",
        })),
        Err(error) => refused(json!({"error": code(&error), "askId": ask_id})),
    }
}

async fn run(issues: &IssuesService, thread: ThreadId, request: Request) -> Value {
    let result = match request {
        Request::Mine => issues.thread_issues(thread.clone()).await.map(|list| {
            let shown: Vec<_> = list
                .iter()
                .take(LIST_ISSUES)
                .map(|issue| summary_within(issue, &thread, LIST_DESCRIPTION_BYTES))
                .collect();
            json!({"issues": shown, "moreIssues": list.len() > LIST_ISSUES})
        }),
        Request::Read { issue, before } => issues
            .thread_read(thread.clone(), IssueRef::Id(issue), before, READ_ENTRIES)
            .await
            .map(|read| {
                let mut budget = READ_ENTRY_BUDGET_BYTES;
                let mut shown = Vec::new();
                for entry in read.entries.iter().rev() {
                    let value = entry_preview(entry);
                    let bytes = value.to_string().len();
                    if bytes > budget {
                        break;
                    }
                    budget -= bytes;
                    shown.push(value);
                }
                let older = read.more || shown.len() < read.entries.len();
                shown.reverse();
                json!({
                    "issue": summary(&read.issue, &thread),
                    "entries": shown,
                    "olderEntries": older,
                })
            }),
        Request::Text { issue, entry } => issues
            .thread_text(thread, IssueRef::Id(issue), entry)
            .await
            .map(|text| json!({"text": text})),
        Request::Post {
            issue,
            body,
            intent,
        } => issues
            .thread_post(thread, IssueRef::Id(issue), body, intent, None)
            .await
            .map(|entry| {
                json!({
                    "entryId": entry.id.as_str(),
                    "issueId": entry.issue.as_str(),
                    "at": entry.at,
                })
            }),
        Request::Ask { .. } => return failed("issue_tools_unavailable"),
        Request::Move { issue, version, to } => issues
            .thread_move(thread.clone(), IssueRef::Id(issue), version, to)
            .await
            .map(|issue| json!({"issue": summary(&issue, &thread)})),
        Request::Split {
            issue,
            version,
            title,
            description,
            priority,
        } => issues
            .thread_split(
                thread.clone(),
                IssueRef::Id(issue),
                version,
                title,
                description,
                priority,
            )
            .await
            .map(|issue| json!({"issue": summary(&issue, &thread)})),
    };
    match result {
        Ok(value) => answer(value),
        Err(error) => failed(code(&error)),
    }
}

const SKILL: &str = "---\n\
name: nessa-issues\n\
description: Work the Nessa issues this thread is on - read them, post plans, updates and questions, move status as the lead, and split off sub-issues.\n\
---\n\n\
# Working an issue\n\n\
An issue is a piece of work your person tracks in Nessa. One thread leads it; others may help.\n\n\
- Start with `my_issues`. It lists the open issues you are on, your role, and each issue's `version`.\n\
- `read_issue` shows one issue and its newest timeline entries, including what your person wrote. Long texts are cut and show their full size; `read_text` returns the whole description, or one comment by its `entryId`.\n\
- Post with `post_to_issue`: `intent` is `plan`, `update`, `review`, `done` or `note`. Post a plan before you start and an update when something real changed. Keep each post short.\n\
- To ask your person something about the issue, use `ask_on_issue`: the same input as `ask_owner` plus `issueId`. It asks them as a Decision and shows the question on the issue. Their answer arrives as their next message here, so end your turn after asking.\n\
- Only the lead moves status, with `move_issue`: `review` when the work is ready to check, `working` to take it back, `done` when it is finished. Pass the `version` you last read; `issue_stale` means read it again first.\n\
- As the lead you may split work off with `split_issue`, passing the parent's `version`. The sub-issue opens with nobody on it; your person decides who works it.\n\
- A post's answer is its `entryId`. If an answer never came, `read_issue` first. Do not post again blindly: the post may already be there.\n\
- Your person's comments on an issue you lead reach you as notes with your next turn. Such a note's `about` has kind `issue` and key `issueId/entryId/assignment`; `read_text` with that issue and entry has a long one in full.\n\
- `issue_not_found` means you are no longer on that issue: your person handed it off or closed it. Stop writing to it.\n";

impl BuiltInServer for IssueTools {
    fn name(&self) -> &str {
        SERVER_NAME
    }

    fn configuration(&self) -> Vec<String> {
        vec!["issues/1".into()]
    }

    fn skills(&self) -> Option<&nessa_sdk::domain::mcp_skills::SkillCatalog> {
        static SKILLS: OnceLock<nessa_sdk::domain::mcp_skills::SkillCatalog> = OnceLock::new();
        Some(SKILLS.get_or_init(|| {
            use nessa_sdk::domain::mcp_skills::{SkillCatalog, SkillDefinition, SkillFile};
            SkillCatalog::new(vec![SkillDefinition {
                skill_path: SERVER_NAME.to_owned(),
                files: vec![SkillFile::markdown("SKILL.md", SKILL)],
            }])
            .expect("built-in nessa-issues skill catalog is valid")
        }))
    }

    fn tools(&self) -> Vec<Value> {
        let issue = json!({"type":"string","pattern":"^iss_[0-9a-f]{32}$","description":"The issue's issueId."});
        let tool = |name: &str,
                    description: &str,
                    properties: Value,
                    required: &[&str],
                    read_only: bool| {
            json!({
                "name": name,
                "description": description,
                "inputSchema": {
                    "type": "object",
                    "properties": properties,
                    "required": required,
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": read_only, "openWorldHint": false},
            })
        };
        vec![
            tool(
                "my_issues",
                "List the open issues this thread is on, with your role and each issue's version.",
                json!({}),
                &[],
                true,
            ),
            tool(
                "read_issue",
                "Read one issue this thread is on and its newest timeline entries. When olderEntries is true, read again with before set to the oldest entryId shown to page back.",
                json!({
                    "issueId": issue,
                    "before": {"type":"string","pattern":"^ent_[0-9a-f]{32}$","description":"Read the entries older than this one."},
                }),
                &["issueId"],
                true,
            ),
            tool(
                "read_text",
                "Read one whole text of an issue this thread is on: its description, or one comment by its entryId. Use it when read_issue shows a text was cut.",
                json!({
                    "issueId": issue,
                    "entryId": {"type":"string","pattern":"^ent_[0-9a-f]{32}$","description":"The comment's entryId; leave out for the description."},
                }),
                &["issueId"],
                true,
            ),
            tool(
                "post_to_issue",
                "Post a plan, update, question, review or done note to an issue this thread is on.",
                json!({
                    "issueId": issue,
                    "body": {"type":"string","minLength":1,"maxLength":CommentBody::MAX_BYTES,"description":"What to say, in Markdown."},
                    "intent": {"type":"string","enum":["note","plan","update","review","done"],"description":"What the post is for; update when left out."},
                }),
                &["issueId", "body"],
                false,
            ),
            {
                let mut schema = owner_ask_input_schema();
                schema["properties"]["issueId"] = issue.clone();
                if let Some(required) = schema["required"].as_array_mut() {
                    required.insert(0, json!("issueId"));
                }
                json!({
                    "name": "ask_on_issue",
                    "description": "Ask your person one decision about an issue this thread is on. The input is ask_owner's plus issueId: it is kept as a Decision in this conversation, which your person answers wherever they look, and the issue's timeline shows the question. Their answer arrives as their next message here, so end your turn after asking. Asking again in this conversation replaces the earlier Decision.",
                    "inputSchema": schema,
                    "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": false},
                })
            },
            tool(
                "move_issue",
                "As the lead, move an issue's status: review, working or done.",
                json!({
                    "issueId": issue,
                    "version": {"type":"integer","minimum":0,"description":"The version you last read."},
                    "to": {"type":"string","enum":["review","working","done"]},
                }),
                &["issueId", "version", "to"],
                false,
            ),
            tool(
                "split_issue",
                "As the lead, open a sub-issue under an issue. It opens with nobody on it.",
                json!({
                    "issueId": issue,
                    "version": {"type":"integer","minimum":0,"description":"The parent's version you last read."},
                    "title": {"type":"string","minLength":1,"maxLength":Title::MAX_BYTES},
                    "description": {"type":"string","maxLength":Description::MAX_BYTES},
                    "priority": {"type":"string","enum":["none","urgent","high","medium","low"]},
                }),
                &["issueId", "version", "title"],
                false,
            ),
        ]
    }

    fn call(
        &self,
        session: &SessionId,
        call: String,
        tool: String,
        arguments: Value,
        stop: watch::Receiver<bool>,
    ) -> BuiltInFuture {
        let conversations = self.conversations.get().cloned();
        let source = ConversationId::new(session.as_str());
        let issues = self.issues.clone();
        Box::pin(async move {
            let result = async {
                let (Some(conversations), Ok(source)) = (conversations, source) else {
                    return failed("issue_tools_unavailable");
                };
                if call.is_empty() || call.len() > 256 {
                    return failed(INVALID);
                }
                let request = match request(&tool, arguments) {
                    Ok(request) => request,
                    Err(code) => return failed(code),
                };
                let Ok(thread) = ThreadId::new(&source.to_string()) else {
                    return failed("issue_tools_unavailable");
                };
                let target = request.issue().map_or("mine", IssueId::as_str).to_owned();
                let label = if matches!(request, Request::Ask { .. }) {
                    ASK_OWNER_TOOL.to_owned()
                } else {
                    format!("{SERVER_NAME}.{tool}:{target}")
                };
                let Ok(admitted) = conversations
                    .admit_agent_tool(
                        source.clone(),
                        call.clone(),
                        label,
                        None,
                        AgentToolRequest {
                            logical: call,
                            command: uuid::Uuid::new_v4().to_string(),
                        },
                        stop,
                    )
                    .await
                else {
                    return failed("issue_source_refused");
                };
                if let Request::Ask { issue, ask: asked } = request {
                    return ask(&issues, &conversations, &admitted, thread, issue, *asked).await;
                }
                run(&issues, thread, request).await
            }
            .await;
            result.into()
        })
    }
}

#[cfg(test)]
#[path = "../../tests/composition/issue_tools.rs"]
mod tests;
