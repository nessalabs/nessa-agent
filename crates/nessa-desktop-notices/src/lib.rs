//! The system's notifications, posted and taken back by name.
//!
//! Nessa posts a notice for each permission review that waits on the person;
//! each installed app's own host (`nessa-app-host`) posts the app's own,
//! under the app's name. Both go through [`NoticeCenter`]:
//!
//! ```text
//! caller ──post / withdraw / withdraw_all──▶ NoticeCenter
//!     macOS: User Notifications, as the running app bundle
//!     Linux: org.freedesktop.Notifications on the session bus
//!     anything else: NoNoticeCenter, which shows nothing
//! the system ──click──▶ NoticeOpened::opened(the notice's target)
//! ```
//!
//! A notice is named by its [`NoticeId`]: the same id replaces itself, and
//! withdrawing it takes back exactly that one. Its target is what a click
//! hands back.
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]

mod center;
mod domain;
#[cfg(target_os = "linux")]
mod freedesktop;
#[cfg(target_os = "macos")]
mod macos;

pub use center::{NoNoticeCenter, NoticeCenter, NoticeOpened};
pub use domain::{
    Notice, NoticeAccess, NoticeId, NoticeRefusal, MAX_BODY_CHARS, MAX_ID_BYTES, MAX_TITLE_CHARS,
};
#[cfg(target_os = "linux")]
pub use freedesktop::FreedesktopNotices;
#[cfg(target_os = "macos")]
pub use macos::{inside_app_bundle, UserNotificationCenter};
