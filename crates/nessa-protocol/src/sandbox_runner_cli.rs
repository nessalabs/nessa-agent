use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const RUNNER_URL: &str = "NESSA_RUNNER_URL";
pub const BOOTSTRAP_TOKEN: &str = "NESSA_BOOTSTRAP_TOKEN";
pub const EGRESS: &str = "NESSA_RUNNER_EGRESS";
pub const RESTORE_URL: &str = "NESSA_RESTORE_URL";
pub const RESTORE_SHA256: &str = "NESSA_RESTORE_SHA256";
pub const RESERVED: [&str; 3] = [RESTORE_URL, RESTORE_SHA256, EGRESS];
pub const RESTORED: &str = "/var/lib/nessa-runner/restored";

pub const RUN: &str = "run";
pub const ARCHIVE: &str = "archive";
pub const DIGEST: &str = "digest";
pub const ROOT_FLAG: &str = "--root";
pub const MAX_BYTES_FLAG: &str = "--max-bytes";
pub const UPLOAD_FLAG: &str = "--upload";
pub const OUT_FLAG: &str = "--out";
pub const TOKEN_HELPER_SUBCOMMAND: &str = "token-helper";

pub const EXIT_USAGE: u8 = 2;
pub const EXIT_TOO_LARGE: u8 = 3;
pub const EXIT_BUSY: u8 = 4;
pub const EXIT_RESTORE_FAILED: u8 = 5;

pub enum ArchiveTarget<'a> {
    Upload(&'a str),
    Out(&'a str),
}

pub fn archive_arguments(max_bytes: u64, target: ArchiveTarget<'_>) -> Vec<String> {
    let (flag, value) = match target {
        ArchiveTarget::Upload(url) => (UPLOAD_FLAG, url),
        ArchiveTarget::Out(path) => (OUT_FLAG, path),
    };
    vec![
        ARCHIVE.to_owned(),
        MAX_BYTES_FLAG.to_owned(),
        max_bytes.to_string(),
        flag.to_owned(),
        value.to_owned(),
    ]
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn unhex32(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 || !text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    let mut out = [0u8; 32];
    for (index, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).ok()?;
    }
    Some(out)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Archived {
    pub bytes: u64,
    pub sha256: [u8; 32],
    pub tree: [u8; 32],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArchiveLine {
    Archived(Archived),
    TooLarge { max_bytes: u64 },
    Busy,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ArchivedText {
    bytes: u64,
    sha256: String,
    tree: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TooLargeText {
    too_large: bool,
    max_bytes: u64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct BusyText {
    busy: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct DigestText {
    tree: String,
}

fn text<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

impl ArchiveLine {
    pub fn line(&self) -> String {
        match self {
            Self::Archived(archived) => text(&ArchivedText {
                bytes: archived.bytes,
                sha256: hex(&archived.sha256),
                tree: hex(&archived.tree),
            }),
            Self::TooLarge { max_bytes } => text(&TooLargeText {
                too_large: true,
                max_bytes: *max_bytes,
            }),
            Self::Busy => text(&BusyText { busy: true }),
        }
    }

    pub fn read(line: &str) -> Option<Self> {
        let line = line.trim();
        if let Ok(archived) = serde_json::from_str::<ArchivedText>(line) {
            return Some(Self::Archived(Archived {
                bytes: archived.bytes,
                sha256: unhex32(&archived.sha256)?,
                tree: unhex32(&archived.tree)?,
            }));
        }
        if let Ok(TooLargeText {
            too_large: true,
            max_bytes,
        }) = serde_json::from_str(line)
        {
            return Some(Self::TooLarge { max_bytes });
        }
        match serde_json::from_str(line) {
            Ok(BusyText { busy: true }) => Some(Self::Busy),
            _ => None,
        }
    }
}

pub fn digest_line(tree: &[u8; 32]) -> String {
    text(&DigestText { tree: hex(tree) })
}

pub fn read_digest_line(line: &str) -> Option<[u8; 32]> {
    serde_json::from_str::<DigestText>(line.trim())
        .ok()
        .and_then(|digest| unhex32(&digest.tree))
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AllowLine {
    pub host: String,
    pub port: u16,
}

pub fn egress_value(mut lines: Vec<AllowLine>) -> String {
    lines.sort();
    lines.dedup();
    text(&lines)
}

pub fn read_egress_value(value: &str) -> Result<Vec<AllowLine>, serde_json::Error> {
    let mut lines: Vec<AllowLine> = serde_json::from_str(value)?;
    lines.sort();
    lines.dedup();
    Ok(lines)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EntryKind {
    File,
    Directory,
    Symlink,
}

impl EntryKind {
    fn word(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Directory => "dir",
            Self::Symlink => "symlink",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TreeEntry {
    pub path: Vec<u8>,
    pub kind: EntryKind,
    pub mode: u32,
    pub content: Option<[u8; 32]>,
}

impl TreeEntry {
    pub fn line(&self) -> Vec<u8> {
        let mut line = Vec::with_capacity(self.path.len() + 80);
        line.extend_from_slice(&self.path);
        line.push(0);
        line.extend_from_slice(self.kind.word().as_bytes());
        line.push(0);
        line.extend_from_slice(format!("{:o}", self.mode & 0o7777).as_bytes());
        line.push(0);
        if let Some(content) = self.content {
            line.extend_from_slice(hex(&content).as_bytes());
        }
        line.push(b'\n');
        line
    }
}

pub fn tree_digest(mut entries: Vec<TreeEntry>) -> [u8; 32] {
    entries.sort_by(|left, right| left.path.cmp(&right.path));
    let mut hasher = Sha256::new();
    for entry in &entries {
        hasher.update(entry.line());
    }
    hasher.finalize().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_reads_back() {
        let archived = ArchiveLine::Archived(Archived {
            bytes: 9,
            sha256: [1; 32],
            tree: [2; 32],
        });
        for line in [
            archived,
            ArchiveLine::TooLarge { max_bytes: 5 },
            ArchiveLine::Busy,
        ] {
            assert_eq!(ArchiveLine::read(&line.line()), Some(line));
        }
        assert_eq!(ArchiveLine::read(r#"{"busy":true,"x":1}"#), None);
        assert_eq!(read_digest_line(&digest_line(&[7; 32])), Some([7; 32]));
        assert_eq!(unhex32(&"A".repeat(64)), None);
    }

    #[test]
    fn egress_value_is_sorted_once_and_strict() {
        let line = |host: &str, port| AllowLine {
            host: host.to_owned(),
            port,
        };
        let value = egress_value(vec![line("b", 443), line("a", 1), line("b", 443)]);
        assert_eq!(value, r#"[{"host":"a","port":1},{"host":"b","port":443}]"#);
        assert_eq!(read_egress_value(&value).unwrap().len(), 2);
        assert!(read_egress_value(r#"[{"host":"a","port":1,"x":1}]"#).is_err());
    }

    #[test]
    fn the_tree_digest_ignores_entry_order() {
        let entry = |path: &str| TreeEntry {
            path: path.as_bytes().to_vec(),
            kind: EntryKind::File,
            mode: 0o100644,
            content: Some([3; 32]),
        };
        assert_eq!(
            tree_digest(vec![entry("b"), entry("a")]),
            tree_digest(vec![entry("a"), entry("b")])
        );
        assert_eq!(
            entry("a").line(),
            format!("a\0file\0644\0{}\n", "03".repeat(32)).into_bytes()
        );
    }
}
