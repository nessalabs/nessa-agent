use super::{ChangeVersion, ChangedStatus};
use nessa_projection_core::guide::{ListingView, RangeCheck, Side};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullName {
    repository: String,
    number: u64,
}

impl PullName {
    pub fn new(repository: &str, number: u64) -> Self {
        Self {
            repository: repository.to_lowercase(),
            number,
        }
    }

    pub fn root(&self) -> PathBuf {
        PathBuf::from(format!("github:{}#{}", self.repository, self.number))
    }

    pub fn version(&self, head: &str) -> ChangeVersion {
        let named = format!("github\n{}\n{}\n{head}", self.repository, self.number);
        let hex: String = Sha256::digest(named.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        ChangeVersion::parse(&hex).expect("SHA-256 hex is 64 lowercase hex digits")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullFile {
    path: String,
    status: ChangedStatus,
    shown: Option<(u64, u64)>,
}

impl PullFile {
    pub fn new(path: String, status: ChangedStatus, patch: Option<&str>) -> Self {
        Self {
            path,
            status,
            shown: patch.and_then(last_lines),
        }
    }
}

fn last_lines(patch: &str) -> Option<(u64, u64)> {
    patch.lines().rev().find_map(hunk)
}

fn hunk(line: &str) -> Option<(u64, u64)> {
    let (old, rest) = line.strip_prefix("@@ -")?.split_once(" +")?;
    let (new, _) = rest.split_once(" @@")?;
    Some((last_of(old)?, last_of(new)?))
}

fn last_of(span: &str) -> Option<u64> {
    let (start, lines) = match span.split_once(',') {
        Some((start, lines)) => (start.parse::<u64>().ok()?, lines.parse::<u64>().ok()?),
        None => (span.parse().ok()?, 1),
    };
    Some(start.saturating_add(lines).saturating_sub(1))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullChange {
    name: PullName,
    version: ChangeVersion,
    files: BTreeMap<String, PullFile>,
}

impl PullChange {
    pub fn new(name: PullName, head: &str, files: Vec<PullFile>) -> Self {
        Self {
            version: name.version(head),
            name,
            files: files
                .into_iter()
                .map(|file| (file.path.clone(), file))
                .collect(),
        }
    }

    pub fn name(&self) -> &PullName {
        &self.name
    }

    pub fn last_line(&self, range: &RangeCheck) -> Option<u64> {
        let (old, new) = self.files.get(&range.path)?.shown?;
        Some(match range.side {
            Side::Old => old,
            Side::New => new,
        })
    }
}

impl ListingView for PullChange {
    fn version(&self) -> &ChangeVersion {
        &self.version
    }

    fn status_of(&self, path: &str) -> Option<ChangedStatus> {
        self.files.get(path).map(|file| file.status)
    }

    fn file_paths(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }
}

#[cfg(test)]
#[path = "../../tests/domain/pull.rs"]
mod tests;
