//! The runs of this computer, kept on this computer.
//!
//! ```text
//! Raised ─────────────────────────────────▶ line ─┐
//! Failed ─ still room among those alike ──▶ line ─┴▶ runs.log ─ full ─▶ runs.log.1
//!        └ no room for 10 minutes ────────▶ counted, told with the next
//! ```
//!
//! Of failures alike, ten minutes have room for 20 that somebody waited for,
//! since each may have shown its code to a person, and for one of work that
//! nobody waits for.
//!
//! Each line is one JSON object. The file and the one before it are each at
//! most the size they were opened with, so the oldest lines go first. A line
//! that was cut off (a full disk, a power cut) is ended before the next one.
use crate::{
    application::Sink,
    domain::{Event, Failure, Shape, StartedBy, Value},
};
use serde_json::{json, Map, Value as Json};
use std::{
    collections::HashMap,
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    time::{Duration, SystemTime},
};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

/// How large the file, and the one before it, may be.
pub const RUN_LOG_BYTES: u64 = 4 * 1024 * 1024;
const ROOM_AGAIN_AFTER: Duration = Duration::from_secs(10 * 60);
const MOST_ALIKE: u32 = 20;
const MOST_REMEMBERED: usize = 128;

/// Keeps what runs raise in a file that stays on this computer.
pub struct RunLog {
    kept: Mutex<Kept>,
}

struct Kept {
    file: BoundedFile,
    said: Said,
}

impl RunLog {
    /// Keep them in the file at `path`, whose directory exists.
    ///
    /// # Errors
    /// The file could not be opened.
    pub fn open(path: PathBuf) -> io::Result<Self> {
        Self::bounded(path, RUN_LOG_BYTES)
    }

    fn bounded(path: PathBuf, limit: u64) -> io::Result<Self> {
        Ok(Self {
            kept: Mutex::new(Kept {
                file: BoundedFile::open(path, limit)?,
                said: Said::default(),
            }),
        })
    }
}

impl Sink for RunLog {
    fn wants(&self, shape: &Shape) -> bool {
        matches!(shape, Shape::Raised { .. } | Shape::Failed { .. })
    }

    fn emit(&self, event: &Event) {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let again = match event.shape() {
            Shape::Failed { by, failure, .. } => match kept.said.say(by, failure, event.at()) {
                Some(again) => again,
                None => return,
            },
            _ => 0,
        };
        if let Some(line) = line(event, again) {
            let _ = kept.file.write(&line);
        }
    }
}

fn line(event: &Event, again: u64) -> Option<String> {
    let at = OffsetDateTime::from(event.at()).format(&Rfc3339).ok()?;
    let (run, by) = match event.shape() {
        Shape::Raised { run, by } | Shape::Failed { run, by, .. } => (run, by),
        _ => return None,
    };
    let mut told = Map::new();
    told.insert("at".into(), at.into());
    told.insert("run".into(), run.as_str().into());
    told.insert("by".into(), by.name().into());
    told.insert("event".into(), event.name().into());
    if let Shape::Failed {
        failure,
        took,
        before,
        ..
    } = event.shape()
    {
        told.insert("part".into(), failure.part().into());
        told.insert("step".into(), failure.step().into());
        told.insert("problem".into(), failure.problem().into());
        if let Some(status) = failure.answered() {
            told.insert("status".into(), status.into());
        }
        if let Some(took) = took {
            told.insert("tookMs".into(), whole(*took));
        }
        if again > 0 {
            told.insert("again".into(), again.into());
        }
        let steps: Vec<Json> = before
            .steps()
            .map(|step| json!([whole(step.after), step.name]))
            .collect();
        told.insert("before".into(), steps.into());
        if before.dropped() > 0 {
            told.insert("beforeThat".into(), before.dropped().into());
        }
    }
    let details: Map<String, Json> = event
        .attributes()
        .iter()
        .map(|(key, value)| (key.to_owned(), detail(value)))
        .collect();
    if !details.is_empty() {
        told.insert("details".into(), details.into());
    }
    Some(Json::Object(told).to_string() + "\n")
}

fn whole(time: Duration) -> Json {
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX).into()
}

fn detail(value: &Value) -> Json {
    match value {
        Value::Text(text) => text.as_ref().into(),
        Value::Int(number) => (*number).into(),
        Value::Float(number) => (*number).into(),
        Value::Bool(is) => (*is).into(),
    }
}

#[derive(Default)]
struct Said(HashMap<(StartedBy, Failure), Alike>);

struct Alike {
    since: SystemTime,
    told: u32,
    untold: u64,
}

impl Alike {
    fn is_over(&self, now: SystemTime) -> bool {
        !now.duration_since(self.since)
            .is_ok_and(|age| age < ROOM_AGAIN_AFTER)
    }
}

fn room(by: &StartedBy) -> u32 {
    match by {
        StartedBy::Request(_) => MOST_ALIKE,
        StartedBy::Work(_) => 1,
    }
}

impl Said {
    fn say(&mut self, by: &StartedBy, failure: &Failure, now: SystemTime) -> Option<u64> {
        let problem = (*by, failure.clone());
        if let Some(alike) = self.0.get_mut(&problem) {
            if alike.is_over(now) {
                alike.since = now;
                alike.told = 0;
            }
            if alike.told == room(by) {
                alike.untold += 1;
                return None;
            }
            alike.told += 1;
            return Some(std::mem::take(&mut alike.untold));
        }
        if self.0.len() == MOST_REMEMBERED {
            let oldest = self
                .0
                .iter()
                .min_by_key(|(_, alike)| (alike.untold > 0 && !alike.is_over(now), alike.since));
            if let Some(oldest) = oldest.map(|(problem, _)| problem.clone()) {
                self.0.remove(&oldest);
            }
        }
        let first = Alike {
            since: now,
            told: 1,
            untold: 0,
        };
        self.0.insert(problem, first);
        Some(0)
    }
}

struct BoundedFile {
    path: PathBuf,
    limit: u64,
    open: Option<(File, u64)>,
}

impl BoundedFile {
    fn open(path: PathBuf, limit: u64) -> io::Result<Self> {
        let open = Some(appending(&path)?);
        Ok(Self { path, limit, open })
    }

    fn write(&mut self, line: &str) -> io::Result<()> {
        let size = line.len() as u64;
        if size > self.limit {
            return Ok(());
        }
        let (file, held) = match self.open.take() {
            Some(open) => open,
            None => appending(&self.path)?,
        };
        let (mut file, held) = if held + size > self.limit {
            drop(file);
            fs::rename(&self.path, previous(&self.path))?;
            appending(&self.path)?
        } else {
            (file, held)
        };
        file.write_all(line.as_bytes())?;
        self.open = Some((file, held + size));
        Ok(())
    }
}

fn previous(path: &Path) -> PathBuf {
    let mut name = path.file_name().map(OsString::from).unwrap_or_default();
    name.push(".1");
    path.with_file_name(name)
}

fn appending(path: &Path) -> io::Result<(File, u64)> {
    let mut options = OpenOptions::new();
    options.read(true).append(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    if fs::symlink_metadata(path).is_ok_and(|found| !found.is_file()) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut file = options.open(path)?;
    let mut held = file.metadata()?.len();
    if held > 0 {
        let mut last = [0];
        file.seek(SeekFrom::End(-1))?;
        file.read_exact(&mut last)?;
        if last != *b"\n" {
            file.write_all(b"\n")?;
            held += 1;
        }
    }
    Ok((file, held))
}

#[cfg(test)]
#[path = "run_log_tests.rs"]
mod tests;
