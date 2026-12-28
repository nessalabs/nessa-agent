use async_trait::async_trait;
use nessa_contract_work::methods::{
    GithubCreateIssue, GithubCreateIssueError, GithubMergePull, GithubMergePullError,
};
use nessa_contract_work::shapes::{
    GithubCreateIssueParams, GithubCreateIssueResult, GithubMergePullParams, GithubMergePullResult,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_github::domain::{CommitSha, MergeMethod, PullMerge};
use nessa_github_access::{GithubChangeError, GithubNotChanged};

use super::area::Desk;
use super::refusals::{about_it, malformed, repository_named, AboutAChange};
use super::rows::parse_issue;
use super::standing::github_caller;

const MAX_TITLE_CHARS: usize = 256;
const MAX_ISSUE_BODY_CHARS: usize = 32_768;

#[async_trait]
impl Handle<GithubMergePull> for Desk {
    async fn handle(
        &self,
        caller: &Caller,
        params: GithubMergePullParams,
    ) -> Result<GithubMergePullResult, Refused<GithubMergePullError>> {
        let (github, unlock) = self.open()?;
        let on = repository_named(&params.repository)?;
        let merge = PullMerge {
            number: Some(params.number)
                .filter(|number| *number > 0)
                .ok_or_else(malformed)?,
            head: CommitSha::parse(&params.head).ok_or_else(malformed)?,
            method: MergeMethod::parse(&params.method).ok_or_else(malformed)?,
        };
        let merged = github
            .connections
            .merge_pull(github_caller(caller), params.request_id, on, merge)
            .await;
        let commit = self.written_within(unlock, merged.map_err(not_done))?;
        Ok(GithubMergePullResult {
            merged: true,
            commit: commit.as_str().to_owned(),
        })
    }
}

#[async_trait]
impl Handle<GithubCreateIssue> for Desk {
    async fn handle(
        &self,
        caller: &Caller,
        params: GithubCreateIssueParams,
    ) -> Result<GithubCreateIssueResult, Refused<GithubCreateIssueError>> {
        let (github, unlock) = self.open()?;
        let on = repository_named(&params.repository)?;
        let title = params.title.trim().to_owned();
        if title.is_empty()
            || params.title.chars().count() > MAX_TITLE_CHARS
            || params.body.chars().count() > MAX_ISSUE_BODY_CHARS
        {
            return Err(malformed());
        }
        let created = github
            .connections
            .create_issue(
                github_caller(caller),
                params.request_id,
                on,
                title,
                params.body,
            )
            .await;
        let created = self.written_within(unlock, created.map_err(not_done))?;
        let issue = parse_issue(&params.repository, &created)
            .ok_or(Refused::Unknown(GithubCreateIssueError::GithubUnreachable))?;
        Ok(GithubCreateIssueResult { issue })
    }
}

fn not_done<E: AboutAChange>(error: GithubChangeError) -> Refused<E> {
    match error {
        GithubChangeError::Unrecorded => Refused::Because(E::AUDIT_UNAVAILABLE),
        GithubChangeError::DoneUnrecorded => Refused::Unknown(E::AUDIT_UNAVAILABLE),
        GithubChangeError::NotChanged(why) => match why {
            GithubNotChanged::HeadMoved => Refused::Because(E::HEAD_MOVED),
            GithubNotChanged::NotMergeable => Refused::Because(E::NOT_MERGEABLE),
            GithubNotChanged::Refused(error) => Refused::Because(about_it(&error)),
            GithubNotChanged::Unknown(error) => Refused::Unknown(about_it(&error)),
        },
    }
}
