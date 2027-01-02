use std::sync::atomic::{AtomicBool, Ordering};

use objc2::rc::Retained;
use objc2_app_kit::NSWindow;
use objc2_foundation::MainThreadMarker;

use super::traffic_lights;

pub fn hold(window: &tauri::WebviewWindow) -> Result<(), String> {
    static WATCHING: AtomicBool = AtomicBool::new(false);
    let main = MainThreadMarker::new()
        .ok_or_else(|| String::from("the traffic lights are placed on the main thread only"))?;
    let handle = window.ns_window().map_err(|error| error.to_string())?;
    // SAFETY: Tauri hands back the live window's NSWindow; retaining it keeps
    let ns_window: Retained<NSWindow> = unsafe { Retained::retain(handle.cast::<NSWindow>()) }
        .ok_or_else(|| String::from("the window has no NSWindow"))?;
    if WATCHING.swap(true, Ordering::SeqCst) {
        return traffic_lights::place(&ns_window, main);
    }
    let watched = traffic_lights::watch(ns_window, main);
    if watched.is_err() {
        WATCHING.store(false, Ordering::SeqCst);
    }
    watched
}

pub fn zoom(window: &tauri::WebviewWindow, zoom: f64) -> Result<(), String> {
    traffic_lights::set_zoom(zoom);
    let target = window.clone();
    window
        .run_on_main_thread(move || {
            if let Err(error) = place(&target) {
                crate::host_log::warn(format!("could not place the traffic lights: {error}"));
            }
        })
        .map_err(|error| error.to_string())
}

fn place(window: &tauri::WebviewWindow) -> Result<(), String> {
    let main = MainThreadMarker::new()
        .ok_or_else(|| String::from("the traffic lights are placed on the main thread only"))?;
    let handle = window.ns_window().map_err(|error| error.to_string())?;
    // SAFETY: Tauri hands back the live window's NSWindow, borrowed for this call.
    let ns_window = unsafe { &*handle.cast::<NSWindow>() };
    traffic_lights::place(ns_window, main)
}
