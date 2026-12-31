use std::ffi::c_void;
use std::time::Duration;

use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSRunningApplication, NSScreen, NSWorkspace};
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSRect, NSString, NSURL};
use tauri::AppHandle;

use super::main_thread::{on_main, primary_height};
use crate::permission_grant::application::{SettingsFailure, SystemSettings};
use nessa_permission_grant_core::{display_holding, Display, Permission, Rect, SettingsWindow};

const SETTINGS_BUNDLE: &str = "com.apple.systempreferences";
const QUIT_LOOK_EVERY: Duration = Duration::from_millis(50);
const QUIT_LOOKS: u32 = 40;
const ON_SCREEN_ONLY: u32 = 1;
const EXCLUDE_DESKTOP: u32 = 1 << 4;
const NO_WINDOW: u32 = 0;
const SMALLEST_SETTINGS_WIDTH: f64 = 200.0;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGWindowListCopyWindowInfo(option: u32, relative_to_window: u32) -> *mut c_void;
}

type WindowEntry = NSDictionary<NSString, AnyObject>;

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

fn number(entry: &WindowEntry, key: &str) -> Option<f64> {
    let value = entry.objectForKey(&NSString::from_str(key))?;
    value
        .downcast::<NSNumber>()
        .ok()
        .map(|number| number.doubleValue())
}

fn bounds(entry: &WindowEntry) -> Option<Rect> {
    let value = entry.objectForKey(&NSString::from_str("kCGWindowBounds"))?;
    let bounds = value.downcast::<NSDictionary>().ok()?;
    let bounds: Retained<WindowEntry> = unsafe { Retained::cast_unchecked(bounds) };
    Some(Rect::new(
        number(&bounds, "X")?,
        number(&bounds, "Y")?,
        number(&bounds, "Width")?,
        number(&bounds, "Height")?,
    ))
}

fn windows() -> Option<Retained<NSArray<WindowEntry>>> {
    let list = unsafe { CGWindowListCopyWindowInfo(ON_SCREEN_ONLY | EXCLUDE_DESKTOP, NO_WINDOW) };
    unsafe { Retained::from_raw(list.cast::<NSArray<WindowEntry>>()) }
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
        windows()?
            .iter()
            .filter_map(|entry| {
                let owner = number(&entry, "kCGWindowOwnerPID")? as i32;
                let layer = number(&entry, "kCGWindowLayer")?;
                let frame = bounds(&entry)?;
                (pids.contains(&owner) && layer == 0.0 && frame.width >= SMALLEST_SETTINGS_WIDTH)
                    .then_some(frame)
            })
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
