use super::{permission, permissions, read, settings_url};
use nessa_permission_grant_core::samples;

#[test]
fn spec_permgrant_007_the_bundled_catalog_reads() {
    assert!(!permissions().is_empty());
    assert_eq!(
        permission("screen-recording"),
        Some(samples::SCREEN_RECORDING)
    );
    assert_eq!(permission("accessibility"), Some(samples::ACCESSIBILITY));
    assert_eq!(permission("microphone"), Some(samples::MICROPHONE));
    assert_eq!(permission("messages"), Some(samples::MESSAGES));
    assert_eq!(permission("camera"), None);
    assert_eq!(
        settings_url(samples::SCREEN_RECORDING),
        "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"
    );
}

#[test]
fn spec_permgrant_007_one_entry_adds_a_permission() {
    let added = read(
        r#"{"permissions": [{"id": "input-monitoring", "allowedBy": "dragging", "settingsPane": "Privacy_ListenEvent",
        "takesEffect": "immediately", "probe": "accessibility", "name": "Input Monitoring",
        "granted": "Nessa can see your keys"}]}"#,
    )
    .unwrap();
    assert_eq!(added.len(), 1);
    assert_eq!(added[0].id(), "input-monitoring");
    assert_eq!(
        settings_url(added[0]),
        "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent"
    );
}

#[test]
fn spec_permgrant_007_a_bad_entry_is_refused() {
    let twice = r#"{"permissions": [
        {"id": "a", "allowedBy": "dragging", "settingsPane": "Privacy_A", "takesEffect": "immediately", "probe": "accessibility"},
        {"id": "a", "allowedBy": "dragging", "settingsPane": "Privacy_B", "takesEffect": "immediately", "probe": "accessibility"}]}"#;
    assert!(read(twice).unwrap_err().contains("twice"));
    let not_privacy = r#"{"permissions": [
        {"id": "a", "allowedBy": "dragging", "settingsPane": "General", "takesEffect": "immediately", "probe": "accessibility"}]}"#;
    assert!(read(not_privacy).unwrap_err().contains("Privacy_"));
    let unknown_probe = r#"{"permissions": [
        {"id": "a", "allowedBy": "dragging", "settingsPane": "Privacy_A", "takesEffect": "immediately", "probe": "camera"}]}"#;
    assert!(read(unknown_probe).is_err());
    let unknown_way = r#"{"permissions": [
        {"id": "a", "allowedBy": "asking nicely", "settingsPane": "Privacy_A", "takesEffect": "immediately", "probe": "accessibility"}]}"#;
    assert!(read(unknown_way).is_err());
}
