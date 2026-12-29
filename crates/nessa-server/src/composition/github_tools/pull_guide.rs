use super::{answer, error, failed, MAX_RESULT_BYTES};
use crate::conversation::application::ConversationService;
use nessa_changes::application::ChangesError;
use nessa_changes::domain::{ChangedStatus, GuideRefusal, PullChange, PullFile, PullName};
use nessa_contract_sessions::shapes::ChangeGuide;
use nessa_conversation::application::{AgentToolSource, ChangesFailure};
use nessa_conversation::changes_wire;
use nessa_gateway_work::github::{PullPart, PullRead, WholePull};
use nessa_github::domain::{GithubReadInputError, GithubReadKind, GithubRepository};
use nessa_github_access::GithubConnections;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::watch;

pub(super) const READ_CHANGES: &str = "read_pull_changes";
pub(super) const SET_GUIDE: &str = "set_pull_guide";
const ANSWER_ITSELF: usize = 1024;
const MOVED: &str = "github_pull_moved";

pub(super) fn definitions() -> Vec<Value> {
    let owner = json!({"type": "string"});
    let number = json!({"type": "integer", "minimum": 1});
    vec![
        json!({
            "name": READ_CHANGES,
            "description": "Read the files one GitHub pull request changes, with the current Nessa sign-in: each file's path, status and line counts, and the version set_pull_guide wants. An answer holds at most 30 files: when it has next, call again with after set to it. With patches, each file also has its changed lines as a unified diff, so an answer holds fewer files; patchTruncated says the rest of a long one is left out. A file without a patch is binary, or too large for GitHub to send.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "owner": owner,
                    "repository": {"type": "string"},
                    "number": number,
                    "after": {"type": "integer", "minimum": 1, "maximum": GithubReadKind::MAX_PULL_FILES, "description": "The next an earlier answer named."},
                    "patches": {"type": "boolean", "description": "Whether to answer the changed lines too. False when left out."},
                },
                "required": ["owner", "repository", "number"],
                "additionalProperties": false,
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true},
        }),
        json!({
            "name": SET_GUIDE,
            "description": "Write the guide a reviewer reads in Nessa beside a pull request's code. It is kept on this computer and never sent to GitHub; a new one replaces the one before. The guide has an overview (title, summary, 3 to 5 points, the flow before and after as sequence diagrams, or why the flow did not change), 1 to 6 core parts in reading order each with the files that do it, and smaller changes in labelled groups. Every changed file must be in a part or a group, or be left to smaller.rest. version is the one read_pull_changes answered; if commits were pushed since, this answers revision_moved with the current version: read the changes again and write the guide for it. Lines are 1-based and inclusive, on the new side (the old side for a deleted file), and no further than the last line the patch shows. Refusals name what to fix.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "owner": owner,
                    "repository": {"type": "string"},
                    "number": number,
                    "version": {"type": "string", "description": "The version read_pull_changes answered."},
                    "guide": changes_wire::guide_input_schema(),
                },
                "required": ["owner", "repository", "number", "version", "guide"],
                "additionalProperties": false,
            },
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true},
        }),
    ]
}

#[derive(Debug)]
pub(super) struct Pull {
    on: GithubRepository,
    number: u64,
}

impl Pull {
    fn new(owner: &str, repository: &str, number: u64) -> Result<Self, &'static str> {
        let on = GithubRepository::new(owner, repository).map_err(|_| "invalid_request")?;
        let pull = Self { on, number };
        pull.path().map_err(|_| "invalid_request")?;
        Ok(pull)
    }

    pub(super) fn path(&self) -> Result<String, GithubReadInputError> {
        self.on.path(GithubReadKind::PullRequest(self.number))
    }

    fn name(&self) -> PullName {
        PullName::new(&self.on.label(), self.number)
    }

    fn reading<'a>(
        &'a self,
        connections: &'a GithubConnections,
        stop: watch::Receiver<bool>,
    ) -> PullRead<'a> {
        PullRead {
            connections,
            on: &self.on,
            number: self.number,
            stop,
        }
    }
}

fn changed(name: PullName, whole: WholePull) -> PullChange {
    let files = whole
        .files
        .into_iter()
        .map(|file| PullFile::new(file.path, status(&file.status), file.patch.as_deref()))
        .collect();
    PullChange::new(name, &whole.head, files)
}

fn status(told: &str) -> ChangedStatus {
    match told {
        "added" => ChangedStatus::Added,
        "deleted" => ChangedStatus::Deleted,
        "renamed" => ChangedStatus::Renamed,
        _ => ChangedStatus::Modified,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ReadArguments {
    owner: String,
    repository: String,
    number: u64,
    after: Option<u32>,
    #[serde(default)]
    patches: bool,
}

#[derive(Debug)]
pub(super) struct ReadChanges {
    pull: Pull,
    after: u32,
    patches: bool,
}

impl ReadChanges {
    pub(super) fn parse(arguments: Value) -> Result<Self, &'static str> {
        let read: ReadArguments =
            serde_json::from_value(arguments).map_err(|_| "invalid_request")?;
        if read
            .after
            .is_some_and(|after| !(1..=GithubReadKind::MAX_PULL_FILES).contains(&after))
        {
            return Err("invalid_request");
        }
        Ok(Self {
            pull: Pull::new(&read.owner, &read.repository, read.number)?,
            after: read.after.unwrap_or(0),
            patches: read.patches,
        })
    }

    pub(super) fn pull(&self) -> &Pull {
        &self.pull
    }

    pub(super) async fn read(
        self,
        connections: &GithubConnections,
        stop: watch::Receiver<bool>,
    ) -> Value {
        let pull = self.pull.reading(connections, stop);
        let head = match pull.head().await {
            Ok(head) => head,
            Err(problem) => return failed(error(problem)),
        };
        let part = PullPart {
            after: self.after,
            room: MAX_RESULT_BYTES - ANSWER_ITSELF,
            patches: self.patches,
        };
        let read = match pull.part(part).await {
            Ok(read) => read,
            Err(problem) => return failed(error(problem)),
        };
        if read.head.is_some_and(|at| at != head) {
            return failed(MOVED);
        }
        let mut told = json!({
            "version": self.pull.name().version(&head).as_str(),
            "head": head,
            "files": read.items,
        });
        if let Some(next) = read.next {
            told["next"] = json!(next);
        }
        answer(told)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct GuideArguments {
    owner: String,
    repository: String,
    number: u64,
    version: String,
    guide: Box<ChangeGuide>,
}

#[derive(Debug)]
pub(super) struct SetGuide {
    pull: Pull,
    version: String,
    guide: Value,
}

impl SetGuide {
    pub(super) fn parse(arguments: Value) -> Result<Self, &'static str> {
        let set: GuideArguments =
            serde_json::from_value(arguments).map_err(|_| "invalid_request")?;
        Ok(Self {
            pull: Pull::new(&set.owner, &set.repository, set.number)?,
            version: set.version,
            guide: serde_json::to_value(&set.guide).map_err(|_| "invalid_request")?,
        })
    }

    pub(super) fn pull(&self) -> &Pull {
        &self.pull
    }

    pub(super) async fn set(
        self,
        service: &ConversationService,
        source: &AgentToolSource,
        connections: &GithubConnections,
        stop: watch::Receiver<bool>,
    ) -> Value {
        let name = self.pull.name();
        let pull = self.pull.reading(connections, stop);
        let head = match pull.head().await {
            Ok(head) => head,
            Err(problem) => return failed(error(problem)),
        };
        let change = if name.version(&head).as_str() == self.version {
            match pull.whole(head).await {
                Ok(Some(whole)) => changed(name, whole),
                Ok(None) => return failed(MOVED),
                Err(problem) => return failed(error(problem)),
            }
        } else {
            PullChange::new(name, &head, Vec::new())
        };
        let set = service
            .agent_set_pull_guide(source, &change, &self.version, self.guide)
            .await;
        match set {
            Ok(()) => answer(json!({"stored": true, "version": self.version})),
            Err(failure) => refused(&failure),
        }
    }
}

fn refused(failure: &ChangesFailure) -> Value {
    let why = match failure {
        ChangesFailure::NotFound => return failed("session_not_found"),
        ChangesFailure::Unavailable => return failed("github_tools_unavailable"),
        ChangesFailure::Changes(why) => why,
    };
    let Some(code) = changes_wire::error_code(why) else {
        return failed("busy");
    };
    let mut told = json!({"error": code.as_str(), "message": changes_wire::error_message(why)});
    if let ChangesError::Guide(GuideRefusal::Stale { current }) = why {
        told["currentVersion"] = json!(current.as_str());
    }
    json!({"content":[{"type":"text","text":told.to_string()}],"structuredContent":told,"isError":true})
}

#[cfg(test)]
#[path = "../../../tests/composition/pull_guide.rs"]
mod tests;
