mod pull_guide;

use crate::conversation::application::{AgentToolRequest, ConversationService};
use crate::mcp_servers::application::{BuiltInFuture, BuiltInServer};
use nessa_github::application::GithubReadFailure;
use nessa_github::domain::{GithubReadKind, GithubRepository};
use nessa_github_access::{GithubConnections, GithubReadError};
use nessa_sdk::sessions::SessionId;
use nessa_session_view::domain::ConversationId;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::{Arc, OnceLock};
use tokio::sync::watch;

const SERVER_NAME: &str = "nessa-github";
const MAX_RESULT_BYTES: usize = 32 * 1024;

pub(super) struct GithubTools {
    service: OnceLock<ConversationService>,
    connections: Arc<GithubConnections>,
}

impl GithubTools {
    pub(super) fn new(connections: Arc<GithubConnections>) -> Arc<Self> {
        Arc::new(Self {
            service: OnceLock::new(),
            connections,
        })
    }

    pub(super) fn attach(&self, service: ConversationService) {
        assert!(self.service.set(service).is_ok(), "service wired once");
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Read {
    owner: String,
    repository: String,
    number: Option<u64>,
}

fn read_input(
    tool: &str,
    arguments: Value,
) -> Result<(GithubRepository, GithubReadKind), &'static str> {
    if !arguments.is_object() {
        return Err("invalid_request");
    }
    let read: Read = serde_json::from_value(arguments).map_err(|_| "invalid_request")?;
    let repository =
        GithubRepository::new(&read.owner, &read.repository).map_err(|_| "invalid_request")?;
    let kind = match (tool, read.number) {
        ("read_repository", None) => GithubReadKind::Repository,
        ("read_issue", Some(number)) => GithubReadKind::Issue(number),
        ("read_pull_request", Some(number)) => GithubReadKind::PullRequest(number),
        _ => return Err("invalid_request"),
    };
    repository.path(kind).map_err(|_| "invalid_request")?;
    Ok((repository, kind))
}

enum Asked {
    Read(GithubRepository, GithubReadKind),
    Changes(pull_guide::ReadChanges),
    Guide(Box<pull_guide::SetGuide>),
}

impl Asked {
    fn read(tool: &str, arguments: Value) -> Result<Self, &'static str> {
        match tool {
            pull_guide::READ_CHANGES => {
                pull_guide::ReadChanges::parse(arguments).map(Self::Changes)
            }
            pull_guide::SET_GUIDE => {
                pull_guide::SetGuide::parse(arguments).map(|guide| Self::Guide(Box::new(guide)))
            }
            _ => read_input(tool, arguments).map(|(repository, kind)| Self::Read(repository, kind)),
        }
    }

    fn resource(&self) -> Result<String, ()> {
        match self {
            Self::Read(repository, kind) => repository.path(*kind),
            Self::Changes(changes) => changes.pull().path(),
            Self::Guide(guide) => guide.pull().path(),
        }
        .map_err(drop)
    }
}

fn failed(code: &str) -> Value {
    let value = json!({"error":code});
    json!({"content":[{"type":"text","text":value.to_string()}],"structuredContent":value,"isError":true})
}

fn answer(value: Value) -> Value {
    let text = value.to_string();
    if text.len() > MAX_RESULT_BYTES {
        return failed("github_answer_too_large");
    }
    json!({"content":[{"type":"text","text":text}],"structuredContent":value,"isError":false})
}

fn error(error: GithubReadError) -> &'static str {
    match error {
        GithubReadError::Cancelled => "github_call_cancelled",
        GithubReadError::NotConnected => "github_not_connected",
        GithubReadError::Api(GithubReadFailure::NotFound) => "github_not_found",
        GithubReadError::Api(GithubReadFailure::Unauthorized | GithubReadFailure::Forbidden) => {
            "github_unauthorized"
        }
        GithubReadError::Api(GithubReadFailure::Unreachable) => "github_unreachable",
        GithubReadError::Api(GithubReadFailure::RateLimited) => "github_rate_limited",
        GithubReadError::Api(
            GithubReadFailure::Moved
            | GithubReadFailure::TooLarge
            | GithubReadFailure::InvalidAnswer
            | GithubReadFailure::NotWritten(_),
        ) => "github_invalid_answer",
    }
}

impl BuiltInServer for GithubTools {
    fn person_credentials(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        SERVER_NAME
    }

    fn configuration(&self) -> Vec<String> {
        vec!["github-read/2".into()]
    }

    fn skills(&self) -> Option<&nessa_sdk::mcp_skills::SkillCatalog> {
        static SKILLS: std::sync::OnceLock<nessa_sdk::mcp_skills::SkillCatalog> =
            std::sync::OnceLock::new();
        Some(SKILLS.get_or_init(|| {
            use nessa_sdk::mcp_skills::{SkillCatalog, SkillDefinition, SkillFile};
            SkillCatalog::new(vec![SkillDefinition {
                skill_path: "nessa-github".to_owned(),
                files: vec![SkillFile::markdown(
                    "SKILL.md",
                    "---\n\
name: nessa-github\n\
description: Read GitHub repositories, issues, pull requests and their changed code using the signed-in Nessa GitHub connection, and write the guide a pull request is reviewed with.\n\
---\n\n\
# Reading GitHub through Nessa\n\n\
- Use `read_repository` for repository metadata (`owner`, `repository`).\n\
- Use `read_issue` and `read_pull_request` with `owner`, `repository`, and `number` to inspect discussions and review context without needing local git credentials.\n\
- Use `read_pull_changes` for the files a pull request changes, then `set_pull_guide` with the version it answered to write the guide Nessa shows beside the code. The guide stays on this computer; nothing is sent to GitHub. On `revision_moved`, read the changes again.\n",
                )],
            }])
            .expect("built-in nessa-github skill catalog is valid")
        }))
    }

    fn tools(&self) -> Vec<Value> {
        [
            (
                "read_repository",
                "Read one GitHub repository's metadata with the current Nessa sign-in.",
                false,
            ),
            (
                "read_issue",
                "Read one GitHub issue with the current Nessa sign-in.",
                true,
            ),
            (
                "read_pull_request",
                "Read one GitHub pull request with the current Nessa sign-in.",
                true,
            ),
        ]
        .into_iter()
        .map(|(name, description, numbered)| {
            let mut properties = json!({
                "owner": {"type":"string"},
                "repository": {"type":"string"},
            });
            let mut required = vec!["owner", "repository"];
            if numbered {
                properties["number"] = json!({"type":"integer","minimum":1});
                required.push("number");
            }
            json!({
                "name": name,
                "description": description,
                "inputSchema": {
                    "type":"object",
                    "properties":properties,
                    "required":required,
                    "additionalProperties":false,
                },
                "annotations":{"readOnlyHint":true,"openWorldHint":true},
            })
        })
        .chain(pull_guide::definitions())
        .collect()
    }

    fn call(
        &self,
        session: &SessionId,
        call: String,
        tool: String,
        arguments: Value,
        stop: watch::Receiver<bool>,
    ) -> BuiltInFuture {
        let service = self.service.get().cloned();
        let source = ConversationId::new(session.as_str());
        let connections = self.connections.clone();
        Box::pin(async move {
            let result = async {
                let (Some(service), Ok(source)) = (service, source) else {
                    return failed("github_tools_unavailable");
                };
                if service.team_session(&source).await
                    != crate::mcp_servers::application::TeamSession::Personal
                {
                    return failed("github_tools_unavailable");
                }
                if call.is_empty() || call.len() > 256 {
                    return failed("invalid_request");
                }
                let asked = match Asked::read(&tool, arguments) {
                    Ok(asked) => asked,
                    Err(code) => return failed(code),
                };
                let Ok(resource) = asked.resource() else {
                    return failed("invalid_request");
                };
                let admitted = service
                    .admit_agent_tool(
                        source,
                        call.clone(),
                        format!("{SERVER_NAME}.{tool}:{resource}"),
                        None,
                        AgentToolRequest {
                            logical: call.clone(),
                            command: uuid::Uuid::new_v4().to_string(),
                        },
                        stop.clone(),
                    )
                    .await;
                let Ok(admitted) = admitted else {
                    return failed("github_source_refused");
                };
                match asked {
                    Asked::Read(repository, kind) => {
                        match connections.read_repository(&repository, kind, stop).await {
                            Ok(value) => answer(value),
                            Err(problem) => failed(error(problem)),
                        }
                    }
                    Asked::Changes(changes) => changes.read(&connections, stop).await,
                    Asked::Guide(guide) => guide.set(&service, &admitted, &connections, stop).await,
                }
            }
            .await;
            result.into()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_fixed_repository_reads_are_parsed() {
        let repo = json!({"owner":"nessalabs","repository":"nessa-agent"});
        assert!(matches!(
            read_input("read_repository", repo.clone()),
            Ok((_, GithubReadKind::Repository))
        ));
        assert!(read_input("read_issue", repo.clone()).is_err());
        assert!(read_input("read_repository", json!({"owner":"a/b","repository":"c"})).is_err());
        assert!(read_input(
            "read_repository",
            json!({"owner":"a","repository":"b","number":1})
        )
        .is_err());
        assert!(matches!(
            read_input(
                "read_issue",
                json!({"owner":"a","repository":"b","number":1})
            ),
            Ok((_, GithubReadKind::Issue(1)))
        ));
        assert!(read_input(
            "read_pull_request",
            json!({"owner":"a","repository":"b","number":0})
        )
        .is_err());
        assert!(read_input("unknown", repo).is_err());
    }
}
