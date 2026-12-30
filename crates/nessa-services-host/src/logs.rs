use std::{
    fs::{self, File, OpenOptions},
    io::{self, ErrorKind, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use async_trait::async_trait;
use nessa_services::{
    application::{LogPart, Logs, StoreProblem},
    domain::ServiceId,
};

const LIMIT: u64 = 8 * 1024 * 1024;
const TAIL: u64 = 64 * 1024;
const CUT: &str =
    "[Nessa removed older lines here. Lines written at that moment may be missing.]\n";

#[derive(Clone)]
pub struct LogFiles {
    folder: PathBuf,
    limit: u64,
    cuts: Arc<Mutex<()>>,
}

impl LogFiles {
    pub fn new(folder: PathBuf) -> Self {
        Self::with_limit(folder, LIMIT)
    }

    pub fn with_limit(folder: PathBuf, limit: u64) -> Self {
        Self {
            folder,
            limit,
            cuts: Arc::default(),
        }
    }

    fn of_service(&self, service: &ServiceId) -> PathBuf {
        self.folder.join(service.as_str())
    }

    pub(crate) fn file(&self, service: &ServiceId, run: u32) -> PathBuf {
        self.of_service(service).join(format!("{run}.log"))
    }

    pub(crate) fn make_room(&self, service: &ServiceId, run: u32) -> io::Result<()> {
        let folder = self.of_service(service);
        nessa_local_storage::create_directory(&self.folder)?;
        nessa_local_storage::create_directory(&folder)?;
        for old in fs::read_dir(&folder)? {
            let old = old?.path();
            if old != self.file(service, run) {
                fs::remove_file(old)?;
            }
        }
        Ok(())
    }

    fn alone<T>(&self, work: impl FnOnce() -> T) -> T {
        let _one = self.cuts.lock().unwrap_or_else(PoisonError::into_inner);
        work()
    }
}

fn read_between(file: &mut File, start: u64, end: u64) -> io::Result<Vec<u8>> {
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.take(end.saturating_sub(start))
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn after_a_line(bytes: &[u8]) -> &[u8] {
    let line = bytes.iter().position(|byte| *byte == b'\n');
    line.map_or(bytes, |end| &bytes[end + 1..])
}

fn cut(path: &Path, limit: u64) -> io::Result<()> {
    let mut file = OpenOptions::new().read(true).write(true).open(path)?;
    let length = file.metadata()?.len();
    let Some(skipped) = nessa_services_core::cut(length, limit) else {
        return Ok(());
    };
    let kept = read_between(&mut file, skipped, length)?;
    let kept = after_a_line(&kept);
    file.seek(SeekFrom::Start(0))?;
    file.write_all(CUT.as_bytes())?;
    file.write_all(kept)?;
    file.set_len((CUT.len() + kept.len()) as u64)
}

fn tail(path: &Path) -> io::Result<LogPart> {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(LogPart::default()),
        Err(error) => return Err(error),
    };
    let length = file.metadata()?.len();
    let start = length.saturating_sub(TAIL);
    let bytes = read_between(&mut file, start, length)?;
    let shown = if start == 0 {
        &bytes[..]
    } else {
        after_a_line(&bytes)
    };
    Ok(LogPart {
        text: String::from_utf8_lossy(shown).into_owned(),
        cut: start > 0,
    })
}

#[async_trait]
impl Logs for LogFiles {
    async fn tail(&self, service: &ServiceId, run: u32) -> Result<LogPart, StoreProblem> {
        let (logs, path) = (self.clone(), self.file(service, run));
        nessa_telemetry::blocking(move || logs.alone(|| tail(&path)))
            .await
            .map_err(|error| StoreProblem(error.to_string()))?
            .map_err(|error| StoreProblem(error.to_string()))
    }

    async fn say(&self, service: &ServiceId, run: u32, line: &str) {
        let (logs, id, line) = (self.clone(), service.clone(), format!("{line}\n"));
        let done = nessa_telemetry::blocking(move || {
            logs.make_room(&id, run)?;
            let mut file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(logs.file(&id, run))?;
            file.write_all(line.as_bytes())
        })
        .await;
        if !matches!(done, Ok(Ok(()))) {
            tracing::warn!(
                service = service.as_str(),
                ?done,
                "a service's log could not be written"
            );
        }
    }

    async fn keep_within_limit(&self, service: &ServiceId, run: u32) {
        let (logs, path) = (self.clone(), self.file(service, run));
        let done = nessa_telemetry::blocking(move || logs.alone(|| cut(&path, logs.limit))).await;
        match done {
            Ok(Ok(())) => {}
            Ok(Err(error)) if error.kind() == ErrorKind::NotFound => {}
            Ok(Err(error)) => {
                tracing::warn!(%error, service = service.as_str(), "a service's log could not be cut");
            }
            Err(error) => {
                tracing::warn!(%error, service = service.as_str(), "a service's log could not be cut");
            }
        }
    }

    async fn remove(&self, service: &ServiceId) {
        let folder = self.of_service(service);
        let done = nessa_telemetry::blocking(move || fs::remove_dir_all(folder)).await;
        if let Ok(Err(error)) = done {
            if error.kind() != ErrorKind::NotFound {
                tracing::warn!(%error, service = service.as_str(), "a service's log could not be removed");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_read_stops_where_the_log_ended_when_it_began() {
        let mut file = tempfile::tempfile().expect("a file");
        file.write_all(b"first\nsecond\nwritten meanwhile\n")
            .expect("lines");
        assert_eq!(read_between(&mut file, 6, 13).expect("read"), b"second\n");
    }
}
