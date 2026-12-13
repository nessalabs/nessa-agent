//! Everyday browser records for one install.
//!
//! ```text
//! page channel ──parse──▶ permission or context target
//! download callback ──▶ rows ──everyday.json
//! address field ──search──▶ visit list
//! menu target ──lines──▶ native menu
//! ```
//!
//! An arrow is a call into this module. The file is written for a normal tab.
//! A private tab's history and permission answers stay in memory and are
//! dropped with the last private tab.

mod command;
mod menu;
mod message;
mod session;
mod store;

pub use command::{EverydayAnswer, EverydayQuery};
pub(in crate::preview_pane) use menu::Armed;
pub(in crate::preview_pane) use message::{page_channel, page_script};
pub(in crate::preview_pane) use session::{begin_download, end_download};
pub(in crate::preview_pane) use store::EverydayStores;

#[cfg(test)]
mod tests;
