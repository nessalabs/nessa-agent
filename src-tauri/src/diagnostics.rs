//! Developer diagnostics carried from a page to the terminal that started it.
//!
//! A webview owns its console, so its warnings and errors otherwise disappear
//! unless developer tools happen to be open. The page keeps writing to that
//! console and, in a debug build, mirrors those two levels through this plugin.
//! Release builds register no command for that. A failed part of the desktop
//! window is kept in `host.log` in every build.

use serde::Deserialize;
use tauri::{plugin::TauriPlugin, Runtime, WebviewWindow};

const MOST_MESSAGE_BYTES: usize = 16 * 1024;
const MOST_SOURCE_BYTES: usize = 8 * 1024;
const MOST_FAILURE_MESSAGE_BYTES: usize = 8 * 1024;

#[cfg(debug_assertions)]
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum ConsoleLevel {
    Warn,
    Error,
}

#[cfg(debug_assertions)]
impl ConsoleLevel {
    fn label(&self) -> &'static str {
        match self {
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }
}

#[cfg(debug_assertions)]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConsoleEntry {
    level: ConsoleLevel,
    message: String,
    source: String,
}

#[cfg(debug_assertions)]
#[tauri::command]
fn forward_webview_console(entry: ConsoleEntry) {
    let message = bounded(&entry.message, MOST_MESSAGE_BYTES);
    let source = bounded(&entry.source, MOST_SOURCE_BYTES);
    eprintln!(
        "[nessa:webview:{}] {message}\n{source}",
        entry.level.label()
    );
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowFailure {
    message: String,
    details: String,
}

#[tauri::command]
pub fn record_window_failure(window: WebviewWindow, failure: WindowFailure) -> Result<(), String> {
    if window.label() != crate::desktop_window::DESKTOP_WINDOW {
        return Err(format!(
            "{} may not record a window failure",
            window.label()
        ));
    }
    crate::host_log::error(failure_line(&failure));
    Ok(())
}

fn failure_line(failure: &WindowFailure) -> String {
    format!(
        "a part of the desktop window stopped working: {:?} details={:?}",
        bounded(&failure.message, MOST_FAILURE_MESSAGE_BYTES),
        bounded(&failure.details, MOST_MESSAGE_BYTES)
    )
}

/// Installs the developer-only page diagnostic command.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    let builder = tauri::plugin::Builder::new("dev-console");
    #[cfg(debug_assertions)]
    let builder = builder.invoke_handler(tauri::generate_handler![forward_webview_console]);
    builder.build()
}

fn bounded(value: &str, most_bytes: usize) -> &str {
    if value.len() <= most_bytes {
        return value;
    }
    let mut end = most_bytes;
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    &value[..end]
}

#[cfg(test)]
mod tests {
    use super::{bounded, failure_line, WindowFailure, MOST_MESSAGE_BYTES};

    #[test]
    fn terminal_fields_are_bounded_at_a_character_boundary() {
        assert_eq!(bounded("one 🐇 two", 6), "one ");
        assert_eq!(bounded("short", 6), "short");
    }

    #[test]
    fn a_window_failure_line_names_the_error_and_keeps_its_details_bounded() {
        let line = failure_line(&WindowFailure {
            message: "Cannot read properties of undefined".into(),
            details: "x".repeat(MOST_MESSAGE_BYTES + 10),
        });
        assert!(line.starts_with(
            "a part of the desktop window stopped working: \"Cannot read properties of undefined\" details=\""
        ));
        assert!(line.len() < MOST_MESSAGE_BYTES + 200);
    }

    #[test]
    fn a_window_failure_stays_on_one_log_line() {
        let line = failure_line(&WindowFailure {
            message: "one\n2026-01-01 WARN nessa: forged".into(),
            details: "stack\nat Broken".into(),
        });
        assert!(!line.contains('\n'));
    }
}
