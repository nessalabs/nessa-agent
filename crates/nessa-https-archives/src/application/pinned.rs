use std::{
    io::{self, Read, Seek},
    path::Path,
};

use sha2::{Digest, Sha256};

use super::{ArchiveSource, SourceFailure, StagedArchive};

#[derive(Clone, Copy, Debug)]
pub struct Pin<'a> {
    pub url: &'a str,
    pub bytes: u64,
    pub sha256: &'a str,
}

#[derive(Debug)]
pub enum PinnedFailure {
    Source(SourceFailure),
    Storage(io::Error),
    Unverified,
}

impl From<io::Error> for PinnedFailure {
    fn from(error: io::Error) -> Self {
        Self::Storage(error)
    }
}

pub fn download_pinned(
    archives: &dyn ArchiveSource,
    pin: Pin<'_>,
    staged: &mut StagedArchive,
) -> Result<(), PinnedFailure> {
    archives
        .download(pin.url, pin.bytes, staged)
        .map_err(PinnedFailure::Source)?;
    let file = staged.file_mut();
    file.rewind()?;
    if !is_exactly(file, pin.bytes, pin.sha256)? {
        return Err(PinnedFailure::Unverified);
    }
    file.rewind()?;
    Ok(())
}

pub fn is_file_exactly(path: &Path, bytes: u64, sha256: &str) -> io::Result<bool> {
    is_exactly(&mut std::fs::File::open(path)?, bytes, sha256)
}

fn is_exactly(file: &mut impl Read, bytes: u64, sha256: &str) -> io::Result<bool> {
    let mut hasher = Sha256::new();
    let read = io::copy(&mut file.take(bytes + 1), &mut hasher)?;
    let found: String = hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Ok(read == bytes && found == sha256)
}
