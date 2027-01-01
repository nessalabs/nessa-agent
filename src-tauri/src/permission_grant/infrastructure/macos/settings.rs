use std::time::Duration;

use block2::RcBlock;
use objc2::msg_send;
use objc2_app_kit::{NSRunningApplication, NSScreen, NSWorkspace, NSWorkspaceOpenConfiguration};
use objc2_foundation::{NSError, NSRect, NSString, NSURL};
use tauri::AppHandle;

use crate::permission_grant::application::{SettingsFailure, SystemSettings};
use crate::platform::{app_window, app_windows, on_main, primary_height, ListedWindow};
use nessa_permission_grant_core::{
    display_holding, Display, FoundWindow, Permission, Rect, SettingsWindow,
};

const SETTINGS_BUNDLE: &str = "com.apple.systempreferences";
const QUIT_LOOK_EVERY: Duration = Duration::from_millis(20);
const QUIT_LOOKS: u32 = 100;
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

fn holds_a_list(window: &ListedWindow) -> bool {
    window.is_ordinary && window.width >= SMALLEST_SETTINGS_WIDTH
}

fn frame_of(window: &ListedWindow) -> Rect {
    Rect::new(window.x, window.y, window.width, window.height)
}

impl SystemSettings for Settings {
    fn open(&self, permission: Permission) -> Result<(), SettingsFailure> {
        let address = NSString::from_str(
            &crate::permission_grant::infrastructure::catalog::settings_url(permission),
        );
        let url = NSURL::URLWithString(&address).ok_or(SettingsFailure::Refused)?;
        on_main(&self.app, move |_| {
            let told = RcBlock::new(move |_: *mut NSRunningApplication, failure: *mut NSError| {
                if let Some(failure) = unsafe { failure.as_ref() } {
                    tracing::warn!(
                        target: "nessa.permission_grant",
                        permission = permission.id(),
                        failure = %failure.localizedDescription(),
                        "System Settings did not open"
                    );
                }
            });
            NSWorkspace::sharedWorkspace().openURL_configuration_completionHandler(
                &url,
                &NSWorkspaceOpenConfiguration::configuration(),
                Some(&told),
            );
        })
        .ok_or(SettingsFailure::Refused)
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

    fn window(&self) -> Option<FoundWindow> {
        let pids = settings_pids();
        if pids.is_empty() {
            return None;
        }
        app_windows()
            .into_iter()
            .filter(|window| pids.contains(&window.process))
            .filter(holds_a_list)
            .max_by(|one, other| (one.width * one.height).total_cmp(&(other.width * other.height)))
            .map(|window| {
                let frame = frame_of(&window);
                FoundWindow {
                    id: window.id,
                    window: SettingsWindow {
                        frame,
                        screen: display_holding(frame, &self.displays()),
                    },
                }
            })
    }

    fn frame(&self, id: u32) -> Option<Rect> {
        app_window(id)
            .filter(holds_a_list)
            .map(|window| frame_of(&window))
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
