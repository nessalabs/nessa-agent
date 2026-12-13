use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

const SETTINGS_FILE: &str = "settings.json";
pub(crate) const MODEL_VARIABLE: &str = "ANTHROPIC_MODEL";
const MAX_SETTINGS_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Default, PartialEq, Eq)]
pub struct UserSettings {
    pub env: BTreeMap<String, String>,
    pub session: Map<String, Value>,
}

impl std::fmt::Debug for UserSettings {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("UserSettings")
            .field("env", &self.env.keys().collect::<Vec<_>>())
            .field("session", &self.session.keys().collect::<Vec<_>>())
            .finish()
    }
}

pub(crate) fn account_folder(process: &BTreeMap<OsString, OsString>) -> Option<PathBuf> {
    let variable = nessa_types::agents::vendors::claude::DESCRIPTOR
        .launch
        .account_home?;
    crate::agents::infrastructure::credentials::config_directory_in(
        |name| process.get(OsStr::new(name)).cloned(),
        variable,
        super::probe::CONFIG_FOLDER,
    )
}

pub fn user_settings(config_directory: &Path) -> UserSettings {
    read(&config_directory.join(SETTINGS_FILE))
        .map(|value| from_value(&value))
        .unwrap_or_default()
}

fn read(path: &Path) -> Option<Value> {
    let text = crate::agents::infrastructure::credentials::read_capped(path, MAX_SETTINGS_BYTES)
        .ok()??;
    serde_json::from_str(&text).ok()
}

pub(crate) fn from_value(value: &Value) -> UserSettings {
    let Some(settings) = value.as_object() else {
        return UserSettings::default();
    };
    let env = settings
        .get("env")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(name, value)| Some((name.clone(), text(value)?)))
        .collect();
    let session = nessa_sdk::infrastructure::acp::sessions::PROVIDER_SESSION_KEYS
        .iter()
        .filter_map(|key| {
            let value = settings.get(*key)?;
            accepted(key, value).then(|| ((*key).to_owned(), value.clone()))
        })
        .collect();
    UserSettings { env, session }
}

fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    }
}

fn accepted(key: &str, value: &Value) -> bool {
    match key {
        "modelOverrides" => value
            .as_object()
            .is_some_and(|overrides| overrides.values().all(Value::is_string)),
        _ => value
            .as_str()
            .is_some_and(|command| !command.trim().is_empty()),
    }
}

#[cfg(test)]
#[path = "../../../../../tests/agents/claude_settings.rs"]
mod tests;
