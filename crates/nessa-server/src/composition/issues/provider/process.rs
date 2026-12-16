use super::super::github_source::{identity, outside};
use super::review::Link;
use super::{project, schemas, scope, Batch, ContentSchema, Identities};
use crate::github::{
    application::{GithubBody, GithubReadFailure},
    domain::{AccessToken, GithubReadKind as ReadKind, GithubRepository},
    infrastructure::{GithubApp, GithubHttps},
};
use jsonschema::Validator;
use nessa_issues::application::RepoIdentity;
use nessa_local_storage::{open, OpenMode};
use nessa_protocol::protocol::unique_value;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    fmt::Write as _,
    io::{self, BufRead, Read, Write},
    path::Path,
};
use zeroize::Zeroizing;

use nessa_gateway::providers::FRAME_LIMIT as LIMIT;
type Reply<T> = Result<T, &'static str>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    review: Option<Link>,
    repository: u64,
    port: u16,
    credential: String,
    #[serde(default, rename = "deletedIssues")]
    deleted: Vec<DeletedIssue>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeletedIssue {
    repository: u64,
    node_id: String,
}

struct Github {
    review: Option<Link>,
    repository: GithubRepository,
    id: u64,
    token: AccessToken,
    base: String,
    api: GithubHttps,
    deleted: Vec<String>,
}

impl Github {
    fn fixture(path: &Path) -> Option<Self> {
        let mut bytes = Zeroizing::new(Vec::new());
        open(path, OpenMode::ReadNonblocking)
            .ok()?
            .take(4097)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() > 4096 {
            return None;
        }
        let fixture: Fixture = serde_json::from_slice(&bytes).ok()?;
        if !fixture
            .credential
            .strip_prefix("synthetic-")
            .is_some_and(|v| v.len() == 32 && v.bytes().all(|b| b.is_ascii_hexdigit()))
            || fixture.port == 0
        {
            return None;
        }
        let mut deleted = Vec::new();
        for event in fixture.deleted {
            if event.repository != fixture.repository
                || event.node_id.is_empty()
                || deleted.contains(&event.node_id)
                || event.node_id.contains(&fixture.credential)
            {
                return None;
            }
            deleted.push(event.node_id);
        }
        if let Some(link) = &fixture.review {
            if link.number == 0
                || link.issue == link.node_id
                || [&link.issue, &link.node_id]
                    .iter()
                    .any(|id| id.is_empty() || id.contains(&fixture.credential))
                || deleted.contains(&link.node_id)
            {
                return None;
            }
        }
        let base = format!("http://127.0.0.1:{}/", fixture.port);
        let app = GithubApp::parse(
            json!({"clientId":"fixture","slug":"fixture","webUrl":base,"apiUrl":base})
                .to_string()
                .as_bytes(),
        )
        .ok()?;
        Some(Self {
            review: fixture.review,
            deleted,
            repository: GithubRepository::by_id(fixture.repository).ok()?,
            id: fixture.repository,
            token: AccessToken::new(fixture.credential)?,
            base,
            api: GithubHttps::new(app)?,
        })
    }

    async fn get(&self, kind: ReadKind) -> Reply<(Value, Option<i64>)> {
        let response = self
            .api
            .read_unique_repository(&self.token, &self.repository, kind)
            .await;
        match response.body {
            Ok(GithubBody::Fresh { value, .. })
                if !value.to_string().contains(self.token.expose()) =>
            {
                Ok((value, response.meta.date))
            }
            Err(GithubReadFailure::RateLimited) => Err("rateLimited"),
            Err(
                GithubReadFailure::NotFound
                | GithubReadFailure::Unauthorized
                | GithubReadFailure::Forbidden
                | GithubReadFailure::Moved,
            ) => Err("revoked"),
            _ => Err("unavailable"),
        }
    }

    async fn public_repo(&self) -> Reply<(RepoIdentity, i64)> {
        let (value, date) = self.get(ReadKind::Repository).await?;
        let repo = identity(&value).map_err(|_| "unavailable")?;
        if !super::review::public_repository(&value, self.id) {
            return Err("revoked");
        }
        Ok((repo, date.ok_or("unavailable")?))
    }

    async fn rows(&self, since: Option<i64>, page: u32, per_page: u32) -> Reply<Vec<Value>> {
        let (value, _) = self
            .get(ReadKind::IssuesSince {
                since,
                page,
                per_page,
            })
            .await?;
        match value {
            Value::Array(rows) if rows.len() <= per_page as usize => {
                if rows
                    .iter()
                    .any(|row| self.deleted.iter().any(|id| row["node_id"] == *id))
                {
                    return Err("unavailable");
                }
                Ok(rows)
            }
            _ => Err("unavailable"),
        }
    }

    async fn comments(&self, raw: &Value, number: u64, mut remaining: usize) -> Reply<Vec<Value>> {
        let count = raw["comments"].as_u64().ok_or("unavailable")?;
        if count == 0 {
            return Ok(Vec::new());
        }
        if count >= u64::from(ReadKind::MAX_LIST_PAGES) * ReadKind::LIST_PER_PAGE as u64 {
            return Err("unavailable");
        }
        let mut comments = Vec::new();
        let mut ids = HashSet::new();
        let mut last = 0;
        let path = self
            .repository
            .path(ReadKind::Issue(number))
            .map_err(|_| "unavailable")?;
        let parent = format!("{}{path}", self.base);
        for page in 1..=ReadKind::MAX_LIST_PAGES {
            let (value, _) = self.get(ReadKind::IssueComments { number, page }).await?;
            let rows = value.as_array().ok_or("unavailable")?;
            if rows.len() > ReadKind::LIST_PER_PAGE || (comments.len() + rows.len()) as u64 > count
            {
                return Err("unavailable");
            }
            for row in rows {
                let id = row["id"].as_u64().ok_or("unavailable")?;
                let node = row["node_id"].as_str().ok_or("unavailable")?;
                let author = row["user"]["login"].as_str().ok_or("unavailable")?;
                let body = row["body"].as_str().ok_or("unavailable")?;
                remaining = remaining
                    .checked_sub(node.len() + author.len() + body.len())
                    .ok_or("unavailable")?;
                if row["issue_url"] != parent || id <= last || !ids.insert(node.to_owned()) {
                    return Err("unavailable");
                }
                last = id;
                comments.push(json!({"comment":node,"author":author,"body":body}));
            }
            if rows.len() < ReadKind::LIST_PER_PAGE {
                return (comments.len() as u64 == count)
                    .then_some(comments)
                    .ok_or("unavailable");
            }
        }
        Err("unavailable")
    }

    fn link(&self) -> Option<(&str, &str)> {
        self.review
            .as_ref()
            .map(|link| (link.issue.as_str(), link.node_id.as_str()))
    }

    async fn pull(
        &self,
        repo: &RepoIdentity,
        link: &Link,
        schema: &ContentSchema,
    ) -> Reply<(Value, Value)> {
        let (pull, _) = self.get(ReadKind::PullRequest(link.number)).await?;
        link.project(repo, &pull, &schema.validator)
    }

    async fn changes(
        &self,
        repo: &RepoIdentity,
        date: i64,
        cursor: &Value,
        schema: &ContentSchema,
    ) -> Reply<Value> {
        let mut batch = Batch::resume(repo, cursor, date, &self.deleted)?;
        let size = ReadKind::MIN_PER_PAGE;
        let mut previous = None;
        let since = if self.review.is_some() {
            None
        } else {
            batch.scan.since
        };
        loop {
            let page = batch.scan.offset / size + 1;
            let rows = self.rows(since, page, size).await?;
            if let Some(expected) = previous {
                if self.rows(since, page - 1, size).await? != expected {
                    return Err("unavailable");
                }
            }
            let mut discussions = HashMap::new();
            for raw in rows.iter().filter(|row| row.get("pull_request").is_none()) {
                let number = raw["number"].as_u64().ok_or("unavailable")?;
                let comments = self.comments(raw, number, schema.chunk_bytes).await?;
                if !comments.is_empty() {
                    discussions.insert(number, comments);
                }
            }
            if !discussions.is_empty() && self.rows(since, page, size).await? != rows {
                return Err("unavailable");
            }
            if let Some(mut reply) =
                batch.push(repo, &rows, &discussions, size, schema, self.link())?
            {
                if let Some(link) = &self.review {
                    let changes = reply["changes"].as_array_mut().ok_or("unavailable")?;
                    if changes.iter().any(|c| c["handle"] == link.node_id) {
                        return Err("unavailable");
                    }
                    if changes
                        .iter()
                        .any(|c| c["kind"] == "put" && c["handle"] == link.issue)
                    {
                        changes.push(self.pull(repo, link, schema).await?.0);
                    }
                }
                return Ok(reply);
            }
            previous = Some(rows);
        }
    }

    async fn item(
        &self,
        repo: &RepoIdentity,
        body: &Value,
        read: bool,
        schema: &ContentSchema,
    ) -> Reply<Value> {
        if !body["continuation"].is_null() {
            return Err("cursorExpired");
        }
        if let Some(link) = self
            .review
            .as_ref()
            .filter(|link| body["handle"] == link.node_id)
        {
            let (descriptor, content) = self.pull(repo, link, schema).await?;
            return deliver(body, read, descriptor, content);
        }
        let mut identities = Identities::default();
        for page in 1..=super::MAX_SCAN_ENTRIES.div_ceil(ReadKind::ISSUES_PER_PAGE) {
            let rows = self.rows(None, page, ReadKind::ISSUES_PER_PAGE).await?;
            identities.check(&rows)?;
            if let Some(raw) = rows.iter().find(|r| r["node_id"] == body["handle"]) {
                if raw.get("pull_request").is_some() {
                    return Err("revoked");
                }
                let issue = outside(raw).map_err(|_| "unavailable")?;
                let comments = self.comments(raw, issue.number, schema.chunk_bytes).await?;
                if !comments.is_empty()
                    && self.rows(None, page, ReadKind::ISSUES_PER_PAGE).await? != rows
                {
                    return Err("unavailable");
                }
                let (descriptor, content) =
                    project(repo, raw, &issue, &comments, schema, self.link())?;
                return deliver(body, read, descriptor, content);
            }
            if rows.len() < ReadKind::ISSUES_PER_PAGE as usize {
                return Err("revoked");
            }
        }
        Err("unavailable")
    }

    async fn answer(
        &self,
        opened: &mut Option<RepoIdentity>,
        request: &Value,
        schema: &ContentSchema,
    ) -> Reply<Value> {
        let body = &request["body"];
        let (repo, date) = self.public_repo().await?;
        if request["op"] == "open" && opened.is_none() && body["scope"] == scope(&repo) {
            *opened = Some(repo);
            return Ok(json!({"capabilities":["read","poll"]}));
        }
        if opened.as_ref() != Some(&repo) {
            return Err("revoked");
        }
        let answer = match request["op"].as_str() {
            Some("changed") => self.changes(&repo, date, &body["cursor"], schema).await?,
            Some("visible" | "read") => {
                self.item(&repo, body, request["op"] == "read", schema)
                    .await?
            }
            _ => return Err("unsupported"),
        };
        if self.public_repo().await?.0 != repo {
            return Err("revoked");
        }
        Ok(answer)
    }
}

fn deliver(body: &Value, read: bool, descriptor: Value, content: Value) -> Reply<Value> {
    if descriptor["version"] != body["version"] {
        return Err("conflict");
    }
    if !read {
        return Ok(json!({}));
    }
    let mut data = String::new();
    for byte in content.to_string().bytes() {
        write!(data, "{byte:02x}").map_err(|_| "unavailable")?;
    }
    Ok(json!({"data":data,"next":null}))
}

fn bounded(reply: Value, frame: &Validator) -> Value {
    if reply.to_string().len() < LIMIT as usize && frame.is_valid(&reply) {
        reply
    } else {
        json!({"v":1,"id":reply["id"],"direction":"failure","code":"unavailable"})
    }
}

pub fn run_github_issue_provider() -> io::Result<()> {
    let invalid = || io::Error::from(io::ErrorKind::InvalidData);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let github = Github::fixture(Path::new("github-fixture.json")).ok_or_else(invalid)?;
    let (frame, issue) = schemas().ok_or_else(invalid)?;
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut opened = None;
    loop {
        let mut line = String::new();
        let len = input.by_ref().take(LIMIT + 1).read_line(&mut line)?;
        if len == 0 {
            return Ok(());
        }
        if len as u64 > LIMIT || !line.ends_with('\n') {
            return Err(invalid());
        }
        let request = unique_value(&line).map_err(|_| invalid())?;
        if request["direction"] != "request" || !frame.is_valid(&request) {
            return Err(invalid());
        }
        let id = &request["id"];
        let reply = match runtime.block_on(github.answer(&mut opened, &request, &issue)) {
            Ok(body) => {
                json!({"v":1,"id":id,"direction":"reply","op":request["op"],"classification":"shareable","body":body})
            }
            Err(code) => json!({"v":1,"id":id,"direction":"failure","code":code}),
        };
        let reply = bounded(reply, &frame);
        let text = reply.to_string();
        if text.contains(github.token.expose()) {
            return Err(invalid());
        }
        writeln!(output, "{text}")?;
        output.flush()?;
        if reply["direction"] == "failure" {
            return Ok(());
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/composition/github_http.rs"]
mod tests;
