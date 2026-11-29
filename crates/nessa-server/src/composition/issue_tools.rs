//! What a thread does on the issues it works (nessa-agent#1540): see them,
//! post to them, move their status as the lead, and split off sub-issues.
//! The thread is the relay's session, never an argument, and each call is
//! admitted against the thread's live turn before the issues service, whose
//! Cedar policies and version check decide the write.
use crate::conversation::application::{AgentToolRequest, ConversationService};
use crate::mcp_servers::application::{BuiltInFuture, BuiltInServer};
use crate::product::{issue_entry_wire, issue_wire};
use nessa_issues::application::{IssueError, IssueRef, IssuesService};
use nessa_issues::domain::{
    AgentMove, CommentBody, Description, Intent, Issue, IssueId, IssueRefusal, Priority, Role,
    ThreadId, Title,
};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::domain::agent_execution::sessions::SessionId;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::{Arc, OnceLock};
use tokio::sync::watch;

const SERVER_NAME: &str = "nessa-issues";
const MAX_RESULT_BYTES: usize = 32 * 1024;
/// How many of an issue's newest entries `read_issue` hands back.
const READ_ENTRIES: usize = 20;
const MAX_DECISION_ID_BYTES: usize = 128;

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

/// One call, read from its arguments.
#[derive(Debug, PartialEq)]
enum Request {
    Mine,
    Read {
        issue: IssueId,
    },
    Post {
        issue: IssueId,
        body: CommentBody,
        intent: Intent,
        decision: Option<String>,
    },
    Move {
        issue: IssueId,
        version: u64,
        to: AgentMove,
    },
    Split {
        issue: IssueId,
        title: Title,
        description: Description,
        priority: Priority,
    },
}

impl Request {
    /// The issue a call names, for the admission's tool label.
    fn issue(&self) -> Option<&IssueId> {
        match self {
            Self::Mine => None,
            Self::Read { issue }
            | Self::Post { issue, .. }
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
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct PostArguments {
    issue_id: String,
    body: String,
    intent: Option<String>,
    decision_id: Option<String>,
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

fn issue_id(value: &str) -> Result<IssueId, &'static str> {
    if !value.starts_with("iss_") {
        return Err(INVALID);
    }
    IssueId::new(value).map_err(|_| INVALID)
}

fn decision_id(value: String) -> Result<String, &'static str> {
    let fits = !value.is_empty()
        && value.len() <= MAX_DECISION_ID_BYTES
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.'));
    if fits {
        Ok(value)
    } else {
        Err(INVALID)
    }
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
            }
        }
        "post_to_issue" => {
            let post: PostArguments = arguments(value)?;
            let intent = match post.intent.as_deref() {
                None => Intent::Update,
                Some(intent) => Intent::parse(intent).ok_or(INVALID)?,
            };
            let decision = post.decision_id.map(decision_id).transpose()?;
            // A decision is a question the thread asked; nothing else points at one.
            if decision.is_some() && intent != Intent::Question {
                return Err(INVALID);
            }
            Request::Post {
                issue: issue_id(&post.issue_id)?,
                body: CommentBody::new(&post.body).map_err(|_| INVALID)?,
                intent,
                decision,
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

fn code(error: &IssueError) -> &'static str {
    match error {
        IssueError::NotFound => "issue_not_found",
        IssueError::Stale | IssueError::Refused(IssueRefusal::Stale) => "issue_stale",
        IssueError::Refused(IssueRefusal::Closed) => "issue_closed",
        IssueError::Refused(IssueRefusal::StatusMove) => "issue_status_move",
        IssueError::Refused(IssueRefusal::AlreadyThere) => "issue_already_there",
        IssueError::Refused(IssueRefusal::NotThere) => "issue_not_there",
        IssueError::Refused(IssueRefusal::Unchanged) => "issue_unchanged",
        IssueError::Refused(IssueRefusal::OwnParent) => "issue_own_parent",
        IssueError::Refused(IssueRefusal::TooManyLinks) => "issue_too_many_links",
        IssueError::NotPermitted { .. } => "issue_not_permitted",
        IssueError::PolicyUnavailable | IssueError::Unavailable => "issues_unavailable",
    }
}

fn failed(code: &str) -> Value {
    let value = json!({"error": code});
    json!({"content":[{"type":"text","text":value.to_string()}],"structuredContent":value,"isError":true})
}

fn answer(value: Value) -> Value {
    let text = value.to_string();
    if text.len() > MAX_RESULT_BYTES {
        return failed("issue_answer_too_large");
    }
    json!({"content":[{"type":"text","text":text}],"structuredContent":value,"isError":false})
}

/// An issue as the thread on it sees it: what it needs to act, and its own
/// place. The description is cut so a list of them stays one answer.
fn summary(issue: &Issue, thread: &ThreadId) -> Value {
    let role = match issue.role_of(thread) {
        Some(Role::Lead) => "lead",
        Some(Role::Helper) => "helper",
        None => "none",
    };
    let mut description = issue.description.as_str().to_owned();
    if description.len() > 600 {
        let mut cut = 600;
        while !description.is_char_boundary(cut) {
            cut -= 1;
        }
        description.truncate(cut);
        description.push('…');
    }
    json!({
        "issueId": issue.id.as_str(),
        "number": issue.number.get(),
        "title": issue.title.as_str(),
        "status": issue.status.as_str(),
        "priority": issue.priority.as_str(),
        "version": issue.version,
        "yourRole": role,
        "description": description,
    })
}

async fn run(issues: &IssuesService, thread: ThreadId, request: Request) -> Value {
    let result = match request {
        Request::Mine => issues.thread_issues(thread.clone()).await.map(|list| {
            json!({"issues": list.iter().map(|issue| summary(issue, &thread)).collect::<Vec<_>>()})
        }),
        Request::Read { issue } => issues
            .thread_read(thread.clone(), IssueRef::Id(issue), READ_ENTRIES)
            .await
            .map(|read| {
                json!({
                    "issue": issue_wire(&read.issue),
                    "yourRole": summary(&read.issue, &thread)["yourRole"],
                    "entries": read.entries.iter().map(issue_entry_wire).collect::<Vec<_>>(),
                })
            }),
        Request::Post {
            issue,
            body,
            intent,
            decision,
        } => issues
            .thread_post(thread, IssueRef::Id(issue), body, intent, decision)
            .await
            .map(|entry| json!({"entry": issue_entry_wire(&entry)})),
        Request::Move { issue, version, to } => issues
            .thread_move(thread.clone(), IssueRef::Id(issue), version, to)
            .await
            .map(|issue| json!({"issue": summary(&issue, &thread)})),
        Request::Split {
            issue,
            title,
            description,
            priority,
        } => issues
            .thread_split(
                thread.clone(),
                IssueRef::Id(issue),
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
- `read_issue` shows one issue and its newest timeline entries, including what your person wrote.\n\
- Post with `post_to_issue`: `intent` is `plan`, `update`, `question`, `review`, `done` or `note`. Post a plan before you start and an update when something real changed. Keep each post short.\n\
- To ask your person something, ask it as a Decision first, then post it with intent `question` and its `decisionId`, so the issue shows it.\n\
- Only the lead moves status, with `move_issue`: `review` when the work is ready to check, `working` to take it back, `done` when it is finished. Pass the `version` you last read; `issue_stale` means read it again first.\n\
- As the lead you may split work off with `split_issue`. The sub-issue opens with nobody on it; your person decides who works it.\n\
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
                "Read one issue this thread is on and its newest timeline entries.",
                json!({"issueId": issue}),
                &["issueId"],
                true,
            ),
            tool(
                "post_to_issue",
                "Post a plan, update, question, review or done note to an issue this thread is on.",
                json!({
                    "issueId": issue,
                    "body": {"type":"string","minLength":1,"maxLength":32768,"description":"What to say, in Markdown."},
                    "intent": {"type":"string","enum":["note","plan","update","question","review","done"],"description":"What the post is for; update when left out."},
                    "decisionId": {"type":"string","maxLength":MAX_DECISION_ID_BYTES,"description":"For a question: the Decision you asked it as."},
                }),
                &["issueId", "body"],
                false,
            ),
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
                    "title": {"type":"string","minLength":1,"maxLength":256},
                    "description": {"type":"string","maxLength":65536},
                    "priority": {"type":"string","enum":["none","urgent","high","medium","low"]},
                }),
                &["issueId", "title"],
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
                // The relay fixes the source session and call; arguments
                // cannot name another thread.
                if conversations
                    .admit_agent_tool(
                        source,
                        call.clone(),
                        format!("{SERVER_NAME}.{tool}:{target}"),
                        None,
                        AgentToolRequest {
                            logical: call,
                            command: uuid::Uuid::new_v4().to_string(),
                        },
                        stop,
                    )
                    .await
                    .is_err()
                {
                    return failed("issue_source_refused");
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
