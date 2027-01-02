use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::composition::ShellDeps;
use crate::settings::storage::{self, Storage};

const DEFAULTS_JSON: &str = include_str!("../../protocol/defaults/shortcuts.v1.json");

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutsDocument {
    pub version: i64,
    pub bindings: Vec<ShortcutBinding>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutBinding {
    pub keys: String,
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<serde_json::Value>,
    pub scope: String,
    pub surface: String,
}

fn defaults() -> ShortcutsDocument {
    serde_json::from_str(DEFAULTS_JSON).expect("bundled shortcuts.v1.json must parse")
}

pub trait ShortcutStore: Send + Sync {
    fn load(&self) -> ShortcutsDocument;
}

pub struct ShortcutsFile {
    path: Option<PathBuf>,
    storage: Arc<dyn Storage>,
}

impl ShortcutsFile {
    pub fn at(config_root: Option<PathBuf>) -> Self {
        Self {
            storage: Arc::new(
                config_root
                    .as_deref()
                    .map(storage::FileStorage::repairing)
                    .unwrap_or_default(),
            ),
            path: config_root.map(|root| root.join("shortcuts.json")),
        }
    }
}

impl ShortcutStore for ShortcutsFile {
    fn load(&self) -> ShortcutsDocument {
        match &self.path {
            Some(path) => load_from(&*self.storage, path),
            None => defaults(),
        }
    }
}

fn load_from(storage: &dyn Storage, path: &Path) -> ShortcutsDocument {
    match storage.read(path) {
        Ok(raw) => match serde_json::from_str::<ShortcutsDocument>(&raw) {
            Ok(doc) if doc.version == 1 => doc,
            Ok(doc) => {
                crate::host_log::warn(format!(
                    "{} is shortcuts version {}, which this build does not read; \
                     using defaults and leaving the file alone",
                    path.display(),
                    doc.version
                ));
                defaults()
            }
            Err(error) => {
                crate::host_log::warn(format!(
                    "{} is not valid shortcuts: {error}",
                    path.display()
                ));
                defaults()
            }
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let doc = defaults();
            write(storage, path, &doc);
            doc
        }
        Err(error) => {
            crate::host_log::warn(format!("could not read {}: {error}", path.display()));
            defaults()
        }
    }
}

fn write(storage: &dyn Storage, path: &Path, doc: &ShortcutsDocument) {
    match serde_json::to_string_pretty(doc) {
        Ok(raw) => {
            if let Err(error) = storage.write(path, format!("{raw}\n").as_bytes()) {
                crate::host_log::warn(format!(
                    "could not cache shortcuts in {}: {error}",
                    path.display()
                ));
            }
        }
        Err(error) => crate::host_log::warn(format!("could not serialise the shortcuts: {error}")),
    }
}

pub fn summon_accelerator(doc: &ShortcutsDocument) -> Option<&str> {
    doc.bindings.iter().find_map(|binding| {
        if binding.action == "panel.summon" && binding.scope == "global" {
            Some(binding.keys.as_str())
        } else {
            None
        }
    })
}

#[tauri::command(async)]
pub fn load_shortcuts(
    window: tauri::WebviewWindow,
    deps: State<'_, ShellDeps>,
) -> Result<ShortcutsDocument, String> {
    crate::window_policy::require_window_label(&window, crate::window_policy::SHELL_WINDOWS)?;
    Ok(deps.shortcuts.load())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_defaults_include_summon() {
        let doc = defaults();
        assert_eq!(doc.version, 1);
        assert_eq!(summon_accelerator(&doc), Some("CmdOrCtrl+Shift+D"));
    }
}

#[cfg(test)]
mod cache_tests {
    use super::*;
    use crate::settings::storage::MemoryStorage;

    fn cache() -> (MemoryStorage, PathBuf) {
        (
            MemoryStorage::default(),
            PathBuf::from("/config/shortcuts.json"),
        )
    }

    #[test]
    fn a_missing_cache_is_seeded_and_written() {
        let (storage, path) = cache();

        let loaded = load_from(&storage, &path);

        assert_eq!(loaded.version, 1);
        assert!(
            storage.get(&path).is_some(),
            "the defaults were not cached for the next launch"
        );
    }

    #[test]
    fn a_version_this_build_does_not_read_is_left_alone() {
        let (storage, path) = cache();
        let newer = br#"{"version":2,"shortcuts":[]}"#.to_vec();
        storage.put(&path, &newer);

        let loaded = load_from(&storage, &path);

        assert_eq!(loaded.version, 1, "this build runs on what it understands");
        assert_eq!(
            storage.get(&path),
            Some(newer),
            "a newer build's shortcuts were overwritten"
        );
    }

    #[test]
    fn a_malformed_cache_is_left_alone() {
        let (storage, path) = cache();
        let rubbish = b"{ not json".to_vec();
        storage.put(&path, &rubbish);

        let loaded = load_from(&storage, &path);

        assert_eq!(loaded.version, 1);
        assert_eq!(storage.get(&path), Some(rubbish));
    }

    #[test]
    fn a_refused_read_does_not_become_a_write() {
        let (storage, path) = cache();
        let existing = br#"{"version":1,"shortcuts":[]}"#.to_vec();
        storage.put(&path, &existing);
        *storage.read_error.lock().unwrap() = Some(io::ErrorKind::PermissionDenied);

        let loaded = load_from(&storage, &path);

        assert_eq!(loaded.version, 1, "the shortcuts still register");
        assert_eq!(
            storage.get(&path),
            Some(existing),
            "a refused read overwrote the file it could not open"
        );
    }

    #[test]
    fn a_refused_write_is_survivable() {
        let (storage, path) = cache();
        *storage.write_error.lock().unwrap() = Some(io::ErrorKind::PermissionDenied);

        let loaded = load_from(&storage, &path);

        assert_eq!(loaded.version, 1);
        assert_eq!(storage.get(&path), None, "nothing reached the disk");
    }
}
