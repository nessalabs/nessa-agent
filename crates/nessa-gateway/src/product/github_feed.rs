use super::{
    github::GithubRoutes,
    socket::{failure, success},
};
use crate::github::application::{GithubReadError, GithubReadFailure};
use crate::github::domain::{
    parse_rfc3339, CommitSha, GithubReadKind, GithubRepository, GithubStatus, GithubUserRead,
    GithubWriteKind,
};
use base64::Engine as _;
use futures_util::stream::{self, StreamExt};
use nessa_protocol::product::generated::{
    GithubAddCommentParams, GithubAddCommentResult, GithubCommentsParams, GithubCommentsResult,
    GithubErrorCode, GithubFeedCheckRun, GithubFeedComment, GithubFeedIssue, GithubFeedParams,
    GithubFeedPull, GithubFeedResult, GithubPullFile, GithubPullFileTextParams,
    GithubPullFileTextResult, GithubPullFilesParams, GithubPullFilesResult,
    GithubReactCommentParams, GithubReactCommentResult,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame, MAX_PAYLOAD_BYTES};
use serde_json::Value;
use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap};

const MAX_REPOSITORIES: usize = 12;
const PER_REPO_ITEMS: u32 = 30;
const MAX_ENRICHED_PULLS: usize = 15;
const FETCH_CONCURRENCY: usize = 6;
const MAX_BODY_CHARS: usize = 2000;
const MAX_COMMENT_BODY_CHARS: usize = 8192;
const MAX_DETAIL_CHARS: usize = 400;
const MAX_LABELS: usize = 32;
const MAX_REVIEWERS: usize = 32;
const MAX_CHECK_RUNS: usize = 64;
const MAX_FEED_ITEMS: usize = 300;
const MAX_COMMENTS: usize = 100;
const MAX_DURATION_SECONDS: u64 = 864_000;
const MAX_URL_BYTES: usize = 2048;

pub(super) async fn feed(
    github: &GithubRoutes,
    frame: &RequestFrame,
    fetched_at_ms: u64,
) -> OutgoingMessage {
    let params: GithubFeedParams = if frame.params.is_null() {
        GithubFeedParams { repositories: None }
    } else {
        match serde_json::from_value(frame.params.clone()) {
            Ok(parsed) => parsed,
            Err(_) => return failure(&frame.id, "invalid_request"),
        }
    };

    let viewer_login = match github.connections.status() {
        GithubStatus::Connected { account, .. } => non_empty(&account.login, "unknown", 256),
        status => {
            tracing::warn!(
                connected = false,
                connecting = matches!(status, GithubStatus::Connecting { .. }),
                "github.feed refused: github not connected"
            );
            return failure(&frame.id, GithubErrorCode::GithubNotConnected.as_str());
        }
    };

    let (resolved_repos, mut truncated) =
        match resolve_repositories(github, params.repositories).await {
            Ok(resolved) => resolved,
            Err(ResolveError::InvalidRequest) => return failure(&frame.id, "invalid_request"),
            Err(ResolveError::Github(code)) => return failure(&frame.id, code.as_str()),
        };

    let repo_names: Vec<String> = resolved_repos
        .iter()
        .map(|(name, _)| name.clone())
        .collect();
    let (_stop_tx, stop) = tokio::sync::watch::channel(false);

    let repo_results: Vec<_> = stream::iter(resolved_repos.into_iter().map(|(full_name, repo)| {
        let connections = github.connections.clone();
        let stop = stop.clone();
        async move {
            let (issues_res, pulls_res) = tokio::join!(
                connections.read_repository(
                    &repo,
                    GithubReadKind::RecentIssues {
                        per_page: PER_REPO_ITEMS,
                    },
                    stop.clone(),
                ),
                connections.read_repository(
                    &repo,
                    GithubReadKind::RecentPulls {
                        per_page: PER_REPO_ITEMS,
                    },
                    stop,
                ),
            );
            (full_name, issues_res, pulls_res)
        }
    }))
    .buffer_unordered(FETCH_CONCURRENCY)
    .collect()
    .await;

    let mut issues: Vec<GithubFeedIssue> = Vec::new();
    let mut pulls: Vec<(GithubFeedPull, Option<CommitSha>)> = Vec::new();
    let mut any_repo_succeeded = repo_names.is_empty();
    let mut any_auth_error = false;

    for (full_name, issues_res, pulls_res) in repo_results {
        match issues_res {
            Ok(Value::Array(items)) => {
                any_repo_succeeded = true;
                for item in &items {
                    if let Some(issue) = parse_issue(&full_name, item) {
                        issues.push(issue);
                    }
                }
            }
            Err(error) => {
                tracing::warn!(repo = %full_name, ?error, "github.feed issues read failed");
                if is_auth_error(&error) {
                    any_auth_error = true;
                }
            }
            _ => {}
        }
        match pulls_res {
            Ok(Value::Array(items)) => {
                any_repo_succeeded = true;
                for item in &items {
                    if let Some(pull) = parse_pull(&full_name, item) {
                        pulls.push(pull);
                    }
                }
            }
            Err(error) => {
                tracing::warn!(repo = %full_name, ?error, "github.feed pulls read failed");
                if is_auth_error(&error) {
                    any_auth_error = true;
                }
            }
            _ => {}
        }
    }

    if !any_repo_succeeded {
        let code = if any_auth_error {
            GithubErrorCode::GithubNotConnected
        } else {
            GithubErrorCode::GithubUnreachable
        };
        return failure(&frame.id, code.as_str());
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
            let connections = github.connections.clone();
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

    let is_disconnected = |error: &GithubReadError| matches!(error, GithubReadError::NotConnected);
    for (idx, detail_res, reviews_res, checks_res, status_res) in enriched_results {
        if detail_res.as_ref().is_err_and(is_disconnected)
            || reviews_res.as_ref().is_err_and(is_disconnected)
            || checks_res
                .as_ref()
                .is_some_and(|r| r.as_ref().is_err_and(is_disconnected))
            || status_res
                .as_ref()
                .is_some_and(|r| r.as_ref().is_err_and(is_disconnected))
        {
            return failure(&frame.id, GithubErrorCode::GithubNotConnected.as_str());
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

    let mut pull_requests: Vec<GithubFeedPull> = pulls.into_iter().map(|(pull, _)| pull).collect();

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

    if issues.len() > MAX_FEED_ITEMS {
        issues.truncate(MAX_FEED_ITEMS);
        truncated = true;
    }
    if pull_requests.len() > MAX_FEED_ITEMS {
        pull_requests.truncate(MAX_FEED_ITEMS);
        truncated = true;
    }

    tracing::info!(
        repos = repo_names.len(),
        issues = issues.len(),
        pulls = pull_requests.len(),
        "github.feed served"
    );
    let result = within_frame_budget(
        &frame.id,
        GithubFeedResult {
            viewer_login,
            repositories: repo_names,
            issues,
            pull_requests,
            truncated,
            fetched_at_ms,
        },
    );
    success(&frame.id, &result)
}

pub(super) async fn comments(github: &GithubRoutes, frame: &RequestFrame) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<GithubCommentsParams>(frame.params.clone()) else {
        return failure(&frame.id, "invalid_request");
    };
    if params.number == 0 {
        return failure(&frame.id, "invalid_request");
    }
    let Some((owner, name)) = params.repository.split_once('/') else {
        return failure(&frame.id, "invalid_request");
    };
    let Ok(repo) = GithubRepository::new(owner, name) else {
        return failure(&frame.id, "invalid_request");
    };
    let (_stop_tx, stop) = tokio::sync::watch::channel(false);
    let answer = match github
        .connections
        .read_repository(
            &repo,
            GithubReadKind::IssueComments {
                number: params.number,
                page: 1,
            },
            stop,
        )
        .await
    {
        Ok(value) => value,
        Err(error) if is_auth_error(&error) => {
            return failure(&frame.id, GithubErrorCode::GithubNotConnected.as_str());
        }
        Err(_) => return failure(&frame.id, GithubErrorCode::GithubUnreachable.as_str()),
    };
    let Some(items) = answer.as_array() else {
        return failure(&frame.id, GithubErrorCode::GithubUnreachable.as_str());
    };
    let parsed: Vec<GithubFeedComment> = items
        .iter()
        .take(MAX_COMMENTS)
        .filter_map(|item| parse_comment(&params.repository, params.number, item))
        .collect();
    let truncated = items.len() > MAX_COMMENTS;
    let result = within_comments_budget(&frame.id, parsed, truncated);
    success(&frame.id, &result)
}

fn parse_comment(repository: &str, number: u64, item: &Value) -> Option<GithubFeedComment> {
    let id = item["id"].as_u64()?;
    if id == 0 {
        return None;
    }
    let author = non_empty(item["user"]["login"].as_str().unwrap_or(""), "unknown", 256);
    let author_avatar_url = item["user"]["avatar_url"]
        .as_str()
        .and_then(safe_avatar_url);
    let body = truncate_chars(item["body"].as_str().unwrap_or(""), MAX_COMMENT_BODY_CHARS);
    let created_at_ms = parse_ts_ms(item["created_at"].as_str());
    let updated_at_ms = parse_ts_ms(item["updated_at"].as_str()).max(created_at_ms);
    let fallback_url = format!("https://github.com/{repository}/issues/{number}#issuecomment-{id}");
    let url = item["html_url"]
        .as_str()
        .and_then(safe_https_url)
        .unwrap_or(fallback_url);
    let likes_count = item["reactions"]["+1"].as_u64();
    Some(GithubFeedComment {
        id,
        author,
        author_avatar_url,
        body,
        created_at_ms,
        updated_at_ms,
        url,
        likes_count,
    })
}

pub(super) async fn add_comment(github: &GithubRoutes, frame: &RequestFrame) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<GithubAddCommentParams>(frame.params.clone()) else {
        return failure(&frame.id, "invalid_request");
    };
    let trimmed = params.body.trim();
    if params.number == 0 || trimmed.is_empty() {
        return failure(&frame.id, "invalid_request");
    }
    let Some((owner, name)) = params.repository.split_once('/') else {
        return failure(&frame.id, "invalid_request");
    };
    let Ok(repo) = GithubRepository::new(owner, name) else {
        return failure(&frame.id, "invalid_request");
    };
    let answer = match github
        .connections
        .write_repository(
            &repo,
            GithubWriteKind::IssueComment {
                number: params.number,
            },
            serde_json::json!({ "body": trimmed }),
        )
        .await
    {
        Ok(value) => value,
        Err(GithubReadError::NotConnected) => {
            return failure(&frame.id, GithubErrorCode::GithubNotConnected.as_str());
        }
        Err(_) => return failure(&frame.id, GithubErrorCode::GithubUnreachable.as_str()),
    };
    let Some(comment) = parse_comment(&params.repository, params.number, &answer) else {
        return failure(&frame.id, GithubErrorCode::GithubUnreachable.as_str());
    };
    success(&frame.id, &GithubAddCommentResult { comment })
}

pub(super) async fn react_comment(github: &GithubRoutes, frame: &RequestFrame) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<GithubReactCommentParams>(frame.params.clone())
    else {
        return failure(&frame.id, "invalid_request");
    };
    if params.comment_id == 0 {
        return failure(&frame.id, "invalid_request");
    }
    let Some((owner, name)) = params.repository.split_once('/') else {
        return failure(&frame.id, "invalid_request");
    };
    let Ok(repo) = GithubRepository::new(owner, name) else {
        return failure(&frame.id, "invalid_request");
    };
    let content = match params.content.as_str() {
        "+1" | "-1" | "laugh" | "confused" | "heart" | "hooray" | "rocket" | "eyes" => {
            params.content.as_str()
        }
        _ => return failure(&frame.id, "invalid_request"),
    };
    let answer = match github
        .connections
        .write_repository(
            &repo,
            GithubWriteKind::CommentReaction {
                comment_id: params.comment_id,
            },
            serde_json::json!({ "content": content }),
        )
        .await
    {
        Ok(value) => value,
        Err(GithubReadError::NotConnected) => {
            return failure(&frame.id, GithubErrorCode::GithubNotConnected.as_str());
        }
        Err(_) => return failure(&frame.id, GithubErrorCode::GithubUnreachable.as_str()),
    };
    let id = answer["id"].as_u64().unwrap_or(1).max(1);
    success(
        &frame.id,
        &GithubReactCommentResult {
            id,
            content: content.to_owned(),
        },
    )
}

pub(super) async fn pull_files(github: &GithubRoutes, frame: &RequestFrame) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<GithubPullFilesParams>(frame.params.clone()) else {
        return failure(&frame.id, "invalid_request");
    };
    if params.number == 0 {
        return failure(&frame.id, "invalid_request");
    }
    let Some((owner, name)) = params.repository.split_once('/') else {
        return failure(&frame.id, "invalid_request");
    };
    let Ok(repo) = GithubRepository::new(owner, name) else {
        return failure(&frame.id, "invalid_request");
    };
    let (_stop_tx, stop) = tokio::sync::watch::channel(false);
    let (pr_res, files_res) = tokio::join!(
        github.connections.read_repository(
            &repo,
            GithubReadKind::PullRequest(params.number),
            stop.clone(),
        ),
        github.connections.read_repository(
            &repo,
            GithubReadKind::PullFiles {
                number: params.number,
                page: 1,
            },
            stop,
        ),
    );
    let pr = match pr_res {
        Ok(v) => v,
        Err(GithubReadError::NotConnected) => {
            return failure(&frame.id, GithubErrorCode::GithubNotConnected.as_str());
        }
        Err(_) => return failure(&frame.id, GithubErrorCode::GithubUnreachable.as_str()),
    };
    let files_val = match files_res {
        Ok(v) => v,
        Err(GithubReadError::NotConnected) => {
            return failure(&frame.id, GithubErrorCode::GithubNotConnected.as_str());
        }
        Err(_) => return failure(&frame.id, GithubErrorCode::GithubUnreachable.as_str()),
    };
    let Some(base_sha) = pr["base"]["sha"].as_str().and_then(CommitSha::parse) else {
        return failure(&frame.id, GithubErrorCode::GithubUnreachable.as_str());
    };
    let Some(head_sha) = pr["head"]["sha"].as_str().and_then(CommitSha::parse) else {
        return failure(&frame.id, GithubErrorCode::GithubUnreachable.as_str());
    };
    let (_compare_stop_tx, compare_stop) = tokio::sync::watch::channel(false);
    let merge_base_sha = github
        .connections
        .read_repository(
            &repo,
            GithubReadKind::CompareCommits {
                base: base_sha,
                head: head_sha,
            },
            compare_stop,
        )
        .await
        .ok()
        .and_then(|cmp| {
            cmp["merge_base_commit"]["sha"]
                .as_str()
                .and_then(CommitSha::parse)
        })
        .unwrap_or(base_sha);
    let Some(items) = files_val.as_array() else {
        return failure(&frame.id, GithubErrorCode::GithubUnreachable.as_str());
    };
    let mut files: Vec<GithubPullFile> = Vec::with_capacity(items.len().min(300));
    for item in items.iter().take(300) {
        let Some(path) = item["filename"]
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= 1024)
        else {
            continue;
        };
        let old_path = item["previous_filename"]
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= 1024)
            .map(str::to_owned);
        let status = match item["status"].as_str() {
            Some("added") => "added",
            Some("removed") => "deleted",
            Some("renamed") => "renamed",
            _ => "modified",
        }
        .to_owned();
        let additions = item["additions"].as_u64().unwrap_or(0);
        let deletions = item["deletions"].as_u64().unwrap_or(0);
        let binary = item["patch"].is_null() && additions == 0 && deletions == 0;
        files.push(GithubPullFile {
            path: path.to_owned(),
            old_path,
            status,
            additions,
            deletions,
            binary,
        });
    }
    let truncated = items.len() >= 100;
    success(
        &frame.id,
        &GithubPullFilesResult {
            base_sha: merge_base_sha.as_str().to_owned(),
            head_sha: head_sha.as_str().to_owned(),
            files,
            truncated,
        },
    )
}

const MAX_DIFF_TEXT_BYTES: usize = 512_000;

fn trim_common_edges(old: &str, new: &str, context: usize) -> (String, String) {
    let old_lines: Vec<&str> = old.lines().collect();
    let new_lines: Vec<&str> = new.lines().collect();
    let mut prefix = 0;
    while prefix < old_lines.len()
        && prefix < new_lines.len()
        && old_lines[prefix] == new_lines[prefix]
    {
        prefix += 1;
    }
    let mut old_end = old_lines.len();
    let mut new_end = new_lines.len();
    while old_end > prefix && new_end > prefix && old_lines[old_end - 1] == new_lines[new_end - 1] {
        old_end -= 1;
        new_end -= 1;
    }
    let start = prefix.saturating_sub(context);
    let old_stop = (old_end + context).min(old_lines.len());
    let new_stop = (new_end + context).min(new_lines.len());
    (
        old_lines[start..old_stop].join("\n"),
        new_lines[start..new_stop].join("\n"),
    )
}

fn decode_github_content(value: &Value) -> Result<String, &'static str> {
    if value["encoding"].as_str() != Some("base64") {
        return Err("binary");
    }
    let raw = value["content"].as_str().unwrap_or("");
    let compact: String = raw.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(compact)
        .map_err(|_| "binary")?;
    if bytes.len() > MAX_DIFF_TEXT_BYTES {
        return Err("tooLarge");
    }
    if bytes.contains(&0) {
        return Err("binary");
    }
    String::from_utf8(bytes).map_err(|_| "binary")
}

const IMAGE_EXTENSIONS: [&str; 7] = ["png", "jpg", "jpeg", "gif", "webp", "svg", "avif"];
const TRUSTED_DOWNLOAD_HOSTS: [&str; 2] = ["raw.githubusercontent.com", "github.com"];

fn is_image_path(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(stem, extension)| {
        !stem.is_empty()
            && !stem.ends_with('/')
            && IMAGE_EXTENSIONS
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
    })
}

fn trusted_download_url(value: &Value) -> Option<String> {
    let raw = value["download_url"].as_str()?;
    if raw.len() > MAX_URL_BYTES {
        return None;
    }
    let parsed = url::Url::parse(raw).ok()?;
    let host = parsed.host_str()?;
    (parsed.scheme() == "https"
        && parsed.port().is_none()
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && TRUSTED_DOWNLOAD_HOSTS.contains(&host))
    .then(|| raw.to_owned())
}

type FileRead = Option<Result<Value, GithubReadError>>;

fn image_side_url(read: &FileRead) -> Result<Option<String>, ()> {
    match read {
        None | Some(Err(GithubReadError::Api(GithubReadFailure::NotFound))) => Ok(None),
        Some(Ok(value)) => trusted_download_url(value).map(Some).ok_or(()),
        Some(Err(_)) => Err(()),
    }
}

fn image_urls(old: &FileRead, new: &FileRead) -> Option<(Option<String>, Option<String>)> {
    let old_url = image_side_url(old).ok()?;
    let new_url = image_side_url(new).ok()?;
    (old_url.is_some() || new_url.is_some()).then_some((old_url, new_url))
}

pub(super) async fn pull_file_text(github: &GithubRoutes, frame: &RequestFrame) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<GithubPullFileTextParams>(frame.params.clone())
    else {
        return failure(&frame.id, "invalid_request");
    };
    let Some((owner, name)) = params.repository.split_once('/') else {
        return failure(&frame.id, "invalid_request");
    };
    let Ok(repo) = GithubRepository::new(owner, name) else {
        return failure(&frame.id, "invalid_request");
    };
    let base_sha = params.base_sha.as_deref().and_then(CommitSha::parse);
    let head_sha = params.head_sha.as_deref().and_then(CommitSha::parse);
    let old_path = params.old_path.as_deref().unwrap_or(&params.path);

    let old_fut = async {
        match base_sha {
            Some(sha) => Some(
                github
                    .connections
                    .read_file_content(&repo, old_path, sha)
                    .await,
            ),
            None => None,
        }
    };
    let new_fut = async {
        match head_sha {
            Some(sha) => Some(
                github
                    .connections
                    .read_file_content(&repo, &params.path, sha)
                    .await,
            ),
            None => None,
        }
    };
    let (old_res, new_res) = tokio::join!(old_fut, new_fut);

    if is_image_path(&params.path) || is_image_path(old_path) {
        if let Some((old_image_url, new_image_url)) = image_urls(&old_res, &new_res) {
            return success(
                &frame.id,
                &GithubPullFileTextResult {
                    state: "binary".to_owned(),
                    old_text: None,
                    new_text: None,
                    limit: None,
                    old_image_url,
                    new_image_url,
                },
            );
        }
    }

    let parse_side =
        |res: Option<Result<Value, GithubReadError>>| -> Result<Option<String>, &'static str> {
            match res {
                None => Ok(None),
                Some(Err(GithubReadError::Api(GithubReadFailure::NotFound))) => Ok(None),
                Some(Err(GithubReadError::Api(GithubReadFailure::TooLarge))) => Err("tooLarge"),
                Some(Err(GithubReadError::NotConnected)) => Err("notConnected"),
                Some(Err(_)) => Err("unreachable"),
                Some(Ok(val)) => decode_github_content(&val).map(Some),
            }
        };

    let old_text = match parse_side(old_res) {
        Ok(t) => t,
        Err("tooLarge") => {
            return success(
                &frame.id,
                &GithubPullFileTextResult {
                    state: "tooLarge".to_owned(),
                    old_text: None,
                    new_text: None,
                    limit: Some(MAX_DIFF_TEXT_BYTES as u64),
                    old_image_url: None,
                    new_image_url: None,
                },
            );
        }
        Err("binary") => {
            return success(
                &frame.id,
                &GithubPullFileTextResult {
                    state: "binary".to_owned(),
                    old_text: None,
                    new_text: None,
                    limit: None,
                    old_image_url: None,
                    new_image_url: None,
                },
            );
        }
        Err("notConnected") => {
            return failure(&frame.id, GithubErrorCode::GithubNotConnected.as_str());
        }
        Err(_) => return failure(&frame.id, GithubErrorCode::GithubUnreachable.as_str()),
    };

    let new_text = match parse_side(new_res) {
        Ok(t) => t,
        Err("tooLarge") => {
            return success(
                &frame.id,
                &GithubPullFileTextResult {
                    state: "tooLarge".to_owned(),
                    old_text: None,
                    new_text: None,
                    limit: Some(MAX_DIFF_TEXT_BYTES as u64),
                    old_image_url: None,
                    new_image_url: None,
                },
            );
        }
        Err("binary") => {
            return success(
                &frame.id,
                &GithubPullFileTextResult {
                    state: "binary".to_owned(),
                    old_text: None,
                    new_text: None,
                    limit: None,
                    old_image_url: None,
                    new_image_url: None,
                },
            );
        }
        Err("notConnected") => {
            return failure(&frame.id, GithubErrorCode::GithubNotConnected.as_str());
        }
        Err(_) => return failure(&frame.id, GithubErrorCode::GithubUnreachable.as_str()),
    };

    let reply = success(
        &frame.id,
        &GithubPullFileTextResult {
            state: "ready".to_owned(),
            old_text: old_text.clone(),
            new_text: new_text.clone(),
            limit: None,
            old_image_url: None,
            new_image_url: None,
        },
    );
    let serialized_len = serde_json::to_vec(&reply)
        .map(|bytes| bytes.len())
        .unwrap_or(usize::MAX);
    if serialized_len <= MAX_PAYLOAD_BYTES as usize {
        return reply;
    }
    if let (Some(old_str), Some(new_str)) = (&old_text, &new_text) {
        let (trimmed_old, trimmed_new) = trim_common_edges(old_str, new_str, 8);
        let trimmed_reply = success(
            &frame.id,
            &GithubPullFileTextResult {
                state: "ready".to_owned(),
                old_text: Some(trimmed_old),
                new_text: Some(trimmed_new),
                limit: None,
                old_image_url: None,
                new_image_url: None,
            },
        );
        let trimmed_len = serde_json::to_vec(&trimmed_reply)
            .map(|bytes| bytes.len())
            .unwrap_or(usize::MAX);
        if trimmed_len <= MAX_PAYLOAD_BYTES as usize {
            return trimmed_reply;
        }
    }
    success(
        &frame.id,
        &GithubPullFileTextResult {
            state: "tooLarge".to_owned(),
            old_text: None,
            new_text: None,
            limit: Some(MAX_PAYLOAD_BYTES as u64),
            old_image_url: None,
            new_image_url: None,
        },
    )
}

enum ResolveError {
    InvalidRequest,
    Github(GithubErrorCode),
}

fn is_auth_error(error: &GithubReadError) -> bool {
    matches!(
        error,
        GithubReadError::NotConnected | GithubReadError::Api(GithubReadFailure::Unauthorized)
    )
}

async fn resolve_repositories(
    github: &GithubRoutes,
    requested: Option<Vec<String>>,
) -> Result<(Vec<(String, GithubRepository)>, bool), ResolveError> {
    if let Some(list) = requested {
        if !list.is_empty() {
            let truncated = list.len() > MAX_REPOSITORIES;
            let mut validated = Vec::with_capacity(list.len().min(MAX_REPOSITORIES));
            for full_name in list.into_iter().take(MAX_REPOSITORIES) {
                let Some((owner, name)) = full_name.split_once('/') else {
                    return Err(ResolveError::InvalidRequest);
                };
                let repo =
                    GithubRepository::new(owner, name).map_err(|_| ResolveError::InvalidRequest)?;
                validated.push((full_name, repo));
            }
            return Ok((validated, truncated));
        }
    }
    let failed = |error: GithubReadError| {
        ResolveError::Github(if is_auth_error(&error) {
            GithubErrorCode::GithubNotConnected
        } else {
            GithubErrorCode::GithubUnreachable
        })
    };
    let installations = github
        .connections
        .read_user(GithubUserRead::Installations)
        .await
        .map_err(|error| {
            tracing::warn!(?error, "github.feed installations read failed");
            failed(error)
        })?;
    let Some(listed) = installations["installations"].as_array() else {
        return Err(ResolveError::Github(GithubErrorCode::GithubUnreachable));
    };
    let installation_ids: Vec<u64> = listed
        .iter()
        .filter(|inst| inst["suspended_at"].is_null())
        .filter_map(|inst| inst["id"].as_u64())
        .collect();

    let inst_answers: Vec<_> = stream::iter(installation_ids.into_iter().map(|id| {
        let connections = github.connections.clone();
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
    for answer in inst_answers {
        let answer = match answer {
            Ok(value) => {
                any_inst_succeeded = true;
                value
            }
            Err(error) => {
                tracing::warn!(?error, "github.feed installation repositories read failed");
                if first_inst_error.is_none() {
                    first_inst_error = Some(error);
                }
                continue;
            }
        };
        let Some(found) = answer["repositories"].as_array() else {
            continue;
        };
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
    let truncated = candidates.len() > MAX_REPOSITORIES;
    let resolved = candidates
        .into_iter()
        .take(MAX_REPOSITORIES)
        .map(|(_, name, repo)| (name, repo))
        .collect();
    Ok((resolved, truncated))
}

fn parse_issue(repository: &str, value: &Value) -> Option<GithubFeedIssue> {
    if !value["pull_request"].is_null() {
        return None;
    }
    let number = value["number"].as_u64().filter(|n| *n > 0)?;
    let title = truncate_chars(value["title"].as_str()?, 512);
    if title.is_empty() {
        return None;
    }
    let state = match value["state"].as_str() {
        Some("closed") => "closed",
        _ => "open",
    }
    .to_owned();
    let author = non_empty(
        value["user"]["login"].as_str().unwrap_or(""),
        "unknown",
        256,
    );
    let assignee = value["assignee"]["login"]
        .as_str()
        .or_else(|| {
            value["assignees"]
                .as_array()
                .and_then(|arr| arr.first())
                .and_then(|u| u["login"].as_str())
        })
        .map(|s| truncate_chars(s, 256))
        .filter(|s| !s.is_empty());
    let labels = parse_labels(&value["labels"]);
    let body = truncate_chars(value["body"].as_str().unwrap_or(""), MAX_BODY_CHARS);
    let comments = value["comments"].as_u64().unwrap_or(0);
    let created_at_ms = parse_ts_ms(value["created_at"].as_str());
    let updated_at_ms = parse_ts_ms(value["updated_at"].as_str()).max(created_at_ms);
    let fallback_url = format!("https://github.com/{repository}/issues/{number}");
    let url = value["html_url"]
        .as_str()
        .and_then(safe_https_url)
        .unwrap_or(fallback_url);
    Some(GithubFeedIssue {
        number,
        repository: repository.to_owned(),
        title,
        body,
        state,
        labels,
        assignee,
        author,
        comments,
        linked_pr: None,
        created_at_ms,
        updated_at_ms,
        url,
    })
}

fn parse_pull(repository: &str, value: &Value) -> Option<(GithubFeedPull, Option<CommitSha>)> {
    let number = value["number"].as_u64().filter(|n| *n > 0)?;
    let title = truncate_chars(value["title"].as_str()?, 512);
    if title.is_empty() {
        return None;
    }
    let state = if !value["merged_at"].is_null() {
        "merged"
    } else if value["state"].as_str() == Some("closed") {
        "closed"
    } else if value["draft"].as_bool().unwrap_or(false) {
        "draft"
    } else {
        "open"
    }
    .to_owned();
    let author = non_empty(
        value["user"]["login"].as_str().unwrap_or(""),
        "unknown",
        256,
    );
    let branch = non_empty(value["head"]["ref"].as_str().unwrap_or(""), "HEAD", 256);
    let base = non_empty(value["base"]["ref"].as_str().unwrap_or(""), "main", 256);
    let head_sha = value["head"]["sha"].as_str().and_then(CommitSha::parse);
    let body_raw = value["body"].as_str().unwrap_or("");
    let linked_issue = extract_linked_issue(body_raw);
    let body = truncate_chars(body_raw, MAX_BODY_CHARS);
    let labels = parse_labels(&value["labels"]);
    let mut reviewers: Vec<String> = Vec::new();
    if let Some(req) = value["requested_reviewers"].as_array() {
        for user in req {
            if let Some(login) = user["login"]
                .as_str()
                .map(|s| truncate_chars(s, 256))
                .filter(|s| !s.is_empty())
            {
                if !reviewers.iter().any(|r| r.eq_ignore_ascii_case(&login))
                    && reviewers.len() < MAX_REVIEWERS
                {
                    reviewers.push(login);
                }
            }
        }
    }
    let created_at_ms = parse_ts_ms(value["created_at"].as_str());
    let updated_at_ms = parse_ts_ms(value["updated_at"].as_str()).max(created_at_ms);
    let fallback_url = format!("https://github.com/{repository}/pull/{number}");
    let url = value["html_url"]
        .as_str()
        .and_then(safe_https_url)
        .unwrap_or(fallback_url);

    let review = if state == "merged" {
        "approved"
    } else {
        "required"
    }
    .to_owned();
    let checks = if state == "merged" { "pass" } else { "pending" }.to_owned();

    Some((
        GithubFeedPull {
            number,
            repository: repository.to_owned(),
            title,
            body,
            state,
            review,
            reviewers,
            checks,
            check_runs: Vec::new(),
            author,
            branch,
            base,
            additions: value["additions"].as_u64().unwrap_or(0),
            deletions: value["deletions"].as_u64().unwrap_or(0),
            linked_issue,
            has_conflicts: false,
            comments: value["comments"]
                .as_u64()
                .unwrap_or(0)
                .saturating_add(value["review_comments"].as_u64().unwrap_or(0)),
            labels,
            created_at_ms,
            updated_at_ms,
            url,
        },
        head_sha,
    ))
}

fn apply_pull_detail(pull: &mut GithubFeedPull, detail: &Value) {
    if let Some(add) = detail["additions"].as_u64() {
        pull.additions = add;
    }
    if let Some(del) = detail["deletions"].as_u64() {
        pull.deletions = del;
    }
    let comments = detail["comments"].as_u64().unwrap_or(0);
    let review_comments = detail["review_comments"].as_u64().unwrap_or(0);
    pull.comments = comments.saturating_add(review_comments);
    pull.has_conflicts = detail["mergeable"].as_bool() == Some(false)
        || detail["mergeable_state"].as_str() == Some("dirty");
}

fn apply_pull_reviews(pull: &mut GithubFeedPull, reviews: &[Value]) {
    let mut latest_by_reviewer: HashMap<String, &str> = HashMap::new();
    for review in reviews {
        let Some(login) = review["user"]["login"]
            .as_str()
            .map(|s| truncate_chars(s, 256))
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let Some(state) = review["state"].as_str() else {
            continue;
        };
        match state {
            "APPROVED" | "CHANGES_REQUESTED" | "DISMISSED" => {
                latest_by_reviewer.insert(login.to_ascii_lowercase(), state);
            }
            _ => {}
        }
    }
    let has_changes = latest_by_reviewer
        .values()
        .any(|s| *s == "CHANGES_REQUESTED");
    let has_approved = latest_by_reviewer.values().any(|s| *s == "APPROVED");
    pull.review = if has_changes {
        "changes"
    } else if has_approved {
        "approved"
    } else {
        "required"
    }
    .to_owned();
}

fn apply_checks_and_statuses(
    pull: &mut GithubFeedPull,
    checks_payload: Option<&Value>,
    status_payload: Option<&Value>,
) {
    let mut latest_runs: HashMap<String, (u64, GithubFeedCheckRun)> = HashMap::new();
    if let Some(runs) = checks_payload.and_then(|v| v["check_runs"].as_array()) {
        for run in runs {
            let name = truncate_chars(run["name"].as_str().unwrap_or(""), 256);
            if name.is_empty() {
                continue;
            }
            let run_id = run["id"].as_u64().unwrap_or(0);
            let status_raw = run["status"].as_str().unwrap_or("queued");
            let conclusion = run["conclusion"].as_str();
            let status = if status_raw != "completed" {
                "pending"
            } else {
                match conclusion {
                    Some("success" | "neutral" | "skipped") => "pass",
                    Some(_) => "fail",
                    None => "pending",
                }
            };
            let detail = run["output"]["title"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .or_else(|| {
                    run["output"]["summary"]
                        .as_str()
                        .filter(|s| !s.trim().is_empty())
                })
                .map(|s| truncate_chars(s.lines().next().unwrap_or(s), MAX_DETAIL_CHARS))
                .unwrap_or_else(|| match status {
                    "pass" => "Successful".to_owned(),
                    "fail" => conclusion.unwrap_or("Failed").to_owned(),
                    _ => {
                        if status_raw == "in_progress" {
                            "Running".to_owned()
                        } else {
                            "Queued".to_owned()
                        }
                    }
                });
            let started = run["started_at"].as_str().and_then(parse_rfc3339);
            let completed = run["completed_at"].as_str().and_then(parse_rfc3339);
            let duration_seconds = match (started, completed) {
                (Some(s), Some(c)) if c >= s => {
                    Some(u64::try_from(c - s).unwrap_or(0).min(MAX_DURATION_SECONDS))
                }
                _ => None,
            };
            let url = run["html_url"].as_str().and_then(safe_https_url);
            let entry = GithubFeedCheckRun {
                name: name.clone(),
                status: status.to_owned(),
                detail,
                duration_seconds,
                url,
            };
            let key = name.to_ascii_lowercase();
            let replace = latest_runs
                .get(&key)
                .is_none_or(|(prev_id, _)| run_id >= *prev_id);
            if replace {
                latest_runs.insert(key, (run_id, entry));
            }
        }
    }

    if let Some(statuses) = status_payload.and_then(|v| v["statuses"].as_array()) {
        for status_item in statuses {
            let name = truncate_chars(status_item["context"].as_str().unwrap_or(""), 256);
            if name.is_empty() {
                continue;
            }
            let key = name.to_ascii_lowercase();
            if latest_runs.contains_key(&key) {
                continue;
            }
            let state = status_item["state"].as_str().unwrap_or("pending");
            let status = match state {
                "success" => "pass",
                "failure" | "error" => "fail",
                _ => "pending",
            };
            let detail = status_item["description"]
                .as_str()
                .map(|s| truncate_chars(s, MAX_DETAIL_CHARS))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| match status {
                    "pass" => "Successful".to_owned(),
                    "fail" => "Failed".to_owned(),
                    _ => "Pending".to_owned(),
                });
            let url = status_item["target_url"].as_str().and_then(safe_https_url);
            latest_runs.insert(
                key,
                (
                    0,
                    GithubFeedCheckRun {
                        name,
                        status: status.to_owned(),
                        detail,
                        duration_seconds: None,
                        url,
                    },
                ),
            );
        }
    }

    let mut parsed: Vec<GithubFeedCheckRun> =
        latest_runs.into_values().map(|(_, run)| run).collect();
    parsed.sort_by(|a, b| a.name.cmp(&b.name));
    parsed.truncate(MAX_CHECK_RUNS);

    if parsed.is_empty() {
        let combined = status_payload
            .and_then(|v| v["state"].as_str())
            .unwrap_or("success");
        pull.checks = match combined {
            "failure" | "error" => "fail",
            "pending" => "pending",
            _ => "pass",
        }
        .to_owned();
    } else if parsed.iter().any(|r| r.status == "fail") {
        pull.checks = "fail".to_owned();
    } else if parsed.iter().any(|r| r.status == "pending") {
        pull.checks = "pending".to_owned();
    } else {
        pull.checks = "pass".to_owned();
    }
    pull.check_runs = parsed;
}

fn parse_labels(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|label| label["name"].as_str())
                .map(|name| truncate_chars(name, 100))
                .filter(|name| !name.is_empty())
                .take(MAX_LABELS)
                .collect()
        })
        .unwrap_or_default()
}

fn parse_ts_ms(value: Option<&str>) -> u64 {
    value
        .and_then(parse_rfc3339)
        .and_then(|secs| u64::try_from(secs).ok())
        .map(|secs| secs.saturating_mul(1000))
        .unwrap_or(0)
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_owned();
    }
    trimmed.chars().take(max_chars).collect()
}

fn non_empty(text: &str, fallback: &str, max_chars: usize) -> String {
    let clean = truncate_chars(text, max_chars);
    if clean.is_empty() {
        fallback.to_owned()
    } else {
        clean
    }
}

fn safe_https_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_URL_BYTES {
        return None;
    }
    let parsed = url::Url::parse(trimmed).ok()?;
    if parsed.scheme() != "https" || parsed.host_str().is_none() {
        return None;
    }
    Some(trimmed.to_owned())
}

fn safe_avatar_url(raw: &str) -> Option<String> {
    let url_str = safe_https_url(raw)?;
    let parsed = url::Url::parse(&url_str).ok()?;
    let host = parsed.host_str()?;
    let trusted = host == "avatars.githubusercontent.com"
        || host == "github.com"
        || host.ends_with(".githubusercontent.com");
    trusted.then_some(url_str)
}

fn extract_linked_issue(body: &str) -> Option<u64> {
    let lower = body.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let keywords = [
        "closes", "close", "closed", "fixes", "fix", "fixed", "resolves", "resolve", "resolved",
    ];
    let mut best: Option<(usize, u64)> = None;
    for keyword in keywords {
        let mut search_from = 0;
        while let Some(rel) = lower[search_from..].find(keyword) {
            let start = search_from + rel;
            let end = start + keyword.len();
            search_from = end;
            if start > 0 && (bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_') {
                continue;
            }
            let rest = lower[end..].trim_start_matches([' ', ':', '\t']);
            if let Some(after_hash) = rest.strip_prefix('#') {
                let digits: String = after_hash
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect();
                if let Ok(number) = digits.parse::<u64>() {
                    if number > 0 && best.is_none_or(|(pos, _)| start < pos) {
                        best = Some((start, number));
                    }
                }
            }
        }
    }
    best.map(|(_, number)| number)
}

fn within_frame_budget(request_id: &str, mut answer: GithubFeedResult) -> GithubFeedResult {
    let limit = MAX_PAYLOAD_BYTES as usize;
    let issues = std::mem::take(&mut answer.issues);
    let pulls = std::mem::take(&mut answer.pull_requests);
    let empty_len = success(request_id, &answer)
        .to_wire_text()
        .map_or(limit, |wire| wire.len());
    let mut size = empty_len;
    let mut i_iter = issues.into_iter();
    let mut p_iter = pulls.into_iter();
    let mut issues_done = false;
    let mut pulls_done = false;

    while !issues_done || !pulls_done {
        if !issues_done {
            match i_iter.next() {
                Some(issue) => {
                    let row_len = serde_json::to_string(&issue).map_or(usize::MAX, |s| {
                        s.len() + usize::from(!answer.issues.is_empty())
                    });
                    if size.saturating_add(row_len) <= limit {
                        size = size.saturating_add(row_len);
                        answer.issues.push(issue);
                    } else {
                        answer.truncated = true;
                        issues_done = true;
                    }
                }
                None => issues_done = true,
            }
        }
        if !pulls_done {
            match p_iter.next() {
                Some(pull) => {
                    let row_len = serde_json::to_string(&pull).map_or(usize::MAX, |s| {
                        s.len() + usize::from(!answer.pull_requests.is_empty())
                    });
                    if size.saturating_add(row_len) <= limit {
                        size = size.saturating_add(row_len);
                        answer.pull_requests.push(pull);
                    } else {
                        answer.truncated = true;
                        pulls_done = true;
                    }
                }
                None => pulls_done = true,
            }
        }
    }
    answer
}

fn within_comments_budget(
    request_id: &str,
    comments: Vec<GithubFeedComment>,
    mut truncated: bool,
) -> GithubCommentsResult {
    let limit = MAX_PAYLOAD_BYTES as usize;
    let mut result = GithubCommentsResult {
        comments: Vec::new(),
        truncated: false,
    };
    let mut size = success(request_id, &result)
        .to_wire_text()
        .map_or(limit, |wire| wire.len());
    for comment in comments {
        let row_len = serde_json::to_string(&comment).map_or(usize::MAX, |s| {
            s.len() + usize::from(!result.comments.is_empty())
        });
        if size.saturating_add(row_len) <= limit {
            size = size.saturating_add(row_len);
            result.comments.push(comment);
        } else {
            truncated = true;
            break;
        }
    }
    result.truncated = truncated;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn recognises_image_paths_case_insensitively() {
        for path in [
            "a.png",
            "docs/Shot.JPG",
            "x.jpeg",
            "y.Gif",
            "z.webp",
            "i.SVG",
            "p.avif",
        ] {
            assert!(is_image_path(path), "{path}");
        }
        for path in ["a.pngx", "png", ".png", "dir/.png", "src/main.rs", "image"] {
            assert!(!is_image_path(path), "{path}");
        }
    }

    #[test]
    fn keeps_only_https_download_urls_on_trusted_github_hosts() {
        let signed = "https://raw.githubusercontent.com/o/r/abc/a.png?token=SIGNED";
        assert_eq!(
            trusted_download_url(&json!({ "download_url": signed })),
            Some(signed.to_owned())
        );
        for refused in [
            "http://raw.githubusercontent.com/o/r/abc/a.png",
            "https://raw.githubusercontent.com.evil.example/a.png",
            "https://evil.example/a.png",
            "https://user@raw.githubusercontent.com/a.png",
            "https://raw.githubusercontent.com:8443/a.png",
            "javascript:alert(1)",
        ] {
            assert_eq!(
                trusted_download_url(&json!({ "download_url": refused })),
                None,
                "{refused}"
            );
        }
        assert_eq!(trusted_download_url(&json!({ "download_url": null })), None);
        let long = format!("https://github.com/{}", "a".repeat(MAX_URL_BYTES));
        assert_eq!(trusted_download_url(&json!({ "download_url": long })), None);
    }

    #[test]
    fn image_urls_need_every_present_side_to_carry_a_trusted_url() {
        let url = "https://raw.githubusercontent.com/o/r/abc/a.png?token=t";
        let ok: FileRead = Some(Ok(json!({ "download_url": url })));
        let missing: FileRead = Some(Err(GithubReadError::Api(GithubReadFailure::NotFound)));
        let untrusted: FileRead = Some(Ok(json!({ "download_url": "https://evil.example/a.png" })));
        let failed: FileRead = Some(Err(GithubReadError::NotConnected));
        assert_eq!(
            image_urls(&missing, &ok),
            Some((None, Some(url.to_owned())))
        );
        assert_eq!(image_urls(&ok, &None), Some((Some(url.to_owned()), None)));
        assert_eq!(image_urls(&missing, &None), None);
        assert_eq!(image_urls(&ok, &untrusted), None);
        assert_eq!(image_urls(&failed, &ok), None);
    }

    #[test]
    fn extracts_closing_issue_reference_with_word_boundaries() {
        assert_eq!(
            extract_linked_issue("Fixes #142 in sensor stream"),
            Some(142)
        );
        assert_eq!(extract_linked_issue("Fixes: #77"), Some(77));
        assert_eq!(extract_linked_issue("This closes #91."), Some(91));
        assert_eq!(extract_linked_issue("Resolves #104"), Some(104));
        assert_eq!(extract_linked_issue("prefix #42 and disclose #10"), None);
        assert_eq!(extract_linked_issue("No linked issue here"), None);
    }

    #[test]
    fn aggregates_review_state_without_polluting_requested_reviewers() {
        let (mut pull, _) = parse_pull(
            "nessalabs/nessa-agent",
            &json!({
                "number": 66,
                "title": "Stream inbox tokens",
                "state": "open",
                "draft": false,
                "user": { "login": "saurav" },
                "requested_reviewers": [{ "login": "maya" }],
                "head": { "ref": "feat/inbox-sse", "sha": "0123456789abcdef0123456789abcdef01234567" },
                "base": { "ref": "main" },
                "created_at": "2026-12-12T10:00:00Z",
                "updated_at": "2026-12-12T12:00:00Z"
            }),
        )
        .expect("pull parses");
        apply_pull_reviews(
            &mut pull,
            &[
                json!({ "user": { "login": "maya" }, "state": "APPROVED" }),
                json!({ "user": { "login": "leo" }, "state": "CHANGES_REQUESTED" }),
            ],
        );
        assert_eq!(pull.review, "changes");
        assert_eq!(pull.reviewers, vec!["maya".to_owned()]);
    }

    #[test]
    fn deduplicates_check_run_reruns_and_merges_commit_statuses() {
        let (mut pull, _) = parse_pull(
            "nessalabs/nessa-agent",
            &json!({
                "number": 88,
                "title": "Fix rate limit",
                "state": "open",
                "draft": false,
                "user": { "login": "maya" },
                "head": { "ref": "fix/rate-limit" },
                "base": { "ref": "main" },
                "created_at": "2026-12-12T10:00:00Z",
                "updated_at": "2026-12-12T12:00:00Z"
            }),
        )
        .expect("pull parses");
        apply_checks_and_statuses(
            &mut pull,
            Some(&json!({
                "check_runs": [
                    {
                        "id": 10,
                        "name": "Unit tests",
                        "status": "completed",
                        "conclusion": "failure",
                        "output": { "title": "old flaky failure" },
                        "started_at": "2026-12-12T10:00:00Z",
                        "completed_at": "2026-12-12T10:02:03Z"
                    },
                    {
                        "id": 20,
                        "name": "Unit tests",
                        "status": "completed",
                        "conclusion": "success",
                        "started_at": "2026-12-12T10:05:00Z",
                        "completed_at": "2026-12-12T10:06:12Z"
                    }
                ]
            })),
            Some(&json!({
                "state": "failure",
                "statuses": [
                    {
                        "context": "Vercel",
                        "state": "failure",
                        "description": "Deployment authorization required",
                        "target_url": "https://vercel.com/deploy/1"
                    }
                ]
            })),
        );
        assert_eq!(pull.checks, "fail");
        assert_eq!(pull.check_runs.len(), 2);
        let unit = pull
            .check_runs
            .iter()
            .find(|r| r.name == "Unit tests")
            .unwrap();
        assert_eq!(unit.status, "pass");
        assert_eq!(unit.duration_seconds, Some(72));
        let vercel = pull.check_runs.iter().find(|r| r.name == "Vercel").unwrap();
        assert_eq!(vercel.status, "fail");
    }

    #[test]
    fn rejects_non_https_urls_and_untrusted_avatar_hosts() {
        assert_eq!(safe_https_url("javascript:alert(1)"), None);
        assert_eq!(safe_https_url("http://github.com/a/b"), None);
        assert_eq!(
            safe_https_url("https://github.com/nessalabs/nessa-agent/issues/1"),
            Some("https://github.com/nessalabs/nessa-agent/issues/1".to_owned())
        );
        assert_eq!(safe_avatar_url("https://evil.example/a.png"), None);
        assert_eq!(
            safe_avatar_url("https://avatars.githubusercontent.com/u/1?v=4"),
            Some("https://avatars.githubusercontent.com/u/1?v=4".to_owned())
        );
    }
}
