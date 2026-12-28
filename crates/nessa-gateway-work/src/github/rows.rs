use std::collections::HashMap;

use nessa_contract_work::shapes::{
    GithubFeedCheckRun, GithubFeedComment, GithubFeedIssue, GithubFeedPull,
};
use nessa_github::domain::{parse_rfc3339, CommitSha};
use serde_json::Value;

pub(super) const MAX_COMMENT_BODY_CHARS: usize = 8192;
const MAX_DETAIL_CHARS: usize = 400;
const MAX_LABELS: usize = 32;
const MAX_REVIEWERS: usize = 32;
const MAX_CHECK_RUNS: usize = 64;
const MAX_DURATION_SECONDS: u64 = 864_000;
const MAX_URL_BYTES: usize = 2048;

pub(super) fn parse_comment(
    repository: &str,
    number: u64,
    item: &Value,
) -> Option<GithubFeedComment> {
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

pub(super) fn parse_issue(repository: &str, value: &Value) -> Option<GithubFeedIssue> {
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

pub(super) fn parse_pull(
    repository: &str,
    value: &Value,
) -> Option<(GithubFeedPull, Option<CommitSha>)> {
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
    let linked_issue = extract_linked_issue(value["body"].as_str().unwrap_or(""));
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

pub(super) fn apply_pull_detail(pull: &mut GithubFeedPull, detail: &Value) {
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

pub(super) fn apply_pull_reviews(pull: &mut GithubFeedPull, reviews: &[Value]) {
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

fn severity(status: &str) -> u8 {
    match status {
        "fail" => 2,
        "pending" => 1,
        _ => 0,
    }
}

pub(super) fn apply_checks_and_statuses(
    pull: &mut GithubFeedPull,
    checks_payload: Option<&Value>,
    status_payload: Option<&Value>,
) -> bool {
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
            let state = status_item["state"].as_str().unwrap_or("pending");
            let status = match state {
                "success" => "pass",
                "failure" | "error" => "fail",
                _ => "pending",
            };
            if latest_runs
                .get(&key)
                .is_some_and(|(_, run)| severity(&run.status) >= severity(status))
            {
                continue;
            }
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
    parsed.sort_by(|a, b| (a.status != "fail", &a.name).cmp(&(b.status != "fail", &b.name)));
    let all_told = parsed.len() <= MAX_CHECK_RUNS;
    parsed.truncate(MAX_CHECK_RUNS);
    parsed.sort_by(|a, b| a.name.cmp(&b.name));
    pull.check_runs = parsed;
    all_told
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

pub(super) fn parse_ts_ms(value: Option<&str>) -> u64 {
    value
        .and_then(parse_rfc3339)
        .and_then(|secs| u64::try_from(secs).ok())
        .map(|secs| secs.saturating_mul(1000))
        .unwrap_or(0)
}

pub(super) fn within(text: &str, room: usize) -> (String, bool) {
    let mut used = 0;
    for (at, letter) in text.char_indices() {
        used += match letter {
            '"' | '\\' | '\n' | '\r' | '\t' | '\u{8}' | '\u{c}' => 2,
            '\0'..='\u{1f}' => 6,
            _ => letter.len_utf8(),
        };
        if used > room {
            return (text[..at].to_owned(), true);
        }
    }
    (text.to_owned(), false)
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_owned();
    }
    trimmed.chars().take(max_chars).collect()
}

pub(super) fn non_empty(text: &str, fallback: &str, max_chars: usize) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
