//! This computer's grants for one installed app: what it may do beyond its
//! window, kept in its launcher as `grants.json`.
//!
//! ```text
//! Nessa: Install pressed, or a switch in Settings ── DesktopGrants::encode ──▶ grants.json
//! nessa-app-host (watching) ── decode ── for_package(the bytes it runs) ──▶ what it may do
//! ```
//!
//! Nessa writes the file and nothing else does; the app's host only reads
//! it. A grant names the digest of the package it was made for, so bytes
//! nobody reviewed here are granted nothing, and it never grants more than
//! that package asks. No file, or one that does not read, grants nothing.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::domain::desktop::DesktopRequest;
use crate::VerifiedPackage;

/// The grants' file name inside a launcher's folder.
pub const GRANTS: &str = "grants.json";
/// The most a grants file may hold.
pub const MAX_GRANTS_BYTES: usize = 1024;

const RECORD_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Record {
    record_version: u32,
    digest: String,
    granted: Vec<String>,
}

/// What this computer lets one package of an app do.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DesktopGrants {
    digest: String,
    granted: BTreeSet<DesktopRequest>,
}

impl DesktopGrants {
    /// `granted`, for the package whose digest is `digest`.
    pub fn new(digest: impl Into<String>, granted: BTreeSet<DesktopRequest>) -> Self {
        Self {
            digest: digest.into(),
            granted,
        }
    }

    /// The digest of the package these were made for.
    pub fn digest(&self) -> &str {
        &self.digest
    }

    /// Granted, for that package.
    pub fn granted(&self) -> &BTreeSet<DesktopRequest> {
        &self.granted
    }

    /// What these let `package` do: nothing unless made for exactly its
    /// bytes, and never what it does not ask for.
    pub fn for_package(&self, package: &VerifiedPackage) -> BTreeSet<DesktopRequest> {
        if package.digest() != self.digest {
            return BTreeSet::new();
        }
        self.granted
            .intersection(package.manifest().desktop())
            .copied()
            .collect()
    }

    /// The file's bytes.
    pub fn encode(&self) -> Vec<u8> {
        let record = Record {
            record_version: RECORD_VERSION,
            digest: self.digest.clone(),
            granted: self
                .granted
                .iter()
                .map(|request| request.as_str().to_owned())
                .collect(),
        };
        serde_json::to_vec(&record).unwrap_or_default()
    }

    /// The grants a file holds, or None for one that does not read: then
    /// nothing is granted.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > MAX_GRANTS_BYTES {
            return None;
        }
        let record: Record = serde_json::from_slice(bytes).ok()?;
        if record.record_version != RECORD_VERSION
            || record.digest.len() != 64
            || !record
                .digest
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return None;
        }
        let mut granted = BTreeSet::new();
        for name in &record.granted {
            granted.insert(DesktopRequest::from_declaration(name)?);
        }
        Some(Self {
            digest: record.digest,
            granted,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::verify_package;

    fn package(desktop: &[&str]) -> VerifiedPackage {
        use sha2::{Digest, Sha256};
        let page = b"<h1>hi</h1>".to_vec();
        let manifest = serde_json::json!({
            "schemaVersion": 1, "appId": "notes", "packageVersion": "1.0.0",
            "entrypoint": "index.html", "requestedCapabilities": [],
            "desktop": desktop,
            "assets": [{"path": "index.html", "sizeBytes": page.len(),
                "sha256": hex::encode(Sha256::digest(&page))}],
        });
        verify_package(
            serde_json::to_vec(&manifest).unwrap(),
            BTreeMap::from([("index.html".to_owned(), page)]),
        )
        .unwrap()
    }

    #[test]
    fn grants_read_back_and_allow_only_what_the_package_asks() {
        let asks = package(&["notifications"]);
        let grants = DesktopGrants::new(asks.digest(), DesktopRequest::ALL.into());
        let read = DesktopGrants::decode(&grants.encode()).unwrap();
        assert_eq!(read, grants);
        assert_eq!(
            read.for_package(&asks),
            BTreeSet::from([DesktopRequest::Notifications])
        );
    }

    #[test]
    fn other_bytes_are_granted_nothing() {
        let reviewed = package(&["notifications", "tray"]);
        let other = package(&["tray", "notifications"]);
        assert_ne!(reviewed.digest(), other.digest());
        let grants = DesktopGrants::new(reviewed.digest(), DesktopRequest::ALL.into());
        assert!(grants.for_package(&other).is_empty());
    }

    #[test]
    fn a_file_that_does_not_read_grants_nothing() {
        let digest = "a".repeat(64);
        for bytes in [
            br#"{"recordVersion":2,"digest":"x","granted":[]}"#.to_vec(),
            format!(r#"{{"recordVersion":1,"digest":"{digest}","granted":["camera"]}}"#)
                .into_bytes(),
            format!(
                r#"{{"recordVersion":1,"digest":"{}","granted":[]}}"#,
                "A".repeat(64)
            )
            .into_bytes(),
            b"{".to_vec(),
            vec![b' '; MAX_GRANTS_BYTES + 1],
        ] {
            assert_eq!(DesktopGrants::decode(&bytes), None);
        }
    }
}
