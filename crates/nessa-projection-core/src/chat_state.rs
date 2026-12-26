//! What one chat is doing, in one word.

/// What is known of a chat at one moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChatFacts {
    /// Its agent asked the person something they have been shown and have
    /// not answered.
    pub question_open: bool,
    /// A call of its agent waits on the person's review.
    pub review_open: bool,
    /// A turn runs in it.
    pub running: bool,
    /// The person archived it.
    pub archived: bool,
}

/// A chat's one state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChatState {
    /// It waits on the person.
    Waiting,
    /// Its agent works.
    Working,
    /// Nothing runs and nothing is asked.
    Idle,
    /// Idle, and archived.
    Archived,
}

impl ChatFacts {
    /// The state these facts make.
    pub const fn state(self) -> ChatState {
        if self.question_open || self.review_open {
            ChatState::Waiting
        } else if self.running {
            ChatState::Working
        } else if self.archived {
            ChatState::Archived
        } else {
            ChatState::Idle
        }
    }
}

impl ChatState {
    /// The state's one name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Working => "working",
            Self::Idle => "idle",
            Self::Archived => "archived",
        }
    }
}
