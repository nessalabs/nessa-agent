use tauri::AppHandle;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::panel;

pub fn register(app: &AppHandle, accelerator: &str) {
    let shortcut: Shortcut = match accelerator.parse() {
        Ok(shortcut) => shortcut,
        Err(error) => {
            eprintln!("[nessa] {accelerator:?} is not a usable shortcut: {error}");
            return;
        }
    };

    let registered = app
        .global_shortcut()
        .on_shortcut(shortcut, |app, _, event| {
            if event.state() == ShortcutState::Pressed {
                if let Some(showing) = panel::toggle(app) {
                    crate::roles::summoned(app, showing);
                }
            }
        });

    if let Err(error) = registered {
        eprintln!("[nessa] could not register {accelerator:?}: {error}");
    }
}
