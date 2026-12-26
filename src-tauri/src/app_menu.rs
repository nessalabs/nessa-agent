//! The native macOS application menu.

#[cfg(target_os = "macos")]
use crate::host;
use crate::host::MenuShortcut;

#[cfg(target_os = "macos")]
use tauri::{
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu},
    AppHandle, Emitter, Manager, WebviewWindow, Wry,
};

pub const NEW_TAB: &str = "menu.new-tab";
pub const FOCUS_ADDRESS: &str = "menu.focus-address";
pub const BOOKMARK_PAGE: &str = "menu.bookmark-page";
pub const CLOSE_TAB: &str = "menu.close-tab";
pub const CLOSE_WINDOW: &str = "menu.close-window";

const NEW_TAB_SHORTCUT: MenuShortcut = MenuShortcut {
    code: "KeyT",
    key: "t",
    shift: false,
};
const FOCUS_ADDRESS_SHORTCUT: MenuShortcut = MenuShortcut {
    code: "KeyL",
    key: "l",
    shift: false,
};
const BOOKMARK_PAGE_SHORTCUT: MenuShortcut = MenuShortcut {
    code: "KeyB",
    key: "B",
    shift: true,
};
const CLOSE_TAB_SHORTCUT: MenuShortcut = MenuShortcut {
    code: "KeyW",
    key: "w",
    shift: false,
};

const fn go_to_tab(
    id: &'static str,
    code: &'static str,
    key: &'static str,
) -> (&'static str, MenuShortcut) {
    (
        id,
        MenuShortcut {
            code,
            key,
            shift: false,
        },
    )
}

const GO_TO_TAB: [(&str, MenuShortcut); 9] = [
    go_to_tab("menu.go-to-tab-1", "Digit1", "1"),
    go_to_tab("menu.go-to-tab-2", "Digit2", "2"),
    go_to_tab("menu.go-to-tab-3", "Digit3", "3"),
    go_to_tab("menu.go-to-tab-4", "Digit4", "4"),
    go_to_tab("menu.go-to-tab-5", "Digit5", "5"),
    go_to_tab("menu.go-to-tab-6", "Digit6", "6"),
    go_to_tab("menu.go-to-tab-7", "Digit7", "7"),
    go_to_tab("menu.go-to-tab-8", "Digit8", "8"),
    go_to_tab("menu.go-to-tab-9", "Digit9", "9"),
];

#[cfg(any(target_os = "macos", test))]
fn takes_keyboard(shortcut: MenuShortcut) -> bool {
    !GO_TO_TAB.iter().any(|(_, tab)| *tab == shortcut)
}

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
            BOOKMARK_PAGE => Some(Self::Shortcut(BOOKMARK_PAGE_SHORTCUT)),
            CLOSE_TAB => Some(Self::Shortcut(CLOSE_TAB_SHORTCUT)),
            CLOSE_WINDOW => Some(Self::CloseWindow),
            _ => GO_TO_TAB
                .iter()
                .find(|(tab, _)| *tab == id)
                .map(|(_, shortcut)| Self::Shortcut(*shortcut)),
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
    let bookmark_page = MenuItem::with_id(
        app,
        BOOKMARK_PAGE,
        "Bookmark This Page",
        true,
        Some("CmdOrCtrl+Shift+B"),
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
            &bookmark_page,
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

    let go_to_tab = Submenu::new(app, "Go to Tab", true)?;
    for (id, shortcut) in GO_TO_TAB {
        go_to_tab.append(&MenuItem::with_id(
            app,
            id,
            format!("Tab {}", shortcut.key),
            true,
            Some(format!("CmdOrCtrl+{}", shortcut.key)),
        )?)?;
    }

    let window_menu = Submenu::with_items(
        app,
        "Window",
        true,
        &[
            &PredefinedMenuItem::minimize(app, None)?,
            &PredefinedMenuItem::maximize(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &go_to_tab,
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
        let (ns_window, responder) = unsafe {
            (
                webview.ns_window().cast::<NSWindow>().as_ref(),
                webview.inner().cast::<NSResponder>().as_ref(),
            )
        };
        if let (Some(ns_window), Some(responder)) = (ns_window, responder) {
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
            if takes_keyboard(shortcut) {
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
            MenuAction::from_id(BOOKMARK_PAGE),
            Some(MenuAction::Shortcut(BOOKMARK_PAGE_SHORTCUT))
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
    fn the_nine_tab_items_forward_their_own_digit_to_the_windows_with_tabs() {
        for number in 1..=9 {
            let action = MenuAction::from_id(&format!("menu.go-to-tab-{number}"))
                .unwrap_or_else(|| panic!("Tab {number} has no action"));
            let MenuAction::Shortcut(shortcut) = action else {
                panic!("Tab {number} closes a window");
            };
            assert_eq!(shortcut.code, format!("Digit{number}"));
            assert_eq!(shortcut.key, number.to_string());
            assert!(!takes_keyboard(shortcut));
            for label in [
                crate::desktop_window::DESKTOP_WINDOW,
                crate::panel::MAIN_WINDOW,
            ] {
                assert_eq!(route(label, action), Dispatch::Forward(shortcut));
            }
            assert_eq!(route(crate::panel::SETUP_WINDOW, action), Dispatch::Ignore);
        }
        for shortcut in [
            NEW_TAB_SHORTCUT,
            FOCUS_ADDRESS_SHORTCUT,
            BOOKMARK_PAGE_SHORTCUT,
            CLOSE_TAB_SHORTCUT,
        ] {
            assert!(takes_keyboard(shortcut));
        }
        assert_eq!(MenuAction::from_id("menu.go-to-tab-0"), None);
        assert_eq!(MenuAction::from_id("menu.go-to-tab-10"), None);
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
                route(label, MenuAction::Shortcut(BOOKMARK_PAGE_SHORTCUT)),
                Dispatch::Forward(BOOKMARK_PAGE_SHORTCUT)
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
