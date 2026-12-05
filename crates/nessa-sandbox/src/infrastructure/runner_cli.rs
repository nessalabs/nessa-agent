//! The runner's command line, as both providers call it (P2-6a owns the
//! runner and its archive format):
//! - `archive --max-bytes N (--upload URL | --out FILE) [--root DIR]` prints
//!   one JSON line: `{"bytes","sha256","tree"}`, or `{"tooLarge":true,
//!   "maxBytes":N}` (exit 3, nothing written), or `{"busy":true}` (exit 4: a
//!   run or task is live, so the runner will not quiesce);
//! - `digest [--root DIR]` prints `{"tree":"<hex>"}`;
//! - at boot, `NESSA_RESTORE_URL` and `NESSA_RESTORE_SHA256` make the runner
//!   fetch, check and unpack an archive before its first hello.
use serde::Deserialize;

use crate::{
    application::SandboxError,
    infrastructure::labels::{hex, unhex32},
};

pub const RESTORE_URL: &str = "NESSA_RESTORE_URL";
pub const RESTORE_SHA256: &str = "NESSA_RESTORE_SHA256";

pub enum ArchiveTarget<'a> {
    Upload(&'a str),
    Out(&'a str),
}

pub fn archive_arguments(max_bytes: u64, target: ArchiveTarget<'_>) -> Vec<String> {
    let (flag, value) = match target {
        ArchiveTarget::Upload(url) => ("--upload", url),
        ArchiveTarget::Out(path) => ("--out", path),
    };
    vec![
        "archive".to_owned(),
        "--max-bytes".to_owned(),
        max_bytes.to_string(),
        flag.to_owned(),
        value.to_owned(),
    ]
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Archived {
    pub bytes: u64,
    pub sha256: [u8; 32],
    pub tree: [u8; 32],
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ArchivedLine {
    bytes: u64,
    sha256: String,
    tree: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TooLargeLine {
    too_large: bool,
    #[allow(
        dead_code,
        reason = "the runner names its limit; the provider reports its own"
    )]
    max_bytes: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BusyLine {
    busy: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DigestLine {
    tree: String,
}

/// Reads `archive`'s answer. `limit` is the provider's own snapshot limit,
/// which a too-large answer is reported against.
pub fn archive_answer(stdout: &str, limit: u64) -> Result<Archived, SandboxError> {
    let line = last_line(stdout);
    if let Ok(archived) = serde_json::from_str::<ArchivedLine>(line) {
        return match (unhex32(&archived.sha256), unhex32(&archived.tree)) {
            (Some(sha256), Some(tree)) if archived.bytes <= limit => Ok(Archived {
                bytes: archived.bytes,
                sha256,
                tree,
            }),
            (Some(_), Some(_)) => Err(SandboxError::SnapshotTooLarge { max_bytes: limit }),
            _ => Err(unreadable("archive", line)),
        };
    }
    if let Ok(TooLargeLine {
        too_large: true, ..
    }) = serde_json::from_str::<TooLargeLine>(line)
    {
        return Err(SandboxError::SnapshotTooLarge { max_bytes: limit });
    }
    if let Ok(BusyLine { busy: true }) = serde_json::from_str::<BusyLine>(line) {
        return Err(SandboxError::Unavailable(
            "the runner is busy with a run or task and will not snapshot".to_owned(),
        ));
    }
    Err(unreadable("archive", line))
}

pub fn digest_answer(stdout: &str) -> Result<[u8; 32], SandboxError> {
    let line = last_line(stdout);
    serde_json::from_str::<DigestLine>(line)
        .ok()
        .and_then(|digest| unhex32(&digest.tree))
        .ok_or_else(|| unreadable("digest", line))
}

pub fn restore_environment(url: &str, sha256: &[u8; 32]) -> [(String, String); 2] {
    [
        (RESTORE_URL.to_owned(), url.to_owned()),
        (RESTORE_SHA256.to_owned(), hex(sha256)),
    ]
}

fn last_line(stdout: &str) -> &str {
    stdout
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("")
        .trim()
}

fn unreadable(command: &str, line: &str) -> SandboxError {
    let shown: String = line.chars().take(120).collect();
    SandboxError::Unavailable(format!(
        "the runner's {command} answer is unreadable: {shown}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "abababababababababababababababababababababababababababababababab";

    #[test]
    fn every_archive_answer_is_read() {
        let archived = format!(r#"{{"bytes":10,"sha256":"{SHA}","tree":"{SHA}"}}"#);
        assert_eq!(
            archive_answer(&format!("log line\n{archived}\n"), 64),
            Ok(Archived {
                bytes: 10,
                sha256: [0xab; 32],
                tree: [0xab; 32]
            })
        );
        assert_eq!(
            archive_answer(r#"{"tooLarge":true,"maxBytes":64}"#, 64),
            Err(SandboxError::SnapshotTooLarge { max_bytes: 64 })
        );
        assert!(matches!(
            archive_answer(r#"{"busy":true}"#, 64),
            Err(SandboxError::Unavailable(_))
        ));
    }

    #[test]
    fn an_archive_above_the_providers_limit_is_too_large_whatever_the_runner_said() {
        let archived = format!(r#"{{"bytes":65,"sha256":"{SHA}","tree":"{SHA}"}}"#);
        assert_eq!(
            archive_answer(&archived, 64),
            Err(SandboxError::SnapshotTooLarge { max_bytes: 64 })
        );
    }

    #[test]
    fn a_malformed_answer_is_unavailable_not_a_snapshot() {
        for line in [
            "",
            "{}",
            r#"{"bytes":1,"sha256":"zz","tree":"zz"}"#,
            r#"{"bytes":1,"sha256":"ab","tree":"ab","extra":1}"#,
            r#"{"tooLarge":false,"maxBytes":1}"#,
            r#"{"busy":false}"#,
        ] {
            assert!(
                matches!(archive_answer(line, 64), Err(SandboxError::Unavailable(_))),
                "{line}"
            );
        }
        assert!(digest_answer("{\"tree\":\"ab\"}").is_err());
        assert_eq!(
            digest_answer(&format!("{{\"tree\":\"{SHA}\"}}")),
            Ok([0xab; 32])
        );
    }
}
