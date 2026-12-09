//! The native macOS application menu.
//!
//! Tauri's default macOS menu binds `⌘W` to `PredefinedMenuItem::close_window`,
//! which AppKit handles before any webview sees a keydown event and therefore
//! dismisses the whole desktop window instead of closing the active tab. In
//! addition, when an embedded browser's native child `WKWebView` holds
//! keyboard focus, `⌘T`, `⌘L`, and `⌘W` never reach the parent shell webview.
//! Owning those shortcuts in the app menu solves both: AppKit routes them here
//! regardless of which child webview is first responder, we return first
//! responder to the shell webview, and we forward the shortcut to the focused
//! window's single key-binding owner.

use crate::host::{self, MenuShortcut};

#[cfg(target_os = "macos")]
use crate::{desktop_window, panel};
#[cfg(target_os = "macos")]
use tauri::{
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu},
    AppHandle, Emitter, Manager, WebviewWindow, Wry,
};

pub const NEW_TAB: &str = "menu.new-tab";
pub const FOCUS_ADDRESS: &str = "menu.focus-address";
pub const CLOSE_TAB: &str = "menu.close-tab";
pub const CLOSE_WINDOW: &str = "menu.close-window";

const NEW_TAB_SHORTCUT: MenuShortcut = MenuShortcut {
    code: "KeyT",
    key: "t",
};
const FOCUS_ADDRESS_SHORTCUT: MenuShortcut = MenuShortcut {
    code: "KeyL",
    key: "l",
};
const CLOSE_TAB_SHORTCUT: MenuShortcut = MenuShortcut {
    code: "KeyW",
    key: "w",
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    Shortcut(MenuShortcut),
    CloseWindow,
}

impl MenuAction {
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            NEW_TAB => Some(Self::Shortcut(NEW_TAB_SHORTCUT)),
            FOCUS_ADDRESS => Some(Self::Shortcut(FOCUS_ADDRESS_SHORTCUT)),
            CLOSE_TAB => Some(Self::Shortcut(CLOSE_TAB_SHORTCUT)),
            CLOSE_WINDOW => Some(Self::CloseWindow),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dispatch {
    Forward(MenuShortcut),
    CloseWindow,
    Ignore,
}

pub fn route(window_label: &str, action: MenuAction) -> Dispatch {
    match action {
        MenuAction::CloseWindow => Dispatch::CloseWindow,
        MenuAction::Shortcut(shortcut) => {
            if matches!(
                window_label,
                crate::desktop_window::DESKTOP_WINDOW | crate::panel::MAIN_WINDOW
            ) {
                Dispatch::Forward(shortcut)
            } else if shortcut == CLOSE_TAB_SHORTCUT {
                Dispatch::CloseWindow
            } else {
                Dispatch::Ignore
            }
        }
    }
}

#[cfg(target_os = "macos")]
pub fn build(app: &AppHandle<Wry>) -> tauri::Result<Menu<Wry>> {
    let name = app.package_info().name.clone();
    let app_menu = Submenu::with_items(
        app,
        &name,
        true,
        &[
            &PredefinedMenuItem::about(app, None, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::services(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, None)?,
            &PredefinedMenuItem::hide_others(app, None)?,
            &PredefinedMenuItem::show_all(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::quit(app, None)?,
        ],
    )?;

    let new_tab = MenuItem::with_id(app, NEW_TAB, "New Tab", true, Some("CmdOrCtrl+T"))?;
    let focus_address = MenuItem::with_id(
        app,
        FOCUS_ADDRESS,
        "Open Location",
        true,
        Some("CmdOrCtrl+L"),
    )?;
    let close_tab = MenuItem::with_id(app, CLOSE_TAB, "Close Tab", true, Some("CmdOrCtrl+W"))?;
    let close_window = MenuItem::with_id(
        app,
        CLOSE_WINDOW,
        "Close Window",
        true,
        Some("CmdOrCtrl+Shift+W"),
    )?;
    let file_menu = Submenu::with_items(
        app,
        "File",
        true,
        &[
            &new_tab,
            &focus_address,
            &PredefinedMenuItem::separator(app)?,
            &close_tab,
            &close_window,
        ],
    )?;

    let edit_menu = Submenu::with_items(
        app,
        "Edit",
        true,
        &[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
        ],
    )?;

    let view_menu = Submenu::with_items(
        app,
        "View",
        true,
        &[&PredefinedMenuItem::fullscreen(app, None)?],
    )?;

    let window_menu = Submenu::with_items(
        app,
        "Window",
        true,
        &[
            &PredefinedMenuItem::minimize(app, None)?,
            &PredefinedMenuItem::maximize(app, None)?,
        ],
    )?;

    Menu::with_items(
        app,
        &[&app_menu, &file_menu, &edit_menu, &view_menu, &window_menu],
    )
}

#[cfg(target_os = "macos")]
fn focus_shell_webview(window: &WebviewWindow<Wry>) {
    let _ = window.with_webview(|webview| {
        use objc2_app_kit::{NSResponder, NSWindow};
        unsafe {
            let ns_window = &*(webview.ns_window() as *const NSWindow);
            let responder = &*(webview.inner() as *const NSResponder);
            ns_window.makeFirstResponder(Some(responder));
        }
    });
}

#[cfg(target_os = "macos")]
pub fn handle(app: &AppHandle<Wry>, event: MenuEvent) {
    let Some(action) = MenuAction::from_id(event.id().as_ref()) else {
        return;
    };
    let Some(window) = app
        .webview_windows()
        .into_values()
        .find(|candidate| candidate.is_focused().unwrap_or(false))
    else {
        return;
    };
    match route(window.label(), action) {
        Dispatch::Forward(shortcut) => {
            if matches!(
                window.label(),
                desktop_window::DESKTOP_WINDOW | panel::MAIN_WINDOW
            ) {
                focus_shell_webview(&window);
            }
            let _ = app.emit_to(window.label(), host::MENU_SHORTCUT, shortcut);
        }
        Dispatch::CloseWindow => {
            let _ = window.close();
        }
        Dispatch::Ignore => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_known_menu_ids_and_ignores_others() {
        assert_eq!(
            MenuAction::from_id(NEW_TAB),
            Some(MenuAction::Shortcut(NEW_TAB_SHORTCUT))
        );
        assert_eq!(
            MenuAction::from_id(FOCUS_ADDRESS),
            Some(MenuAction::Shortcut(FOCUS_ADDRESS_SHORTCUT))
        );
        assert_eq!(
            MenuAction::from_id(CLOSE_TAB),
            Some(MenuAction::Shortcut(CLOSE_TAB_SHORTCUT))
        );
        assert_eq!(
            MenuAction::from_id(CLOSE_WINDOW),
            Some(MenuAction::CloseWindow)
        );
        assert_eq!(MenuAction::from_id("tray.quit"), None);
    }

    #[test]
    fn forwards_tab_shortcuts_to_desktop_and_panel_and_closes_other_windows_on_cmd_w() {
        for label in [
            crate::desktop_window::DESKTOP_WINDOW,
            crate::panel::MAIN_WINDOW,
        ] {
            assert_eq!(
                route(label, MenuAction::Shortcut(NEW_TAB_SHORTCUT)),
                Dispatch::Forward(NEW_TAB_SHORTCUT)
            );
            assert_eq!(
                route(label, MenuAction::Shortcut(FOCUS_ADDRESS_SHORTCUT)),
                Dispatch::Forward(FOCUS_ADDRESS_SHORTCUT)
            );
            assert_eq!(
                route(label, MenuAction::Shortcut(CLOSE_TAB_SHORTCUT)),
                Dispatch::Forward(CLOSE_TAB_SHORTCUT)
            );
            assert_eq!(route(label, MenuAction::CloseWindow), Dispatch::CloseWindow);
        }

        for label in [crate::panel::SETUP_WINDOW, crate::call_pill::CALL_WINDOW] {
            assert_eq!(
                route(label, MenuAction::Shortcut(CLOSE_TAB_SHORTCUT)),
                Dispatch::CloseWindow
            );
            assert_eq!(
                route(label, MenuAction::Shortcut(NEW_TAB_SHORTCUT)),
                Dispatch::Ignore
            );
            assert_eq!(
                route(label, MenuAction::Shortcut(FOCUS_ADDRESS_SHORTCUT)),
                Dispatch::Ignore
            );
            assert_eq!(route(label, MenuAction::CloseWindow), Dispatch::CloseWindow);
        }
    }
}
