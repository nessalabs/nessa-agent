//! The seven `provider_*` tools for GitHub (protocol/providers/mcp/README.md),
//! one method each. Inputs arrive already checked against the contract's
//! schema; outputs are checked again by the transport before they leave.
//!
//! One `GithubProvider` serves one MCP session: the scopes it opened belong
//! to that session, and an item tool on a scope it has not opened answers
//! `revoked`.
use super::content::{content, native, version};
use super::cursor_codec;
use super::ports::{GithubIssues, IntentRecords, Upstream};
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

/// The contract's failure codes (`$defs/failure`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The whole scope can no longer be read.
    Revoked,
    /// This one item was deleted, moved out of the scope, or can no longer
    /// be read.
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
            Upstream::RateLimited => Self::RateLimited,
            Upstream::Unavailable => Self::Unavailable,
        }
    }
}

/// For a write, no answer means the effect is not known.
fn written(upstream: Upstream) -> Failure {
    match upstream {
        Upstream::Unavailable => Failure::Uncertain,
        other => other.into(),
    }
}

/// The `ui://` page this provider shows under an opened issue.
pub const ISSUE_DETAILS: &str = "ui://nessa-github/issue-details";
/// Every item is shareable: a person who brings a repository into a project
/// can already read it, private or not, as the GitHub mirror always could.
const SHAREABLE: &str = "shareable";
const CAPABILITIES: [&str; 4] = ["read", "comment", "react", "poll"];

pub type Answer = Result<Value, Failure>;

pub struct GithubProvider {
    github: Arc<dyn GithubIssues>,
    intents: Arc<dyn IntentRecords>,
    opened: Mutex<HashSet<Scope>>,
}

impl GithubProvider {
    pub fn new(github: Arc<dyn GithubIssues>, intents: Arc<dyn IntentRecords>) -> Self {
        Self {
            github,
            intents,
            opened: Mutex::new(HashSet::new()),
        }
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
        self.github.repository(scope.repository()).await?;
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
        let repository = self.github.repository(scope.repository()).await?;
        let bookmark = match cursor {
            None => Bookmark::start(repository.id, &repository.name),
            Some(cursor) => cursor_codec::decode(cursor)
                .ok_or(Failure::CursorExpired)?
                .resume(repository.id, &repository.name)
                .map_err(|_| Failure::CursorExpired)?,
        };
        let page = self
            .github
            .issues(&repository, bookmark.since(), bookmark.after())
            .await?;
        let mut changes = Vec::with_capacity(page.issues.len());
        for issue in &page.issues {
            if issue.repository != repository.id {
                return Err(Failure::Unavailable);
            }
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

    /// The issue `handle` as it is now, if it is still in `scope`. An issue
    /// GitHub no longer shows is `gone` while the repository can still be
    /// read, and `revoked` once the repository cannot.
    async fn current(&self, scope: Scope, handle: &str) -> Result<GithubIssue, Failure> {
        match self.github.issue(handle).await? {
            Some(issue) if issue.repository == scope.repository() => Ok(issue),
            Some(_) => Err(Failure::Gone),
            None => {
                self.github.repository(scope.repository()).await?;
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
        let issue = self.current(scope, handle).await?;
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

    /// Post a comment once per intent. `version` is the one the person acted
    /// on: a deleted issue is `gone`, a changed one is not a conflict.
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
        self.current(scope, handle).await?;
        self.intents
            .write(intent, &IntentRecord::Sending)
            .map_err(|_| Failure::Unavailable)?;
        let comment = self
            .github
            .add_comment(handle, body)
            .await
            .map_err(written)?;
        // A record left as sending only makes a repeat of this intent
        // uncertain; the comment exists either way.
        let _ = self.intents.write(
            intent,
            &IntentRecord::Posted {
                comment: comment.clone(),
            },
        );
        Ok(json!({"classification": SHAREABLE, "comment": comment}))
    }

    /// Give or take back a reaction on the issue or one of its comments.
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
        let issue = self.current(scope, handle).await?;
        let subject = match comment {
            None => handle,
            Some(comment) if issue.has_comment(comment) => comment,
            Some(_) => return Err(Failure::Gone),
        };
        self.github
            .set_reaction(subject, reaction, on)
            .await
            .map_err(written)?;
        Ok(json!({"classification": SHAREABLE, "on": on}))
    }
}
