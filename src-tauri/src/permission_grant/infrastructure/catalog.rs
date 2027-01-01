use std::collections::HashSet;
use std::sync::LazyLock;

use serde::Deserialize;

use nessa_permission_grant_core::{AllowedBy, Permission, Probe, TakesEffect};

const CATALOG_JSON: &str = include_str!("../../../../protocol/defaults/macos-permissions.json");

#[derive(Deserialize)]
struct CatalogFile {
    #[serde(borrow)]
    permissions: Vec<CatalogEntry<'static>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CatalogEntry<'a> {
    id: &'a str,
    allowed_by: CatalogAllowedBy,
    settings_pane: &'a str,
    takes_effect: CatalogTakesEffect,
    probe: CatalogProbe,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum CatalogProbe {
    ScreenCapture,
    Accessibility,
    Microphone,
    FullDiskAccess,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum CatalogAllowedBy {
    Dragging,
    Prompt,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum CatalogTakesEffect {
    Immediately,
    AfterRelaunch,
}

fn read(json: &'static str) -> Result<Vec<Permission>, String> {
    let file: CatalogFile = serde_json::from_str(json).map_err(|error| error.to_string())?;
    let mut seen = HashSet::new();
    file.permissions
        .into_iter()
        .map(|entry| {
            if !seen.insert(entry.id) {
                return Err(format!("permission {} is listed twice", entry.id));
            }
            if !entry.settings_pane.starts_with("Privacy_") {
                return Err(format!(
                    "permission {} names {}, not a Privacy_ list",
                    entry.id, entry.settings_pane
                ));
            }
            Ok(Permission::new(
                entry.id,
                entry.settings_pane,
                match entry.probe {
                    CatalogProbe::ScreenCapture => Probe::ScreenCapture,
                    CatalogProbe::Accessibility => Probe::Accessibility,
                    CatalogProbe::Microphone => Probe::Microphone,
                    CatalogProbe::FullDiskAccess => Probe::FullDiskAccess,
                },
                match entry.allowed_by {
                    CatalogAllowedBy::Dragging => AllowedBy::Dragging,
                    CatalogAllowedBy::Prompt => AllowedBy::Prompt,
                },
                match entry.takes_effect {
                    CatalogTakesEffect::Immediately => TakesEffect::Immediately,
                    CatalogTakesEffect::AfterRelaunch => TakesEffect::AfterRelaunch,
                },
            ))
        })
        .collect()
}

static CATALOG: LazyLock<Vec<Permission>> = LazyLock::new(|| {
    read(CATALOG_JSON).unwrap_or_else(|error| panic!("bundled macos-permissions.json: {error}"))
});

#[cfg(any(target_os = "macos", test))]
pub(crate) fn settings_url(permission: Permission) -> String {
    format!(
        "x-apple.systempreferences:com.apple.preference.security?{}",
        permission.settings_pane()
    )
}

pub(crate) fn permission(id: &str) -> Option<Permission> {
    CATALOG
        .iter()
        .copied()
        .find(|permission| permission.id() == id)
}

#[cfg(test)]
pub(crate) fn permissions() -> &'static [Permission] {
    &CATALOG
}

#[cfg(test)]
mod tests {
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
}
