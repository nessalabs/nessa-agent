use super::github_source::changed_page;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use jsonschema::{Registry, Resource, Validator};
use nessa_issues::{
    application::{
        OutsideIssue, OutsideState, RepoIdentity, Scan, MAX_SCAN_ENTRIES, SCAN_MARGIN_SECONDS,
    },
    domain::{GithubRepo, Status},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

#[cfg(feature = "github-issue-provider")]
mod process;
#[cfg(feature = "github-issue-provider")]
mod review;
#[cfg(feature = "github-issue-provider")]
pub use process::run_github_issue_provider;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Bookmark {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    deleted: Vec<String>,
    repository: u64,
    name: String,
    since: Option<i64>,
    pending: Option<(i64, u32, Option<u64>)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    round: Option<u64>,
}

pub(super) struct ContentSchema {
    validator: Validator,
    chunk_bytes: usize,
}

impl ContentSchema {
    pub(super) fn is_valid(&self, content: &Value) -> bool {
        content.to_string().len() <= self.chunk_bytes && self.validator.is_valid(content)
    }
}

pub(super) fn scope(repo: &RepoIdentity) -> String {
    format!("repository-{}", repo.id)
}
pub(super) fn project(
    repo: &RepoIdentity,
    raw: &Value,
    issue: &OutsideIssue,
    comments: &[Value],
    schema: &ContentSchema,
    link: Option<(&str, &str)>,
) -> Result<(Value, Value), &'static str> {
    let handle = raw["node_id"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("unavailable")?;
    let address = repo
        .name
        .issue(issue.number)
        .map_err(|_| "unavailable")?
        .to_string();
    let state = match issue.state {
        OutsideState::Open => Status::Todo,
        OutsideState::Closed => Status::Done,
        OutsideState::NotPlanned => Status::Canceled,
    };
    let labels = raw["labels"]
        .as_array()
        .ok_or("unavailable")?
        .iter()
        .map(|label| label["name"].as_str().ok_or("unavailable"))
        .collect::<Result<Vec<_>, _>>()?;
    for field in ["state_reason", "project_status"] {
        if !raw[field].is_null() && !raw[field].is_string() {
            return Err("unavailable");
        }
    }
    let mut native = json!({"state":raw["state"],"reason":raw["state_reason"],"projectStatus":raw["project_status"]});
    native.sort_all_objects();
    let mut content = json!({
        "kind":"issue", "title":issue.title, "body":issue.body,
        "workflow":{"state":state.as_str(),"native":native.to_string(),"labels":labels},
        "assignees":[], "comments":comments, "reviewHandles":[]
    });
    if let Some((_, review)) = link.filter(|(issue, _)| *issue == handle) {
        content["reviewHandles"] = json!([review]);
    }
    content.sort_all_objects();
    if !schema.is_valid(&content) {
        return Err("unavailable");
    }
    let version = format!(
        "{:x}",
        Sha256::digest(json!([handle, address, issue.updated_at, content]).to_string())
    );
    let descriptor = json!({"kind":"put","handle":handle,"version":version,"contentKind":"issue","address":{"scope":scope(repo),"item":address}});
    Ok((descriptor, content))
}

#[derive(Default)]
pub(super) struct Identities {
    numbers: HashSet<u64>,
    handles: HashSet<[u8; 32]>,
}

impl Identities {
    pub(super) fn check(&mut self, rows: &[Value]) -> Result<(), &'static str> {
        for row in rows {
            let number = row["number"]
                .as_u64()
                .filter(|n| *n > 0)
                .ok_or("unavailable")?;
            let handle = row["node_id"]
                .as_str()
                .filter(|h| !h.is_empty())
                .ok_or("unavailable")?;
            if !self.numbers.insert(number)
                || !self
                    .handles
                    .insert(Sha256::digest(handle.as_bytes()).into())
            {
                return Err("unavailable");
            }
        }
        Ok(())
    }
}

pub(super) struct Batch {
    pub(super) scan: Scan,
    bookmark: Bookmark,
    identities: Identities,
    changes: Vec<Value>,
    bytes: u64,
}

impl Batch {
    pub(super) fn resume(
        repo: &RepoIdentity,
        cursor: &Value,
        server_time: i64,
        deleted: &[String],
    ) -> Result<Self, &'static str> {
        let mut bookmark = match cursor.as_str() {
            None if cursor.is_null() => Bookmark {
                deleted: Vec::new(),
                repository: repo.id,
                name: repo.name.to_string(),
                since: None,
                pending: None,
                round: None,
            },
            None => return Err("cursorExpired"),
            Some(token) => {
                let bytes = URL_SAFE_NO_PAD.decode(token).map_err(|_| "cursorExpired")?;
                serde_json::from_slice(&bytes).map_err(|_| "cursorExpired")?
            }
        };
        let previous = GithubRepo::parse(&bookmark.name).map_err(|_| "cursorExpired")?;
        if bookmark.repository != repo.id || previous.owner() != repo.name.owner() {
            return Err("cursorExpired");
        }
        if previous != repo.name {
            bookmark.name = repo.name.to_string();
            bookmark.since = None;
        }
        let Some(new) = deleted.strip_prefix(bookmark.deleted.as_slice()) else {
            return Err("unavailable");
        };
        let began = bookmark.pending.take().map_or_else(
            || {
                server_time
                    .checked_sub(SCAN_MARGIN_SECONDS)
                    .ok_or("unavailable")
            },
            |(began, offset, _)| {
                (offset < MAX_SCAN_ENTRIES)
                    .then_some(began)
                    .ok_or("cursorExpired")
            },
        )?;
        let scan = Scan {
            began,
            since: bookmark.since,
            offset: 0,
            last: None,
            floor: None,
        };
        bookmark.deleted = deleted.to_vec();
        Ok(Self {
            scan,
            bookmark,
            identities: Identities::default(),
            changes: new
                .iter()
                .map(|handle| json!({"kind":"remove","handle":handle}))
                .collect(),
            bytes: 0,
        })
    }

    pub(super) fn push(
        &mut self,
        repo: &RepoIdentity,
        rows: &[Value],
        discussions: &HashMap<u64, Vec<Value>>,
        size: u32,
        schema: &ContentSchema,
        link: Option<(&str, &str)>,
    ) -> Result<Option<Value>, &'static str> {
        if rows.len() > size as usize || rows.len() > (MAX_SCAN_ENTRIES - self.scan.offset) as usize
        {
            return Err("unavailable");
        }
        self.identities.check(rows)?;
        let page = changed_page(rows, size as usize, None).map_err(|_| "unavailable")?;
        for (issue, raw) in page
            .issues
            .iter()
            .zip(rows.iter().filter(|row| row.get("pull_request").is_none()))
        {
            if raw["number"] != issue.number {
                return Err("unavailable");
            }
            let comments = discussions
                .get(&issue.number)
                .map_or(&[][..], Vec::as_slice);
            let descriptor = project(repo, raw, issue, comments, schema, link)?.0;
            self.bytes += descriptor.to_string().len() as u64;
            if self.bytes >= nessa_gateway::providers::FRAME_LIMIT {
                return Err("unavailable");
            }
            self.changes.push(descriptor);
        }
        if self.scan.advance(&page, false) {
            if self.scan.offset >= MAX_SCAN_ENTRIES {
                return Err("unavailable");
            }
            return Ok(None);
        }
        self.finish().map(Some)
    }

    fn finish(&mut self) -> Result<Value, &'static str> {
        let since = Some(self.scan.watermark());
        self.bookmark.round = if self.scan.since == since {
            Some(
                self.bookmark
                    .round
                    .unwrap_or_default()
                    .checked_add(1)
                    .ok_or("cursorExpired")?,
            )
        } else {
            None
        };
        self.bookmark.since = since;
        let cursor =
            URL_SAFE_NO_PAD.encode(serde_json::to_vec(&self.bookmark).map_err(|_| "unavailable")?);
        Ok(json!({"cursor":cursor,"more":false,"changes":self.changes}))
    }
}

pub(super) fn deliver(
    body: &Value,
    read: bool,
    descriptor: Value,
    content: Value,
) -> Result<Value, &'static str> {
    if descriptor["version"] != body["version"] {
        return Err("conflict");
    }
    if !read {
        return Ok(json!({}));
    }
    Ok(json!({"data":hex::encode(content.to_string()),"next":null}))
}

pub(super) fn schemas() -> Option<(Validator, ContentSchema)> {
    let product: Value =
        serde_json::from_str(include_str!("../../../../../protocol/product/v1.json")).ok()?;
    let provider: Value =
        serde_json::from_str(include_str!("../../../../../protocol/providers/v1.json")).ok()?;
    let hex = provider["$defs"]["chunk"]["properties"]["data"]["maxLength"].as_u64()?;
    let mut registry = Registry::new();
    for schema in [product, provider] {
        let id = schema["$id"].as_str()?.to_owned();
        registry = registry.add(&id, Resource::from_contents(schema)).ok()?;
    }
    let registry = registry.prepare().ok()?;
    let compile = |reference: &str| {
        jsonschema::options()
            .offline()
            .with_registry(&registry)
            .build(&json!({"$ref":reference}))
            .ok()
    };
    Some((
        compile("nessa://protocol/providers/v1")?,
        ContentSchema {
            validator: compile("nessa://protocol/providers/v1#/$defs/content")?,
            chunk_bytes: usize::try_from(hex / 2).ok()?,
        },
    ))
}
