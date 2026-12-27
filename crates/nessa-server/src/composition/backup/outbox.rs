use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

use async_trait::async_trait;
use nessa_attachments::domain::Attachment;
use nessa_local_storage::{create_directory, open, OpenMode};

use super::gateway::content_is_secret;
use nessa_backup::application::{CopiedStore, ExportSource, PinnedStore};
use nessa_backup::domain::{outbox_watermark, CapturedRecord, Sensitivity, SourceCut, StoreKind};

#[cfg(test)]
#[path = "../../../tests/backup/outbox_lock.rs"]
mod lock_tests;

pub struct OutboxDirectory {
    kind: StoreKind,
    root: PathBuf,
}

impl OutboxDirectory {
    pub fn new(kind: StoreKind, root: PathBuf) -> Self {
        Self { kind, root }
    }
}

#[async_trait]
impl ExportSource for OutboxDirectory {
    fn kind(&self) -> StoreKind {
        self.kind
    }

    async fn pin(&self) -> Result<Box<dyn PinnedStore>, ()> {
        let kind = self.kind;
        let root = self.root.clone();
        let cut = nessa_telemetry::blocking(move || read_outbox(kind, &root))
            .await
            .map_err(|_| ())??;
        Ok(Box::new(CopiedStore::new(cut)))
    }
}

struct Row {
    identity: String,
    len: u64,
    bytes: Vec<u8>,
}

fn read_outbox(kind: StoreKind, root: &Path) -> Result<SourceCut, ()> {
    let _lock = shared_outbox_lock(root)?;
    match fs::symlink_metadata(root) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return SourceCut::absent(kind).map_err(|_| ());
        }
        Err(_) => return Err(()),
        Ok(meta) if meta.file_type().is_symlink() || !meta.is_dir() => return Err(()),
        Ok(_) => {}
    }
    let mut rows = Vec::new();
    collect(root, root, &mut rows)?;
    rows.sort_by(|left, right| left.identity.cmp(&right.identity));
    let pairs: Vec<(&str, u64)> = rows
        .iter()
        .map(|row| (row.identity.as_str(), row.len))
        .collect();
    let watermark = outbox_watermark(&pairs).map_err(|_| ())?;
    let mut records = Vec::with_capacity(rows.len());
    for row in rows {
        let sensitivity = if content_is_secret(&row.bytes) {
            Sensitivity::Secret
        } else {
            Sensitivity::Public
        };
        records
            .push(CapturedRecord::new(kind, row.identity, sensitivity, row.bytes).map_err(|_| ())?);
    }
    SourceCut::new(kind, watermark, records, Vec::new()).map_err(|_| ())
}

fn collect(root: &Path, directory: &Path, rows: &mut Vec<Row>) -> Result<(), ()> {
    let mut pending = Vec::new();
    let mut total = 0u64;
    list_rows(directory, &mut pending, &mut total)?;
    for path in pending {
        rows.push(read_row(root, &path)?);
    }
    Ok(())
}

fn list_rows(directory: &Path, pending: &mut Vec<PathBuf>, total: &mut u64) -> Result<(), ()> {
    let entries = fs::read_dir(directory).map_err(|_| ())?;
    for entry in entries {
        let entry = entry.map_err(|_| ())?;
        let path = entry.path();
        let meta = fs::symlink_metadata(&path).map_err(|_| ())?;
        if meta.file_type().is_symlink() {
            return Err(());
        }
        if meta.is_dir() {
            list_rows(&path, pending, total)?;
            continue;
        }
        if !meta.is_file() {
            return Err(());
        }
        count_toward_budget(pending.len(), total, meta.len())?;
        pending.push(path);
    }
    Ok(())
}

pub(crate) const OUTBOX_FILES: usize = 64;
pub(crate) const OUTBOX_BYTES: u64 = 1024 * 1024 * 1024;

fn count_toward_budget(counted: usize, total: &mut u64, len: u64) -> Result<(), ()> {
    if counted >= OUTBOX_FILES {
        return Err(());
    }
    let next = total.checked_add(len).ok_or(())?;
    if next > OUTBOX_BYTES {
        return Err(());
    }
    *total = next;
    Ok(())
}

fn shared_outbox_lock(root: &Path) -> Result<File, ()> {
    let Some(parent) = root
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    else {
        return Err(());
    };
    match fs::symlink_metadata(parent) {
        Ok(meta) if meta.is_dir() => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            create_directory(parent).map_err(|_| ())?;
        }
        _ => return Err(()),
    }
    let file = open(&root.with_extension("lock"), OpenMode::OpenOrCreate).map_err(|_| ())?;
    file.lock_shared().map_err(|_| ())?;
    Ok(file)
}

fn open_nofollow(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "an outbox file is opened without following a link",
        ));
    }
    options.open(path)
}

fn read_row(root: &Path, path: &Path) -> Result<Row, ()> {
    let identity = relative_identity(root, path)?;
    let file = open_nofollow(path).map_err(|_| ())?;
    let opened = file.metadata().map_err(|_| ())?;
    if !opened.is_file() {
        return Err(());
    }
    let len = opened.len();
    if len > Attachment::MAX_BYTES {
        return Err(());
    }
    let mut bytes = Vec::new();
    file.take(len).read_to_end(&mut bytes).map_err(|_| ())?;
    if bytes.len() as u64 != len {
        return Err(());
    }
    Ok(Row {
        identity,
        len,
        bytes,
    })
}

fn relative_identity(root: &Path, path: &Path) -> Result<String, ()> {
    let relative = path.strip_prefix(root).map_err(|_| ())?;
    let mut parts = Vec::new();
    for component in relative.components() {
        match component {
            Component::Normal(part) => {
                let part = part.to_str().ok_or(())?;
                parts.push(part);
            }
            _ => return Err(()),
        }
    }
    if parts.is_empty() {
        return Err(());
    }
    Ok(parts.join("/"))
}
