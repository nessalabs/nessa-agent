use super::control::RetirementEvidence;
use std::{
    ffi::OsString,
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

const STAGING_PREFIX: &str = ".staging-";

pub(super) struct RetainedRuntimes {
    registered: String,
    running: String,
    pending: Option<String>,
    fenced: Option<String>,
}

pub(super) fn retained_runtimes(
    registered: &str,
    running: &str,
    pending: Option<&RetirementEvidence>,
    fence: Option<&RetirementEvidence>,
) -> RetainedRuntimes {
    RetainedRuntimes::new(
        registered,
        running,
        pending.map(|evidence| evidence.fingerprint.as_str()),
        fence
            .filter(|evidence| !evidence.retired)
            .map(|evidence| evidence.fingerprint.as_str()),
    )
}

impl RetainedRuntimes {
    fn new(registered: &str, running: &str, pending: Option<&str>, fenced: Option<&str>) -> Self {
        Self {
            registered: registered.to_owned(),
            running: running.to_owned(),
            pending: pending.map(str::to_owned),
            fenced: fenced.map(str::to_owned),
        }
    }
    fn holds(&self, fingerprint: &str) -> bool {
        self.registered == fingerprint
            || self.running == fingerprint
            || self.pending.as_deref() == Some(fingerprint)
            || self.fenced.as_deref() == Some(fingerprint)
    }
}

fn removable(name: &str, retained: &RetainedRuntimes) -> bool {
    match name.strip_prefix(STAGING_PREFIX) {
        Some(attempt) => sha256(attempt),
        None => sha256(name) && !retained.holds(name),
    }
}

fn sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Skipped {
    #[cfg(test)]
    Directory(String),
    Unreadable(String),
    Unnamed(String),
    #[cfg(test)]
    Removal {
        name: String,
        reason: String,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Listing {
    pub names: Vec<String>,
    pub passed_over: Vec<Skipped>,
}

fn listing(entries: Vec<Result<OsString, String>>) -> Listing {
    let mut listing = Listing::default();
    for entry in entries {
        match entry {
            Ok(entry) => match entry.into_string() {
                Ok(name) => listing.names.push(name),
                Err(raw) => listing
                    .passed_over
                    .push(Skipped::Unnamed(raw.to_string_lossy().into_owned())),
            },
            Err(error) => listing.passed_over.push(Skipped::Unreadable(error)),
        }
    }
    listing.names.sort();
    listing.passed_over.sort();
    listing
}

pub(super) trait RuntimeVersions {
    fn list(&self) -> Result<Listing, String>;
    fn remove(&self, name: &str) -> Result<(), String>;
}

#[cfg(test)]
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Collected {
    pub removed: Vec<String>,
    pub skipped: Vec<Skipped>,
}

#[cfg(test)]
pub(super) fn collect(versions: &impl RuntimeVersions, retained: &RetainedRuntimes) -> Collected {
    let mut collected = Collected::default();
    let listing = match versions.list() {
        Ok(listing) => listing,
        Err(error) => {
            collected.skipped.push(Skipped::Directory(error));
            return collected;
        }
    };
    for name in listing.names {
        if !removable(&name, retained) {
            continue;
        }
        match versions.remove(&name) {
            Ok(()) => collected.removed.push(name),
            Err(reason) => collected.skipped.push(Skipped::Removal { name, reason }),
        }
    }
    collected.skipped.extend(listing.passed_over);
    collected
}

pub(super) struct LabelDirectory(PathBuf);

impl LabelDirectory {
    pub(super) fn at(installations: &Path) -> Self {
        Self(installations.to_path_buf())
    }
}

impl RuntimeVersions for LabelDirectory {
    fn list(&self) -> Result<Listing, String> {
        let entries = fs::read_dir(&self.0)
            .map_err(|error| error.to_string())?
            .map(|entry| {
                entry
                    .map(|entry| entry.file_name())
                    .map_err(|error| error.to_string())
            })
            .collect();
        Ok(listing(entries))
    }
    fn remove(&self, name: &str) -> Result<(), String> {
        let path = self.0.join(name);
        let metadata = fs::symlink_metadata(&path).map_err(|error| error.to_string())?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err("Staged runtime entry is not a directory".into());
        }
        if metadata.uid() != unsafe { libc::geteuid() } {
            return Err("Staged runtime entry has another owner".into());
        }
        let removed = if sha256(name) {
            let removing = self.0.join(format!("{STAGING_PREFIX}{name}"));
            if fs::symlink_metadata(&removing).is_ok() {
                self.remove(&format!("{STAGING_PREFIX}{name}"))?;
            }
            fs::rename(&path, &removing).map_err(|error| error.to_string())?;
            removing
        } else {
            path
        };
        fs::remove_dir_all(&removed).map_err(|error| error.to_string())
    }
}

pub(super) fn removable_runtime_names(
    installations: &Path,
    retained: &RetainedRuntimes,
) -> Result<Vec<String>, String> {
    let listing = LabelDirectory::at(installations).list()?;
    for skipped in listing.passed_over {
        crate::host_log::info(format!(
            "Staged runtime entry was preserved during planned pruning: {skipped:?}"
        ));
    }
    Ok(listing
        .names
        .into_iter()
        .filter(|name| removable(name, retained))
        .collect())
}

pub(super) fn prune_runtime(installations: &Path, fingerprint: &str) -> Result<(), String> {
    if !sha256(fingerprint) && !fingerprint.strip_prefix(STAGING_PREFIX).is_some_and(sha256) {
        return Err("Invalid staged runtime entry".into());
    }
    LabelDirectory::at(installations).remove(fingerprint)
}
#[cfg(test)]
#[path = "../../../../tests/gateway/infrastructure/pruning.rs"]
mod tests;
