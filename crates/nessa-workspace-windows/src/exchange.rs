use std::sync::Arc;

use crate::{WindowAction, WorkspaceWindow};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowCommand {
    pub id: u64,
    pub window_id: String,
    pub action: WindowAction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowAnswer {
    Applied { revision: u64 },
    Unchanged { revision: u64 },
    Refused(WindowCannot),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowCannot {
    ConversationNotListed,
    NotOnScreen,
    TabNotFound,
    NoSessionList,
    NoChatFocused,
    NoRoom,
    Covered,
}

impl WindowCannot {
    pub fn code(self) -> &'static str {
        match self {
            Self::ConversationNotListed => "conversation_not_listed",
            Self::NotOnScreen => "not_on_screen",
            Self::TabNotFound => "tab_not_found",
            Self::NoSessionList => "no_session_list",
            Self::NoChatFocused => "no_chat_focused",
            Self::NoRoom => "no_room",
            Self::Covered => "covered",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublishedWindow {
    pub id: String,
    pub revision: u64,
    pub window: Arc<WorkspaceWindow>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowPublished {
    pub revision: u64,
    pub applied: bool,
}
