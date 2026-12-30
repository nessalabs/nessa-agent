use async_trait::async_trait;
use nessa_contract_work::methods::{GithubGetPull, GithubGetPullError};
use nessa_contract_work::shapes::{
    GithubFeedCheckRun, GithubFeedPull, GithubGetPullParams, GithubGetPullResult, GithubPullReview,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_github::application::GithubReadFailure;
use nessa_github::domain::{CommitSha, GithubReadKind, GithubRepository, MergeMethod};
use nessa_github_access::GithubReadError;
use nessa_protocol::protocol::LISTED_ROOM_BYTES;
use serde_json::{json, Value};
use tokio::sync::watch;

use super::area::{Desk, Github};
use super::feed::Room;
use super::refusals::{is_auth_error, malformed, repository_named, unopened, AboutOne};
use super::rows::{
    apply_checks_and_statuses, apply_pull_detail, apply_pull_reviews, non_empty, parse_pull,
    parse_ts_ms, within,
};

const BODY_ROOM: usize = 24 * 1024;
const CHECKS_ROOM: usize = 12 * 1024;
const REVIEW_BODY_ROOM: usize = 8192;
const ANSWER_ITSELF: usize = 512;

type Refusal = Refused<GithubGetPullError>;

#[async_trait]
impl Handle<GithubGetPull> for Desk {
    async fn handle(
        &self,
        _: &Caller,
        params: GithubGetPullParams,
    ) -> Result<GithubGetPullResult, Refusal> {
        let (github, unlock) = self.open()?;
        let read = pull(github, params).await;
        self.read_within(unlock, read)
    }
}

pub(super) struct Reading<'a> {
    pub(super) github: &'a Github,
    pub(super) on: GithubRepository,
    pub(super) stop: watch::Receiver<bool>,
}

impl Reading<'_> {
    pub(super) async fn one(&self, kind: GithubReadKind) -> Result<Value, GithubReadError> {
        self.github
            .connections
            .read_repository(&self.on, kind, self.stop.clone())
            .await
    }

    pub(super) async fn all(
        &self,
        page: impl Fn(u32) -> GithubReadKind,
        rows_of: impl Fn(Value) -> Option<Vec<Value>>,
    ) -> Result<Pages, GithubReadError> {
        let mut rows = Vec::new();
        for number in 1..=GithubReadKind::MAX_LIST_PAGES {
            let more = rows_of(self.one(page(number)).await?)
                .ok_or(GithubReadError::Api(GithubReadFailure::InvalidAnswer))?;
            let last = more.len() < GithubReadKind::LIST_PER_PAGE;
            rows.extend(more);
            if last {
                return Ok(Pages { rows, whole: true });
            }
        }
        Ok(Pages { rows, whole: false })
    }

    pub(super) async fn checks<E: AboutOne>(
        &self,
        sha: CommitSha,
        pull: &mut GithubFeedPull,
    ) -> Result<bool, Refused<E>> {
        let (runs, statuses) = tokio::join!(
            self.all(
                |page| GithubReadKind::CheckRuns { sha, page },
                |answer| rows_in(answer, "check_runs"),
            ),
            self.one(GithubReadKind::CombinedStatus { sha }),
        );
        let runs = readable(runs)?;
        let statuses = readable(statuses)?;
        let whole = runs.as_ref().is_some_and(|runs| runs.whole)
            && statuses
                .as_ref()
                .is_some_and(|answer| rows_told(answer, "statuses"));
        let runs = runs.map(|runs| json!({ "check_runs": runs.rows }));
        if runs.is_none() && statuses.is_none() {
            return Ok(false);
        }
        let all_told = apply_checks_and_statuses(pull, runs.as_ref(), statuses.as_ref());
        if !whole && pull.checks == "pass" {
            pull.checks = "pending".to_owned();
        }
        Ok(whole && all_told)
    }
}

pub(super) struct Pages {
    pub(super) rows: Vec<Value>,
    pub(super) whole: bool,
}

pub(super) fn rows(answer: Value) -> Option<Vec<Value>> {
    match answer {
        Value::Array(rows) => Some(rows),
        _ => None,
    }
}

fn rows_in(mut answer: Value, field: &str) -> Option<Vec<Value>> {
    rows(answer.get_mut(field)?.take())
}

fn rows_told(answer: &Value, field: &str) -> bool {
    answer[field].as_array().is_some_and(|rows| {
        answer["total_count"]
            .as_u64()
            .is_none_or(|total| total <= rows.len() as u64)
    })
}

fn readable<A, E: AboutOne>(read: Result<A, GithubReadError>) -> Result<Option<A>, Refused<E>> {
    match read {
        Ok(read) => Ok(Some(read)),
        Err(error) if is_auth_error(&error) => Err(unopened(error)),
        Err(error) => {
            tracing::warn!(?error, "some checks of a pull request could not be read");
            Ok(None)
        }
    }
}

fn unreadable() -> Refusal {
    Refused::Because(GithubGetPullError::GithubUnreachable)
}

async fn pull(
    github: &Github,
    params: GithubGetPullParams,
) -> Result<GithubGetPullResult, Refusal> {
    let on = repository_named(&params.repository)?;
    let number = params.number;
    if number == 0 {
        return Err(malformed());
    }
    let (_stop, stop) = watch::channel(false);
    let reading = Reading { github, on, stop };
    let pull_and_checks = async {
        let detail = reading
            .one(GithubReadKind::PullRequest(number))
            .await
            .map_err(unopened)?;
        let (mut pull, head) = parse_pull(&params.repository, &detail).ok_or_else(unreadable)?;
        let sha = head.ok_or_else(unreadable)?;
        apply_pull_detail(&mut pull, &detail);
        let checks_complete = is_open(&detail) && reading.checks(sha, &mut pull).await?;
        Ok((detail, pull, sha, checks_complete))
    };
    let repository = async {
        reading
            .one(GithubReadKind::Repository)
            .await
            .map_err(unopened)
    };
    let ((detail, mut pull, sha, checks_complete), repository, reviews, comments) = tokio::try_join!(
        pull_and_checks,
        repository,
        async {
            let reviews = |page| GithubReadKind::PullReviews { number, page };
            reading.all(reviews, rows).await.map_err(unopened)
        },
        async {
            let comments = |page| GithubReadKind::PullComments { number, page };
            reading.all(comments, rows).await.map_err(unopened)
        },
    )?;
    if is_open(&detail) && reviews.whole {
        apply_pull_reviews(&mut pull, &reviews.rows);
    }

    let mut room = Room::new(LISTED_ROOM_BYTES - ANSWER_ITSELF);
    let runs = std::mem::take(&mut pull.check_runs);
    room.takes(&pull);
    let runs_read = runs.len();
    pull.check_runs = checks_within(runs, &mut room);
    let checks_complete = checks_complete && pull.check_runs.len() == runs_read;
    let written = detail["body"].as_str().unwrap_or("");
    let (kept, _) = within(written, BODY_ROOM);
    let mut for_reviews = room.without(&kept);
    let (told, left_out) = newest_reviews(&reviews.rows, &comments.rows, &mut for_reviews);
    let reviews_truncated = left_out || !reviews.whole;
    let reviews = told;
    room.takes(&reviews);
    let (body, body_truncated) = within(written, room.left());
    Ok(GithubGetPullResult {
        pull,
        checks_complete,
        head: sha.as_str().to_owned(),
        body,
        body_truncated,
        reviews,
        reviews_truncated,
        notes_complete: comments.whole,
        mergeable: mergeable(&detail).to_owned(),
        methods: methods(&repository),
    })
}

pub(super) fn is_open(detail: &Value) -> bool {
    detail["merged_at"].is_null() && detail["state"].as_str() != Some("closed")
}

pub(super) fn checks_within(
    runs: Vec<GithubFeedCheckRun>,
    room: &mut Room,
) -> Vec<GithubFeedCheckRun> {
    let mut for_checks = Room::new(CHECKS_ROOM.min(room.left()));
    let (failing, others): (Vec<_>, Vec<_>) =
        runs.into_iter().partition(|run| run.status == "fail");
    let mut kept: Vec<_> = failing
        .into_iter()
        .chain(others)
        .filter(|run| for_checks.takes(run))
        .collect();
    kept.sort_by(|a, b| a.name.cmp(&b.name));
    room.takes(&kept);
    kept
}

fn newest_reviews(
    reviews: &[Value],
    comments: &[Value],
    room: &mut Room,
) -> (Vec<GithubPullReview>, bool) {
    let mut read: Vec<_> = reviews
        .iter()
        .filter_map(|review| parse_review(review, comments))
        .collect();
    read.sort_by_key(|review| review.submitted_at_ms);
    let all = read.len();
    let mut kept: Vec<_> = read
        .into_iter()
        .rev()
        .take_while(|review| room.takes(review))
        .collect();
    kept.reverse();
    let truncated = kept.len() < all;
    (kept, truncated)
}

fn parse_review(review: &Value, comments: &[Value]) -> Option<GithubPullReview> {
    let id = review["id"].as_u64().filter(|id| *id > 0)?;
    let verdict = match review["state"].as_str()? {
        "APPROVED" => "approved",
        "CHANGES_REQUESTED" => "changes",
        "COMMENTED" | "DISMISSED" => "commented",
        _ => return None,
    };
    let (body, body_truncated) = within(review["body"].as_str().unwrap_or(""), REVIEW_BODY_ROOM);
    let notes = comments
        .iter()
        .filter(|comment| comment["pull_request_review_id"].as_u64() == Some(id))
        .count();
    Some(GithubPullReview {
        id: id.to_string(),
        author: non_empty(
            review["user"]["login"].as_str().unwrap_or(""),
            "unknown",
            256,
        ),
        verdict: verdict.to_owned(),
        body,
        body_truncated,
        notes: notes as u64,
        submitted_at_ms: parse_ts_ms(review["submitted_at"].as_str()),
    })
}

pub(super) fn mergeable(detail: &Value) -> &'static str {
    if !is_open(detail) || detail["draft"].as_bool() == Some(true) {
        return "blocked";
    }
    match (
        detail["mergeable"].as_bool(),
        detail["mergeable_state"].as_str(),
    ) {
        (_, Some("dirty")) | (Some(false), _) => "conflicts",
        (None, _) | (_, None | Some("unknown")) => "checking",
        (Some(true), Some("clean" | "unstable" | "has_hooks")) => "ready",
        (Some(true), Some(_)) => "blocked",
    }
}

fn methods(repository: &Value) -> Vec<String> {
    if repository["permissions"]["push"].as_bool() != Some(true) {
        return Vec::new();
    }
    MergeMethod::ALL
        .into_iter()
        .filter(|method| repository[method.repository_setting()].as_bool() != Some(false))
        .map(|method| method.as_str().to_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_workarea_046_whether_it_can_be_merged_is_what_github_says_now() {
        let detail = |mergeable: Value, state: &str| {
            json!({
                "state": "open", "draft": false, "merged_at": null,
                "mergeable": mergeable, "mergeable_state": state,
            })
        };
        for (mergeable_now, state, told) in [
            (json!(true), "clean", "ready"),
            (json!(true), "unstable", "ready"),
            (json!(true), "has_hooks", "ready"),
            (json!(true), "blocked", "blocked"),
            (json!(true), "behind", "blocked"),
            (json!(true), "a new state", "blocked"),
            (json!(false), "dirty", "conflicts"),
            (json!(null), "unknown", "checking"),
            (json!(true), "unknown", "checking"),
            (json!(null), "clean", "checking"),
        ] {
            assert_eq!(mergeable(&detail(mergeable_now, state)), told, "{state}");
        }
        let ready = detail(json!(true), "clean");
        for (field, value) in [
            ("draft", json!(true)),
            ("state", json!("closed")),
            ("merged_at", json!("2026-12-01T00:00:00Z")),
        ] {
            let mut ended = ready.clone();
            ended[field] = value;
            assert_eq!(mergeable(&ended), "blocked", "{field}");
        }
    }
}
