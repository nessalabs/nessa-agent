#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

#[macro_use]
mod names;

mod action;
mod clicks;
mod drawing;
mod exchange;
pub mod limits;
mod screen;
mod shown;
mod trips;
mod window;
mod words;

pub use action::{OpenPlace, WindowAction, WindowActionSeverity, WindowSide, WindowView};
pub use clicks::{Click, ClickBy, ClickFound, ClickKind, ClickRefused};
pub use drawing::{
    Drawing, DrawingStep, DrawnColor, DrawnGuess, DrawnHeight, DrawnKind, DrawnMove, DrawnPart,
    GuessWay, Mark, MarkKind,
};
pub use exchange::{PublishedWindow, WindowAnswer, WindowCannot, WindowCommand, WindowPublished};
pub use screen::{
    CardReply, ScreenAction, ScreenAnswer, ScreenArea, ScreenEnd, ScreenField, ScreenPicture,
    ScreenSpot, ScreenTold,
};
pub use shown::{CardBody, ScreenShown};
pub use trips::{LineLetters, RowRefused, TripRow, Trips, TripsRefused};
pub use window::{
    AppViewRef, PaneContent, PanePlace, WidgetRef, WindowArrangement, WindowColumn, WindowPane,
    WindowPanel, WindowRefusal, WindowShowing, WorkspaceWindow, MAX_PANEL_TABS,
};
