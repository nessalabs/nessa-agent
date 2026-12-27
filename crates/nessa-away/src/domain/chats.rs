use super::AwayEvent;
use nessa_away_core::{ChatCopy, ChatPlace};
pub use nessa_conversation_core::approval_mode::ApprovalMode;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatRuns {
    Ours { place: ChatPlace, machine: String },
    Visits(Option<ChatCopy>),
    HandedTo(HandedChat),
    Received(ReceivedChat),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandedWish {
    Nothing,
    Cancel,
    TakeBack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeatStands {
    Held,
    Open,
    Shut,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandedChat {
    invitation: String,
    wish: HandedWish,
    before: Option<(ChatPlace, String)>,
}

impl HandedChat {
    pub fn restored(
        invitation: String,
        wish: HandedWish,
        before: Option<(ChatPlace, String)>,
    ) -> Option<Self> {
        let was_here = before
            .as_ref()
            .is_none_or(|(place, _)| place.may_run_here());
        was_here.then_some(Self {
            invitation,
            wish,
            before,
        })
    }

    pub fn invitation(&self) -> &str {
        &self.invitation
    }

    pub const fn wish(&self) -> HandedWish {
        self.wish
    }

    pub const fn before(&self) -> Option<&(ChatPlace, String)> {
        self.before.as_ref()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReceivedChat {
    invitation: String,
    stands: SeatStands,
}

impl ReceivedChat {
    pub const fn new(invitation: String, stands: SeatStands) -> Self {
        Self { invitation, stands }
    }

    pub fn invitation(&self) -> &str {
        &self.invitation
    }

    pub const fn stands(&self) -> SeatStands {
        self.stands
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoxProject {
    pub key: String,
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatRecord {
    pub chat: String,
    pub runs: ChatRuns,
    pub boxes: BTreeMap<String, Option<BoxProject>>,
    pub opened: bool,
    pub who: String,
    pub trouble: Option<String>,
    pub failures: u32,
    pub waits_until_ms: u64,
    pub told: Option<String>,
    pub untold: Vec<AwayEvent>,
}

pub(crate) const ENDED: &str = "deleted";

impl ChatRecord {
    pub fn has_ended(&self) -> bool {
        self.untold.last().is_some_and(|event| event.after == ENDED)
    }

    pub fn new(chat: &str, runs: ChatRuns, who: &str) -> Self {
        Self {
            chat: chat.to_owned(),
            runs,
            boxes: BTreeMap::new(),
            opened: false,
            who: who.to_owned(),
            trouble: None,
            failures: 0,
            waits_until_ms: 0,
            told: None,
            untold: Vec::new(),
        }
    }

    pub fn has_left_before(&self) -> bool {
        let place = match &self.runs {
            ChatRuns::Ours { place, .. } => Some(place),
            ChatRuns::HandedTo(handed) => handed.before().map(|(place, _)| place),
            ChatRuns::Visits(_) | ChatRuns::Received(_) => None,
        };
        place.is_some_and(|place| place.trips() > 0)
    }

    pub fn began_here(&self) -> bool {
        matches!(self.runs, ChatRuns::Ours { .. } | ChatRuns::HandedTo(_))
    }

    pub fn has_only_a_place(&self) -> bool {
        matches!(self.runs, ChatRuns::Ours { .. }) && !self.has_left_before()
    }

    pub fn may_run_here(&self) -> bool {
        match &self.runs {
            ChatRuns::Ours { place, .. } => place.may_run_here(),
            ChatRuns::Visits(copy) => copy.is_some_and(|copy| copy.may_run()),
            ChatRuns::HandedTo(_) => false,
            ChatRuns::Received(received) => received.stands() == SeatStands::Open,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatRoot {
    pub gateway: String,
    pub project: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatCard {
    pub agent: String,
    pub model: String,
    pub approval_mode: ApprovalMode,
}
