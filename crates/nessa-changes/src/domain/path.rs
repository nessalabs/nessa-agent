use std::fmt;

/// A path inside a repository as git names it: relative, `/` between
/// folders, never `.`, `..` or an empty part, no NUL, at most 4,096 bytes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RepoPath(String);

impl RepoPath {
    pub const MAX_BYTES: usize = 4096;

    pub fn parse(text: &str) -> Option<Self> {
        let parts_ok = text
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..");
        let ok = !text.is_empty()
            && text.len() <= Self::MAX_BYTES
            && !text.contains('\0')
            && !text.contains('\\')
            && parts_ok;
        ok.then(|| Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn parts(&self) -> impl Iterator<Item = &str> {
        self.0.split('/')
    }
}

impl fmt::Display for RepoPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
