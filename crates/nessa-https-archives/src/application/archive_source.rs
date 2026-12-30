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
    Stopped,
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
            Self::Stopped => write!(f, "the download was stopped"),
        }
    }
}

impl std::error::Error for SourceFailure {}

pub type GoesOn = Box<dyn FnMut(u64) -> bool + Send>;

pub struct StagedArchive {
    file: File,
    path: PathBuf,
    goes_on: Option<GoesOn>,
}

impl StagedArchive {
    pub fn new(file: File, path: PathBuf) -> Self {
        Self {
            file,
            path,
            goes_on: None,
        }
    }

    pub fn watched(self, goes_on: GoesOn) -> Self {
        Self {
            goes_on: Some(goes_on),
            ..self
        }
    }

    pub fn stored(&mut self, bytes: u64) -> Result<(), SourceFailure> {
        let goes_on = self.goes_on.as_mut().is_none_or(|goes_on| goes_on(bytes));
        goes_on.then_some(()).ok_or(SourceFailure::Stopped)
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
