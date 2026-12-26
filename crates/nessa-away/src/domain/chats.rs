use nessa_away_core::{ChatCopy, ChatPlace};
pub use nessa_conversation_core::approval_mode::ApprovalMode;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatRuns {
    Ours { place: ChatPlace, machine: String },
    Visits(Option<ChatCopy>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatRecord {
    pub chat: String,
    pub runs: ChatRuns,
    pub opened: bool,
    pub who: String,
    pub trouble: Option<String>,
    pub failures: u32,
    pub waits_until_ms: u64,
    pub told: Option<String>,
}

impl ChatRecord {
    pub fn new(chat: &str, runs: ChatRuns, who: &str) -> Self {
        Self {
            chat: chat.to_owned(),
            runs,
            opened: false,
            who: who.to_owned(),
            trouble: None,
            failures: 0,
            waits_until_ms: 0,
            told: None,
        }
    }

    pub fn may_run_here(&self) -> bool {
        match &self.runs {
            ChatRuns::Ours { place, .. } => place.may_run_here(),
            ChatRuns::Visits(copy) => copy.is_some_and(|copy| copy.may_run()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatCard {
    pub agent: String,
    pub model: String,
    pub approval_mode: ApprovalMode,
}
