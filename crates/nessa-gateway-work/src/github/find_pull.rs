use async_trait::async_trait;
use nessa_contract_work::methods::{GithubFindPull, GithubFindPullError};
use nessa_contract_work::shapes::{GithubFindPullParams, GithubFindPullResult, GithubFoundPull};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_github::domain::{BranchName, GithubReadKind};
use nessa_protocol::protocol::LISTED_ROOM_BYTES;
use serde_json::Value;
use tokio::sync::watch;

use super::area::{Desk, Github};
use super::feed::Room;
use super::pull::{checks_within, is_open, mergeable, rows, Reading};
use super::refusals::{malformed, repository_named, unopened};
use super::rows::{apply_pull_detail, apply_pull_reviews, parse_pull};

type Refusal = Refused<GithubFindPullError>;

#[async_trait]
impl Handle<GithubFindPull> for Desk {
    async fn handle(
        &self,
        _: &Caller,
        params: GithubFindPullParams,
    ) -> Result<GithubFindPullResult, Refusal> {
        let (github, unlock) = self.open()?;
        let read = pull_of_branch(github, params).await;
        self.read_within(unlock, read)
    }
}

async fn pull_of_branch(
    github: &Github,
    params: GithubFindPullParams,
) -> Result<GithubFindPullResult, Refusal> {
    let on = repository_named(&params.repository)?;
    let branch = BranchName::parse(&params.branch).ok_or_else(malformed)?;
    let (_stop, stop) = watch::channel(false);
    let reading = Reading { github, on, stop };
    let listed = of_branch(&reading, GithubReadKind::PullsOfBranch { branch }).await?;
    let among_all = the_one_to_show(&listed, branch.as_str());
    let more_exist = listed.len() >= GithubReadKind::PULLS_OF_A_BRANCH;
    let open = if more_exist && !among_all.is_some_and(is_open) {
        of_branch(&reading, GithubReadKind::OpenPullsOfBranch { branch }).await?
    } else {
        Vec::new()
    };
    let Some(listed) = the_one_to_show(&open, branch.as_str()).or(among_all) else {
        return Ok(GithubFindPullResult { found: None });
    };
    let found = if is_open(listed) {
        let number = listed["number"].as_u64().ok_or_else(unreadable)?;
        open_pull(&reading, &params.repository, number).await?
    } else {
        let (pull, _) = parse_pull(&params.repository, listed).ok_or_else(unreadable)?;
        GithubFoundPull {
            pull,
            checks_complete: false,
            mergeable: mergeable(listed).to_owned(),
        }
    };
    Ok(GithubFindPullResult { found: Some(found) })
}

async fn of_branch(reading: &Reading<'_>, kind: GithubReadKind) -> Result<Vec<Value>, Refusal> {
    let listed = reading.one(kind).await.map_err(unopened)?;
    rows(listed).ok_or_else(unreadable)
}

fn the_one_to_show<'a>(listed: &'a [Value], branch: &str) -> Option<&'a Value> {
    let mut of_branch = listed
        .iter()
        .filter(|pull| pull["head"]["ref"].as_str() == Some(branch));
    let newest = of_branch.clone().next();
    of_branch.find(|pull| is_open(pull)).or(newest)
}

async fn open_pull(
    reading: &Reading<'_>,
    repository: &str,
    number: u64,
) -> Result<GithubFoundPull, Refusal> {
    let detail_and_checks = async {
        let detail = reading
            .one(GithubReadKind::PullRequest(number))
            .await
            .map_err(unopened)?;
        let (mut pull, head) = parse_pull(repository, &detail).ok_or_else(unreadable)?;
        apply_pull_detail(&mut pull, &detail);
        let sha = head.ok_or_else(unreadable)?;
        let whole = is_open(&detail) && reading.checks(sha, &mut pull).await?;
        Ok((detail, pull, whole))
    };
    let reviews = async {
        let page = |page| GithubReadKind::PullReviews { number, page };
        reading.all(page, rows).await.map_err(unopened)
    };
    let ((detail, mut pull, whole), reviews) = tokio::try_join!(detail_and_checks, reviews)?;
    if is_open(&detail) && reviews.whole {
        apply_pull_reviews(&mut pull, &reviews.rows);
    }
    let runs = std::mem::take(&mut pull.check_runs);
    let read = runs.len();
    pull.check_runs = checks_within(runs, &mut Room::new(LISTED_ROOM_BYTES));
    Ok(GithubFoundPull {
        checks_complete: whole && pull.check_runs.len() == read,
        mergeable: mergeable(&detail).to_owned(),
        pull,
    })
}

fn unreadable() -> Refusal {
    Refused::Because(GithubFindPullError::GithubUnreachable)
}
