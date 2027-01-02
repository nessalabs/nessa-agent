use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use flate2::read::GzDecoder;
use nessa_https_archives::application::{
    download_pinned, ArchiveSource, Pin, PinnedFailure, SourceFailure, StagedArchive,
};

use crate::speech::application::{GoesOn, ModelShelf, PartFolder};
use crate::speech::domain::{ModelFile, NotFetched, SpeechFiles};

const PART: &str = "part-";
const PACKED: &str = "packed";
const PLACING: &str = ".placing";
const LEFT_BEHIND_AFTER: Duration = Duration::from_secs(60 * 60);

pub type Archives = Box<dyn Fn() -> Result<Arc<dyn ArchiveSource>, NotFetched> + Send + Sync>;

pub struct FolderShelf {
    root: Option<PathBuf>,
    files: SpeechFiles,
    archives: Archives,
}

struct Folder {
    root: PathBuf,
    part: PathBuf,
    placed: PathBuf,
    files: SpeechFiles,
    archives: Arc<dyn ArchiveSource>,
}

fn holds_all(folder: &Path, files: &SpeechFiles) -> bool {
    files.each().iter().all(|file| {
        fs::metadata(folder.join(file.name))
            .is_ok_and(|found| found.is_file() && found.len() == file.bytes)
    })
}

fn place_alone(root: &Path) -> io::Result<File> {
    let turn = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join(PLACING))?;
    turn.lock()?;
    Ok(turn)
}

fn being_filled(entry: &fs::DirEntry) -> bool {
    let is_part = entry.file_name().to_string_lossy().starts_with(PART);
    is_part
        && entry
            .metadata()
            .and_then(|found| found.modified())
            .is_ok_and(|changed| {
                nessa_timer::clock::wall_now()
                    .duration_since(changed)
                    .is_ok_and(|age| age < LEFT_BEHIND_AFTER)
            })
}

fn not_written(error: io::Error) -> NotFetched {
    crate::host_log::warn(format!("the speech model was not written: {error}"));
    match error.kind() {
        io::ErrorKind::InvalidInput | io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof => {
            NotFetched::Damaged
        }
        _ => NotFetched::NotWritten,
    }
}

fn not_downloaded(failure: PinnedFailure) -> NotFetched {
    match failure {
        PinnedFailure::Source(SourceFailure::NotStored(why)) => not_written(io::Error::other(why)),
        PinnedFailure::Source(failure) => {
            crate::host_log::warn(format!("the speech model was not fetched: {failure}"));
            NotFetched::Unreachable
        }
        PinnedFailure::Storage(error) => not_written(error),
        PinnedFailure::Unverified => {
            crate::host_log::warn("the speech model's digest differs");
            NotFetched::Damaged
        }
    }
}

fn unpack(packed: &mut File, file: &ModelFile, unpacked: PathBuf) -> Result<(), NotFetched> {
    let mut unpacked = File::create_new(unpacked).map_err(not_written)?;
    let mut bytes = GzDecoder::new(packed).take(file.bytes + 1);
    let written = io::copy(&mut bytes, &mut unpacked).map_err(not_written)?;
    if written != file.bytes {
        crate::host_log::warn("the speech model has another size");
        return Err(NotFetched::Damaged);
    }
    unpacked.sync_all().map_err(not_written)
}

impl PartFolder for Folder {
    fn get(&self, file: &ModelFile, goes_on: GoesOn) -> Result<(), NotFetched> {
        let path = self.part.join(PACKED);
        let packed = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)
            .map_err(not_written)?;
        let mut packed = StagedArchive::new(packed, path.clone()).watched(goes_on);
        let pin = Pin {
            url: &file.address,
            bytes: file.packed_bytes,
            sha256: file.sha256,
        };
        download_pinned(self.archives.as_ref(), pin, &mut packed).map_err(not_downloaded)?;
        unpack(packed.file_mut(), file, self.part.join(file.name))?;
        drop(packed);
        fs::remove_file(path).map_err(not_written)
    }

    fn place(&self) -> Result<(), NotFetched> {
        let _turn = place_alone(&self.root).map_err(not_written)?;
        if holds_all(&self.placed, &self.files) {
            self.remove();
            return Ok(());
        }
        if self.placed.exists() {
            fs::remove_dir_all(&self.placed).map_err(not_written)?;
        }
        fs::rename(&self.part, &self.placed).map_err(not_written)
    }

    fn remove(&self) {
        let _ = fs::remove_dir_all(&self.part);
    }
}

impl FolderShelf {
    pub fn new(root: Option<PathBuf>, files: SpeechFiles, archives: Archives) -> Self {
        Self {
            root,
            files,
            archives,
        }
    }

    fn folder(&self) -> Option<PathBuf> {
        Some(self.root.as_ref()?.join(self.files.folder()))
    }
}

impl ModelShelf for FolderShelf {
    fn placed(&self) -> Option<PathBuf> {
        let folder = self.folder()?;
        holds_all(&folder, &self.files).then_some(folder)
    }

    fn sweep(&self) {
        let Some(root) = &self.root else { return };
        let kept = self.files.folder();
        for entry in fs::read_dir(root).into_iter().flatten().flatten() {
            let name = entry.file_name();
            if name != kept.as_str() && name != PLACING && !being_filled(&entry) {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }

    fn begin(&self) -> Result<Box<dyn PartFolder>, NotFetched> {
        let (Some(root), Some(placed)) = (&self.root, self.folder()) else {
            return Err(NotFetched::NotWritten);
        };
        let archives = (self.archives)()?;
        let mut name = [0u8; 8];
        getrandom::fill(&mut name).map_err(|_| NotFetched::NotWritten)?;
        let name: String = name.iter().map(|byte| format!("{byte:02x}")).collect();
        let part = root.join(format!("{PART}{name}"));
        fs::create_dir_all(root).map_err(not_written)?;
        fs::create_dir(&part).map_err(not_written)?;
        Ok(Box::new(Folder {
            root: root.clone(),
            part,
            placed,
            files: self.files.clone(),
            archives,
        }))
    }

    fn discard(&self) {
        let (Some(root), Some(folder)) = (&self.root, self.folder()) else {
            return;
        };
        let _turn = place_alone(root);
        let _ = fs::remove_dir_all(folder);
    }
}
