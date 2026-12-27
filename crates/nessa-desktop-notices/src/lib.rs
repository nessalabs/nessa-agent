#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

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
