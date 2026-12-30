#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod action;
mod exchange;
mod screen;
mod window;

pub use action::{OpenPlace, WindowAction, WindowActionSeverity, WindowSide, WindowView};
pub use exchange::{PublishedWindow, WindowAnswer, WindowCannot, WindowCommand, WindowPublished};
pub use screen::{ScreenAction, ScreenAnswer, ScreenField, ScreenSpot, ScreenTold};
pub use window::{
    AppViewRef, PaneContent, PanePlace, WidgetRef, WindowArrangement, WindowColumn, WindowPane,
    WindowPanel, WindowRefusal, WindowShowing, WorkspaceWindow, MAX_PANEL_TABS,
};
