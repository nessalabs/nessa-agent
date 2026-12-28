use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use futures_util::stream::{self, StreamExt};
use nessa_contract_work::methods::GithubGetFeedError;
use nessa_contract_work::shapes::{
    GithubFeedCheckRun, GithubFeedIssue, GithubFeedPull, GithubGetFeedParams, GithubGetFeedResult,
};
use nessa_gateway_frame::Refused;
use nessa_github::domain::{
    parse_rfc3339, CommitSha, GithubListedState, GithubReadKind, GithubRepository, GithubStatus,
    GithubUserRead,
};
use nessa_github_access::{GithubConnections, GithubReadError};
use nessa_product_values::SharedRefusal;
use nessa_protocol::protocol::LISTED_ROOM_BYTES;
use serde::Serialize;
use serde_json::Value;

use super::refusals::is_auth_error;
use super::rows::{
    apply_checks_and_statuses, apply_pull_detail, apply_pull_reviews, non_empty, parse_issue,
    parse_pull,
};

const MAX_REPOSITORIES: usize = 64;
const OPEN_PER_REPOSITORY: u32 = GithubReadKind::ISSUES_PER_PAGE;
const CLOSED_PER_REPOSITORY: u32 = 30;
const MAX_ENRICHED_PULLS: usize = 15;
const FETCH_CONCURRENCY: usize = 6;
const MAX_FEED_ITEMS: usize = 300;

pub(super) async fn feed(
    connections: &Arc<GithubConnections>,
    params: GithubGetFeedParams,
    fetched_at_ms: u64,
) -> Result<GithubGetFeedResult, Refused<GithubGetFeedError>> {
    let viewer_login = match connections.status() {
        GithubStatus::Connected { account, .. } => non_empty(&account.login, "unknown", 256),
        status => {
            tracing::warn!(
                connected = false,
                connecting = matches!(status, GithubStatus::Connecting { .. }),
                "github.getFeed refused: github not connected"
            );
            return Err(Refused::Because(GithubGetFeedError::GithubNotConnected));
        }
    };

    let (resolved_repos, mut truncated) =
        resolve_repositories(connections, params.repositories).await?;

    let repo_names: Vec<String> = resolved_repos
        .iter()
        .map(|(name, _)| name.clone())
        .collect();
    let (_stop_tx, stop) = tokio::sync::watch::channel(false);

    let repo_results: Vec<_> = stream::iter(resolved_repos.into_iter().map(|(full_name, repo)| {
        let connections = connections.clone();
        let stop = stop.clone();
        async move {
            let issues = |state, per_page| {
                let kind = GithubReadKind::Issues {
                    state,
                    page: 1,
                    per_page,
                };
                connections.read_repository(&repo, kind, stop.clone())
            };
            let pulls = |state, per_page| {
                let kind = GithubReadKind::Pulls { state, per_page };
                connections.read_repository(&repo, kind, stop.clone())
            };
            let (open_issues, closed_issues, open_pulls, closed_pulls) = tokio::join!(
                issues(GithubListedState::Open, OPEN_PER_REPOSITORY),
                issues(GithubListedState::Closed, CLOSED_PER_REPOSITORY),
                pulls(GithubListedState::Open, OPEN_PER_REPOSITORY),
                pulls(GithubListedState::Closed, CLOSED_PER_REPOSITORY),
            );
            (
                full_name,
                [open_issues, closed_issues],
                [open_pulls, closed_pulls],
            )
        }
    }))
    .buffer_unordered(FETCH_CONCURRENCY)
    .collect()
    .await;

    let mut issues: Vec<GithubFeedIssue> = Vec::new();
    let mut pulls: Vec<(GithubFeedPull, Option<CommitSha>)> = Vec::new();
    let mut any_repo_succeeded = repo_names.is_empty();
    let mut any_auth_error = false;

    let mut more_issues_in: BTreeSet<String> = BTreeSet::new();
    let mut more_pulls_in: BTreeSet<String> = BTreeSet::new();
    let mut failed = |full_name: &str, what: &str, error: GithubReadError| {
        tracing::warn!(repo = %full_name, what, ?error, "github.getFeed read failed");
        any_auth_error |= is_auth_error(&error);
    };
    for (full_name, issue_answers, pull_answers) in repo_results {
        for (answer, open) in issue_answers.into_iter().zip([true, false]) {
            match answer {
                Ok(Value::Array(items)) => {
                    any_repo_succeeded = true;
                    if open && items.len() >= OPEN_PER_REPOSITORY as usize {
                        more_issues_in.insert(full_name.clone());
                    }
                    issues.extend(
                        items
                            .iter()
                            .filter_map(|item| parse_issue(&full_name, item)),
                    );
                }
                unread => {
                    truncated = true;
                    if open {
                        more_issues_in.insert(full_name.clone());
                    }
                    if let Err(error) = unread {
                        failed(&full_name, "issues", error);
                    }
                }
            }
        }
        for (answer, open) in pull_answers.into_iter().zip([true, false]) {
            match answer {
                Ok(Value::Array(items)) => {
                    any_repo_succeeded = true;
                    if open && items.len() >= OPEN_PER_REPOSITORY as usize {
                        more_pulls_in.insert(full_name.clone());
                    }
                    pulls.extend(items.iter().filter_map(|item| parse_pull(&full_name, item)));
                }
                unread => {
                    truncated = true;
                    if open {
                        more_pulls_in.insert(full_name.clone());
                    }
                    if let Err(error) = unread {
                        failed(&full_name, "pulls", error);
                    }
                }
            }
        }
    }

    if !any_repo_succeeded {
        let code = if any_auth_error {
            GithubGetFeedError::GithubNotConnected
        } else {
            GithubGetFeedError::GithubUnreachable
        };
        return Err(Refused::Because(code));
    }

    issues.sort_by_key(|a| (a.state != "open", Reverse(a.updated_at_ms)));
    pulls.sort_by_key(|a| {
        (
            a.0.state != "open" && a.0.state != "draft",
            Reverse(a.0.updated_at_ms),
        )
    });

    let enrich_indices: Vec<(usize, GithubRepository, u64, Option<CommitSha>)> = pulls
        .iter()
        .enumerate()
        .filter(|(_, (pull, _))| pull.state == "open" || pull.state == "draft")
        .filter_map(|(idx, (pull, sha))| {
            let (owner, name) = pull.repository.split_once('/')?;
            let repo = GithubRepository::new(owner, name).ok()?;
            Some((idx, repo, pull.number, *sha))
        })
        .take(MAX_ENRICHED_PULLS)
        .collect();

    let enriched_results: Vec<_> = stream::iter(enrich_indices.into_iter().map(
        |(idx, repo, number, head_sha)| {
            let connections = connections.clone();
            let stop = stop.clone();
            async move {
                let detail_fut = connections.read_repository(
                    &repo,
                    GithubReadKind::PullRequest(number),
                    stop.clone(),
                );
                let reviews_fut = connections.read_repository(
                    &repo,
                    GithubReadKind::PullReviews { number, page: 1 },
                    stop.clone(),
                );
                let checks_fut = async {
                    match head_sha {
                        Some(sha) => Some(
                            connections
                                .read_repository(
                                    &repo,
                                    GithubReadKind::CheckRuns { sha, page: 1 },
                                    stop.clone(),
                                )
                                .await,
                        ),
                        None => None,
                    }
                };
                let status_fut = async {
                    match head_sha {
                        Some(sha) => Some(
                            connections
                                .read_repository(
                                    &repo,
                                    GithubReadKind::CombinedStatus { sha },
                                    stop.clone(),
                                )
                                .await,
                        ),
                        None => None,
                    }
                };
                let (detail_res, reviews_res, checks_res, status_res) =
                    tokio::join!(detail_fut, reviews_fut, checks_fut, status_fut);
                (idx, detail_res, reviews_res, checks_res, status_res)
            }
        },
    ))
    .buffer_unordered(FETCH_CONCURRENCY)
    .collect()
    .await;

    for (idx, detail_res, reviews_res, checks_res, status_res) in enriched_results {
        if detail_res.as_ref().is_err_and(is_auth_error)
            || reviews_res.as_ref().is_err_and(is_auth_error)
            || checks_res
                .as_ref()
                .is_some_and(|r| r.as_ref().is_err_and(is_auth_error))
            || status_res
                .as_ref()
                .is_some_and(|r| r.as_ref().is_err_and(is_auth_error))
        {
            return Err(Refused::Because(GithubGetFeedError::GithubNotConnected));
        }
        let pull = &mut pulls[idx].0;
        if let Ok(detail) = detail_res {
            apply_pull_detail(pull, &detail);
        }
        if let Ok(Value::Array(reviews)) = reviews_res {
            apply_pull_reviews(pull, &reviews);
        }
        let checks_val = checks_res.and_then(Result::ok);
        let status_val = status_res.and_then(Result::ok);
        if checks_val.is_some() || status_val.is_some() {
            apply_checks_and_statuses(pull, checks_val.as_ref(), status_val.as_ref());
        }
    }

    let pull_requests: Vec<GithubFeedPull> = pulls.into_iter().map(|(pull, _)| pull).collect();

    let mut pr_by_issue: HashMap<(String, u64), (u8, String)> = HashMap::new();
    for pull in &pull_requests {
        if let Some(issue_num) = pull.linked_issue {
            let priority = match pull.state.as_str() {
                "open" | "draft" => 2,
                "merged" => 1,
                _ => 0,
            };
            let key = (pull.repository.clone(), issue_num);
            let replace = pr_by_issue
                .get(&key)
                .is_none_or(|(existing, _)| priority > *existing);
            if replace {
                pr_by_issue.insert(
                    key,
                    (priority, format!("{}#{}", pull.repository, pull.number)),
                );
            }
        }
    }
    for issue in &mut issues {
        if let Some((_, pr_ref)) = pr_by_issue.get(&(issue.repository.clone(), issue.number)) {
            issue.linked_pr = Some(pr_ref.clone());
        }
    }

    let told = within_room(
        GithubGetFeedResult {
            viewer_login,
            repositories: repo_names,
            issues: Vec::new(),
            pull_requests: Vec::new(),
            more_issues_in: more_issues_in.into_iter().collect(),
            more_pull_requests_in: more_pulls_in.into_iter().collect(),
            truncated,
            fetched_at_ms,
        },
        issues,
        pull_requests,
    );
    tracing::info!(
        repos = told.repositories.len(),
        issues = told.issues.len(),
        pulls = told.pull_requests.len(),
        more = told.more_issues_in.len(),
        "github.getFeed served"
    );
    Ok(told)
}

async fn resolve_repositories(
    connections: &Arc<GithubConnections>,
    requested: Option<Vec<String>>,
) -> Result<(Vec<(String, GithubRepository)>, bool), Refused<GithubGetFeedError>> {
    if let Some(list) = requested {
        if !list.is_empty() {
            let truncated = list.len() > MAX_REPOSITORIES;
            let mut validated = Vec::with_capacity(list.len().min(MAX_REPOSITORIES));
            for full_name in list.into_iter().take(MAX_REPOSITORIES) {
                let Some((owner, name)) = full_name.split_once('/') else {
                    return Err(Refused::Shared(SharedRefusal::InvalidRequest));
                };
                let repo = GithubRepository::new(owner, name)
                    .map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))?;
                validated.push((full_name, repo));
            }
            return Ok((validated, truncated));
        }
    }
    let failed = |error: GithubReadError| {
        Refused::Because(if is_auth_error(&error) {
            GithubGetFeedError::GithubNotConnected
        } else {
            GithubGetFeedError::GithubUnreachable
        })
    };
    let installations = connections
        .read_user(GithubUserRead::Installations)
        .await
        .map_err(|error| {
            tracing::warn!(?error, "github.getFeed installations read failed");
            failed(error)
        })?;
    let Some(listed) = installations["installations"].as_array() else {
        return Err(Refused::Because(GithubGetFeedError::GithubUnreachable));
    };
    let installation_ids: Vec<u64> = listed
        .iter()
        .filter(|inst| inst["suspended_at"].is_null())
        .filter_map(|inst| inst["id"].as_u64())
        .collect();

    let inst_answers: Vec<_> = stream::iter(installation_ids.into_iter().map(|id| {
        let connections = connections.clone();
        async move {
            connections
                .read_user(GithubUserRead::InstallationRepositories {
                    installation: id,
                    page: 1,
                })
                .await
        }
    }))
    .buffer_unordered(FETCH_CONCURRENCY)
    .collect()
    .await;

    let mut candidates: Vec<(i64, String, GithubRepository)> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut any_inst_succeeded = inst_answers.is_empty();
    let mut first_inst_error: Option<GithubReadError> = None;
    let mut truncated = installations["total_count"]
        .as_u64()
        .is_some_and(|total| total > listed.len() as u64);
    for answer in inst_answers {
        let answer = match answer {
            Ok(value) => {
                any_inst_succeeded = true;
                value
            }
            Err(error) => {
                tracing::warn!(
                    ?error,
                    "github.getFeed installation repositories read failed"
                );
                truncated = true;
                if first_inst_error.is_none()
                    || (is_auth_error(&error)
                        && !first_inst_error.as_ref().is_some_and(is_auth_error))
                {
                    first_inst_error = Some(error);
                }
                continue;
            }
        };
        let Some(found) = answer["repositories"].as_array() else {
            continue;
        };
        if found.len() >= 100
            || answer["total_count"]
                .as_u64()
                .is_some_and(|total| total > found.len() as u64)
        {
            truncated = true;
        }
        for repo_json in found {
            if repo_json["archived"].as_bool().unwrap_or(false) {
                continue;
            }
            let Some(full_name) = repo_json["full_name"].as_str() else {
                continue;
            };
            let Some((owner, name)) = full_name.split_once('/') else {
                continue;
            };
            let Ok(repo) = GithubRepository::new(owner, name) else {
                continue;
            };
            let key = full_name.to_ascii_lowercase();
            if !seen.insert(key) {
                continue;
            }
            let pushed = repo_json["pushed_at"]
                .as_str()
                .and_then(parse_rfc3339)
                .unwrap_or(0);
            candidates.push((pushed, full_name.to_owned(), repo));
        }
    }
    if !any_inst_succeeded {
        if let Some(error) = first_inst_error {
            return Err(failed(error));
        }
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    if candidates.len() > MAX_REPOSITORIES {
        truncated = true;
    }
    let resolved = candidates
        .into_iter()
        .take(MAX_REPOSITORIES)
        .map(|(_, name, repo)| (name, repo))
        .collect();
    Ok((resolved, truncated))
}

fn is_open(state: &str) -> bool {
    matches!(state, "open" | "draft")
}

pub(super) struct Room(usize);

impl Room {
    pub(super) fn new(bytes: usize) -> Self {
        Self(bytes)
    }

    pub(super) fn left(&self) -> usize {
        self.0
    }

    pub(super) fn without<T: Serialize>(&self, row: &T) -> Self {
        let mut rest = Self(self.0);
        rest.takes(row);
        rest
    }

    pub(super) fn takes<T: Serialize>(&mut self, row: &T) -> bool {
        let needs = serde_json::to_vec(row).map_or(usize::MAX, |text| text.len().saturating_add(1));
        let fits = needs <= self.0;
        if fits {
            self.0 -= needs;
        }
        fits
    }
}

fn within_room(
    mut answer: GithubGetFeedResult,
    issues: Vec<GithubFeedIssue>,
    mut pulls: Vec<GithubFeedPull>,
) -> GithubGetFeedResult {
    let mut more_issues: BTreeSet<String> = answer.more_issues_in.drain(..).collect();
    let mut more_pulls: BTreeSet<String> = answer.more_pull_requests_in.drain(..).collect();
    let mut room = Room(LISTED_ROOM_BYTES);
    for names in [&answer.repositories; 2] {
        room.takes(names);
    }
    room.takes(&answer);
    let runs: Vec<Vec<GithubFeedCheckRun>> = pulls
        .iter_mut()
        .map(|pull| std::mem::take(&mut pull.check_runs))
        .collect();
    let (open_issues, closed_issues): (Vec<_>, Vec<_>) =
        issues.into_iter().partition(|issue| is_open(&issue.state));
    let (open_pulls, closed_pulls): (Vec<_>, Vec<_>) =
        pulls.into_iter().partition(|pull| is_open(&pull.state));
    let (mut issues_fit, mut pulls_fit) = (true, true);
    for (issues, pulls) in [(open_issues, open_pulls), (closed_issues, closed_pulls)] {
        let (mut issues, mut pulls) = (issues.into_iter(), pulls.into_iter());
        loop {
            let (issue, pull) = (issues.next(), pulls.next());
            if issue.is_none() && pull.is_none() {
                break;
            }
            if let Some(issue) = issue {
                issues_fit =
                    issues_fit && answer.issues.len() < MAX_FEED_ITEMS && room.takes(&issue);
                if issues_fit {
                    answer.issues.push(issue);
                } else {
                    answer.truncated = true;
                    if is_open(&issue.state) {
                        more_issues.insert(issue.repository);
                    }
                }
            }
            if let Some(pull) = pull {
                pulls_fit =
                    pulls_fit && answer.pull_requests.len() < MAX_FEED_ITEMS && room.takes(&pull);
                if pulls_fit {
                    answer.pull_requests.push(pull);
                } else {
                    answer.truncated = true;
                    if is_open(&pull.state) {
                        more_pulls.insert(pull.repository);
                    }
                }
            }
        }
    }
    for (pull, runs) in answer.pull_requests.iter_mut().zip(runs) {
        if room.takes(&runs) {
            pull.check_runs = runs;
            continue;
        }
        let failing: Vec<_> = runs
            .into_iter()
            .filter(|run| run.status == "fail")
            .collect();
        if room.takes(&failing) {
            pull.check_runs = failing;
        }
    }
    answer.truncated |= !more_issues.is_empty() || !more_pulls.is_empty();
    answer.more_issues_in = more_issues.into_iter().collect();
    answer.more_pull_requests_in = more_pulls.into_iter().collect();
    answer
}
