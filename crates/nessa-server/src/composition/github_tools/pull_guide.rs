use super::{answer, error, failed, MAX_RESULT_BYTES};
use crate::conversation::application::ConversationService;
use nessa_changes::application::ChangesError;
use nessa_changes::domain::{
    ChangedStatus, PullChange, PullFile, PullName, MAX_GUIDE_PARTS, MIN_GUIDE_PARTS,
};
use nessa_contract_sessions::shapes::ChangeGuide;
use nessa_contract_work::shapes::GithubPullFile;
use nessa_conversation::application::{AgentToolSource, ChangesFailure};
use nessa_conversation::changes_wire;
use nessa_gateway_work::github::{PullPart, PullRead, PullWhole};
use nessa_github::domain::{GithubReadInputError, GithubReadKind, GithubRepository};
use nessa_github_access::{GithubConnections, GithubReadError};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::watch;

pub(super) const READ_CHANGES: &str = "read_pull_changes";
pub(super) const SET_GUIDE: &str = "set_pull_guide";
const ANSWER_ITSELF: usize = 1024;
const MOVED: &str = "github_pull_moved";
const TOO_LARGE: &str = "github_pull_too_large";

pub(super) fn definitions() -> Vec<Value> {
    let owner = json!({"type": "string"});
    let number = json!({"type": "integer", "minimum": 1});
    vec![
        json!({
            "name": READ_CHANGES,
            "description": format!("Read the files one GitHub pull request changes, with the current Nessa sign-in: each file's path, status and line counts, the version set_pull_guide wants, and changedFiles, how many files it changes in all. An answer holds at most {} files: when it has next, call again with after set to it. With patches, each file also has its changed lines as a unified diff, so an answer holds fewer files; patchTruncated says the rest of a long one is left out. A file without a patch is binary, or too large for GitHub to send. GitHub lists no more than {} files.", GithubReadKind::PULL_FILES_PER_PAGE, GithubReadKind::MAX_PULL_FILES),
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
            "description": format!("Write the guide a reviewer reads in Nessa beside a pull request's code. It is kept on this computer and never sent to GitHub; a new one replaces the one before. The guide has an overview (title, summary, 3 to 5 points, the flow before and after as sequence diagrams, or why the flow did not change), {MIN_GUIDE_PARTS} to {MAX_GUIDE_PARTS} core parts in reading order each with the files that do it, and smaller changes in labelled groups. Every changed file must be in a part or a group, or be left to smaller.rest. version is the one read_pull_changes answered; if commits were pushed since, or it was pointed at another branch, this answers revision_moved with the current version: read the changes again and write the guide for it. Lines are 1-based and inclusive, on the new side (the old side for a deleted file), and no further than the last line the patch shows. Refusals name what to fix. A pull request with more files than GitHub lists is refused with {TOO_LARGE}: it can't have a guide."),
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

fn change_of(file: GithubPullFile) -> PullFile {
    PullFile::new(file.path, status(&file.status), file.patch.as_deref())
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
        let at = match pull.at().await {
            Ok(at) => at,
            Err(problem) => return failed(error(problem)),
        };
        let part = PullPart {
            after: self.after,
            room: MAX_RESULT_BYTES - ANSWER_ITSELF,
            patches: self.patches,
        };
        let read = match pull.part_of(&at, part).await {
            Ok(Some(read)) => read,
            Ok(None) => return failed(MOVED),
            Err(problem) => return failed(error(problem)),
        };
        let mut told = json!({
            "version": self.pull.name().version(&at.head, &at.base).as_str(),
            "head": at.head,
            "changedFiles": at.files,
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
        let version = self.version.as_str();
        let pull = self.pull.reading(connections, stop);
        let read = async {
            let at = pull.at().await?;
            let files = if name.version(&at.head, &at.base).as_str() == version {
                match pull.whole(&at, change_of).await? {
                    PullWhole::Read(files) => files,
                    PullWhole::Moved => return Err(Unset::Moved),
                    PullWhole::Cut => return Err(Unset::TooLarge),
                }
            } else {
                Vec::new()
            };
            Ok(PullChange::new(&name, &at.head, &at.base, files))
        };
        let set = service
            .agent_set_pull_guide(source, &name, read, version, self.guide)
            .await;
        match set {
            Ok(()) => answer(json!({"stored": true, "version": version})),
            Err(unset) => refused(unset),
        }
    }
}

enum Unset {
    Github(GithubReadError),
    Moved,
    TooLarge,
    Guide(ChangesFailure),
}

impl From<GithubReadError> for Unset {
    fn from(problem: GithubReadError) -> Self {
        Self::Github(problem)
    }
}

impl From<ChangesFailure> for Unset {
    fn from(failure: ChangesFailure) -> Self {
        Self::Guide(failure)
    }
}

impl From<ChangesError> for Unset {
    fn from(why: ChangesError) -> Self {
        Self::Guide(why.into())
    }
}

fn refused(unset: Unset) -> Value {
    match unset {
        Unset::Github(problem) => failed(error(problem)),
        Unset::Moved => failed(MOVED),
        Unset::TooLarge => failed(TOO_LARGE),
        Unset::Guide(ChangesFailure::NotFound) => failed("session_not_found"),
        Unset::Guide(ChangesFailure::Unavailable) => failed("github_tools_unavailable"),
        Unset::Guide(ChangesFailure::Changes(why)) => {
            changes_wire::told_to_agent(&why).unwrap_or_else(|| failed("busy"))
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/composition/pull_guide.rs"]
mod tests;
