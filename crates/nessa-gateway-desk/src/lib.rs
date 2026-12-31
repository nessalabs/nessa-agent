#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
pub mod bookmarks;
mod browser_pages;
mod gateway_methods;
pub mod host_client;
mod local_pages;
pub mod previews;
mod references;
mod reminders;
pub mod terminal;
mod terminal_methods;
mod window_methods;

pub use bookmarks::{BookmarkFollows, BookmarksArea};
pub use browser_pages::{BrowserPagesArea, NoProject, SeesProjects};
pub use gateway_methods::{
    AboutThisGateway, AutoContinue, AutoContinueArea, ChatWork, GatewayArea, NotSet, RunningChats,
};
pub use local_pages::LocalPagesArea;
pub use references::{MayNotSee, ReferencesArea, SeesChats};
pub use reminders::{whose_reminders, ReminderFollows, RemindersArea};
pub use terminal_methods::{NoPlace, StartsIn, TerminalPlaces, TerminalsArea};
pub use window_methods::{
    AgentTabActivity, AgentTabsFeed, AgentTabsFollow, NotChanged, NotRead, OpenedPlace,
    PeoplesWindows, WhyNot, WindowChanged, WindowPlace, WindowsArea,
};
