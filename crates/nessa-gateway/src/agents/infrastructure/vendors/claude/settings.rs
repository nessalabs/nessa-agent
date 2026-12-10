use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

use serde_json::{Map, Value};

const SETTINGS_FILE: &str = "settings.json";
const MAX_SETTINGS_BYTES: u64 = 1024 * 1024;
const SESSION_KEYS: [&str; 5] = [
    "modelOverrides",
    "awsAuthRefresh",
    "awsCredentialExport",
    "gcpAuthRefresh",
    "apiKeyHelper",
];

#[derive(Clone, Default, PartialEq, Eq)]
pub struct ClaudeUserSettings {
    pub env: BTreeMap<String, String>,
    pub session: Map<String, Value>,
}

impl std::fmt::Debug for ClaudeUserSettings {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ClaudeUserSettings")
            .field("env", &self.env.keys().collect::<Vec<_>>())
            .field("session", &self.session.keys().collect::<Vec<_>>())
            .finish()
    }
}

pub fn user_settings(config_directory: &Path) -> ClaudeUserSettings {
    read(&config_directory.join(SETTINGS_FILE))
        .map(|value| from_value(&value))
        .unwrap_or_default()
}

fn read(path: &Path) -> Option<Value> {
    let file = std::fs::File::open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut text = String::new();
    file.take(MAX_SETTINGS_BYTES + 1)
        .read_to_string(&mut text)
        .ok()?;
    if text.len() as u64 > MAX_SETTINGS_BYTES {
        return None;
    }
    serde_json::from_str(&text).ok()
}

pub(crate) fn from_value(value: &Value) -> ClaudeUserSettings {
    let Some(settings) = value.as_object() else {
        return ClaudeUserSettings::default();
    };
    let env = settings
        .get("env")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(name, value)| Some((name.clone(), text(value)?)))
        .collect();
    let session = SESSION_KEYS
        .iter()
        .filter_map(|key| {
            let value = settings.get(*key)?;
            accepted(key, value).then(|| ((*key).to_owned(), value.clone()))
        })
        .collect();
    ClaudeUserSettings { env, session }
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
