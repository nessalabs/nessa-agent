use super::scope;
use crate::composition::issue_linked_work::pull_of;
use crate::github::domain::CommitSha;
use jsonschema::Validator;
use nessa_issues::application::RepoIdentity;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;

type Result<T> = std::result::Result<T, &'static str>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Link {
    pub issue: String,
    pub number: u64,
    pub node_id: String,
}

fn nodes(connection: &Value) -> Result<&[Value]> {
    if connection["pageInfo"]["hasNextPage"] != false
        || connection["pageInfo"]["hasPreviousPage"] != false
    {
        return Err("unavailable");
    }
    let nodes = connection["nodes"].as_array().ok_or("unavailable")?;
    if connection["totalCount"] != nodes.len() {
        return Err("unavailable");
    }
    Ok(nodes)
}

pub(super) fn public_repository(value: &Value, id: u64) -> bool {
    value["id"] == id && value["private"] == false && value["visibility"] == "public"
}

fn text(value: &Value) -> Result<&str> {
    value
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("unavailable")
}

fn sha(value: &Value) -> Result<&str> {
    let value = text(value)?;
    CommitSha::parse(value).ok_or("unavailable")?;
    Ok(value)
}

fn discussion(thread: &Value, head: &str, paths: &HashSet<&str>) -> Result<Value> {
    let path = text(&thread["path"])?;
    let side = match thread["diffSide"].as_str() {
        Some("LEFT") => "before",
        Some("RIGHT") => "after",
        _ => return Err("unavailable"),
    };
    if !paths.contains(path) || thread["isOutdated"] != false || !thread["startLine"].is_null() {
        return Err("unavailable");
    }
    let mut comments = Vec::new();
    let mut ids = HashSet::new();
    for comment in nodes(&thread["comments"])? {
        let id = text(&comment["id"])?;
        if !ids.insert(id) || comment["commit"]["oid"] != head {
            return Err("unavailable");
        }
        comments
            .push(json!({"comment":id,"author":comment["author"]["login"],"body":comment["body"]}));
    }
    if comments.is_empty() {
        return Err("unavailable");
    }
    Ok(
        json!({"thread":thread["id"],"resolved":thread["isResolved"],"comments":comments,
        "anchor":{"revision":head,"file":path,"side":side,"line":thread["line"]}}),
    )
}

impl Link {
    pub(super) fn project(
        &self,
        repo: &RepoIdentity,
        pull: &Value,
        schema: &Validator,
    ) -> Result<(Value, Value)> {
        let reference = repo.name.issue(self.number).map_err(|_| "unavailable")?;
        if pull["number"] != self.number
            || pull["node_id"] != self.node_id
            || !public_repository(&pull["base"]["repo"], repo.id)
            || !public_repository(&pull["head"]["repo"], repo.id)
        {
            return Err("revoked");
        }
        if !matches!(pull["state"].as_str(), Some("open" | "closed"))
            || !pull["draft"].is_boolean()
            || !pull["merged"].is_boolean()
            || (pull["merged"] == true && pull["state"] != "closed")
            || (pull["merged"] == false && !pull["merged_at"].is_null())
        {
            return Err("unavailable");
        }
        if !nodes(&pull["fixtureVerdicts"])?.is_empty() {
            return Err("unavailable");
        }
        let lifecycle = pull_of(&reference, pull)
            .ok_or("unavailable")?
            .state
            .as_str();
        let mut revisions = Vec::new();
        let mut threads = Vec::new();
        let mut identities = HashSet::new();
        let mut heads = HashSet::new();
        let captures = pull["fixtureRevisions"].as_array().ok_or("unavailable")?;
        let last = captures.last().ok_or("unavailable")?;
        if last["headSha"] != pull["head"]["sha"]
            || last["baseSha"] != pull["base"]["sha"]
            || last["changedFiles"] != pull["changed_files"]
        {
            return Err("unavailable");
        }
        for capture in captures {
            let head = sha(&capture["headSha"])?;
            sha(&capture["baseSha"])?;
            let list = capture["files"].as_array().ok_or("unavailable")?;
            if capture["repositoryId"] != repo.id
                || capture["pullRequestId"] != self.node_id
                || !heads.insert(head)
                || capture["changedFiles"] != list.len()
            {
                return Err("unavailable");
            }
            let mut paths = HashSet::new();
            let mut files = Vec::new();
            for entry in list {
                let path = text(&entry["filename"])?;
                if !paths.insert(path) {
                    return Err("unavailable");
                }
                let patch = text(&entry["patch"])?;
                files.push(json!({"file":path,"path":path,"source":{"kind":"diff","origin":{"kind":"repository","handle":scope(repo)},"patch":patch}}));
            }
            revisions.push(json!({"revision":head,"files":files}));
            for thread in nodes(&capture["reviewThreads"])? {
                if !identities.insert(text(&thread["id"])?) {
                    return Err("unavailable");
                }
                threads.push(discussion(thread, head, &paths)?);
            }
        }
        let mut content = json!({"kind":"review","title":pull["title"],"revisions":revisions,"threads":threads,"verdicts":[],
            "status":{"lifecycle":lifecycle,"mergeability":"unavailable","checks":"unavailable"}});
        content.sort_all_objects();
        if !schema.is_valid(&content) {
            return Err("unavailable");
        }
        let address = reference.to_string();
        let version = format!(
            "{:x}",
            Sha256::digest(
                json!([self.node_id, address, pull["fixtureRevisions"], content]).to_string()
            )
        );
        let descriptor = json!({"kind":"put","handle":self.node_id,"version":version,"contentKind":"review","address":{"scope":scope(repo),"item":address}});
        Ok((descriptor, content))
    }
}
