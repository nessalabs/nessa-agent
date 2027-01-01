#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod guide;
mod picture;
mod placement;
mod view;
mod watch;

#[cfg(any(test, feature = "test-support"))]
pub use guide::samples;
pub use guide::{
    AllowedBy, Attempt, Effect, Event, GrantGuide, Guide, Guiding, Hand, Holder, Permission, Probe,
    SettingsWindow, TakesEffect,
};
pub use picture::DragPicture;
pub use placement::{display_holding, Display};
pub use placement::{Point, Rect, CARD_HEIGHT, CARD_WIDTH};
pub use view::{view, GuideView, Stage, Target};
pub use watch::{
    Watch, LET_GO_AFTER_LOOKS, LOOKS_A_BEAT, LOST_AFTER_MISSES, UNOPENED_AFTER_MISSES,
};
