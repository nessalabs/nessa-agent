use crate::github::application::{GithubConnections, GithubReadError, GithubReadFailure};
use crate::github::domain::{parse_rfc3339, CommitSha, GithubReadKind, GithubRepository};
use nessa_issues::application::{LinkedWorkSource, SignInMark, SourceError, SourceFuture};
use nessa_issues::domain::{
    check_state, review_of, Check, GithubIssueRef, LinkedIssue, LinkedWork, PullRequest, PullState,
    ReviewState, MAX_CHECKS, MAX_PULLS,
};
use serde_json::Value;
use std::sync::Arc;
use tokio::sync::watch;

pub(super) struct GithubLinkedWork {
    connections: Arc<GithubConnections>,
}

impl GithubLinkedWork {
    pub(super) fn new(connections: Arc<GithubConnections>) -> Arc<Self> {
        Arc::new(Self { connections })
    }

    async fn get(
        &self,
        reference: &GithubIssueRef,
        kind: GithubReadKind,
    ) -> Result<Value, SourceError> {
        let repository = GithubRepository::new(reference.owner(), reference.repository())
            .map_err(|_| SourceError::NotFound)?;
        let (_running, stop) = watch::channel(false);
        self.connections
            .read_repository(&repository, kind, stop)
            .await
            .map_err(source_error)
    }

    async fn optional(
        &self,
        reference: &GithubIssueRef,
        kind: GithubReadKind,
    ) -> Result<Option<Value>, SourceError> {
        match self.get(reference, kind).await {
            Ok(value) => Ok(Some(value)),
            Err(SourceError::NotFound) => Ok(None),
            Err(error) => Err(error),
        }
    }

    async fn pull(&self, reference: &GithubIssueRef) -> Result<Option<PullRequest>, SourceError> {
        let Some(answer) = self
            .optional(reference, GithubReadKind::PullRequest(reference.number()))
            .await?
        else {
            return Ok(None);
        };
        let mut pull = pull_of(reference, &answer).ok_or(SourceError::Unreachable)?;
        if let Some(sha) = answer
            .pointer("/head/sha")
            .and_then(Value::as_str)
            .and_then(CommitSha::parse)
        {
            if let Some(runs) = self
                .optional(reference, GithubReadKind::CheckRuns(sha))
                .await?
            {
                let (checks, truncated) = checks_of(&runs);
                pull.checks = checks;
                pull.checks_truncated = truncated;
            }
        }
        if let Some(Value::Array(reviews)) = self
            .optional(reference, GithubReadKind::PullReviews(reference.number()))
            .await?
        {
            let (reviewers, review) = review_of(reviews.iter().filter_map(|review| {
                Some((
                    review.pointer("/user/login")?.as_str()?,
                    review.get("state")?.as_str()?,
                ))
            }));
            pull.reviewers = reviewers.into_iter().take(16).collect();
            pull.review = review;
        }
        Ok(Some(pull))
    }

    async fn read_links(&self, links: &[GithubIssueRef]) -> Result<LinkedWork, SourceError> {
        let mut pulls: Vec<GithubIssueRef> = Vec::new();
        let mut issues = Vec::new();
        for link in links {
            let Some(item) = self
                .optional(link, GithubReadKind::Issue(link.number()))
                .await?
            else {
                continue;
            };
            if item.get("pull_request").is_some() {
                if !pulls.contains(link) {
                    pulls.push(link.clone());
                }
                continue;
            }
            issues.push(LinkedIssue {
                reference: link.clone(),
                title: text(&item, "title"),
                closed: item.get("state").and_then(Value::as_str) == Some("closed"),
            });
            if let Some(timeline) = self
                .optional(link, GithubReadKind::IssueTimeline(link.number()))
                .await?
            {
                for pull in cross_referencing_pulls(&timeline) {
                    if !pulls.contains(&pull) {
                        pulls.push(pull);
                    }
                }
            }
        }
        let truncated = pulls.len() > MAX_PULLS;
        let mut read = Vec::new();
        for reference in pulls.iter().take(MAX_PULLS) {
            if let Some(pull) = self.pull(reference).await? {
                read.push(pull);
            }
        }
        read.sort_by_key(|pull| matches!(pull.state, PullState::Merged | PullState::Closed));
        Ok(LinkedWork {
            pulls: read,
            issues,
            truncated,
        })
    }
}

impl LinkedWorkSource for GithubLinkedWork {
    fn generation(&self) -> Option<SignInMark> {
        self.connections.signed_in()
    }

    fn read<'a>(&'a self, links: &'a [GithubIssueRef]) -> SourceFuture<'a, LinkedWork> {
        Box::pin(self.read_links(links))
    }
}

fn source_error(error: GithubReadError) -> SourceError {
    match error {
        GithubReadError::NotConnected => SourceError::NotConnected,
        GithubReadError::Api(GithubReadFailure::NotFound | GithubReadFailure::Moved) => {
            SourceError::NotFound
        }
        GithubReadError::Api(GithubReadFailure::Unauthorized) => SourceError::Unauthorized,
        GithubReadError::Api(GithubReadFailure::RateLimited) => SourceError::RateLimited,
        GithubReadError::Cancelled
        | GithubReadError::Api(
            GithubReadFailure::Unreachable
            | GithubReadFailure::TooLarge
            | GithubReadFailure::InvalidAnswer,
        ) => SourceError::Unreachable,
    }
}

fn text(value: &Value, field: &str) -> String {
    value
        .get(field)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .chars()
        .take(1024)
        .collect()
}

fn login(value: Option<&Value>) -> Option<String> {
    value?
        .pointer("/login")?
        .as_str()
        .filter(|login| (1..=39).contains(&login.len()))
        .map(str::to_owned)
}

pub(super) fn pull_of(reference: &GithubIssueRef, answer: &Value) -> Option<PullRequest> {
    let merged = answer
        .get("merged")
        .and_then(Value::as_bool)
        .unwrap_or(false)
        || answer.get("merged_at").is_some_and(|at| !at.is_null());
    let state = match (answer.get("state")?.as_str()?, merged) {
        (_, true) => PullState::Merged,
        ("closed", false) => PullState::Closed,
        _ if answer.get("draft").and_then(Value::as_bool) == Some(true) => PullState::Draft,
        _ => PullState::Open,
    };
    Some(PullRequest {
        reference: reference.clone(),
        title: text(answer, "title"),
        state,
        commits: answer
            .get("commits")
            .and_then(Value::as_u64)
            .and_then(|count| u32::try_from(count).ok())
            .unwrap_or(0),
        base: answer
            .pointer("/base/ref")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .chars()
            .take(256)
            .collect(),
        merged_by: login(answer.get("merged_by")),
        conflicts: answer
            .get("mergeable")
            .and_then(Value::as_bool)
            .map(|mergeable| !mergeable),
        reviewers: Vec::new(),
        review: ReviewState::None,
        checks: Vec::new(),
        checks_truncated: false,
    })
}

pub(super) fn checks_of(answer: &Value) -> (Vec<Check>, bool) {
    let runs = answer
        .get("check_runs")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let total = answer
        .get("total_count")
        .and_then(Value::as_u64)
        .unwrap_or(runs.len() as u64);
    let checks: Vec<Check> = runs
        .iter()
        .take(MAX_CHECKS)
        .filter_map(|run| {
            let name: String = run.get("name")?.as_str()?.chars().take(256).collect();
            let state = check_state(
                run.get("status")?.as_str()?,
                run.get("conclusion").and_then(Value::as_str),
            );
            let at = |field: &str| {
                run.get(field)
                    .and_then(Value::as_str)
                    .and_then(parse_rfc3339)
            };
            let seconds = match (at("started_at"), at("completed_at")) {
                (Some(start), Some(end)) if end >= start => u64::try_from(end - start).ok(),
                _ => None,
            };
            (!name.is_empty()).then_some(Check {
                name,
                state,
                seconds,
            })
        })
        .collect();
    let truncated = total > checks.len() as u64;
    (checks, truncated)
}

pub(super) fn cross_referencing_pulls(timeline: &Value) -> Vec<GithubIssueRef> {
    timeline
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter(|event| event.get("event").and_then(Value::as_str) == Some("cross-referenced"))
        .filter_map(|event| {
            let issue = event.pointer("/source/issue")?;
            issue.get("pull_request")?;
            let repository = issue.pointer("/repository/full_name")?.as_str()?;
            let number = issue.get("number")?.as_u64()?;
            GithubIssueRef::parse(&format!("{repository}#{number}")).ok()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_issues::domain::CheckState;
    use serde_json::json;

    fn reference() -> GithubIssueRef {
        GithubIssueRef::parse("nessalabs/nessa-agent#1519").unwrap()
    }

    #[test]
    fn a_pull_reads_its_state_base_commits_and_conflicts() {
        let open = pull_of(
            &reference(),
            &json!({"state": "open", "draft": false, "title": "Apply", "commits": 7,
                    "base": {"ref": "main"}, "mergeable": true, "merged": false}),
        )
        .unwrap();
        assert_eq!(open.state, PullState::Open);
        assert_eq!((open.commits, open.base.as_str()), (7, "main"));
        assert_eq!(open.conflicts, Some(false));
        let draft = pull_of(&reference(), &json!({"state": "open", "draft": true})).unwrap();
        assert_eq!(draft.state, PullState::Draft);
        assert_eq!(draft.conflicts, None);
        let merged = pull_of(
            &reference(),
            &json!({"state": "closed", "merged": true, "merged_by": {"login": "claude"}}),
        )
        .unwrap();
        assert_eq!(merged.state, PullState::Merged);
        assert_eq!(merged.merged_by.as_deref(), Some("claude"));
        let closed = pull_of(&reference(), &json!({"state": "closed", "merged_at": null})).unwrap();
        assert_eq!(closed.state, PullState::Closed);
        assert!(pull_of(&reference(), &json!({})).is_none());
    }

    #[test]
    fn check_runs_read_their_state_and_how_long_they_took() {
        let (checks, truncated) = checks_of(&json!({
            "total_count": 3,
            "check_runs": [
                {"name": "Unit tests", "status": "completed", "conclusion": "success",
                 "started_at": "2026-11-30T10:00:00Z", "completed_at": "2026-11-30T10:06:12Z"},
                {"name": "Desktop stress", "status": "in_progress", "conclusion": null,
                 "started_at": "2026-11-30T10:00:00Z", "completed_at": null},
                {"name": "", "status": "queued"}
            ]
        }));
        assert_eq!(checks.len(), 2);
        assert_eq!(checks[0].state, CheckState::Passed);
        assert_eq!(checks[0].seconds, Some(372));
        assert_eq!(checks[1].state, CheckState::Running);
        assert_eq!(checks[1].seconds, None);
        assert!(truncated);
    }

    #[test]
    fn only_pull_requests_that_cross_reference_the_issue_are_taken() {
        let pulls = cross_referencing_pulls(&json!([
            {"event": "cross-referenced", "source": {"issue": {
                "number": 172, "pull_request": {}, "repository": {"full_name": "nessalabs/nessa_ui"}}}},
            {"event": "cross-referenced", "source": {"issue": {
                "number": 9, "repository": {"full_name": "nessalabs/nessa_ui"}}}},
            {"event": "labeled"},
            {"event": "cross-referenced", "source": {"issue": {
                "number": 3, "pull_request": {}, "repository": {"full_name": "../x"}}}}
        ]));
        assert_eq!(
            pulls,
            vec![GithubIssueRef::parse("nessalabs/nessa_ui#172").unwrap()]
        );
    }
}
