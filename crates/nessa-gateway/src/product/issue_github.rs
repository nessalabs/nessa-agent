use nessa_issues::application::{GithubReadRefused, LinkedError, LinkedRead};
use nessa_issues::domain::{
    CheckState, IssueId, LinkedIssue, PullRequest, PullState, ReviewState, Roll,
};
use nessa_protocol::product::generated as wire;

pub(super) fn refused(refused: &GithubReadRefused) -> wire::IssueErrorCode {
    use wire::IssueErrorCode as Code;
    match refused {
        GithubReadRefused::NotPermitted { .. } => Code::IssueNotPermitted,
        GithubReadRefused::PolicyUnavailable => Code::IssuesUnavailable,
        GithubReadRefused::Unavailable | GithubReadRefused::Linked(LinkedError::NotConnected) => {
            Code::IssueSourceNotConnected
        }
        GithubReadRefused::Linked(LinkedError::Unauthorized) => Code::IssueSourceUnauthorized,
        GithubReadRefused::Linked(LinkedError::Unreachable) => Code::IssueSourceUnreachable,
        GithubReadRefused::Linked(LinkedError::RateLimited { .. }) => Code::IssueSourceRateLimited,
    }
}

fn millis(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

fn pull(pull: &PullRequest) -> wire::IssueGithubPull {
    wire::IssueGithubPull {
        reference: pull.reference.to_string(),
        title: pull.title.clone(),
        state: match pull.state {
            PullState::Open => "open",
            PullState::Draft => "draft",
            PullState::Merged => "merged",
            PullState::Closed => "closed",
        }
        .to_owned(),
        roll: match pull.roll() {
            Roll::Merged => "merged",
            Roll::Failed => "failed",
            Roll::Passed => "passed",
            Roll::Running => "running",
            Roll::NoChecks => "noChecks",
        }
        .to_owned(),
        commits: u64::from(pull.commits),
        base: pull.base.clone(),
        merged_by: pull.merged_by.clone(),
        conflicts: pull.conflicts,
        reviewers: pull.reviewers.clone(),
        review: match pull.review {
            ReviewState::None => "none",
            ReviewState::Commented => "commented",
            ReviewState::Approved => "approved",
            ReviewState::ChangesRequested => "changesRequested",
        }
        .to_owned(),
        checks: pull
            .checks
            .iter()
            .map(|check| wire::IssueGithubCheck {
                name: check.name.clone(),
                state: match check.state {
                    CheckState::Passed => "passed",
                    CheckState::Failed => "failed",
                    CheckState::Running => "running",
                    CheckState::Queued => "queued",
                    CheckState::Skipped => "skipped",
                }
                .to_owned(),
                seconds: check.seconds,
            })
            .collect(),
        checks_truncated: pull.checks_truncated,
    }
}

fn linked_issue(issue: &LinkedIssue) -> wire::IssueGithubIssue {
    wire::IssueGithubIssue {
        reference: issue.reference.to_string(),
        title: issue.title.clone(),
        closed: issue.closed,
    }
}

pub(super) fn result(issue: &IssueId, read: &LinkedRead) -> wire::IssueReadGithubResult {
    wire::IssueReadGithubResult {
        issue_id: issue.as_str().to_owned(),
        read_at: millis(read.read_at),
        fresh: read.fresh,
        retry_at: read.retry_at.map(millis),
        pull_requests: read.work.pulls.iter().map(pull).collect(),
        issues: read.work.issues.iter().map(linked_issue).collect(),
        truncated: read.work.truncated,
    }
}
