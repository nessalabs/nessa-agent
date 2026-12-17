//! A GitHub issue as the contract's generic issue (`$defs/issue`), its
//! GitHub extras (`native`, read only by this provider's slot page), and its
//! version. The version is a digest of everything returned for the item,
//! reactions included, so any change to what a read returns changes it.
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

pub fn content(issue: &GithubIssue) -> Value {
    json!({
        "kind": "issue",
        "title": issue.title,
        "body": issue.body,
        "workflow": {
            "state": issue.state.status(),
            "native": issue.state.native(),
            "labels": issue.labels.iter().map(|label| label.name.as_str()).collect::<Vec<_>>(),
        },
        "assignees": issue.assignees,
        "comments": issue.comments.iter().map(|comment| json!({
            "comment": comment.id,
            "author": comment.author,
            "body": comment.body,
            "reactions": reactions(&comment.reactions),
        })).collect::<Vec<_>>(),
        "reviewHandles": [],
        "url": issue.url,
        "reactions": reactions(&issue.reactions),
    })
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

/// The digest of the handle, address, content and native extras.
pub fn version(issue: &GithubIssue) -> String {
    let mut whole = json!([issue.handle, issue.address(), content(issue), native(issue)]);
    whole.sort_all_objects();
    let digest = Sha256::digest(whole.to_string().as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}
