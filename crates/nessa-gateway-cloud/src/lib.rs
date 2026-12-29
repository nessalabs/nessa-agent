#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
pub mod external_events;
pub mod live_docs;
mod methods;
pub mod nessa_cloud;
#[cfg(test)]
mod told_facts;

pub use methods::{
    AccountArea, ChatClosed, ConnectedCloud, CopiesArea, DevicesArea, DevicesParts, DocsArea,
    HookChats, ItsPerson, LibraryDoor, NoCopies, PageBuilderRoutes, PageBuilding, PageViews,
    PagesArea, PublishedViews, SignedInBuilding, WebhooksArea,
};

#[cfg(test)]
#[path = "../tests/methods/mod.rs"]
mod method_tests;
