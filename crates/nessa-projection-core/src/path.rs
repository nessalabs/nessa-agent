//! Repository-relative path invariant (`RepoPath`).

use std::fmt;

/// A path inside a repository as git names it: relative, `/` between
/// folders, never `.`, `..` or an empty part, no NUL, no `\`, at most 4,096 bytes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RepoPath(String);

impl RepoPath {
    /// Maximum allowed byte length of a repository path.
    pub const MAX_BYTES: usize = 4096;

    /// Checks whether `bytes` satisfy the [`RepoPath`] syntax invariant.
    pub fn is_valid_bytes(bytes: &[u8]) -> bool {
        if bytes.is_empty() || bytes.len() > Self::MAX_BYTES {
            return false;
        }
        let mut seg_start = 0usize;
        let mut i = 0usize;
        while i < bytes.len() {
            let b = bytes[i];
            if b == 0 || b == b'\\' {
                return false;
            }
            if b == b'/' {
                let seg = &bytes[seg_start..i];
                if seg.is_empty() || seg == b"." || seg == b".." {
                    return false;
                }
                seg_start = i + 1;
            }
            i += 1;
        }
        let last = &bytes[seg_start..];
        !last.is_empty() && last != b"." && last != b".."
    }

    /// Parses `text` as a valid repository-relative path.
    pub fn parse(text: &str) -> Option<Self> {
        Self::is_valid_bytes(text.as_bytes()).then(|| Self(text.to_owned()))
    }

    /// Underlying path string.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Path components separated by `/`.
    pub fn parts(&self) -> impl Iterator<Item = &str> {
        self.0.split('/')
    }
}

impl fmt::Display for RepoPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_repo_paths() {
        assert!(RepoPath::parse("").is_none());
        assert!(RepoPath::parse("/a/b").is_none());
        assert!(RepoPath::parse("a/b/").is_none());
        assert!(RepoPath::parse("a//b").is_none());
        assert!(RepoPath::parse(".").is_none());
        assert!(RepoPath::parse("..").is_none());
        assert!(RepoPath::parse("a/../b").is_none());
        assert!(RepoPath::parse("a/./b").is_none());
        assert!(RepoPath::parse("a\\b").is_none());
        assert!(RepoPath::parse("a\0b").is_none());
        assert!(RepoPath::parse(&"a".repeat(RepoPath::MAX_BYTES + 1)).is_none());
    }

    #[test]
    fn accepts_valid_repo_paths() {
        let p = RepoPath::parse("src/domain/path.rs").unwrap();
        assert_eq!(p.as_str(), "src/domain/path.rs");
        assert_eq!(
            p.parts().collect::<Vec<_>>(),
            vec!["src", "domain", "path.rs"]
        );
        assert!(RepoPath::parse(&"a".repeat(RepoPath::MAX_BYTES)).is_some());
    }
}
