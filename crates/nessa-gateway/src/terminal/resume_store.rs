//! Where resume settings and saved records are kept across restarts: a
//! folder only the person can read, one file for the settings and one per
//! terminal holding a record, each written whole when it changes.
use super::ResumeSettings;
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// A terminal whose program asked to come back, with what it needs to start
/// again where it was.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedTerminal {
    /// The terminal's id; a resumed terminal keeps it, so a pane showing it
    /// before the restart shows it after.
    pub id: String,
    pub request_id: String,
    pub title: String,
    pub organization: String,
    pub principal: String,
    #[serde(default)]
    pub channel_id: Option<String>,
    #[serde(default)]
    pub conversation_id: Option<String>,
    /// The terminal's own folder (the channel's or the agent's).
    pub folder: String,
    /// What the terminal was opened as. It comes back as the same kind, so
    /// a Run block still shows its Run.
    pub kind: SavedKind,
    pub cols: u16,
    pub rows: u16,
    pub record: SavedRecord,
    /// Which save of this terminal wrote the file, counted by the gateway. A
    /// pending entry names the generation it is owed for, so a newer save is
    /// not mistaken for it. A file without one reads as `0`.
    #[serde(default)]
    pub generation: u64,
}

/// A kept terminal's kind, as written to its file. Always written, never
/// guessed: a file without it is not read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum SavedKind {
    /// A shell, from ⌘J.
    Shell,
    /// Run in a reply, with the command it was given.
    Run { command: String },
}

/// The record a program reported last.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedRecord {
    pub pid: u32,
    /// When that process started, to tell it from a later one with its pid.
    #[serde(default)]
    pub started: Option<u64>,
    /// The account that accepted it; another account never resumes it.
    pub uid: u32,
    pub argv: Vec<String>,
    /// The folder the program named, if it named one.
    #[serde(default)]
    pub cwd: Option<String>,
    /// The program's folder as the system said when the report was taken.
    #[serde(default)]
    pub owner_cwd: Option<String>,
    pub time: u64,
    pub saved_at_ms: u64,
    /// Started once by a restart, and not reported since: never started
    /// again, so a command that fails or crashes is not run on every start.
    #[serde(default)]
    pub resumed: bool,
}

impl SavedRecord {
    /// Where it runs: the folder it named, else where the system saw it.
    pub fn folder(&self) -> Option<&str> {
        self.cwd.as_deref().or(self.owner_cwd.as_deref())
    }
}

/// Why a kept record changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResumeCause {
    Person,
    Reconnect,
    Helper,
}

/// Which kept fact a commit changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResumeFact {
    Settings,
    Close,
    Retention,
    Title,
    Forget,
    Saved,
}

/// Evidence of one committed change. Written in the same commit as the
/// files it describes. A commit that cannot write this does not keep the files.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumeAudit {
    pub at_ms: u64,
    pub fact: ResumeFact,
    pub target: String,
    pub before: String,
    pub after: String,
    pub cause: ResumeCause,
    pub initiator: String,
}

/// Where a retention tell sits. `enabled` changes only in the commit that
/// arrives at `On` or `Off`. `Reconciling` is the tell that has not been
/// accepted yet; `left` is the phase that tell moved out of.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResumePhase {
    Off,
    #[default]
    Starting,
    Reconciling {
        toward_on: bool,
        initiator: String,
        left: LeftPhase,
    },
    On,
}

/// The phase a retention tell moved out of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LeftPhase {
    Starting,
    On,
    Off,
}

/// One debt for one terminal. A commit writes it or clears it. The commit
/// that removes a file writes the audit and clears a close's pending entry.
/// A failed commit writes none of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum ResumePending {
    Save {
        generation: u64,
    },
    Forget {
        generation: u64,
        cause: ResumeCause,
        initiator: String,
    },
    Title {
        generation: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingEntry {
    pub id: String,
    pub pending: ResumePending,
}

/// The phase and the one pending entry per terminal, stored on the settings file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumeRecord {
    #[serde(default)]
    pub phase: ResumePhase,
    #[serde(default)]
    pub pending: Vec<PendingEntry>,
}

impl Default for ResumeRecord {
    fn default() -> Self {
        Self {
            phase: ResumePhase::Starting,
            pending: Vec::new(),
        }
    }
}

/// Files and the audit rows that land together, or not at all.
/// `phase` and `pending` change in this same commit. `None` leaves that part.
pub struct ResumeWrite {
    pub settings: Option<ResumeSettings>,
    pub phase: Option<ResumePhase>,
    pub pending: Option<Vec<PendingEntry>>,
    pub save: Vec<SavedTerminal>,
    pub remove: Vec<String>,
    pub audits: Vec<ResumeAudit>,
}

/// What keeps settings and records.
pub trait ResumeStore: Send + Sync {
    /// The kept settings; off when none were kept or they cannot be read.
    fn settings(&self) -> ResumeSettings;
    /// The phase and pending entries on the settings file.
    fn record(&self) -> ResumeRecord;
    fn save_settings(&self, settings: &ResumeSettings) -> Result<(), String>;
    /// Every readable saved terminal, oldest first, with equal times ordered by id.
    fn saved(&self) -> Vec<SavedTerminal>;
    fn saved_file_absent(&self, id: &str) -> Result<bool, String> {
        Ok(!self.saved().iter().any(|terminal| terminal.id == id))
    }
    fn save(&self, terminal: &SavedTerminal) -> Result<(), String>;
    /// Forget `id`'s record; forgetting one not kept is not an error.
    fn remove(&self, id: &str) -> Result<(), String>;
    /// Write `write`'s files and its audit rows as one commit.
    /// A failed audit restores the files this commit replaced.
    fn commit(&self, write: &ResumeWrite) -> Result<(), String>;
}

/// Settings and records in `dir`.
pub struct FileResumeStore {
    dir: PathBuf,
    startup_error: Option<String>,
    /// One write at a time, so two changes never interleave a file.
    writing: Mutex<()>,
}

#[derive(Serialize, Deserialize)]
enum ResumeFile {
    Settings,
    Saved(String),
}

#[derive(Serialize, Deserialize)]
struct AuditPosition {
    previous_len: Option<u64>,
}

#[derive(Serialize, Deserialize)]
struct ResumeRollback {
    files: Vec<(ResumeFile, Option<Vec<u8>>)>,
    audit: Option<AuditPosition>,
}

impl FileResumeStore {
    pub fn new(dir: PathBuf) -> Self {
        let mut store = Self {
            dir,
            startup_error: None,
            writing: Mutex::new(()),
        };
        store.startup_error = store.recover().err();
        store
    }

    fn records(&self) -> PathBuf {
        self.dir.join("saved")
    }

    fn record(&self, id: &str) -> Option<PathBuf> {
        let valid = !id.is_empty()
            && id.len() <= 128
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        valid.then(|| self.records().join(format!("{id}.json")))
    }

    fn hold(&self) -> Result<std::sync::MutexGuard<'_, ()>, String> {
        if let Some(error) = &self.startup_error {
            return Err(error.clone());
        }
        let held = self
            .writing
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        self.recover()?;
        Ok(held)
    }

    fn path(&self, file: &ResumeFile) -> Result<PathBuf, String> {
        match file {
            ResumeFile::Settings => Ok(self.dir.join("settings.json")),
            ResumeFile::Saved(id) => self.record(id).ok_or_else(|| "invalid id".to_owned()),
        }
    }

    fn write_unlocked(&self, path: &Path, bytes: &[u8]) -> Result<(), String> {
        let parent = path.parent().ok_or("no folder")?;
        private_dir(&self.dir)?;
        private_dir(parent)?;
        let mut file = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
        file.write_all(bytes).map_err(|e| e.to_string())?;
        file.as_file().sync_all().map_err(|e| e.to_string())?;
        file.persist(path).map_err(|e| e.to_string())?;
        Ok(())
    }

    fn restore_file(&self, path: &Path, previous: &Option<Vec<u8>>) -> Result<(), String> {
        if optional_file(std::fs::read(path))? == *previous {
            return Ok(());
        }
        match previous {
            Some(bytes) => self.write_unlocked(path, bytes),
            None => Self::remove_unlocked(path),
        }
    }

    fn append_audit(
        &self,
        lines: &[u8],
        append: impl FnOnce(&mut File, &[u8]) -> io::Result<()>,
    ) -> Result<(), String> {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join("audit.jsonl"))
            .map_err(|error| error.to_string())?;
        append(&mut file, lines).map_err(|error| error.to_string())
    }

    fn journal(&self) -> PathBuf {
        self.dir.join("resume-rollback.json")
    }

    fn recover(&self) -> Result<(), String> {
        let Some(bytes) = optional_file(std::fs::read(self.journal()))? else {
            return Ok(());
        };
        let rollback = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
        self.rollback(&rollback)
    }

    fn rollback(&self, rollback: &ResumeRollback) -> Result<(), String> {
        let mut errors = Vec::new();
        if let Some(audit) = &rollback.audit {
            errors.extend(self.restore_audit(audit).err());
        }
        for (file, bytes) in &rollback.files {
            errors.extend(
                self.path(file)
                    .and_then(|path| self.restore_file(&path, bytes))
                    .err(),
            );
        }
        if !errors.is_empty() {
            return Err(errors.join("; "));
        }
        Self::remove_unlocked(&self.journal())
    }

    fn restore_audit(&self, audit: &AuditPosition) -> Result<(), String> {
        let path = self.dir.join("audit.jsonl");
        match audit.previous_len {
            Some(len) => {
                let current = std::fs::metadata(&path)
                    .map_err(|error| error.to_string())?
                    .len();
                if current == len {
                    return Ok(());
                }
                if current < len {
                    return Err("terminal audit is shorter than its rollback position".into());
                }
                let file = OpenOptions::new()
                    .write(true)
                    .open(path)
                    .map_err(|error| error.to_string())?;
                file.set_len(len)
                    .and_then(|()| file.sync_all())
                    .map_err(|error| error.to_string())
            }
            None => Self::remove_unlocked(&path),
        }
    }
}

/// Make `dir` if needed, readable by its owner only.
fn private_dir(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SettingsDocument {
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    rules: Vec<crate::terminal::ResumeRule>,
    #[serde(default)]
    phase: ResumePhase,
    #[serde(default)]
    pending: Vec<PendingEntry>,
}

impl Default for SettingsDocument {
    fn default() -> Self {
        Self {
            enabled: false,
            rules: Vec::new(),
            phase: ResumePhase::Starting,
            pending: Vec::new(),
        }
    }
}

impl SettingsDocument {
    fn settings(&self) -> ResumeSettings {
        ResumeSettings {
            enabled: self.enabled,
            rules: self.rules.clone(),
        }
        .checked()
        .unwrap_or_default()
    }

    fn record(&self) -> ResumeRecord {
        ResumeRecord {
            phase: self.phase.clone(),
            pending: self.pending.clone(),
        }
    }
}

impl FileResumeStore {
    fn read_document(&self) -> SettingsDocument {
        std::fs::read(self.dir.join("settings.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }
}

impl ResumeStore for FileResumeStore {
    fn settings(&self) -> ResumeSettings {
        let Ok(_held) = self.hold().inspect_err(log_recovery_failure) else {
            return ResumeSettings::default();
        };
        self.read_document().settings()
    }

    fn record(&self) -> ResumeRecord {
        let Ok(_held) = self.hold().inspect_err(log_recovery_failure) else {
            return ResumeRecord::default();
        };
        self.read_document().record()
    }

    fn save_settings(&self, settings: &ResumeSettings) -> Result<(), String> {
        let _held = self.hold()?;
        let mut document = self.read_document();
        document.enabled = settings.enabled;
        document.rules = settings.rules.clone();
        let bytes = serde_json::to_vec_pretty(&document).map_err(|e| e.to_string())?;
        self.write_unlocked(&self.dir.join("settings.json"), &bytes)
    }

    fn saved(&self) -> Vec<SavedTerminal> {
        let Ok(_held) = self.hold().inspect_err(log_recovery_failure) else {
            return Vec::new();
        };
        let Ok(entries) = std::fs::read_dir(self.records()) else {
            return Vec::new();
        };
        let mut saved: Vec<SavedTerminal> = entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                if path.extension().and_then(|extension| extension.to_str()) != Some("json") {
                    return None;
                }
                let bytes = std::fs::read(&path).ok()?;
                let terminal = serde_json::from_slice::<SavedTerminal>(&bytes).ok()?;
                (self.record(&terminal.id).as_ref() == Some(&path)).then_some(terminal)
            })
            .collect();
        sort_saved(&mut saved);
        saved
    }

    fn saved_file_absent(&self, id: &str) -> Result<bool, String> {
        let path = self.record(id).ok_or("invalid id")?;
        let _held = self.hold()?;
        match std::fs::symlink_metadata(path) {
            Ok(_) => Ok(false),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(true),
            Err(error) => Err(error.to_string()),
        }
    }

    fn save(&self, terminal: &SavedTerminal) -> Result<(), String> {
        let path = self.record(&terminal.id).ok_or("invalid id")?;
        let bytes = serde_json::to_vec_pretty(terminal).map_err(|e| e.to_string())?;
        let _held = self.hold()?;
        self.write_unlocked(&path, &bytes)
    }

    fn remove(&self, id: &str) -> Result<(), String> {
        let path = self.record(id).ok_or("invalid id")?;
        let _held = self.hold()?;
        Self::remove_unlocked(&path)
    }

    fn commit(&self, write: &ResumeWrite) -> Result<(), String> {
        self.commit_with_audit(write, |file, lines| {
            file.write_all(lines)?;
            file.sync_all()
        })
    }
}

fn optional_file<T>(result: io::Result<T>) -> Result<Option<T>, String> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

fn log_recovery_failure(error: &String) {
    tracing::error!(target: "nessa::terminal", %error, "terminal resume transaction recovery failed");
}

impl FileResumeStore {
    fn commit_with_audit(
        &self,
        write: &ResumeWrite,
        append: impl FnOnce(&mut File, &[u8]) -> io::Result<()>,
    ) -> Result<(), String> {
        let _held = self.hold()?;
        let mut updates = Vec::new();
        if write.settings.is_some() || write.phase.is_some() || write.pending.is_some() {
            let mut document = self.read_document();
            if let Some(settings) = &write.settings {
                document.enabled = settings.enabled;
                document.rules = settings.rules.clone();
            }
            if let Some(phase) = &write.phase {
                document.phase = phase.clone();
            }
            if let Some(pending) = &write.pending {
                document.pending = pending.clone();
            }
            let bytes = serde_json::to_vec_pretty(&document).map_err(|e| e.to_string())?;
            updates.push((ResumeFile::Settings, Some(bytes)));
        }
        for saved in &write.save {
            let bytes = serde_json::to_vec_pretty(saved).map_err(|e| e.to_string())?;
            updates.push((ResumeFile::Saved(saved.id.clone()), Some(bytes)));
        }
        for id in &write.remove {
            updates.push((ResumeFile::Saved(id.clone()), None));
        }
        let mut lines = Vec::new();
        for audit in &write.audits {
            serde_json::to_writer(&mut lines, audit).map_err(|e| e.to_string())?;
            lines.push(b'\n');
        }
        if updates.is_empty() && lines.is_empty() {
            return Ok(());
        }
        let paths = updates
            .iter()
            .map(|(file, _)| self.path(file))
            .collect::<Result<Vec<_>, _>>()?;
        let audit = if lines.is_empty() {
            None
        } else {
            let metadata = optional_file(std::fs::metadata(self.dir.join("audit.jsonl")))?;
            if metadata
                .as_ref()
                .is_some_and(|metadata| !metadata.is_file())
            {
                return Err("terminal audit path is not a file".into());
            }
            Some(AuditPosition {
                previous_len: metadata.map(|metadata| metadata.len()),
            })
        };
        let (files, new_bytes) = updates.into_iter().unzip::<_, _, Vec<_>, Vec<_>>();
        let files = files
            .into_iter()
            .zip(&paths)
            .map(|(file, path)| optional_file(std::fs::read(path)).map(|bytes| (file, bytes)))
            .collect::<Result<Vec<_>, _>>()?;
        let rollback = ResumeRollback { files, audit };
        let journal = serde_json::to_vec(&rollback).map_err(|error| error.to_string())?;
        self.write_unlocked(&self.journal(), &journal)?;

        let result: Result<(), String> = (|| {
            for (path, contents) in paths.iter().zip(new_bytes) {
                match contents {
                    Some(bytes) => self.write_unlocked(path, &bytes)?,
                    None => Self::remove_unlocked(path)?,
                }
            }
            if !lines.is_empty() {
                self.append_audit(&lines, append)?;
            }
            Self::remove_unlocked(&self.journal())
        })();
        result.map_err(|error| match self.rollback(&rollback) {
            Ok(()) => error,
            Err(rollback) => format!("{error}; rollback failed: {rollback}"),
        })
    }

    fn remove_unlocked(path: &Path) -> Result<(), String> {
        match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error.to_string()),
        }
    }
}

fn sort_saved(programs: &mut [SavedTerminal]) {
    programs.sort_unstable_by(|left, right| {
        left.record
            .saved_at_ms
            .cmp(&right.record.saved_at_ms)
            .then_with(|| left.id.cmp(&right.id))
    });
}

/// Settings and records in memory, for tests and a gateway with no folder.
pub struct MemoryResumeStore {
    settings: Mutex<ResumeSettings>,
    phase: Mutex<ResumePhase>,
    pending: Mutex<Vec<PendingEntry>>,
    saved: Mutex<Vec<SavedTerminal>>,
    audits: Mutex<Vec<ResumeAudit>>,
    /// When set, `commit` restores the files and returns an error.
    pub fail_audit: std::sync::atomic::AtomicBool,
    /// Fail this many commits, then succeed. Each failed commit counts as one.
    pub fail_commits: std::sync::atomic::AtomicUsize,
}

impl Default for MemoryResumeStore {
    fn default() -> Self {
        Self {
            settings: Mutex::new(ResumeSettings::default()),
            phase: Mutex::new(ResumePhase::Starting),
            pending: Mutex::new(Vec::new()),
            saved: Mutex::new(Vec::new()),
            audits: Mutex::new(Vec::new()),
            fail_audit: std::sync::atomic::AtomicBool::new(false),
            fail_commits: std::sync::atomic::AtomicUsize::new(0),
        }
    }
}

impl ResumeStore for MemoryResumeStore {
    fn settings(&self) -> ResumeSettings {
        self.settings.lock().map(|s| s.clone()).unwrap_or_default()
    }

    fn record(&self) -> ResumeRecord {
        ResumeRecord {
            phase: self
                .phase
                .lock()
                .map(|phase| phase.clone())
                .unwrap_or_default(),
            pending: self
                .pending
                .lock()
                .map(|pending| pending.clone())
                .unwrap_or_default(),
        }
    }

    fn save_settings(&self, settings: &ResumeSettings) -> Result<(), String> {
        *self.settings.lock().map_err(|e| e.to_string())? = settings.clone();
        Ok(())
    }

    fn saved(&self) -> Vec<SavedTerminal> {
        let mut saved = self.saved.lock().map(|s| s.clone()).unwrap_or_default();
        sort_saved(&mut saved);
        saved
    }

    fn save(&self, terminal: &SavedTerminal) -> Result<(), String> {
        let mut saved = self.saved.lock().map_err(|e| e.to_string())?;
        saved.retain(|each| each.id != terminal.id);
        saved.push(terminal.clone());
        Ok(())
    }

    fn remove(&self, id: &str) -> Result<(), String> {
        self.saved
            .lock()
            .map_err(|e| e.to_string())?
            .retain(|each| each.id != id);
        Ok(())
    }

    fn commit(&self, write: &ResumeWrite) -> Result<(), String> {
        let previous_settings = self.settings();
        let previous_record = self.record();
        let previous_saved = self.saved();
        if let Some(settings) = &write.settings {
            self.save_settings(settings)?;
        }
        if let Some(phase) = &write.phase {
            if let Ok(mut held) = self.phase.lock() {
                *held = phase.clone();
            }
        }
        if let Some(pending) = &write.pending {
            if let Ok(mut held) = self.pending.lock() {
                *held = pending.clone();
            }
        }
        for saved in &write.save {
            self.save(saved)?;
        }
        for id in &write.remove {
            self.remove(id)?;
        }
        let fail_one = loop {
            let left = self.fail_commits.load(std::sync::atomic::Ordering::SeqCst);
            if left == 0 {
                break false;
            }
            if self
                .fail_commits
                .compare_exchange(
                    left,
                    left - 1,
                    std::sync::atomic::Ordering::SeqCst,
                    std::sync::atomic::Ordering::SeqCst,
                )
                .is_ok()
            {
                break true;
            }
        };
        if fail_one || self.fail_audit.load(std::sync::atomic::Ordering::SeqCst) {
            let _ = self.save_settings(&previous_settings);
            if let Ok(mut phase) = self.phase.lock() {
                *phase = previous_record.phase;
            }
            if let Ok(mut pending) = self.pending.lock() {
                *pending = previous_record.pending;
            }
            if let Ok(mut saved) = self.saved.lock() {
                *saved = previous_saved;
            }
            return Err("audit".into());
        }
        self.audits
            .lock()
            .map_err(|e| e.to_string())?
            .extend(write.audits.iter().cloned());
        Ok(())
    }
}

impl MemoryResumeStore {
    pub fn audits(&self) -> Vec<ResumeAudit> {
        self.audits
            .lock()
            .map(|audits| audits.clone())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terminal::{ResumeRule, RuleAction};

    fn terminal(id: &str) -> SavedTerminal {
        SavedTerminal {
            kind: SavedKind::Shell,
            id: id.into(),
            request_id: "r".into(),
            title: "zsh".into(),
            organization: "o".into(),
            principal: "p".into(),
            channel_id: None,
            conversation_id: None,
            folder: "/tmp".into(),
            cols: 80,
            rows: 24,
            record: SavedRecord {
                pid: 7,
                started: Some(1),
                uid: 501,
                argv: vec!["nvim".into()],
                cwd: None,
                owner_cwd: Some("/tmp".into()),
                time: 1,
                saved_at_ms: 1,
                resumed: false,
            },
            generation: 0,
        }
    }

    #[test]
    fn resume_stores_list_oldest_first_with_a_stable_order_for_equal_times() {
        let dir = tempfile::tempdir().unwrap();
        let file = FileResumeStore::new(dir.path().join("terminals"));
        let memory = MemoryResumeStore::default();
        for store in [&file as &dyn ResumeStore, &memory] {
            let mut newer = terminal("t_0");
            newer.record.saved_at_ms += 1;
            store.save(&newer).unwrap();
            store.save(&terminal("t_2")).unwrap();
            store.save(&terminal("t_1")).unwrap();
            assert_eq!(store.saved(), vec![terminal("t_1"), terminal("t_2"), newer]);
        }
    }

    #[test]
    fn keeps_settings_and_records_in_private_files() {
        let dir = tempfile::tempdir().unwrap();
        let store = FileResumeStore::new(dir.path().join("terminals"));
        assert_eq!(store.settings(), ResumeSettings::default());
        assert!(store.saved().is_empty());
        let settings = ResumeSettings {
            enabled: true,
            rules: vec![ResumeRule {
                program: "nvim".into(),
                folder: None,
                args: Vec::new(),
                action: RuleAction::Allow,
            }],
        };
        store.save_settings(&settings).unwrap();
        store.save(&terminal("t_1")).unwrap();
        store.save(&terminal("t_2")).unwrap();
        let again = FileResumeStore::new(dir.path().join("terminals"));
        assert_eq!(again.settings(), settings);
        assert_eq!(again.saved().len(), 2);
        again.remove("t_1").unwrap();
        again.remove("t_1").unwrap();
        assert_eq!(again.saved(), vec![terminal("t_2")]);
        assert!(again.save(&terminal("../escape")).is_err());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&dir.path().join("terminals")), 0o700);
            assert_eq!(mode(&dir.path().join("terminals/saved")), 0o700);
            assert_eq!(mode(&dir.path().join("terminals/saved/t_2.json")), 0o600);
            assert_eq!(mode(&dir.path().join("terminals/settings.json")), 0o600);
        }
    }

    #[test]
    fn a_failed_audit_append_restores_files_and_the_previous_log() {
        for failure in ["partial write", "sync", "interrupted"] {
            let dir = tempfile::tempdir().unwrap();
            let store = FileResumeStore::new(dir.path().to_owned());
            let settings = ResumeSettings {
                enabled: true,
                rules: Vec::new(),
            };
            store.save_settings(&settings).unwrap();
            let saved = terminal("t_1");
            store.save(&saved).unwrap();
            let audit = ResumeAudit {
                at_ms: 1,
                fact: ResumeFact::Forget,
                target: saved.id.clone(),
                before: "saved".into(),
                after: "gone".into(),
                cause: ResumeCause::Person,
                initiator: "org:ana".into(),
            };
            let audit_path = dir.path().join("audit.jsonl");
            let original = ResumeAudit {
                fact: ResumeFact::Saved,
                ..audit.clone()
            };
            let mut before = serde_json::to_vec(&original).unwrap();
            before.push(b'\n');
            std::fs::write(&audit_path, &before).unwrap();
            let write = ResumeWrite {
                settings: Some(ResumeSettings::default()),
                phase: Some(ResumePhase::Off),
                pending: None,
                save: Vec::new(),
                remove: vec![saved.id.clone()],
                audits: vec![audit.clone()],
            };
            let result = std::panic::catch_unwind(|| {
                store.commit_with_audit(&write, |file, lines| {
                    let written = if failure == "sync" { lines.len() } else { 8 };
                    file.write_all(&lines[..written])?;
                    assert_ne!(failure, "interrupted", "interrupted transaction");
                    Err(io::Error::other("injected audit failure"))
                })
            });
            if failure == "interrupted" {
                assert!(result.is_err());
                assert!(store.journal().exists());
            } else {
                assert_eq!(result.unwrap(), Err("injected audit failure".into()));
            }
            drop(store);
            let reopened = FileResumeStore::new(dir.path().to_owned());
            assert_eq!(reopened.settings(), settings);
            assert!(!reopened.journal().exists());
            assert_eq!(reopened.saved(), vec![saved]);
            assert_eq!(std::fs::read(&audit_path).unwrap(), before);
            reopened.commit(&write).unwrap();
            let log = std::fs::read_to_string(audit_path).unwrap();
            let rows: Vec<ResumeAudit> = log
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect();
            assert_eq!(rows, vec![original, audit]);
            assert!(reopened.saved().is_empty());
            assert!(!reopened.settings().enabled);
        }
    }

    #[test]
    fn an_unrecoverable_startup_snapshot_stays_unavailable_until_reopened() {
        let dir = tempfile::tempdir().unwrap();
        let store = FileResumeStore::new(dir.path().to_owned());
        let settings = ResumeSettings {
            enabled: true,
            rules: Vec::new(),
        };
        store.save_settings(&settings).unwrap();
        let path = dir.path().join("audit.jsonl");
        let original = b"original evidence\n";
        std::fs::write(&path, original).unwrap();
        let rollback = ResumeRollback {
            files: Vec::new(),
            audit: Some(AuditPosition {
                previous_len: Some(original.len() as u64),
            }),
        };
        std::fs::write(store.journal(), serde_json::to_vec(&rollback).unwrap()).unwrap();
        std::fs::write(&path, b"short").unwrap();
        drop(store);

        let blocked = FileResumeStore::new(dir.path().to_owned());
        assert!(!blocked.settings().enabled);
        std::fs::write(&path, original).unwrap();
        assert!(blocked.save_settings(&ResumeSettings::default()).is_err());
        assert!(blocked.journal().exists());
        assert_eq!(
            FileResumeStore::new(dir.path().to_owned()).settings(),
            settings
        );
    }

    #[test]
    fn opening_the_store_ignores_an_unpublished_saved_file() {
        let dir = tempfile::tempdir().unwrap();
        let store = FileResumeStore::new(dir.path().to_owned());
        let committed = terminal("t_1");
        store.save(&committed).unwrap();
        let uncommitted = terminal("t_2");
        std::fs::write(
            dir.path().join("saved/.tmpInterrupted"),
            serde_json::to_vec(&uncommitted).unwrap(),
        )
        .unwrap();
        let reopened = FileResumeStore::new(dir.path().to_owned());
        assert_eq!(reopened.saved(), vec![committed]);
    }

    #[test]
    fn a_record_that_does_not_say_its_kind_is_not_read() {
        let dir = tempfile::tempdir().unwrap();
        let store = FileResumeStore::new(dir.path().join("terminals"));
        store.save(&terminal("t_1")).unwrap();
        let path = dir.path().join("terminals/saved/t_1.json");
        let mut json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(json["kind"], serde_json::json!({ "type": "shell" }));
        json.as_object_mut().unwrap().remove("kind");
        std::fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();
        assert!(store.saved().is_empty());
    }
}
