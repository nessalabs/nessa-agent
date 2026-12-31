use std::time::Duration;

use objc2::msg_send;
use objc2_app_kit::{NSRunningApplication, NSScreen, NSWorkspace};
use objc2_foundation::{NSRect, NSString, NSURL};
use tauri::AppHandle;

use super::main_thread::{on_main, primary_height};
use crate::permission_grant::application::{SettingsFailure, SystemSettings};
use crate::platform::app_windows;
use nessa_permission_grant_core::{display_holding, Display, Permission, Rect, SettingsWindow};

const SETTINGS_BUNDLE: &str = "com.apple.systempreferences";
const QUIT_LOOK_EVERY: Duration = Duration::from_millis(50);
const QUIT_LOOKS: u32 = 40;
const SMALLEST_SETTINGS_WIDTH: f64 = 200.0;

pub(crate) struct Settings {
    app: AppHandle,
}

impl Settings {
    pub(crate) fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

fn settings_pids() -> Vec<i32> {
    let bundle = NSString::from_str(SETTINGS_BUNDLE);
    NSRunningApplication::runningApplicationsWithBundleIdentifier(&bundle)
        .iter()
        .map(|app| unsafe { msg_send![&*app, processIdentifier] })
        .collect()
}

impl SystemSettings for Settings {
    fn open(&self, permission: Permission) -> Result<(), SettingsFailure> {
        let address = NSString::from_str(&super::super::catalog::settings_url(permission));
        let url = NSURL::URLWithString(&address).ok_or(SettingsFailure::Refused)?;
        let opened = on_main(&self.app, move |_| {
            NSWorkspace::sharedWorkspace().openURL(&url)
        });
        match opened {
            Some(true) => Ok(()),
            Some(false) | None => Err(SettingsFailure::Refused),
        }
    }

    fn quit(&self) {
        let bundle = NSString::from_str(SETTINGS_BUNDLE);
        for app in &NSRunningApplication::runningApplicationsWithBundleIdentifier(&bundle) {
            app.terminate();
        }
        for _ in 0..QUIT_LOOKS {
            if settings_pids().is_empty() {
                return;
            }
            nessa_timer::clock::os::sleep(QUIT_LOOK_EVERY);
        }
        tracing::warn!(
            target: "nessa.permission_grant",
            "System Settings did not close; its list may be slow to take a drop"
        );
    }

    fn window(&self) -> Option<SettingsWindow> {
        let pids = settings_pids();
        if pids.is_empty() {
            return None;
        }
        app_windows()
            .into_iter()
            .filter(|window| {
                window.is_ordinary
                    && pids.contains(&window.process)
                    && window.width >= SMALLEST_SETTINGS_WIDTH
            })
            .map(|window| Rect::new(window.x, window.y, window.width, window.height))
            .max_by(|one, other| (one.width * one.height).total_cmp(&(other.width * other.height)))
            .map(|frame| SettingsWindow {
                frame,
                screen: display_holding(frame, &self.displays()),
            })
    }

    fn home_screen(&self) -> Rect {
        on_main(&self.app, |marker| {
            let height = primary_height(marker)?;
            Some(top_left(
                height,
                NSScreen::mainScreen(marker)?.visibleFrame(),
            ))
        })
        .flatten()
        .unwrap_or(Rect::new(0.0, 0.0, 1440.0, 900.0))
    }
}

fn top_left(primary_height: f64, rect: NSRect) -> Rect {
    Rect::new(
        rect.origin.x,
        primary_height - (rect.origin.y + rect.size.height),
        rect.size.width,
        rect.size.height,
    )
}

impl Settings {
    fn displays(&self) -> Vec<Display> {
        on_main(&self.app, |marker| {
            let Some(height) = primary_height(marker) else {
                return Vec::new();
            };
            NSScreen::screens(marker)
                .iter()
                .map(|screen| Display {
                    frame: top_left(height, screen.frame()),
                    visible: top_left(height, screen.visibleFrame()),
                })
                .collect()
        })
        .unwrap_or_default()
    }
}
