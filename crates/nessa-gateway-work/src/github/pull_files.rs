use async_trait::async_trait;
use nessa_contract_work::methods::{GithubListPullFiles, GithubListPullFilesError};
use nessa_contract_work::shapes::{
    GithubListPullFilesParams, GithubListPullFilesResult, GithubPullFile,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_github::application::GithubReadFailure;
use nessa_github::domain::{CommitSha, GithubReadKind, GithubRepository};
use nessa_github_access::{GithubConnections, GithubReadError};
use nessa_protocol::protocol::LISTED_ROOM_BYTES;
use serde_json::Value;
use tokio::sync::watch;

use super::area::{Desk, Github};
use super::feed::Room;
use super::refusals::{malformed, repository_named, unopened};
use super::rows::within;

const PER_PAGE: u32 = GithubReadKind::PULL_FILES_PER_PAGE;
const MAX_PATH_CHARS: usize = 4096;

#[async_trait]
impl Handle<GithubListPullFiles> for Desk {
    async fn handle(
        &self,
        _: &Caller,
        params: GithubListPullFilesParams,
    ) -> Result<GithubListPullFilesResult, Refused<GithubListPullFilesError>> {
        let (github, unlock) = self.open()?;
        let read = files(github, params).await;
        self.read_within(unlock, read)
    }
}

async fn files(
    github: &Github,
    params: GithubListPullFilesParams,
) -> Result<GithubListPullFilesResult, Refused<GithubListPullFilesError>> {
    let on = repository_named(&params.repository)?;
    let passed = match params.after {
        None => 0,
        Some(after) => u32::try_from(after)
            .ok()
            .filter(|passed| (1..=GithubReadKind::MAX_PULL_FILES).contains(passed))
            .ok_or_else(malformed)?,
    };
    if params.number == 0 {
        return Err(malformed());
    }
    let (_stop, stop) = watch::channel(false);
    let pull = PullRead {
        connections: &github.connections,
        on: &on,
        number: params.number,
        stop,
    };
    let part = PullPart {
        after: passed,
        room: LISTED_ROOM_BYTES,
        patches: true,
    };
    pull.part(part).await.map_err(unopened)
}

#[derive(Clone, Copy, Debug)]
pub struct PullPart {
    pub after: u32,
    pub room: usize,
    pub patches: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullAt {
    pub head: String,
    pub base: String,
    pub files: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PullWhole<Kept> {
    Read(Vec<Kept>),
    Moved,
    Cut,
}

pub struct PullRead<'a> {
    pub connections: &'a GithubConnections,
    pub on: &'a GithubRepository,
    pub number: u64,
    pub stop: watch::Receiver<bool>,
}

impl PullRead<'_> {
    async fn one(&self, kind: GithubReadKind) -> Result<Value, GithubReadError> {
        self.connections
            .read_repository(self.on, kind, self.stop.clone())
            .await
    }

    pub async fn at(&self) -> Result<PullAt, GithubReadError> {
        let pull = self.one(GithubReadKind::PullRequest(self.number)).await?;
        pull["head"]["sha"]
            .as_str()
            .and_then(CommitSha::parse)
            .zip(pull["base"]["ref"].as_str())
            .zip(pull["changed_files"].as_u64())
            .map(|((head, base), files)| PullAt {
                head: head.as_str().to_owned(),
                base: base.to_owned(),
                files,
            })
            .ok_or(GithubReadError::Api(GithubReadFailure::InvalidAnswer))
    }

    async fn moved(&self, at: &PullAt) -> Result<bool, GithubReadError> {
        let now = self.at().await?;
        Ok((now.head, now.base) != (at.head.clone(), at.base.clone()))
    }

    pub async fn whole<Kept>(
        &self,
        at: &PullAt,
        keep: impl Fn(GithubPullFile) -> Kept,
    ) -> Result<PullWhole<Kept>, GithubReadError> {
        let mut files = Vec::new();
        let mut after = Some(0);
        while let Some(passed) = after {
            let part = PullPart {
                after: passed,
                room: usize::MAX,
                patches: true,
            };
            let read = self.part(part).await?;
            if read.head.is_some_and(|head| head != at.head) {
                return Ok(PullWhole::Moved);
            }
            files.extend(read.items.into_iter().map(&keep));
            after = read.next.and_then(|next| u32::try_from(next).ok());
        }
        Ok(if self.moved(at).await? {
            PullWhole::Moved
        } else if (files.len() as u64) < at.files {
            PullWhole::Cut
        } else {
            PullWhole::Read(files)
        })
    }

    pub async fn part_of(
        &self,
        at: &PullAt,
        part: PullPart,
    ) -> Result<Option<GithubListPullFilesResult>, GithubReadError> {
        let read = self.part(part).await?;
        let moved =
            read.head.as_ref().is_some_and(|head| *head != at.head) || self.moved(at).await?;
        Ok((!moved).then_some(read))
    }

    pub async fn part(&self, part: PullPart) -> Result<GithubListPullFilesResult, GithubReadError> {
        let passed = part.after;
        if passed >= GithubReadKind::MAX_PULL_FILES {
            return Ok(GithubListPullFilesResult {
                items: Vec::new(),
                head: None,
                next: None,
            });
        }
        let kind = GithubReadKind::PullFiles {
            number: self.number,
            page: passed / PER_PAGE + 1,
        };
        let answer = self.one(kind).await?;
        let entries = answer
            .as_array()
            .ok_or(GithubReadError::Api(GithubReadFailure::InvalidAnswer))?;
        let head = entries.iter().find_map(head_of);
        let mut room = Room::new(part.room);
        let mut items: Vec<GithubPullFile> = Vec::new();
        let mut next = passed;
        for entry in entries.iter().skip((passed % PER_PAGE) as usize) {
            if let Some(mut file) = parse_file(entry) {
                if !part.patches {
                    file.patch = None;
                }
                if !room.takes(&file) {
                    if !items.is_empty() {
                        return Ok(GithubListPullFilesResult {
                            items,
                            head,
                            next: Some(u64::from(next)),
                        });
                    }
                    cut(&mut file, &mut room);
                }
                items.push(file);
            }
            next += 1;
        }
        let more = entries.len() >= PER_PAGE as usize && next < GithubReadKind::MAX_PULL_FILES;
        Ok(GithubListPullFilesResult {
            items,
            head,
            next: more.then_some(u64::from(next)),
        })
    }
}

fn head_of(entry: &Value) -> Option<String> {
    if entry["status"].as_str() == Some("removed") {
        return None;
    }
    let (_, at) = entry["contents_url"].as_str()?.rsplit_once("?ref=")?;
    CommitSha::parse(at).map(|head| head.as_str().to_owned())
}

fn cut(file: &mut GithubPullFile, room: &mut Room) {
    let patch = file.patch.take().unwrap_or_default();
    file.patch_truncated = true;
    file.patch = Some(String::new());
    room.takes(file);
    let (kept, _) = within(&patch, room.left());
    let whole_lines = kept.rfind('\n').map_or("", |end| &kept[..end]);
    room.takes(&whole_lines);
    file.patch = Some(whole_lines.to_owned());
}

fn parse_file(entry: &Value) -> Option<GithubPullFile> {
    let path = |field: &str| {
        entry[field]
            .as_str()
            .filter(|path| !path.is_empty() && path.chars().count() <= MAX_PATH_CHARS)
            .map(str::to_owned)
    };
    let status = match entry["status"].as_str()? {
        "added" | "copied" => "added",
        "removed" => "deleted",
        "renamed" => "renamed",
        _ => "modified",
    };
    Some(GithubPullFile {
        path: path("filename")?,
        previous_path: path("previous_filename").filter(|_| status == "renamed"),
        status: status.to_owned(),
        additions: entry["additions"].as_u64().unwrap_or(0),
        deletions: entry["deletions"].as_u64().unwrap_or(0),
        patch: entry["patch"].as_str().map(str::to_owned),
        patch_truncated: false,
    })
}
