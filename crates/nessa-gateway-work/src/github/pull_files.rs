use async_trait::async_trait;
use nessa_contract_work::methods::{GithubListPullFiles, GithubListPullFilesError};
use nessa_contract_work::shapes::{
    GithubListPullFilesParams, GithubListPullFilesResult, GithubPullFile,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_github::domain::{CommitSha, GithubReadKind};
use nessa_protocol::protocol::LISTED_ROOM_BYTES;
use serde_json::Value;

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
    if passed == GithubReadKind::MAX_PULL_FILES {
        return Ok(GithubListPullFilesResult {
            items: Vec::new(),
            head: None,
            next: None,
        });
    }
    let kind = GithubReadKind::PullFiles {
        number: params.number,
        page: passed / PER_PAGE + 1,
    };
    let (_stop, stop) = tokio::sync::watch::channel(false);
    let answer = github
        .connections
        .read_repository(&on, kind, stop)
        .await
        .map_err(unopened)?;
    let entries = answer.as_array().ok_or(Refused::Because(
        GithubListPullFilesError::GithubUnreachable,
    ))?;
    let head = entries.iter().find_map(head_of);
    let mut room = Room::new(LISTED_ROOM_BYTES);
    let mut items: Vec<GithubPullFile> = Vec::new();
    let mut next = passed;
    for entry in entries.iter().skip((passed % PER_PAGE) as usize) {
        if let Some(mut file) = parse_file(entry) {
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
