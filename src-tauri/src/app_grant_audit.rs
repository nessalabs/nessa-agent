//! Every change to an installed app's grants, kept on disk before it is
//! reported done.
//!
//! ```text
//! InstalledApps ── GrantChange ──▶ FileGrantAudit::record ── one JSON line, synced ──▶
//!     <config>/installed-apps-grants.jsonl (this user's alone)
//! ```
//!
//! One line per change, appended and synced to disk before `record`
//! returns: the app, the digest the grants were for before and after, what
//! was held before and after, why (`installDialog`, `settings`, `newBytes`,
//! `removed`) and who (`person` or `nessa`), with when it was kept. Lines are
//! never rewritten. A record that cannot be kept is an error the caller
//! reports; the file survives uninstall, so an app's history outlives it.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::json;

use crate::installed_apps::{GrantAudit, GrantChange, WallClock};

const FILE: &str = "installed-apps-grants.jsonl";
/// The decisions each removed app's host recorded, as it wrote them.
const DECISIONS_FILE: &str = "installed-apps-decisions.jsonl";
const RECORD_VERSION: u32 = 1;

pub struct FileGrantAudit {
    config: PathBuf,
    clock: Arc<dyn WallClock>,
    /// One append at a time, so lines never interleave.
    writing: Mutex<()>,
}

impl FileGrantAudit {
    pub fn new(config: PathBuf, clock: Arc<dyn WallClock>) -> Self {
        Self {
            config,
            clock,
            writing: Mutex::new(()),
        }
    }

    fn open(&self, name: &str) -> std::io::Result<File> {
        std::fs::create_dir_all(&self.config)?;
        let mut options = OpenOptions::new();
        options.append(true).create(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        options.open(self.config.join(name))
    }

    /// `bytes` appended to `name` and synced, one append at a time.
    fn append(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = self.open(name).and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_data()
        });
        kept.map_err(|error| format!("{}: {error}", self.config.join(name).display()))
    }
}

impl GrantAudit for FileGrantAudit {
    fn record(&self, change: &GrantChange) -> Result<(), String> {
        let line = json!({
            "recordVersion": RECORD_VERSION,
            "recordedAt": self.clock.now(),
            "app": change.app,
            "beforeDigest": change.before_digest,
            "afterDigest": change.after_digest,
            "before": change.before,
            "after": change.after,
            "cause": change.cause.as_str(),
            "initiator": change.cause.initiator(),
        });
        let mut bytes = line.to_string().into_bytes();
        bytes.push(b'\n');
        self.append(FILE, &bytes)
    }

    fn keep_decisions(&self, _app: &str, lines: &[u8]) -> Result<(), String> {
        // Each line names its app. A last line the host was cut off writing
        // is ended, so the next app's first line starts a line of its own.
        let mut bytes = lines.to_vec();
        if bytes.last().is_some_and(|last| *last != b'\n') {
            bytes.push(b'\n');
        }
        self.append(DECISIONS_FILE, &bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::installed_apps::GrantCause;

    struct At(u64);

    impl WallClock for At {
        fn now(&self) -> Option<u64> {
            Some(self.0)
        }
    }

    #[test]
    fn each_change_is_one_line_appended() {
        let dir = tempfile::tempdir().unwrap();
        let audit = FileGrantAudit::new(dir.path().join("config"), Arc::new(At(7)));
        let change = GrantChange {
            app: "notes".into(),
            before_digest: None,
            after_digest: Some("d".into()),
            before: Vec::new(),
            after: vec!["notifications"],
            cause: GrantCause::InstallDialog,
        };
        audit.record(&change).unwrap();
        audit
            .record(&GrantChange {
                cause: GrantCause::Removed,
                ..change
            })
            .unwrap();
        let text = std::fs::read_to_string(dir.path().join("config").join(FILE)).unwrap();
        let lines: Vec<serde_json::Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["initiator"], "person");
        assert_eq!(lines[0]["after"], json!(["notifications"]));
        assert_eq!(lines[0]["recordedAt"], 7);
        assert_eq!(lines[1]["cause"], "removed");
        assert_eq!(lines[1]["initiator"], "nessa");
    }

    #[test]
    fn a_removed_apps_decisions_are_kept_whole_lines() {
        let dir = tempfile::tempdir().unwrap();
        let audit = FileGrantAudit::new(dir.path().join("config"), Arc::new(At(7)));
        audit
            .keep_decisions("notes", b"{\"app\":\"notes\"}\n{\"app\":\"no")
            .unwrap();
        audit
            .keep_decisions("todo", b"{\"app\":\"todo\"}\n")
            .unwrap();
        let text = std::fs::read_to_string(dir.path().join("config").join(DECISIONS_FILE)).unwrap();
        assert_eq!(
            text,
            "{\"app\":\"notes\"}\n{\"app\":\"no\n{\"app\":\"todo\"}\n"
        );
    }

    #[test]
    fn a_record_that_cannot_be_kept_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let blocked = dir.path().join("file");
        std::fs::write(&blocked, b"").unwrap();
        let audit = FileGrantAudit::new(blocked, Arc::new(At(1)));
        let change = GrantChange {
            app: "notes".into(),
            before_digest: None,
            after_digest: None,
            before: Vec::new(),
            after: Vec::new(),
            cause: GrantCause::Settings,
        };
        assert!(audit.record(&change).is_err());
    }
}
