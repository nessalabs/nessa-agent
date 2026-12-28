//! What a conversation's agent chose to show, for a conversation that shows
//! only that. [`SessionSnapshot::posts`] is `None` for a conversation that
//! shows everything, and stays so once it has a turn: whether it shows only
//! posts is fixed before its first one. Each post is saved with the turn
//! that made it and how many events the turn had then, so a reader can tell
//! whether it came after a message steered into that turn. Posts are never
//! changed or removed.
//!
//! ```text
//! host opens a new conversation ──show_only_posts──▶ SessionChange::PostsOnly ──fold──▶ posts = Some([])
//! an agent posts ──record_post──▶ SessionChange::Post ──fold──▶ posts = Some([.., post])
//! ```
use super::{InvocationRecord, SessionSnapshot, StorageError};
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use std::{collections::HashMap, fmt};

/// The text of one post: not blank, at most [`Self::MAX_BYTES`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PostText(Box<str>);

impl PostText {
    /// Most bytes one post's text takes.
    pub const MAX_BYTES: usize = 32_768;

    /// Own `text` when it says something within [`Self::MAX_BYTES`].
    ///
    /// # Errors
    /// [`PostValueError`] when `text` is blank or past the bound.
    pub fn new(text: impl Into<String>) -> Result<Self, PostValueError> {
        let text = text.into();
        if text.trim().is_empty() || text.len() > Self::MAX_BYTES {
            return Err(PostValueError);
        }
        Ok(Self(text.into_boxed_str()))
    }

    /// The text, exactly as it was posted.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Text that is blank or past [`PostText::MAX_BYTES`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PostValueError;

impl fmt::Display for PostValueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a post says something, within its bound")
    }
}

impl std::error::Error for PostValueError {}

/// One message a turn's agent chose to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PostRecord {
    /// The turn whose agent posted it: one the conversation accepted.
    pub turn: ExecutionId,
    /// How many events the turn had when it was posted.
    pub after_events: usize,
    /// The last message sent into the turn before it, if any was. Posts and
    /// messages at one place are told apart by it.
    pub after_message: Option<ExecutionId>,
    /// What it says.
    pub text: PostText,
}

impl PostRecord {
    /// The most posts one turn makes.
    pub const MAX_PER_TURN: usize = 16;
}

/// Why a post was not recorded.
#[derive(Debug)]
pub enum PostRecordError {
    /// The conversation is not loaded here.
    NotLoaded,
    /// The turn is not one the conversation accepted.
    UnknownTurn,
    /// The conversation shows everything its agent says.
    ShowsEverything,
    /// The turn made [`PostRecord::MAX_PER_TURN`] posts already.
    TooMany,
    /// Recorded here, not yet saved: the next save carries it.
    Storage(StorageError),
}

impl fmt::Display for PostRecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotLoaded => f.write_str("the conversation is not loaded"),
            Self::UnknownTurn => {
                f.write_str("the post names a turn the conversation does not hold")
            }
            Self::ShowsEverything => {
                f.write_str("the conversation shows everything its agent says")
            }
            Self::TooMany => f.write_str("the turn made as many posts as a turn may"),
            Self::Storage(error) => write!(f, "the post was not saved: {error}"),
        }
    }
}

impl std::error::Error for PostRecordError {}

/// The record to add for `turn` saying `text`: `None` when the turn's last
/// post already says exactly that and nothing was sent into the turn since,
/// so a call made again shows once.
#[doc(hidden)]
pub fn next(
    snapshot: &SessionSnapshot,
    turn: Option<&InvocationRecord>,
    text: PostText,
) -> Result<Option<PostRecord>, PostRecordError> {
    let posts = snapshot
        .posts
        .as_ref()
        .ok_or(PostRecordError::ShowsEverything)?;
    let turn = turn.ok_or(PostRecordError::UnknownTurn)?;
    let id = &turn.request.execution_id;
    let after_message = last_message_into(snapshot, id);
    let mut own = posts.iter().rev().filter(|post| post.turn == *id);
    if own
        .next()
        .is_some_and(|last| last.text == text && last.after_message.as_ref() == after_message)
    {
        return Ok(None);
    }
    if posts.iter().filter(|post| post.turn == *id).count() >= PostRecord::MAX_PER_TURN {
        return Err(PostRecordError::TooMany);
    }
    Ok(Some(PostRecord {
        turn: id.clone(),
        after_events: turn.events.len(),
        after_message: after_message.cloned(),
        text,
    }))
}

/// The last message sent into `turn`.
fn last_message_into<'a>(
    snapshot: &'a SessionSnapshot,
    turn: &ExecutionId,
) -> Option<&'a ExecutionId> {
    let sent = |record: &&InvocationRecord| sent_into(record, turn);
    let record = snapshot.invocations.iter().rev().find(sent)?;
    Some(&record.request.execution_id)
}

fn sent_into(message: &InvocationRecord, turn: &ExecutionId) -> bool {
    let mut scheduling = message.scheduling.iter();
    scheduling.any(|event| event.target.as_ref() == Some(turn))
}

/// The newest post made since `message` was taken, in the turn it started or
/// was sent into. A later message into that turn does not hide a post.
#[doc(hidden)]
pub fn last_since<'a>(
    snapshot: &'a SessionSnapshot,
    message: &ExecutionId,
) -> Option<&'a PostRecord> {
    let place = |id: &ExecutionId| {
        let mut held = snapshot.invocations.iter();
        held.position(|record| record.request.execution_id == *id)
    };
    let from = place(message)?;
    let since = |post: &&PostRecord| {
        post.turn == *message
            || (sent_into(&snapshot.invocations[from], &post.turn)
                && post.after_message.as_ref().and_then(place) >= Some(from))
    };
    snapshot.posts.as_ref()?.iter().rev().find(since)
}

/// Whether `snapshot` may still be set to show only posts: it has no turn.
#[doc(hidden)]
pub fn may_show_only_posts(snapshot: &SessionSnapshot) -> bool {
    snapshot.posts.is_none() && snapshot.invocations.is_empty()
}

/// Checks a saved post against the snapshot it follows: the conversation
/// shows only posts, the turn is held and has room, and the post is not made
/// before the turn's last one or past its events.
#[doc(hidden)]
pub fn admit_saved(
    snapshot: &SessionSnapshot,
    turn: Option<&InvocationRecord>,
    record: &PostRecord,
) -> Result<(), StorageError> {
    let posts = snapshot
        .posts
        .as_ref()
        .ok_or_else(|| corrupt("a conversation that shows everything has a post"))?;
    let turn = turn.ok_or_else(|| corrupt("a post names a turn the conversation does not hold"))?;
    let (count, last) = posts
        .iter()
        .filter(|post| post.turn == record.turn)
        .fold((0, 0), |(count, _), post| (count + 1, post.after_events));
    let held = |id: &ExecutionId| {
        snapshot
            .invocations
            .iter()
            .any(|record| record.request.execution_id == *id)
    };
    if !record.after_message.as_ref().is_none_or(held) {
        return Err(corrupt(UNKNOWN_MESSAGE));
    }
    admit(count, last, turn.events.len(), record)
}

const UNKNOWN_MESSAGE: &str = "a post follows a message the conversation does not hold";

fn admit(
    count: usize,
    last: usize,
    events: usize,
    record: &PostRecord,
) -> Result<(), StorageError> {
    if count >= PostRecord::MAX_PER_TURN {
        return Err(corrupt("a turn has more posts than one may make"));
    }
    if record.after_events < last || record.after_events > events {
        return Err(corrupt("a post is out of its turn's order"));
    }
    Ok(())
}

/// Checks a snapshot's posts by the same rules, all at once.
#[doc(hidden)]
pub fn validate_saved(snapshot: &SessionSnapshot) -> Result<(), StorageError> {
    let Some(posts) = snapshot.posts.as_ref().filter(|posts| !posts.is_empty()) else {
        return Ok(());
    };
    let held: HashMap<&ExecutionId, usize> = snapshot
        .invocations
        .iter()
        .map(|record| (&record.request.execution_id, record.events.len()))
        .collect();
    let mut made: HashMap<&ExecutionId, (usize, usize)> = HashMap::new();
    for record in posts {
        let events = *held
            .get(&record.turn)
            .ok_or_else(|| corrupt("a post names a turn the conversation does not hold"))?;
        if record
            .after_message
            .as_ref()
            .is_some_and(|id| !held.contains_key(id))
        {
            return Err(corrupt(UNKNOWN_MESSAGE));
        }
        let (count, last) = made.entry(&record.turn).or_default();
        admit(*count, *last, events, record)?;
        *count += 1;
        *last = record.after_events;
    }
    Ok(())
}

fn corrupt(reason: &str) -> StorageError {
    StorageError::Corrupt(format!("post record: {reason}"))
}
