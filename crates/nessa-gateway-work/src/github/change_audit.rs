use nessa_github::application::GithubReadFailure;
use nessa_github_access::{
    GithubChange, GithubChangeStep, GithubChanged, GithubNotChanged, GithubReadError,
};
use serde_json::{json, Value};

pub(super) const KIND: &str = "github_change";

pub(super) struct Names {
    pub(super) record: &'static str,
    pub(super) fact: &'static str,
}

pub(super) fn names(change: &GithubChange, step: &GithubChangeStep) -> Names {
    let (record, fact) = match (change, step) {
        (GithubChange::MergePull { .. }, GithubChangeStep::Requested { .. }) => {
            ("pull-merge-requested", "github.pull_merge_requested")
        }
        (GithubChange::MergePull { .. }, GithubChangeStep::Ended(end)) => match end {
            Ok(GithubChanged::FoundMerged { .. }) => {
                ("pull-found-merged", "github.pull_found_merged")
            }
            Ok(_) => ("pull-merged", "github.pull_merged"),
            Err(GithubNotChanged::Unknown(_)) => {
                ("pull-merge-unconfirmed", "github.pull_merge_unconfirmed")
            }
            Err(_) => ("pull-merge-failed", "github.pull_merge_failed"),
        },
        (GithubChange::CreateIssue { .. }, GithubChangeStep::Requested { .. }) => {
            ("issue-create-requested", "github.issue_create_requested")
        }
        (GithubChange::CreateIssue { .. }, GithubChangeStep::Ended(end)) => match end {
            Ok(_) => ("issue-created", "github.issue_created"),
            Err(GithubNotChanged::Unknown(_)) => (
                "issue-create-unconfirmed",
                "github.issue_create_unconfirmed",
            ),
            Err(_) => ("issue-create-failed", "github.issue_create_failed"),
        },
    };
    Names { record, fact }
}

pub(super) fn cause(step: &GithubChangeStep) -> &'static str {
    match step {
        GithubChangeStep::Requested { .. } => "caller_requested",
        GithubChangeStep::Ended(Ok(_)) => "github_answered",
        GithubChangeStep::Ended(Err(why)) => match why {
            GithubNotChanged::HeadMoved | GithubNotChanged::NotMergeable => "github_answered",
            GithubNotChanged::Refused(error) | GithubNotChanged::Unknown(error) => match error {
                GithubReadError::NotConnected => "vault_locked_or_signed_out",
                GithubReadError::Cancelled => "gateway_stopped",
                GithubReadError::Api(GithubReadFailure::Unreachable) => "github_unreachable",
                GithubReadError::Api(_) => "github_answered",
            },
        },
    }
}

pub(super) fn failure(step: &GithubChangeStep) -> Option<&'static str> {
    let GithubChangeStep::Ended(Err(why)) = step else {
        return None;
    };
    Some(match why {
        GithubNotChanged::HeadMoved => "head_moved",
        GithubNotChanged::NotMergeable => "not_mergeable",
        GithubNotChanged::Refused(error) | GithubNotChanged::Unknown(error) => match error {
            GithubReadError::NotConnected => "not_connected",
            GithubReadError::Cancelled => "broken_off",
            GithubReadError::Api(failure) => match failure {
                GithubReadFailure::NotFound => "not_found",
                GithubReadFailure::Unauthorized => "unauthorized",
                GithubReadFailure::Forbidden => "forbidden",
                GithubReadFailure::Unreachable => "unreachable",
                GithubReadFailure::RateLimited => "rate_limited",
                GithubReadFailure::Moved => "repository_moved",
                GithubReadFailure::TooLarge => "answer_too_large",
                GithubReadFailure::InvalidAnswer => "answer_unreadable",
                GithubReadFailure::NotWritten(_) => "rejected",
            },
        },
    })
}

pub(super) fn detail(change: &GithubChange, step: &GithubChangeStep) -> Value {
    let mut detail = match change {
        GithubChange::MergePull { repository, merge } => json!({
            "repository": repository.label(),
            "pullRequest": merge.number,
            "head": merge.head.as_str(),
            "method": merge.method.as_str(),
        }),
        GithubChange::CreateIssue { repository, title } => {
            json!({ "repository": repository.label(), "title": title })
        }
    };
    match step {
        GithubChangeStep::Requested { request_id } => detail["requestId"] = json!(request_id),
        GithubChangeStep::Ended(Ok(
            GithubChanged::Merged { commit } | GithubChanged::FoundMerged { commit },
        )) => detail["commit"] = json!(commit.as_str()),
        GithubChangeStep::Ended(Ok(GithubChanged::IssueCreated { number })) => {
            detail["issue"] = json!(number);
        }
        GithubChangeStep::Ended(Err(_)) => detail["reason"] = json!(failure(step)),
    }
    detail
}
