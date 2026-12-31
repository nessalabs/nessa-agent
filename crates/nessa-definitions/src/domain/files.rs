use std::collections::BTreeMap;

use nessa_projection_core::slice::clipped_encoded;
use sha2::{Digest, Sha256};

use super::header::{body_at, Invalid, Why};

pub const MAX_FILES: usize = 100;
pub const MAX_PATH_BYTES: usize = 200;
pub const MAX_PATHS_BYTES: usize = 16 * 1024;
pub const MAX_FILE_BYTES: usize = 256 * 1024;
pub const MAX_FILES_BYTES: usize = 1024 * 1024;
const QUOTES: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub path: String,
    pub text: Option<String>,
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub text: String,
    pub next: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Files(BTreeMap<String, String>);

impl Files {
    pub fn new(files: impl IntoIterator<Item = (String, String)>) -> Result<Self, Invalid> {
        let mut kept = BTreeMap::new();
        for (path, text) in files {
            if !inside(&path) || text.contains('\0') {
                return Err(Invalid::file(&path, Why::Path));
            }
            if kept.insert(path.clone(), text).is_some() {
                return Err(Invalid::file(&path, Why::Twice));
            }
            if kept.len() > MAX_FILES {
                return Err(Invalid::file(&path, Why::TooMany));
            }
        }
        let paths: usize = kept.keys().map(String::len).sum();
        let largest = kept.iter().max_by_key(|(_, text)| text.len());
        let largest = largest.map_or(("", 0), |(path, text)| (path.as_str(), text.len()));
        let all: usize = kept.values().map(String::len).sum();
        if paths > MAX_PATHS_BYTES {
            return Err(Invalid::file(largest.0, Why::TooMany));
        }
        if largest.1 > MAX_FILE_BYTES || all > MAX_FILES_BYTES {
            return Err(Invalid::file(largest.0, Why::TooLarge));
        }
        Ok(Self(kept))
    }

    pub fn joined(base: Option<&Self>, pieces: Vec<Piece>) -> Result<Self, Invalid> {
        let whole = |piece: Piece| {
            let missing = || Invalid::file(&piece.path, Why::Missing);
            let before = || {
                base.and_then(|base| base.get(&piece.path))
                    .ok_or_else(missing)
            };
            let text = match &piece.text {
                None => before()?.to_owned(),
                Some(text) if piece.start == 0 && piece.end == 0 => text.clone(),
                Some(text) => {
                    let before = before()?;
                    let ends = before.len().checked_sub(piece.end).ok_or_else(missing)?;
                    if piece.start > ends {
                        return Err(missing());
                    }
                    let start = before.get(..piece.start).ok_or_else(missing)?;
                    let end = before.get(ends..).ok_or_else(missing)?;
                    let unended = !start.is_empty()
                        && piece.start == body_at(before)
                        && !start.ends_with('\n')
                        && !text.is_empty();
                    let line = if unended { "\n" } else { "" };
                    format!("{start}{line}{text}{end}")
                }
            };
            Ok((piece.path, text))
        };
        Self::new(
            pieces
                .into_iter()
                .map(whole)
                .collect::<Result<Vec<_>, _>>()?,
        )
    }

    pub fn with(&self, path: &str, text: String) -> Result<Self, Invalid> {
        let mut files = self.0.clone();
        files.insert(path.to_owned(), text);
        Self::new(files)
    }

    pub fn get(&self, path: &str) -> Option<&str> {
        self.0.get(path).map(String::as_str)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str()))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn digest(&self) -> String {
        let mut digest = Sha256::new();
        for (path, text) in &self.0 {
            for part in [path, text] {
                digest.update((part.len() as u64).to_be_bytes());
                digest.update(part);
            }
        }
        hex(&digest.finalize())
    }
}

pub fn part(text: &str, from: usize, most_json_bytes: usize) -> Option<Part> {
    let rest = text.get(from..)?;
    let text = clipped_encoded(rest, most_json_bytes.saturating_sub(QUOTES));
    let more = text.len() < rest.len();
    Some(Part {
        next: more.then_some(from + text.len()),
        text: text.to_owned(),
    })
}

pub fn text_digest(text: &str) -> String {
    hex(&Sha256::digest(text))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn inside(path: &str) -> bool {
    (1..=MAX_PATH_BYTES).contains(&path.len())
        && !path.contains('\\')
        && !path.contains(':')
        && !path.chars().any(char::is_control)
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != ".." && part.trim() == part)
}
