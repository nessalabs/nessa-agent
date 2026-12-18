use super::content::{content, native, version};
use super::cursor_codec;
use super::ports::{Claim, GithubIssues, IntentRecords, Lineage, Placed, Upstream, Whereabouts};
use super::sign_in::Generation;
use crate::domain::{
    intent::{CommentStep, IntentRecord},
    issue::GithubIssue,
    reaction::Reaction,
    scope::Scope,
    sync::cursor::Bookmark,
};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Revoked,
    Gone,
    RateLimited,
    CursorExpired,
    Conflict,
    Unavailable,
    Unsupported,
    Uncertain,
}

impl Failure {
    pub fn code(self) -> &'static str {
        match self {
            Self::Revoked => "revoked",
            Self::Gone => "gone",
            Self::RateLimited => "rateLimited",
            Self::CursorExpired => "cursorExpired",
            Self::Conflict => "conflict",
            Self::Unavailable => "unavailable",
            Self::Unsupported => "unsupported",
            Self::Uncertain => "uncertain",
        }
    }
}

impl From<Upstream> for Failure {
    fn from(upstream: Upstream) -> Self {
        match upstream {
            Upstream::Revoked => Self::Revoked,
            Upstream::Gone => Self::Gone,
            Upstream::RateLimited => Self::RateLimited,
            Upstream::Unavailable => Self::Unavailable,
        }
    }
}

fn written(upstream: Upstream) -> Failure {
    match upstream {
        Upstream::Unavailable => Failure::Uncertain,
        other => other.into(),
    }
}

pub const ISSUE_DETAILS: &str = "ui://nessa-github/issue-details";
const SHAREABLE: &str = "shareable";
const CAPABILITIES: [&str; 4] = ["read", "comment", "react", "poll"];

pub type Answer = Result<Value, Failure>;

const TRANSFER_HOPS: usize = 8;

pub struct GithubProvider {
    github: Arc<dyn GithubIssues>,
    intents: Arc<dyn IntentRecords>,
    lineage: Arc<dyn Lineage>,
    opened: Mutex<HashSet<Scope>>,
}

impl GithubProvider {
    pub fn new(
        github: Arc<dyn GithubIssues>,
        intents: Arc<dyn IntentRecords>,
        lineage: Arc<dyn Lineage>,
    ) -> Self {
        Self {
            github,
            intents,
            lineage,
            opened: Mutex::new(HashSet::new()),
        }
    }

    async fn handle_for(&self, at: Generation, issue: &GithubIssue) -> Result<String, Failure> {
        if let Some(handle) = self
            .lineage
            .handle_of(&issue.node)
            .map_err(|_| Failure::Unavailable)?
        {
            return Ok(handle);
        }
        let Some(from) = issue
            .transferred_from
            .filter(|from| *from != issue.repository)
        else {
            return Ok(issue.node.clone());
        };
        let mut sources = vec![from];
        sources.extend(
            self.lineage
                .repositories()
                .map_err(|_| Failure::Unavailable)?
                .into_iter()
                .filter(|repository| *repository != from && *repository != issue.repository),
        );
        for source in sources {
            if let Some(handle) = self.followed_from(at, issue, source).await? {
                return Ok(handle);
            }
        }
        Ok(issue.node.clone())
    }

    async fn followed_from(
        &self,
        at: Generation,
        issue: &GithubIssue,
        from: u64,
    ) -> Result<Option<String>, Failure> {
        let placed: Vec<Placed> = self
            .lineage
            .placed(from)
            .map_err(|_| Failure::Unavailable)?
            .into_iter()
            .filter(|placed| placed.node != issue.node)
            .collect();
        for batch in placed.chunks(super::ports::NODES_PER_ASK) {
            let nodes: Vec<String> = batch.iter().map(|placed| placed.node.clone()).collect();
            let found = self.github.repositories_of(at, &nodes).await?;
            for (placed, repository) in batch.iter().zip(found) {
                if repository == Some(from) {
                    continue;
                }
                match self.landed(at, from, placed.number).await? {
                    Whereabouts::MovedTo { repository, number }
                        if repository == issue.repository && number == issue.number =>
                    {
                        self.lineage
                            .follow(&issue.node, &placed.handle)
                            .and_then(|()| self.lineage.unplace(from, placed.number))
                            .map_err(|_| Failure::Unavailable)?;
                        return Ok(Some(placed.handle.clone()));
                    }
                    Whereabouts::Gone => self
                        .lineage
                        .unplace(from, placed.number)
                        .map_err(|_| Failure::Unavailable)?,
                    Whereabouts::Here | Whereabouts::MovedTo { .. } => {}
                }
            }
        }
        Ok(None)
    }

    async fn landed(
        &self,
        at: Generation,
        repository: u64,
        number: u64,
    ) -> Result<Whereabouts, Failure> {
        let mut seen = self.github.whereabouts(at, repository, number).await?;
        for _ in 0..TRANSFER_HOPS {
            let Whereabouts::MovedTo { repository, number } = seen else {
                break;
            };
            match self.github.whereabouts(at, repository, number).await? {
                Whereabouts::Here => break,
                next => seen = next,
            }
        }
        Ok(seen)
    }

    pub fn describe(&self) -> Answer {
        Ok(json!({
            "protocol": "nessa.provider/1",
            "classification": SHAREABLE,
            "slots": [{"slot": "issue.details", "uri": ISSUE_DETAILS}],
        }))
    }

    pub async fn open(&self, scope: &str) -> Answer {
        let scope = Scope::parse(scope).ok_or(Failure::Revoked)?;
        let at = self.github.authority()?;
        self.github.repository(at, scope.repository()).await?;
        self.opened
            .lock()
            .map_err(|_| Failure::Unavailable)?
            .insert(scope);
        Ok(json!({"classification": SHAREABLE, "capabilities": CAPABILITIES}))
    }

    fn opened(&self, scope: &str) -> Result<Scope, Failure> {
        let scope = Scope::parse(scope).ok_or(Failure::Revoked)?;
        let opened = self.opened.lock().map_err(|_| Failure::Unavailable)?;
        opened
            .contains(&scope)
            .then_some(scope)
            .ok_or(Failure::Revoked)
    }

    pub async fn changed(&self, scope: &str, cursor: Option<&str>) -> Answer {
        let scope = self.opened(scope)?;
        let at = self.github.authority()?;
        let repository = self.github.repository(at, scope.repository()).await?;
        let bookmark = match cursor {
            None => Bookmark::start(repository.id, &repository.name),
            Some(cursor) => cursor_codec::decode(cursor)
                .ok_or(Failure::CursorExpired)?
                .resume(repository.id, &repository.name)
                .map_err(|_| Failure::CursorExpired)?,
        };
        let mut page = self
            .github
            .issues(at, &repository, bookmark.since(), bookmark.after())
            .await?;
        let mut changes = Vec::with_capacity(page.issues.len());
        for issue in &mut page.issues {
            if issue.repository != repository.id {
                return Err(Failure::Unavailable);
            }
            issue.handle = self.handle_for(at, issue).await?;
            self.lineage
                .place(
                    issue.repository,
                    &Placed {
                        number: issue.number,
                        handle: issue.handle.clone(),
                        node: issue.node.clone(),
                    },
                )
                .map_err(|_| Failure::Unavailable)?;
            changes.push(json!({
                "kind": "put",
                "handle": issue.handle,
                "address": {"scope": scope.to_string(), "item": issue.address()},
                "version": version(issue),
                "contentKind": "issue",
                "classification": SHAREABLE,
            }));
        }
        let turned = bookmark
            .turn(page.server_time, page.end, page.has_next)
            .ok_or(Failure::Unavailable)?;
        let cursor = cursor_codec::encode(&turned.bookmark).ok_or(Failure::Unavailable)?;
        Ok(json!({"page": {"cursor": cursor, "more": turned.more, "changes": changes}}))
    }

    async fn current(
        &self,
        at: Generation,
        scope: Scope,
        handle: &str,
    ) -> Result<GithubIssue, Failure> {
        let node = self
            .lineage
            .node_of(handle)
            .map_err(|_| Failure::Unavailable)?
            .unwrap_or_else(|| handle.to_owned());
        match self.github.issue(at, &node).await? {
            Some(mut issue) if issue.repository == scope.repository() => {
                issue.handle = handle.to_owned();
                Ok(issue)
            }
            Some(_) => Err(Failure::Gone),
            None => {
                self.github.repository(at, scope.repository()).await?;
                Err(Failure::Gone)
            }
        }
    }

    async fn at_version(
        &self,
        scope: &str,
        handle: &str,
        wanted: &str,
    ) -> Result<GithubIssue, Failure> {
        let scope = self.opened(scope)?;
        let at = self.github.authority()?;
        let issue = self.current(at, scope, handle).await?;
        if version(&issue) != wanted {
            return Err(Failure::Conflict);
        }
        Ok(issue)
    }

    pub async fn visible(&self, scope: &str, handle: &str, version: &str) -> Answer {
        self.at_version(scope, handle, version).await?;
        Ok(json!({"classification": SHAREABLE}))
    }

    pub async fn read(&self, scope: &str, handle: &str, version: &str) -> Answer {
        let issue = self.at_version(scope, handle, version).await?;
        Ok(
            json!({"classification": SHAREABLE, "content": content(&issue), "native": native(&issue)}),
        )
    }

    pub async fn comment(&self, scope: &str, handle: &str, intent: &str, body: &str) -> Answer {
        let scope = self.opened(scope)?;
        let record = self
            .intents
            .read(intent)
            .map_err(|_| Failure::Unavailable)?;
        match CommentStep::for_record(record.as_ref()) {
            CommentStep::Answer { comment } => {
                return Ok(json!({"classification": SHAREABLE, "comment": comment}))
            }
            CommentStep::Uncertain => return Err(Failure::Uncertain),
            CommentStep::Post => {}
        }
        let at = self.github.authority()?;
        let issue = self.current(at, scope, handle).await?;
        match self.intents.claim(intent) {
            Ok(Claim::Mine) => {}
            Ok(Claim::Taken) => return Err(Failure::Uncertain),
            Err(_) => return Err(Failure::Unavailable),
        }
        let comment = self
            .github
            .add_comment(at, &issue.node, body)
            .await
            .map_err(written)?;
        let _ = self.intents.write(
            intent,
            &IntentRecord::Posted {
                comment: comment.clone(),
            },
        );
        Ok(json!({"classification": SHAREABLE, "comment": comment}))
    }

    pub async fn react(
        &self,
        scope: &str,
        handle: &str,
        comment: Option<&str>,
        reaction: &str,
        on: bool,
    ) -> Answer {
        let scope = self.opened(scope)?;
        let reaction = Reaction::from_key(reaction).ok_or(Failure::Unsupported)?;
        let at = self.github.authority()?;
        let issue = self.current(at, scope, handle).await?;
        let subject = match comment {
            None => issue.node.as_str(),
            Some(comment) if issue.has_comment(comment) => comment,
            Some(_) => return Err(Failure::Gone),
        };
        self.github
            .set_reaction(at, subject, reaction, on)
            .await
            .map_err(written)?;
        Ok(json!({"classification": SHAREABLE, "on": on}))
    }
}
