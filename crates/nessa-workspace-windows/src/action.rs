use crate::WidgetRef;
use nessa_conversation_core::ConversationId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowSide {
    Sidebar,
    SessionList,
    Panel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowView {
    Panes,
    Agents,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenPlace {
    Here,
    Beside,
    Right,
    Below,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowActionSeverity {
    Arrange,
    Destructive,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WindowAction {
    Show {
        side: WindowSide,
        open: bool,
    },
    PanelTab(WidgetRef),
    View(WindowView),
    Open {
        conversation: ConversationId,
        place: OpenPlace,
    },
    Focus(ConversationId),
    Close(ConversationId),
}

impl WindowAction {
    pub fn severity(&self) -> WindowActionSeverity {
        match self {
            Self::Close(_) => WindowActionSeverity::Destructive,
            Self::Show { .. }
            | Self::PanelTab(_)
            | Self::View(_)
            | Self::Open { .. }
            | Self::Focus(_) => WindowActionSeverity::Arrange,
        }
    }

    pub fn conversation(&self) -> Option<&ConversationId> {
        match self {
            Self::Open { conversation, .. }
            | Self::Focus(conversation)
            | Self::Close(conversation) => Some(conversation),
            Self::Show { .. } | Self::PanelTab(_) | Self::View(_) => None,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Show {
                side: WindowSide::Sidebar,
                ..
            } => "sidebar",
            Self::Show {
                side: WindowSide::SessionList,
                ..
            } => "session_list",
            Self::Show {
                side: WindowSide::Panel,
                ..
            } => "panel",
            Self::PanelTab(_) => "panel_tab",
            Self::View(_) => "show",
            Self::Open { .. } => "open_conversation",
            Self::Focus(_) => "focus_pane",
            Self::Close(_) => "close_pane",
        }
    }
}

impl WindowView {
    pub fn name(self) -> &'static str {
        match self {
            Self::Panes => "panes",
            Self::Agents => "agents",
        }
    }
}

impl OpenPlace {
    pub fn name(self) -> &'static str {
        match self {
            Self::Here => "here",
            Self::Beside => "beside",
            Self::Right => "right",
            Self::Below => "below",
        }
    }
}
