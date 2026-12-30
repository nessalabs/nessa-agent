use std::fs::{self, File};
use std::io::{self, Write};
use std::path::PathBuf;

use flate2::write::GzDecoder;
use sha2::{Digest, Sha256};

use crate::speech::application::{ModelShelf, NewPart, PartFolder};
use crate::speech::domain::{ModelFile, NotFetched, SpeechFiles};

const PART: &str = "part-";

pub struct FolderShelf {
    root: Option<PathBuf>,
    files: SpeechFiles,
}

struct Folder {
    part: PathBuf,
    placed: PathBuf,
}

struct Checked {
    file: File,
    digest: Sha256,
    written: u64,
    most: u64,
}

struct Part {
    unpacked: GzDecoder<Checked>,
    sha256: &'static str,
}

fn not_written(error: io::Error) -> NotFetched {
    eprintln!("[nessa] the speech model was not written: {error}");
    match error.kind() {
        io::ErrorKind::InvalidInput | io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof => {
            NotFetched::Damaged
        }
        _ => NotFetched::NotWritten,
    }
}

impl Write for Checked {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.written + bytes.len() as u64 > self.most {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "more bytes than the model has",
            ));
        }
        let count = self.file.write(bytes)?;
        self.digest.update(&bytes[..count]);
        self.written += count as u64;
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

impl NewPart for Part {
    fn write(&mut self, packed: &[u8]) -> Result<u64, NotFetched> {
        self.unpacked.write_all(packed).map_err(not_written)?;
        Ok(self.unpacked.get_ref().written)
    }

    fn finish(self: Box<Self>) -> Result<(), NotFetched> {
        let checked = self.unpacked.finish().map_err(not_written)?;
        checked.file.sync_all().map_err(not_written)?;
        let digest = checked
            .digest
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        if digest == self.sha256 {
            Ok(())
        } else {
            eprintln!("[nessa] the speech model's digest differs");
            Err(NotFetched::Damaged)
        }
    }
}

impl PartFolder for Folder {
    fn part(&self, file: &ModelFile) -> Result<Box<dyn NewPart + Send>, NotFetched> {
        let written = File::create_new(self.part.join(file.name)).map_err(not_written)?;
        Ok(Box::new(Part {
            unpacked: GzDecoder::new(Checked {
                file: written,
                digest: Sha256::new(),
                written: 0,
                most: file.bytes,
            }),
            sha256: file.sha256,
        }))
    }

    fn place(&self) -> Result<(), NotFetched> {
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
    pub fn new(root: Option<PathBuf>, files: SpeechFiles) -> Self {
        Self { root, files }
    }

    fn folder(&self) -> Option<PathBuf> {
        Some(self.root.as_ref()?.join(self.files.folder()))
    }
}

impl ModelShelf for FolderShelf {
    fn placed(&self) -> Option<PathBuf> {
        let folder = self.folder()?;
        self.files
            .each()
            .iter()
            .all(|file| {
                fs::metadata(folder.join(file.name))
                    .is_ok_and(|found| found.is_file() && found.len() == file.bytes)
            })
            .then_some(folder)
    }

    fn sweep(&self) {
        let Some(root) = &self.root else { return };
        let kept = self.files.folder();
        for entry in fs::read_dir(root).into_iter().flatten().flatten() {
            if entry.file_name() != kept.as_str() {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }

    fn begin(&self) -> Result<Box<dyn PartFolder>, NotFetched> {
        let (Some(root), Some(placed)) = (&self.root, self.folder()) else {
            return Err(NotFetched::NotWritten);
        };
        let mut name = [0u8; 8];
        getrandom::fill(&mut name).map_err(|_| NotFetched::NotWritten)?;
        let name: String = name.iter().map(|byte| format!("{byte:02x}")).collect();
        let part = root.join(format!("{PART}{name}"));
        fs::create_dir_all(root).map_err(not_written)?;
        fs::create_dir(&part).map_err(not_written)?;
        Ok(Box::new(Folder { part, placed }))
    }

    fn discard(&self) {
        if let Some(folder) = self.folder() {
            let _ = fs::remove_dir_all(folder);
        }
    }
}
