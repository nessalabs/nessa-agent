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
            "only_desktop(",
            "may_speak(",
            "may_use(&window",
            "only(&window",
            "desktop(&window",
            "install_offer(&window",
            "ready(&window",
            "admit(",
            "bundled_window(",
            "may_open_app(",
            "may_zoom(",
            "allowed_window(",
            "load_for(window.label()",
            "request(window.label()",
            "GatewayReader::of_window(window.label()",
        ];
        let compact: String = body.chars().filter(|ch| !ch.is_whitespace()).collect();
        let has_window = body.contains("WebviewWindow");
        let has_guard = guards.iter().any(|marker| compact.contains(marker));
        if !(has_window && has_guard) {
            unguarded.push(format!("{}:{}", path.display(), fn_line + 1));
        }
    }
}
