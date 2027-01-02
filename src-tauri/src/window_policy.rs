use tauri::WebviewWindow;

use crate::desktop_window::DESKTOP_WINDOW;
use crate::panel::{MAIN_WINDOW, SETUP_WINDOW};

pub(crate) const PERMISSION_GUIDE_WINDOW: &str = "permission-guide";
pub(crate) const PERMISSION_TARGET_WINDOW: &str = "permission-target";

pub(crate) const CONVERSATION_WINDOWS: &[&str] = &[MAIN_WINDOW, DESKTOP_WINDOW];

pub(crate) const SHELL_WINDOWS: &[&str] = &[MAIN_WINDOW, DESKTOP_WINDOW, SETUP_WINDOW];

pub(crate) const DESKTOP_ONLY: &[&str] = &[DESKTOP_WINDOW];

pub(crate) const MAIN_ONLY: &[&str] = &[MAIN_WINDOW];

pub(crate) const SETUP_ONLY: &[&str] = &[SETUP_WINDOW];

pub(crate) const DESKTOP_AND_SETUP_WINDOWS: &[&str] = &[DESKTOP_WINDOW, SETUP_WINDOW];

pub(crate) const PERMISSION_GUIDE_ONLY: &[&str] = &[PERMISSION_GUIDE_WINDOW];

pub(crate) const PERMISSION_GUIDE_AND_DESKTOP: &[&str] = &[DESKTOP_WINDOW, PERMISSION_GUIDE_WINDOW];

pub(crate) const PERMISSION_SURFACES: &[&str] =
    &[PERMISSION_GUIDE_WINDOW, PERMISSION_TARGET_WINDOW];

pub(crate) fn allow_window_label(label: &str, allowed: &[&str]) -> Result<(), String> {
    if allowed.contains(&label) {
        Ok(())
    } else {
        Err(format!(
            "window `{label}` is not allowed to call this command"
        ))
    }
}

pub(crate) fn require_window_label(window: &WebviewWindow, allowed: &[&str]) -> Result<(), String> {
    allow_window_label(window.label(), allowed)
}

#[cfg(test)]
#[path = "../tests/unit/window_policy.rs"]
mod tests;
