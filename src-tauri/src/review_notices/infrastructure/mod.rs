//! The commands the window calls, where opening a notice goes, and the
//! system notification centers (`nessa-desktop-notices`).

mod commands;
mod leave;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod opened;

pub(crate) use commands::{
    __cmd__review_notice_access, __cmd__review_notice_ask, __cmd__review_notice_sync,
    __tauri_command_name_review_notice_access, __tauri_command_name_review_notice_ask,
    __tauri_command_name_review_notice_sync, review_notice_access, review_notice_ask,
    review_notice_sync,
};
pub(crate) use leave::leave_before_exit;
#[cfg(target_os = "linux")]
pub(crate) use nessa_desktop_notices::FreedesktopNotices;
#[cfg(target_os = "macos")]
pub(crate) use nessa_desktop_notices::UserNotificationCenter;
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(crate) use opened::OpenInDesktopWindow;
