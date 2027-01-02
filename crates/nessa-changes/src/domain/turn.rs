use super::blob::ObjectId;
use super::path::RepoPath;
use std::collections::BTreeSet;
use std::path::PathBuf;

pub const MAX_KEPT_TURNS: usize = 200;
pub const MAX_KEPT_FILE_BYTES: u64 = 20 * 1024 * 1024;
const MAX_NAME_BYTES: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TurnName {
    chat: String,
    turn: String,
}

impl TurnName {
    pub fn new(chat: &str, turn: &str) -> Option<Self> {
        let is_plain = |part: &str| {
            (1..=MAX_NAME_BYTES).contains(&part.len())
                && !part.starts_with('-')
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        };
        (is_plain(chat) && is_plain(turn)).then(|| Self {
            chat: chat.to_owned(),
            turn: turn.to_owned(),
        })
    }

    pub fn chat(&self) -> &str {
        &self.chat
    }

    pub fn turn(&self) -> &str {
        &self.turn
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnFiles {
    All,
    Only(BTreeSet<RepoPath>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TurnCounts {
    pub files: u64,
    pub additions: u64,
    pub deletions: u64,
    pub others: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptFiles {
    pub from: ObjectId,
    pub to: ObjectId,
    pub everything: Option<ObjectId>,
    pub ended: u64,
    pub counts: TurnCounts,
    pub is_whole: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptTurn {
    pub name: TurnName,
    pub execution: String,
    pub root: PathBuf,
    pub started: u64,
    pub kept: Option<KeptFiles>,
}
