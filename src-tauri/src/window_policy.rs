use tauri::WebviewWindow;

use crate::desktop_window::DESKTOP_WINDOW;
use crate::panel::{MAIN_WINDOW, SETUP_WINDOW};

pub(crate) const PERMISSION_GUIDE_WINDOW: &str = "permission-guide";
pub(crate) const PERMISSION_TARGET_WINDOW: &str = "permission-target";

/// The bundled conversation windows (`main` panel and `desktop` workspace).
pub(crate) const CONVERSATION_WINDOWS: &[&str] = &[MAIN_WINDOW, DESKTOP_WINDOW];

/// The bundled shell windows (`main`, `desktop`, and `setup`), excluding
/// restricted surfaces (`output-*`, `call`, `permission-guide`, `permission-target`).
pub(crate) const SHELL_WINDOWS: &[&str] = &[MAIN_WINDOW, DESKTOP_WINDOW, SETUP_WINDOW];

/// Desktop workspace window only (`desktop`).
pub(crate) const DESKTOP_ONLY: &[&str] = &[DESKTOP_WINDOW];

/// Floating panel window only (`main`).
pub(crate) const MAIN_ONLY: &[&str] = &[MAIN_WINDOW];

/// Setup / onboarding window only (`setup`).
pub(crate) const SETUP_ONLY: &[&str] = &[SETUP_WINDOW];

/// Desktop workspace and setup windows (`desktop`, `setup`).
pub(crate) const DESKTOP_AND_SETUP_WINDOWS: &[&str] = &[DESKTOP_WINDOW, SETUP_WINDOW];

/// Permission guide card window only (`permission-guide`).
pub(crate) const PERMISSION_GUIDE_ONLY: &[&str] = &[PERMISSION_GUIDE_WINDOW];

/// Windows that may close an active permission guide (`desktop`, `permission-guide`).
pub(crate) const PERMISSION_GUIDE_AND_DESKTOP: &[&str] = &[DESKTOP_WINDOW, PERMISSION_GUIDE_WINDOW];

/// Windows that render the permission guide view (`permission-guide`, `permission-target`).
pub(crate) const PERMISSION_SURFACES: &[&str] =
    &[PERMISSION_GUIDE_WINDOW, PERMISSION_TARGET_WINDOW];

/// Verifies that a window label is in `allowed`.
///
/// Tauri v2 capability JSONs only gate plugin commands; custom `#[tauri::command]`
/// handlers must enforce window-class authorization explicitly so restricted
/// windows (`output-*`, `call`, `permission-guide`, `permission-target`, `setup`)
/// cannot invoke privileged host commands.
pub(crate) fn allow_window_label(label: &str, allowed: &[&str]) -> Result<(), String> {
    if allowed.contains(&label) {
        Ok(())
    } else {
        Err(format!(
            "window `{label}` is not allowed to call this command"
        ))
    }
}

/// Verifies that `window.label()` is in `allowed`.
pub(crate) fn require_window_label(
    window: &WebviewWindow,
    allowed: &[&str],
) -> Result<(), String> {
    allow_window_label(window.label(), allowed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::call_pill::CALL_WINDOW;

    #[test]
    fn output_and_call_windows_are_refused_by_every_non_call_window_class() {
        let all_classes: &[&[&str]] = &[
            CONVERSATION_WINDOWS,
            SHELL_WINDOWS,
            DESKTOP_ONLY,
            MAIN_ONLY,
            SETUP_ONLY,
            DESKTOP_AND_SETUP_WINDOWS,
            PERMISSION_GUIDE_ONLY,
            PERMISSION_GUIDE_AND_DESKTOP,
            PERMISSION_SURFACES,
        ];
        for restricted in ["output-1", "output-abc", CALL_WINDOW, "unknown", ""] {
            for class in all_classes {
                assert!(
                    allow_window_label(restricted, class).is_err(),
                    "restricted window `{restricted}` must be refused by {class:?}"
                );
            }
        }
    }

    #[test]
    fn setup_and_permission_windows_cannot_reach_conversation_or_desktop_commands() {
        for restricted in [
            SETUP_WINDOW,
            PERMISSION_GUIDE_WINDOW,
            PERMISSION_TARGET_WINDOW,
            CALL_WINDOW,
            "output-0",
        ] {
            assert!(allow_window_label(restricted, CONVERSATION_WINDOWS).is_err());
            assert!(allow_window_label(restricted, DESKTOP_ONLY).is_err());
            assert!(allow_window_label(restricted, MAIN_ONLY).is_err());
        }
        assert!(allow_window_label(MAIN_WINDOW, CONVERSATION_WINDOWS).is_ok());
        assert!(allow_window_label(DESKTOP_WINDOW, CONVERSATION_WINDOWS).is_ok());
        assert!(allow_window_label(DESKTOP_WINDOW, DESKTOP_ONLY).is_ok());
        assert!(allow_window_label(MAIN_WINDOW, DESKTOP_ONLY).is_err());
        assert!(allow_window_label(SETUP_WINDOW, SETUP_ONLY).is_ok());
        assert!(allow_window_label(DESKTOP_WINDOW, SETUP_ONLY).is_err());
    }

    #[test]
    fn permission_windows_only_reach_permission_classes() {
        assert!(allow_window_label(PERMISSION_GUIDE_WINDOW, PERMISSION_GUIDE_ONLY).is_ok());
        assert!(allow_window_label(PERMISSION_TARGET_WINDOW, PERMISSION_GUIDE_ONLY).is_err());
        assert!(allow_window_label(DESKTOP_WINDOW, PERMISSION_GUIDE_ONLY).is_err());

        assert!(allow_window_label(PERMISSION_GUIDE_WINDOW, PERMISSION_SURFACES).is_ok());
        assert!(allow_window_label(PERMISSION_TARGET_WINDOW, PERMISSION_SURFACES).is_ok());
        assert!(allow_window_label(SETUP_WINDOW, PERMISSION_SURFACES).is_err());

        assert!(allow_window_label(DESKTOP_WINDOW, PERMISSION_GUIDE_AND_DESKTOP).is_ok());
        assert!(allow_window_label(PERMISSION_GUIDE_WINDOW, PERMISSION_GUIDE_AND_DESKTOP).is_ok());
        assert!(allow_window_label(MAIN_WINDOW, PERMISSION_GUIDE_AND_DESKTOP).is_err());
    }

    #[test]
    fn every_custom_tauri_command_enforces_a_window_label_guard() {
        let src_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut unguarded = Vec::new();
        scan_dir(&src_dir, &mut unguarded);
        assert!(
            unguarded.is_empty(),
            "custom #[tauri::command] handlers missing a window label guard:\n{}",
            unguarded.join("\n")
        );
    }

    fn scan_dir(dir: &std::path::Path, unguarded: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                scan_dir(&path, unguarded);
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                check_file(&path, unguarded);
            }
        }
    }

    fn check_file(path: &std::path::Path, unguarded: &mut Vec<String>) {
        let Ok(source) = std::fs::read_to_string(path) else {
            return;
        };
        let lines: Vec<&str> = source.lines().collect();
        for (index, line) in lines.iter().enumerate() {
            if !line.trim_start().starts_with("#[tauri::command") {
                continue;
            }
            let mut fn_line = index + 1;
            while fn_line < lines.len() && !lines[fn_line].contains("fn ") {
                fn_line += 1;
            }
            if fn_line >= lines.len() {
                continue;
            }
            let mut depth: i32 = 0;
            let mut started = false;
            let mut body = String::new();
            for candidate in &lines[fn_line..lines.len().min(fn_line + 60)] {
                body.push_str(candidate);
                body.push('\n');
                for ch in candidate.chars() {
                    if ch == '{' {
                        depth += 1;
                        started = true;
                    } else if ch == '}' {
                        depth -= 1;
                    }
                }
                if started && depth <= 0 {
                    break;
                }
            }
            let guards = [
                "require_window_label(",
                "allow_window_label(",
                "window.label()",
                "only_desktop(",
                "may_speak(",
                "only(&window",
                "desktop(&window",
                "install_offer(&window",
                "ready(&window",
                "admit(",
                "bundled_window(",
                "may_open_app(",
                "may_zoom(",
                "allowed_window(",
            ];
            let has_window = body.contains("WebviewWindow");
            let has_guard = guards.iter().any(|marker| body.contains(marker));
            if !(has_window && has_guard) {
                unguarded.push(format!("{}:{}", path.display(), fn_line + 1));
            }
        }
    }
}
