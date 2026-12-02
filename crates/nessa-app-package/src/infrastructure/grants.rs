//! This computer's grants for one installed app: what it may do beyond its
//! window, kept in its launcher as `grants.json`.
//!
//! ```text
//! Nessa: Install pressed, or a switch in Settings ── DesktopGrants::encode ──▶ grants.json
//! nessa-app-host (watching) ── decode ──▶ AppDesktopPolicyEvaluator (Cedar) ──▶ what it may do
//! ```
//!
//! Nessa writes the file and nothing else does; the app's host only reads
//! it. A grant names the digest of the package it was made for. These are
//! facts: what they let the bytes that run do is Cedar's to say. No file, or
//! one that does not read, holds no grant.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::domain::desktop::{DesktopGrants, DesktopRequest};

/// The grants' file name inside a launcher's folder.
pub const GRANTS: &str = "grants.json";
/// Every decision the app's host made for it, one JSON line each, appended
/// by the host and kept by Nessa when the launcher goes.
pub const DECISIONS: &str = "decisions.jsonl";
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

impl DesktopGrants {
    /// The file's bytes.
    pub fn encode(&self) -> Vec<u8> {
        let record = Record {
            record_version: RECORD_VERSION,
            digest: self.digest().to_owned(),
            granted: self
                .granted()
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
            granted.insert(DesktopRequest::from_name(name)?);
        }
        Some(Self::new(record.digest, granted))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grants_read_back_as_written() {
        let grants = DesktopGrants::new("b".repeat(64), DesktopRequest::ALL.into());
        assert_eq!(DesktopGrants::decode(&grants.encode()), Some(grants));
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
