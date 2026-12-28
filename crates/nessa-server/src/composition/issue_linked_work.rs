use nessa_github::application::GithubReadFailure;
use nessa_github::domain::{parse_rfc3339, CommitSha, GithubReadKind, GithubRepository};
use nessa_github_access::{GithubConnections, GithubReadError};
use nessa_issues::application::{LinkedWorkSource, SignInMark, SourceError, SourceFuture};
use nessa_issues::domain::{
    check_state, review_of, Check, CheckSummary, GithubIssueRef, LinkedIssue, LinkedWork,
    PullRequest, PullState, ReviewState, MAX_CHECKS, MAX_PULLS,
};
use serde_json::Value;
use std::sync::Arc;
use tokio::sync::watch;

#[derive(Debug)]
struct Listed {
    entries: Vec<Value>,
    whole: bool,
}

impl Listed {
    fn take(&mut self, answer: Option<Value>) -> Result<bool, SourceError> {
        let items = match answer {
            None => Vec::new(),
            Some(Value::Array(items)) => items,
            Some(_) => return Err(SourceError::Unreachable),
        };
        self.whole = items.len() < GithubReadKind::LIST_PER_PAGE;
        self.entries.extend(items);
        Ok(self.whole)
    }
}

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

    async fn every_page(
        &self,
        reference: &GithubIssueRef,
        kind: impl Fn(u32) -> GithubReadKind,
    ) -> Result<Listed, SourceError> {
        let mut listed = Listed {
            entries: Vec::new(),
            whole: false,
        };
        for page in 1..=GithubReadKind::MAX_LIST_PAGES {
            let answer = self.optional(reference, kind(page)).await?;
            if listed.take(answer)? {
                break;
            }
        }
        Ok(listed)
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
            let mut runs = Runs::default();
            for page in 1..=GithubReadKind::MAX_LIST_PAGES {
                let answer = self
                    .optional(reference, GithubReadKind::CheckRuns { sha, page })
                    .await?;
                if runs.take(answer)? {
                    break;
                }
            }
            let statuses = self
                .optional(reference, GithubReadKind::CombinedStatus { sha })
                .await?;
            runs.take_statuses(statuses)?;
            let (checks, truncated, summary) = checks_of(&runs);
            pull.checks = checks;
            pull.checks_truncated = truncated;
            pull.summary = summary;
        }
        let reviews = self
            .every_page(reference, |page| GithubReadKind::PullReviews {
                number: reference.number(),
                page,
            })
            .await?;
        if reviews.whole {
            let (reviewers, review) = review_of(reviews.entries.iter().filter_map(|review| {
                Some((
                    review.pointer("/user/login")?.as_str()?,
                    review.get("state")?.as_str()?,
                ))
            }));
            pull.reviewers = reviewers.into_iter().take(16).collect();
            pull.review = review;
        } else {
            pull.review = ReviewState::Unknown;
        }
        Ok(Some(pull))
    }

    async fn read_links(&self, links: &[GithubIssueRef]) -> Result<LinkedWork, SourceError> {
        let mut pulls: Vec<GithubIssueRef> = Vec::new();
        let mut issues = Vec::new();
        let mut unread = false;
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
            let timeline = self
                .every_page(link, |page| GithubReadKind::IssueTimeline {
                    number: link.number(),
                    page,
                })
                .await?;
            unread |= !timeline.whole;
            for pull in cross_referencing_pulls(&timeline.entries) {
                if !pulls.contains(&pull) {
                    pulls.push(pull);
                }
            }
        }
        let truncated = unread || pulls.len() > MAX_PULLS;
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
        GithubReadError::Api(GithubReadFailure::Unauthorized | GithubReadFailure::Forbidden) => {
            SourceError::Unauthorized
        }
        GithubReadError::Api(GithubReadFailure::RateLimited) => SourceError::RateLimited,
        GithubReadError::Cancelled
        | GithubReadError::Api(
            GithubReadFailure::Unreachable
            | GithubReadFailure::TooLarge
            | GithubReadFailure::InvalidAnswer
            | GithubReadFailure::NotWritten(_),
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
        summary: CheckSummary::default(),
    })
}

#[derive(Debug, Default)]
pub(super) struct Runs {
    runs: Vec<Value>,
    total: u64,
    whole: bool,
}

impl Runs {
    pub(super) fn take(&mut self, answer: Option<Value>) -> Result<bool, SourceError> {
        let Some(answer) = answer else {
            self.whole = true;
            return Ok(true);
        };
        let Some(Value::Array(page)) = answer.get("check_runs").cloned() else {
            return Err(SourceError::Unreachable);
        };
        self.total = answer
            .get("total_count")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let short = page.len() < GithubReadKind::LIST_PER_PAGE;
        self.runs.extend(page);
        self.whole = short || self.runs.len() as u64 >= self.total;
        Ok(self.whole)
    }
}

impl Runs {
    pub(super) fn take_statuses(&mut self, answer: Option<Value>) -> Result<(), SourceError> {
        let Some(answer) = answer else {
            return Ok(());
        };
        let Some(Value::Array(statuses)) = answer.get("statuses") else {
            return Err(SourceError::Unreachable);
        };
        let listed = statuses.len() as u64;
        let total = answer
            .get("total_count")
            .and_then(Value::as_u64)
            .unwrap_or(listed)
            .max(listed);
        if listed < total {
            self.whole = false;
        }
        self.total = self.total.max(self.runs.len() as u64) + total;
        self.runs.extend(statuses.iter().filter_map(status_run));
        Ok(())
    }
}

fn status_run(status: &Value) -> Option<Value> {
    let name = status.get("context")?.as_str()?;
    let (state, conclusion) = match status.get("state")?.as_str()? {
        "success" => ("completed", Some("success")),
        "failure" | "error" => ("completed", Some("failure")),
        "pending" => ("in_progress", None),
        _ => return None,
    };
    Some(serde_json::json!({
        "name": name,
        "status": state,
        "conclusion": conclusion,
        "started_at": status.get("created_at"),
        "completed_at": (state == "completed").then(|| status.get("updated_at")).flatten(),
    }))
}

pub(super) fn checks_of(runs: &Runs) -> (Vec<Check>, bool, CheckSummary) {
    let state_of = |run: &Value| {
        Some(check_state(
            run.get("status")?.as_str()?,
            run.get("conclusion").and_then(Value::as_str),
        ))
    };
    let summary = CheckSummary::of(runs.runs.iter().filter_map(state_of), runs.whole);
    let read: Vec<Check> = runs
        .runs
        .iter()
        .filter_map(|run| {
            let name: String = run.get("name")?.as_str()?.chars().take(256).collect();
            let state = state_of(run)?;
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
    let total = runs.total.max(read.len() as u64);
    let checks: Vec<Check> = read.into_iter().take(MAX_CHECKS).collect();
    let truncated = !runs.whole || total > checks.len() as u64;
    (checks, truncated, summary)
}

pub(super) fn cross_referencing_pulls(timeline: &[Value]) -> Vec<GithubIssueRef> {
    timeline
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
        let mut runs = Runs::default();
        assert!(runs
            .take(Some(json!({
                "total_count": 3,
                "check_runs": [
                    {"name": "Unit tests", "status": "completed", "conclusion": "success",
                     "started_at": "2026-11-30T10:00:00Z", "completed_at": "2026-11-30T10:06:12Z"},
                    {"name": "Desktop stress", "status": "in_progress", "conclusion": null,
                     "started_at": "2026-11-30T10:00:00Z", "completed_at": null},
                    {"name": "", "status": "queued"}
                ]
            })))
            .unwrap());
        let (checks, truncated, summary) = checks_of(&runs);
        assert!(summary.active && !summary.failed);
        assert_eq!(checks.len(), 2);
        assert_eq!(checks[0].state, CheckState::Passed);
        assert_eq!(checks[0].seconds, Some(372));
        assert_eq!(checks[1].state, CheckState::Running);
        assert_eq!(checks[1].seconds, None);
        assert!(truncated);
    }

    #[test]
    fn commit_statuses_count_as_checks_beside_the_runs() {
        let mut runs = Runs::default();
        runs.take(Some(json!({"total_count": 1, "check_runs": [
            {"name": "Unit tests", "status": "completed", "conclusion": "success"}
        ]})))
        .unwrap();
        runs.take_statuses(Some(
            json!({"state": "failure", "total_count": 3, "statuses": [
                {"context": "ci/legacy", "state": "success",
                 "created_at": "2026-11-30T10:00:00Z", "updated_at": "2026-11-30T10:01:05Z"},
                {"context": "deploy", "state": "error"},
                {"context": "lint", "state": "pending"}
            ]}),
        ))
        .unwrap();
        let (checks, truncated, summary) = checks_of(&runs);
        let states: Vec<_> = checks
            .iter()
            .map(|check| (check.name.as_str(), check.state))
            .collect();
        assert_eq!(
            states,
            [
                ("Unit tests", CheckState::Passed),
                ("ci/legacy", CheckState::Passed),
                ("deploy", CheckState::Failed),
                ("lint", CheckState::Running),
            ]
        );
        assert_eq!(checks[1].seconds, Some(65));
        assert!(summary.failed && !truncated);
        let mut only = Runs::default();
        only.take(None).unwrap();
        only.take_statuses(Some(json!({"total_count": 2, "statuses": [
            {"context": "ci/legacy", "state": "success"}
        ]})))
        .unwrap();
        let (_, truncated, _) = checks_of(&only);
        assert!(truncated, "fewer listed than GitHub counts");
        assert_eq!(
            Runs::default().take_statuses(Some(json!({"state": "success"}))),
            Err(SourceError::Unreachable)
        );
    }

    #[test]
    fn the_summary_sees_every_run_even_past_the_ones_shown() {
        let passed = json!({"name": "a", "status": "completed", "conclusion": "success"});
        let first = vec![passed; GithubReadKind::LIST_PER_PAGE];
        let mut runs = Runs::default();
        assert!(!runs
            .take(Some(json!({"total_count": 101, "check_runs": first})))
            .unwrap());
        assert!(runs
            .take(Some(json!({"total_count": 101, "check_runs": [
                {"name": "late", "status": "completed", "conclusion": "failure"}
            ]})))
            .unwrap());
        let (checks, truncated, summary) = checks_of(&runs);
        assert_eq!(checks.len(), MAX_CHECKS);
        assert!(truncated);
        assert!(summary.failed);

        let mut cut = Runs::default();
        for _ in 0..GithubReadKind::MAX_LIST_PAGES {
            let page = vec![
                json!({"name": "a", "status": "completed", "conclusion": "success"});
                GithubReadKind::LIST_PER_PAGE
            ];
            assert!(!cut
                .take(Some(json!({"total_count": 5000, "check_runs": page})))
                .unwrap());
        }
        let (_, truncated, summary) = checks_of(&cut);
        assert!(truncated);
        assert!(summary.active && !summary.failed);
    }

    #[test]
    fn a_listing_is_whole_only_once_a_page_comes_back_short() {
        let full = || Some(Value::Array(vec![json!({}); GithubReadKind::LIST_PER_PAGE]));
        let mut listed = Listed {
            entries: Vec::new(),
            whole: false,
        };
        for _ in 0..GithubReadKind::MAX_LIST_PAGES {
            assert!(!listed.take(full()).unwrap());
        }
        assert!(!listed.whole);
        assert!(listed.take(Some(json!([{}]))).unwrap());
        assert!(listed.whole);
        assert_eq!(listed.entries.len(), 1001);
        let mut missing = Listed {
            entries: Vec::new(),
            whole: false,
        };
        assert!(missing.take(None).unwrap());
        assert!(missing.whole && missing.entries.is_empty());
        assert!(matches!(
            missing.take(Some(json!({}))),
            Err(SourceError::Unreachable)
        ));
    }

    #[test]
    fn only_pull_requests_that_cross_reference_the_issue_are_taken() {
        let timeline = json!([
            {"event": "cross-referenced", "source": {"issue": {
                "number": 172, "pull_request": {}, "repository": {"full_name": "nessalabs/nessa_ui"}}}},
            {"event": "cross-referenced", "source": {"issue": {
                "number": 9, "repository": {"full_name": "nessalabs/nessa_ui"}}}},
            {"event": "labeled"},
            {"event": "cross-referenced", "source": {"issue": {
                "number": 3, "pull_request": {}, "repository": {"full_name": "../x"}}}}
        ]);
        let pulls = cross_referencing_pulls(timeline.as_array().unwrap());
        assert_eq!(
            pulls,
            vec![GithubIssueRef::parse("nessalabs/nessa_ui#172").unwrap()]
        );
    }
}
