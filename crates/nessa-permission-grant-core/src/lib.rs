#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod guide;
mod placement;
mod view;

#[cfg(any(test, feature = "test-support"))]
pub use guide::samples;
pub use guide::{
    AllowedBy, Attempt, Effect, Event, GrantGuide, Guide, Guiding, Hand, Holder, Permission, Probe,
    SettingsWindow, TakesEffect,
};
pub use placement::{display_holding, Display};
pub use placement::{Point, Rect, CARD_HEIGHT, CARD_WIDTH};
pub use view::{view, GuideView, Stage, Target};
