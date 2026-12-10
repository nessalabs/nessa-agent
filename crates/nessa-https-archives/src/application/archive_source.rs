use std::{
    fmt,
    fs::File,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceFailure {
    Unreachable(String),
    Refused(u16),
    TooLarge(u64),
    NotStored(String),
}

impl fmt::Display for SourceFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreachable(detail) => write!(f, "could not reach the release archive: {detail}"),
            Self::Refused(status) => {
                write!(f, "the release archive was refused with status {status}")
            }
            Self::TooLarge(limit) => {
                write!(f, "the release archive is larger than {limit} bytes")
            }
            Self::NotStored(detail) => {
                write!(f, "could not store the release archive: {detail}")
            }
        }
    }
}

impl std::error::Error for SourceFailure {}

#[derive(Debug)]
pub struct StagedArchive {
    file: File,
    path: PathBuf,
}

impl StagedArchive {
    pub fn new(file: File, path: PathBuf) -> Self {
        Self { file, path }
    }

    pub fn file_mut(&mut self) -> &mut File {
        &mut self.file
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

pub trait ArchiveSource: Send + Sync {
    fn download(
        &self,
        url: &str,
        at_most: u64,
        staged: &mut StagedArchive,
    ) -> Result<(), SourceFailure>;
}
