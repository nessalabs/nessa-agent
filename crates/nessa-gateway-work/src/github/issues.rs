use async_trait::async_trait;
use nessa_contract_work::methods::{
    GithubGetDescription, GithubGetDescriptionError, GithubListIssues, GithubListIssuesError,
};
use nessa_contract_work::shapes::{
    GithubFeedIssue, GithubGetDescriptionParams, GithubGetDescriptionResult,
    GithubListIssuesParams, GithubListIssuesResult,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_github::domain::{GithubListedState, GithubReadKind};
use nessa_protocol::protocol::LISTED_ROOM_BYTES;

use super::area::{Desk, Github};
use super::refusals::{malformed, repository_named, unread};
use super::rows::parse_issue;

const PER_PAGE: u32 = GithubReadKind::ISSUES_PER_PAGE;

#[async_trait]
impl Handle<GithubListIssues> for Desk {
    async fn handle(
        &self,
        _: &Caller,
        params: GithubListIssuesParams,
    ) -> Result<GithubListIssuesResult, Refused<GithubListIssuesError>> {
        let (github, unlock) = self.open()?;
        let read = issues(github, params).await;
        self.read_within(unlock, read)
    }
}

#[async_trait]
impl Handle<GithubGetDescription> for Desk {
    async fn handle(
        &self,
        _: &Caller,
        params: GithubGetDescriptionParams,
    ) -> Result<GithubGetDescriptionResult, Refused<GithubGetDescriptionError>> {
        let (github, unlock) = self.open()?;
        let read = description(github, params).await;
        self.read_within(unlock, read)
    }
}

async fn issues(
    github: &Github,
    params: GithubListIssuesParams,
) -> Result<GithubListIssuesResult, Refused<GithubListIssuesError>> {
    let on = repository_named(&params.repository)?;
    let state = match params.state.as_str() {
        "open" => GithubListedState::Open,
        "closed" => GithubListedState::Closed,
        _ => return Err(malformed()),
    };
    let passed = params
        .after
        .map_or(Some(0), |after| u32::try_from(after).ok())
        .filter(|passed| params.after != Some(0) && *passed < GithubReadKind::MAX_ISSUE_ENTRIES)
        .ok_or_else(malformed)?;
    let kind = GithubReadKind::Issues {
        state,
        page: passed / PER_PAGE + 1,
        per_page: PER_PAGE,
    };
    let (_stop, stop) = tokio::sync::watch::channel(false);
    let answer = github
        .connections
        .read_repository(&on, kind, stop)
        .await
        .map_err(unread)?;
    let entries = answer
        .as_array()
        .ok_or(Refused::Because(GithubListIssuesError::GithubUnreachable))?;
    let mut items: Vec<GithubFeedIssue> = Vec::new();
    let mut used = 0;
    let mut next = passed;
    for entry in entries.iter().skip((passed % PER_PAGE) as usize) {
        if let Some(issue) = parse_issue(&params.repository, entry) {
            used += serde_json::to_vec(&issue).map_or(LISTED_ROOM_BYTES, |row| row.len() + 1);
            if used > LISTED_ROOM_BYTES && !items.is_empty() {
                return Ok(GithubListIssuesResult {
                    items,
                    next: Some(u64::from(next)),
                });
            }
            items.push(issue);
        }
        next += 1;
    }
    let more = entries.len() >= PER_PAGE as usize && next < GithubReadKind::MAX_ISSUE_ENTRIES;
    Ok(GithubListIssuesResult {
        items,
        next: more.then_some(u64::from(next)),
    })
}

async fn description(
    github: &Github,
    params: GithubGetDescriptionParams,
) -> Result<GithubGetDescriptionResult, Refused<GithubGetDescriptionError>> {
    let on = repository_named(&params.repository)?;
    if params.number == 0 {
        return Err(malformed());
    }
    let (_stop, stop) = tokio::sync::watch::channel(false);
    let answer = github
        .connections
        .read_repository(&on, GithubReadKind::Issue(params.number), stop)
        .await
        .map_err(unread)?;
    if !answer.is_object() {
        return Err(Refused::Because(
            GithubGetDescriptionError::GithubUnreachable,
        ));
    }
    let (body, truncated) = within(answer["body"].as_str().unwrap_or(""), LISTED_ROOM_BYTES);
    Ok(GithubGetDescriptionResult { body, truncated })
}

fn within(text: &str, room: usize) -> (String, bool) {
    let mut used = 0;
    for (at, letter) in text.char_indices() {
        used += match letter {
            '"' | '\\' | '\n' | '\r' | '\t' | '\u{8}' | '\u{c}' => 2,
            '\0'..='\u{1f}' => 6,
            _ => letter.len_utf8(),
        };
        if used > room {
            return (text[..at].to_owned(), true);
        }
    }
    (text.to_owned(), false)
}
