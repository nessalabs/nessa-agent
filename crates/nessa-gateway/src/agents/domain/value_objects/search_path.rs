use std::{error::Error, fmt, path::Path};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchPath(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchPathError {
    TooLong,
    Control,
    NoAbsoluteEntry,
}

impl fmt::Display for SearchPathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooLong => "search path exceeds its length limit",
            Self::Control => "search path contains control characters",
            Self::NoAbsoluteEntry => "search path has no absolute entry",
        })
    }
}

impl Error for SearchPathError {}

impl SearchPath {
    const SYSTEM_ENTRIES: &'static str = "/usr/bin:/bin:/usr/sbin:/sbin";

    pub const LIMIT: usize = 4096;

    pub fn system() -> Self {
        Self(Self::SYSTEM_ENTRIES.into())
    }

    pub fn parse(reported: &str) -> Result<Self, SearchPathError> {
        if reported.len() > Self::LIMIT {
            return Err(SearchPathError::TooLong);
        }
        if reported.chars().any(char::is_control) {
            return Err(SearchPathError::Control);
        }
        Self::from_entries(reported.split(':')).ok_or(SearchPathError::NoAbsoluteEntry)
    }

    pub fn excluding(&self, directory: &Path) -> Option<Self> {
        let Some(directory) = directory.to_str() else {
            return Some(self.clone());
        };
        let directory = directory.trim_end_matches('/');
        Self::from_entries(
            self.0
                .split(':')
                .filter(|entry| entry.trim_end_matches('/') != directory),
        )
    }

    pub fn followed_by(&self, other: &Self) -> Result<Self, SearchPathError> {
        let mut entries: Vec<&str> = self.0.split(':').collect();
        for entry in other.0.split(':') {
            if !entries.contains(&entry) {
                entries.push(entry);
            }
        }
        let combined = entries.join(":");
        if combined.len() > Self::LIMIT {
            return Err(SearchPathError::TooLong);
        }
        Ok(Self(combined))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn entries(&self) -> impl Iterator<Item = &Path> {
        self.0.split(':').map(Path::new)
    }

    fn from_entries<'a>(entries: impl Iterator<Item = &'a str>) -> Option<Self> {
        let kept: Vec<&str> = entries.filter(|entry| entry.starts_with('/')).collect();
        (!kept.is_empty()).then(|| Self(kept.join(":")))
    }
}

#[cfg(test)]
#[path = "../../../../tests/agents/search_path.rs"]
mod tests;
