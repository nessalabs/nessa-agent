use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

use toml_edit::{DocumentMut, Item};

use crate::agents::application::ProbeFailure;
use crate::agents::infrastructure::credentials;

pub(super) const CONFIG_FOLDER: &str = ".codex";
const CONFIG_FILE: &str = "config.toml";
const MAX_CONFIG_BYTES: u64 = 1024 * 1024;
const OPENAI: &str = "openai";
const NESSA_PREFIX: &str = "NESSA_";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CustomProvider {
    pub(crate) id: String,
    pub(crate) env_key: Option<String>,
}

impl CustomProvider {
    pub(crate) fn usable(&self, environment: &BTreeMap<OsString, OsString>) -> bool {
        match self.env_key.as_deref() {
            None => true,
            Some(key) => {
                (!reserved(key) || is_own_credential(key))
                    && environment
                        .get(OsStr::new(key))
                        .is_some_and(|value| !value.is_empty())
            }
        }
    }
}

pub(crate) fn account_folder(process: &BTreeMap<OsString, OsString>) -> Option<PathBuf> {
    let variable = nessa_types::agents::vendors::codex::DESCRIPTOR
        .launch
        .account_home?;
    credentials::config_directory_in(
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
    Ok(
        credentials::read_capped(&folder.join(CONFIG_FILE), MAX_CONFIG_BYTES)?
            .and_then(|text| from_config(&text)),
    )
}

pub(crate) fn sign_in_version() -> Option<String> {
    version_in(&std::env::vars_os().collect())
}

pub(crate) fn version_in(process: &BTreeMap<OsString, OsString>) -> Option<String> {
    let custom = selected(process).ok()??;
    if !custom.usable(process) {
        return None;
    }
    let mark = credentials::file_version(&account_folder(process)?.join(CONFIG_FILE))?;
    Some(format!("{}:{mark}", custom.id))
}

pub(crate) fn credentials(
    process: &BTreeMap<OsString, OsString>,
    lookup: impl Fn(&str) -> Option<OsString>,
) -> BTreeMap<OsString, OsString> {
    selected(process)
        .ok()
        .flatten()
        .and_then(|provider| provider.env_key)
        .filter(|key| !reserved(key) && !process.contains_key(OsStr::new(key)))
        .and_then(|key| lookup(&key).map(|value| (OsString::from(key), value)))
        .into_iter()
        .collect()
}

fn is_own_credential(key: &str) -> bool {
    nessa_types::agents::vendors::codex::DESCRIPTOR
        .credential_variables()
        .any(|name| name == key)
}

fn reserved(key: &str) -> bool {
    key.starts_with(NESSA_PREFIX)
        || nessa_types::agents::vendors::descriptors().any(|descriptor| {
            let launch = &descriptor.launch;
            descriptor.credential_variables().any(|name| name == key)
                || launch.inherited_environment.contains(&key)
                || launch.login_variables.contains(&key)
                || launch.lease_login_variables.contains(&key)
                || launch.account_home == Some(key)
                || launch
                    .shell_environment
                    .iter()
                    .any(|variable| variable.name == key)
                || launch
                    .bundled
                    .as_ref()
                    .is_some_and(|adapter| adapter.executable_variable == key)
        })
}

pub(crate) fn from_config(text: &str) -> Option<CustomProvider> {
    let config = text.parse::<DocumentMut>().ok()?;
    let chosen = match config.get("profile").and_then(Item::as_str) {
        Some(name) => config
            .get("profiles")?
            .get(name)?
            .get("model_provider")
            .or_else(|| config.get("model_provider")),
        None => config.get("model_provider"),
    };
    let id = chosen.and_then(Item::as_str)?;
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
