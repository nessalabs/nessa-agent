use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

use super::header::{Invalid, Why};

pub const MAX_FILES: usize = 64;
pub const MAX_PATH_BYTES: usize = 200;
pub const MAX_FILES_JSON_BYTES: usize = 55_296;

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
        let files = Self(kept);
        if files.json_bytes() > MAX_FILES_JSON_BYTES {
            let largest = files.0.iter().max_by_key(|(_, text)| text.len());
            let path = largest.map_or("", |(path, _)| path.as_str());
            return Err(Invalid::file(path, Why::TooLarge));
        }
        Ok(files)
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
        let digest = digest.finalize();
        digest.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn json_bytes(&self) -> usize {
        let files = self.0.iter();
        let around = r#"{"path":,"text":},"#.len();
        let each: usize = files
            .map(|(path, text)| around + json_text_bytes(path) + json_text_bytes(text))
            .sum();
        1 + each
    }
}

pub fn json_text_bytes(text: &str) -> usize {
    let bytes = text.bytes().map(|byte| match byte {
        b'"' | b'\\' | b'\n' | b'\r' | b'\t' | 0x08 | 0x0c => 2,
        0x00..=0x1f => 6,
        _ => 1,
    });
    2 + bytes.sum::<usize>()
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
