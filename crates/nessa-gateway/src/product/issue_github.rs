use nessa_issues::application::{GithubReadRefused, LinkedError, LinkedRead};
use nessa_issues::domain::{CheckState, IssueId, LinkedIssue, PullRequest, ReviewState, Roll};

pub(super) fn refused(refused: &GithubReadRefused) -> nessa_contract_work::shapes::IssueErrorCode {
    use nessa_contract_work::shapes::IssueErrorCode as Code;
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

fn pull(pull: &PullRequest) -> nessa_contract_work::shapes::IssueGithubPull {
    nessa_contract_work::shapes::IssueGithubPull {
        reference: pull.reference.to_string(),
        title: pull.title.clone(),
        state: pull.state.as_str().to_owned(),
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
            ReviewState::Unknown => "unknown",
            ReviewState::Commented => "commented",
            ReviewState::Approved => "approved",
            ReviewState::ChangesRequested => "changesRequested",
        }
        .to_owned(),
        checks: pull
            .checks
            .iter()
            .map(|check| nessa_contract_work::shapes::IssueGithubCheck {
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
        checking: pull.checking(),
    }
}

fn linked_issue(issue: &LinkedIssue) -> nessa_contract_work::shapes::IssueGithubIssue {
    nessa_contract_work::shapes::IssueGithubIssue {
        reference: issue.reference.to_string(),
        title: issue.title.clone(),
        closed: issue.closed,
    }
}

fn json_len<T: serde::Serialize>(value: &T) -> usize {
    serde_json::to_vec(value).map_or(usize::MAX, |text| text.len())
}

pub(super) fn result(
    issue: &IssueId,
    read: &LinkedRead,
) -> nessa_contract_work::shapes::IssueReadGithubResult {
    fitted(
        nessa_contract_work::shapes::IssueReadGithubResult {
            issue_id: issue.as_str().to_owned(),
            read_at: millis(read.read_at),
            fresh: read.fresh,
            retry_at: read.retry_at.map(millis),
            pull_requests: Vec::new(),
            issues: read.work.issues.iter().map(linked_issue).collect(),
            truncated: read.work.truncated,
        },
        read.work.pulls.iter().map(pull).collect(),
        super::issues::BUDGET,
    )
}

fn fitted(
    mut out: nessa_contract_work::shapes::IssueReadGithubResult,
    pulls: Vec<nessa_contract_work::shapes::IssueGithubPull>,
    budget: usize,
) -> nessa_contract_work::shapes::IssueReadGithubResult {
    let mut size = json_len(&out);
    for mut pull in pulls {
        let whole = json_len(&pull).saturating_add(1);
        if size.saturating_add(whole) <= budget {
            size = size.saturating_add(whole);
            out.pull_requests.push(pull);
            continue;
        }
        let checks = std::mem::take(&mut pull.checks);
        pull.checks_truncated = true;
        let bare = json_len(&pull).saturating_add(1);
        if size.saturating_add(bare) > budget {
            out.truncated = true;
            break;
        }
        size = size.saturating_add(bare);
        for check in checks {
            let extra = json_len(&check).saturating_add(1);
            if size.saturating_add(extra) > budget {
                break;
            }
            size = size.saturating_add(extra);
            pull.checks.push(check);
        }
        out.pull_requests.push(pull);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide_pull(n: usize) -> nessa_contract_work::shapes::IssueGithubPull {
        nessa_contract_work::shapes::IssueGithubPull {
            reference: format!("o/r#{n}"),
            title: "t".repeat(1024),
            state: "open".to_owned(),
            roll: "running".to_owned(),
            commits: 1,
            base: "main".to_owned(),
            merged_by: None,
            conflicts: None,
            reviewers: Vec::new(),
            review: "none".to_owned(),
            checks: (0..50)
                .map(|at| nessa_contract_work::shapes::IssueGithubCheck {
                    name: format!("{at}{}", "c".repeat(255)),
                    state: "running".to_owned(),
                    seconds: Some(600),
                })
                .collect(),
            checks_truncated: false,
            checking: false,
        }
    }

    fn empty() -> nessa_contract_work::shapes::IssueReadGithubResult {
        nessa_contract_work::shapes::IssueReadGithubResult {
            issue_id: "iss_1".to_owned(),
            read_at: 1,
            fresh: true,
            retry_at: None,
            pull_requests: Vec::new(),
            issues: Vec::new(),
            truncated: false,
        }
    }

    #[test]
    fn ten_wide_pull_requests_fit_one_frame_and_say_what_was_left_out() {
        let out = fitted(
            empty(),
            (0..10).map(wide_pull).collect(),
            super::super::issues::BUDGET,
        );
        assert!(json_len(&out) <= super::super::issues::BUDGET);
        let checks: usize = out.pull_requests.iter().map(|pull| pull.checks.len()).sum();
        assert!(checks < 500);
        assert!(out.pull_requests.iter().any(|pull| pull.checks_truncated));
        assert!(out.pull_requests.len() == 10 || out.truncated);
    }

    #[test]
    fn a_small_read_is_sent_whole() {
        let out = fitted(empty(), vec![wide_pull(1)], super::super::issues::BUDGET);
        assert_eq!(out.pull_requests[0].checks.len(), 50);
        assert!(!out.pull_requests[0].checks_truncated);
        assert!(!out.truncated);
    }

    #[test]
    fn a_pull_request_that_cannot_fit_ends_the_list() {
        let out = fitted(
            empty(),
            vec![wide_pull(1), wide_pull(2)],
            json_len(&empty()) + 200,
        );
        assert!(out.pull_requests.is_empty());
        assert!(out.truncated);
    }
}
