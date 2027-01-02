use serde::Deserialize;
use tauri::{plugin::TauriPlugin, Runtime, WebviewWindow};

const MOST_MESSAGE_BYTES: usize = 16 * 1024;
const MOST_SOURCE_BYTES: usize = 8 * 1024;
const OUTPUT_WINDOWS: &str = "output-";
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
#[allow(clippy::print_stderr)]
#[tauri::command]
fn forward_webview_console<R: Runtime>(
    window: tauri::WebviewWindow<R>,
    entry: ConsoleEntry,
) -> Result<(), String> {
    crate::window_policy::allow_window_label(window.label(), crate::window_policy::SHELL_WINDOWS)?;
    let message = bounded(&entry.message, MOST_MESSAGE_BYTES);
    let source = bounded(&entry.source, MOST_SOURCE_BYTES);
    eprintln!(
        "[nessa:webview:{}] {message}\n{source}",
        entry.level.label()
    );
    Ok(())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowFailure {
    message: String,
    details: String,
}

#[tauri::command]
pub fn record_window_failure(window: WebviewWindow, failure: WindowFailure) -> Result<(), String> {
    let name = name_of(window.label())
        .ok_or_else(|| format!("{} may not record a window failure", window.label()))?;
    crate::host_log::error(failure_line(name, &failure));
    Ok(())
}

fn name_of(label: &str) -> Option<&'static str> {
    match label {
        crate::desktop_window::DESKTOP_WINDOW => Some("desktop"),
        crate::panel::MAIN_WINDOW => Some("panel"),
        crate::panel::SETUP_WINDOW => Some("setup"),
        crate::call_pill::CALL_WINDOW => Some("call"),
        crate::ask::infrastructure::ASK_WINDOW => Some("ask"),
        crate::card::infrastructure::CARD_WINDOW => Some("card"),
        crate::permission_grant::infrastructure::GUIDE_LABEL => Some("permission guide"),
        crate::permission_grant::infrastructure::TARGET_LABEL => Some("permission target"),
        label if label.starts_with(OUTPUT_WINDOWS) => Some("output"),
        _ => None,
    }
}

fn failure_line(window: &str, failure: &WindowFailure) -> String {
    format!(
        "an error in the {window} window was not handled: {:?} at={:?}",
        bounded(&failure.message, MOST_FAILURE_MESSAGE_BYTES),
        bounded(&failure.details, MOST_MESSAGE_BYTES)
    )
}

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
    use super::{bounded, failure_line, name_of, WindowFailure, MOST_MESSAGE_BYTES};

    #[test]
    fn terminal_fields_are_bounded_at_a_character_boundary() {
        assert_eq!(bounded("one 🐇 two", 6), "one ");
        assert_eq!(bounded("short", 6), "short");
    }

    #[test]
    fn a_window_failure_line_names_the_error_and_keeps_its_details_bounded() {
        let line = failure_line(
            "desktop",
            &WindowFailure {
                message: "TypeError".into(),
                details: "x".repeat(MOST_MESSAGE_BYTES + 10),
            },
        );
        assert!(
            line.starts_with("an error in the desktop window was not handled: \"TypeError\" at=\"")
        );
        assert!(line.len() < MOST_MESSAGE_BYTES + 200);
    }

    #[test]
    fn a_window_failure_stays_on_one_log_line() {
        let line = failure_line(
            "desktop",
            &WindowFailure {
                message: "one\n2026-01-01 WARN nessa: forged".into(),
                details: "stack\nat Broken".into(),
            },
        );
        assert!(!line.contains('\n'));
    }

    #[test]
    fn spec_hostlog_002_every_window_with_a_page_of_ours_may_tell_and_no_other() {
        let mut told = Vec::new();
        for config in [
            include_str!("../tauri.conf.json"),
            include_str!("../panel/tauri.conf.json"),
        ] {
            let config: serde_json::Value = serde_json::from_str(config).unwrap();
            for window in config["app"]["windows"].as_array().unwrap() {
                told.push(window["label"].as_str().unwrap().to_owned());
            }
        }
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/capabilities");
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|kind| kind != "json") {
                continue;
            }
            let capability = std::fs::read_to_string(path).unwrap();
            let capability: serde_json::Value = serde_json::from_str(&capability).unwrap();
            for window in capability["windows"].as_array().unwrap() {
                told.push(window.as_str().unwrap().replace('*', "1"));
            }
        }
        for label in told {
            assert!(name_of(&label).is_some(), "{label} is not heard");
        }
        assert_eq!(name_of("preview-1"), None);
    }
}
