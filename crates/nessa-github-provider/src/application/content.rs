use crate::domain::issue::{GithubIssue, ReactionCount};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

fn reactions(counts: &[ReactionCount]) -> Value {
    Value::Array(
        counts
            .iter()
            .filter(|count| count.count > 0)
            .map(|count| json!({"reaction": count.reaction.key(), "count": count.count, "mine": count.mine}))
            .collect(),
    )
}

pub const CONTENT_BYTES: usize = 320 * 1024;

pub fn content(issue: &GithubIssue) -> Value {
    let mut whole = json!({
        "kind": "issue",
        "title": issue.title,
        "body": issue.body,
        "workflow": {
            "state": issue.state.status(),
            "native": issue.state.native(),
            "labels": issue.labels.iter().map(|label| label.name.as_str()).collect::<Vec<_>>(),
        },
        "assignees": issue.assignees,
        "comments": [],
        "reviewHandles": [],
        "url": issue.url,
        "reactions": reactions(&issue.reactions),
    });
    let mut left = CONTENT_BYTES.saturating_sub(whole.to_string().len());
    let mut kept = Vec::new();
    for comment in issue.comments.iter().rev() {
        let shown = json!({
            "comment": comment.id,
            "author": comment.author,
            "body": comment.body,
            "reactions": reactions(&comment.reactions),
        });
        let size = shown.to_string().len() + 1;
        if size > left {
            break;
        }
        left -= size;
        kept.push(shown);
    }
    kept.reverse();
    whole["comments"] = Value::Array(kept);
    whole
}

pub fn native(issue: &GithubIssue) -> Value {
    json!({
        "number": issue.number,
        "repository": issue.repository_name,
        "author": issue.author,
        "labels": issue.labels.iter().map(|label| json!({"name": label.name, "color": label.color})).collect::<Vec<_>>(),
        "milestone": issue.milestone,
        "locked": issue.locked,
    })
}

pub fn version(issue: &GithubIssue) -> String {
    let mut whole = json!([issue.handle, issue.address(), content(issue), native(issue)]);
    whole.sort_all_objects();
    let digest = Sha256::digest(whole.to_string().as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}
