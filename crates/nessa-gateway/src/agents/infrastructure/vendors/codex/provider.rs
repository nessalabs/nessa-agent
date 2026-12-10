use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

use nessa_protocol::agents::AgentId;
use toml_edit::{DocumentMut, Item};

use crate::agents::application::ProbeFailure;

const CONFIG_FILE: &str = "config.toml";
const CONFIG_FOLDER: &str = ".codex";
const MAX_CONFIG_BYTES: u64 = 1024 * 1024;
const OPENAI: &str = "openai";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CustomProvider {
    pub(crate) id: String,
    pub(crate) env_key: Option<String>,
}

impl CustomProvider {
    pub(crate) fn usable(&self, environment: &BTreeMap<OsString, OsString>) -> bool {
        self.env_key.as_deref().is_none_or(|key| {
            environment
                .get(OsStr::new(key))
                .is_some_and(|value| !value.is_empty())
        })
    }
}

pub(crate) fn account_folder(process: &BTreeMap<OsString, OsString>) -> Option<PathBuf> {
    let variable = AgentId::CODEX.descriptor().launch.account_home?;
    crate::agents::infrastructure::credentials::config_directory_in(
        |name| process.get(OsStr::new(name)).cloned(),
        variable,
        CONFIG_FOLDER,
    )
}

pub(crate) fn selected(
    process: &BTreeMap<OsString, OsString>,
) -> Result<Option<CustomProvider>, ProbeFailure> {
    let Some(folder) = account_folder(process) else {
        return Ok(None);
    };
    Ok(read(&folder.join(CONFIG_FILE))?.and_then(|text| from_config(&text)))
}

pub(crate) fn credentials(
    process: &BTreeMap<OsString, OsString>,
    lookup: impl Fn(&str) -> Option<OsString>,
) -> BTreeMap<OsString, OsString> {
    selected(process)
        .ok()
        .flatten()
        .and_then(|provider| provider.env_key)
        .filter(|key| !is_launch_variable(key))
        .and_then(|key| lookup(&key).map(|value| (OsString::from(key), value)))
        .into_iter()
        .collect()
}

fn is_launch_variable(key: &str) -> bool {
    let launch = &AgentId::CODEX.descriptor().launch;
    key == "PATH"
        || key == "HOME"
        || launch.account_home == Some(key)
        || launch.inherited_environment.contains(&key)
        || launch
            .bundled
            .as_ref()
            .is_some_and(|adapter| adapter.executable_variable == key)
}

fn read(path: &Path) -> Result<Option<String>, ProbeFailure> {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(ProbeFailure::Unanswered),
    };
    let metadata = file.metadata().map_err(|_| ProbeFailure::Unanswered)?;
    if !metadata.is_file() {
        return Ok(None);
    }
    let mut text = String::new();
    file.take(MAX_CONFIG_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|_| ProbeFailure::Unanswered)?;
    if text.len() as u64 > MAX_CONFIG_BYTES {
        return Err(ProbeFailure::Unanswered);
    }
    Ok(Some(text))
}

pub(crate) fn from_config(text: &str) -> Option<CustomProvider> {
    let config = text.parse::<DocumentMut>().ok()?;
    let profile = config
        .get("profile")
        .and_then(Item::as_str)
        .and_then(|name| config.get("profiles")?.get(name));
    let id = profile
        .and_then(|profile| profile.get("model_provider"))
        .or_else(|| config.get("model_provider"))
        .and_then(Item::as_str)?;
    if id == OPENAI {
        return None;
    }
    let entry = config.get("model_providers")?.get(id)?;
    if entry.get("requires_openai_auth").and_then(Item::as_bool) == Some(true) {
        return None;
    }
    Some(CustomProvider {
        id: id.to_owned(),
        env_key: entry
            .get("env_key")
            .and_then(Item::as_str)
            .map(str::to_owned),
    })
}

#[cfg(test)]
#[path = "../../../../../tests/agents/codex_provider.rs"]
mod tests;
