use std::ffi::c_void;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::NSWindow;
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString};
use tauri::{AppHandle, Manager};

use super::main_thread::on_main;

const ON_SCREEN_ONLY: u32 = 1;
const THIS_WINDOW: u32 = 1 << 3;
const EXCLUDE_DESKTOP: u32 = 1 << 4;
const NO_WINDOW: u32 = 0;
const ORDINARY_LAYER: f64 = 0.0;
const DOCK_LAYER: f64 = 20.0;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGWindowListCopyWindowInfo(option: u32, relative_to_window: u32) -> *mut c_void;
}

type WindowEntry = NSDictionary<NSString, AnyObject>;

pub(crate) struct ListedWindow {
    pub(crate) id: u32,
    pub(crate) process: i32,
    pub(crate) is_ordinary: bool,
    pub(crate) is_clear: bool,
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) width: f64,
    pub(crate) height: f64,
}

fn number(entry: &WindowEntry, key: &str) -> Option<f64> {
    let value = entry.objectForKey(&NSString::from_str(key))?;
    value
        .downcast::<NSNumber>()
        .ok()
        .map(|number| number.doubleValue())
}

fn listed(entry: &WindowEntry) -> Option<ListedWindow> {
    let layer = number(entry, "kCGWindowLayer")?;
    if !(ORDINARY_LAYER..DOCK_LAYER).contains(&layer) {
        return None;
    }
    let bounds = entry.objectForKey(&NSString::from_str("kCGWindowBounds"))?;
    let bounds = bounds.downcast::<NSDictionary>().ok()?;
    let bounds: Retained<WindowEntry> = unsafe { Retained::cast_unchecked(bounds) };
    Some(ListedWindow {
        id: number(entry, "kCGWindowNumber")? as u32,
        process: number(entry, "kCGWindowOwnerPID")? as i32,
        is_ordinary: layer == ORDINARY_LAYER,
        is_clear: number(entry, "kCGWindowAlpha").is_some_and(|alpha| alpha <= 0.0),
        x: number(&bounds, "X")?,
        y: number(&bounds, "Y")?,
        width: number(&bounds, "Width")?,
        height: number(&bounds, "Height")?,
    })
}

fn entries(option: u32, window: u32) -> Option<Retained<NSArray<WindowEntry>>> {
    let list = unsafe { CGWindowListCopyWindowInfo(option, window) };
    unsafe { Retained::from_raw(list.cast()) }
}

pub(crate) fn app_window(id: u32) -> Option<ListedWindow> {
    entries(THIS_WINDOW, id)?
        .iter()
        .filter(|entry| number(entry, "kCGWindowIsOnscreen").is_some_and(|on| on != 0.0))
        .filter_map(|entry| listed(&entry))
        .find(|window| window.id == id)
}

pub(crate) fn app_windows() -> Vec<ListedWindow> {
    let list = entries(ON_SCREEN_ONLY | EXCLUDE_DESKTOP, NO_WINDOW);
    list.map(|list| list.iter().filter_map(|entry| listed(&entry)).collect())
        .unwrap_or_default()
}

pub(crate) fn window_number(app: &AppHandle, label: &'static str) -> Option<u32> {
    let owner = app.clone();
    on_main(app, move |_| {
        let handle = owner.get_webview_window(label)?.ns_window().ok()?;
        let window = unsafe { handle.cast::<NSWindow>().as_ref() }?;
        u32::try_from(window.windowNumber())
            .ok()
            .filter(|id| *id > 0)
    })
    .flatten()
}
