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
    MessagesHelper,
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
                    CatalogProbe::MessagesHelper => Probe::MessagesHelper,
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
#[path = "../../../tests/permission_grant/catalog.rs"]
mod tests;
