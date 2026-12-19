//! Pure change-listing value objects, normalization, and totals invariants.

use std::fmt;

/// The most files one listing names; past it the listing is truncated.
pub const MAX_LISTED_FILES: usize = 2000;
/// The most untracked files one listing reads; past it the listing is
/// truncated.
pub const MAX_UNTRACKED_FILES: usize = 500;
/// The longest path a listing names; a longer one is left out and the
/// listing is truncated.
pub const MAX_PATH_BYTES: usize = 1024;
/// The mode of a gitlink: a submodule, or a nested repository.
pub const GITLINK_MODE: u32 = 0o160_000;

/// Kind of change observed at one repository path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChangedStatus {
    /// Newly added file.
    Added,
    /// Modified existing file.
    Modified,
    /// Deleted file.
    Deleted,
    /// Renamed file.
    Renamed,
    /// Submodule / gitlink entry.
    Submodule,
}

impl ChangedStatus {
    /// Wire representation of the status.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Modified => "modified",
            Self::Deleted => "deleted",
            Self::Renamed => "renamed",
            Self::Submodule => "submodule",
        }
    }
}

/// The identity of one listing: lowercase hex SHA-256 of the base commit and
/// its rows. Two listings with the same version list the same files at the
/// same contents; a version says nothing about which listing is newer.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChangeVersion(String);

impl ChangeVersion {
    /// Required byte length of a lowercase hex SHA-256 version string.
    pub const HEX_LEN: usize = 64;

    /// Parses a 64-character lowercase hexadecimal version digest.
    pub fn parse(text: &str) -> Option<Self> {
        let ok = text.len() == Self::HEX_LEN
            && text
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        ok.then(|| Self(text.to_owned()))
    }

    /// Underlying version string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ChangeVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Aggregate file and line-change counts across a listing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Totals {
    /// Number of listed files.
    pub files: u64,
    /// Total added lines across listed files (saturating).
    pub additions: u64,
    /// Total deleted lines across listed files (saturating).
    pub deletions: u64,
}

impl Totals {
    /// Accumulates `(additions, deletions)` pairs into [`Totals`] without
    /// overflowing `u64`.
    pub fn accumulate(file_count: usize, counts: impl IntoIterator<Item = (u64, u64)>) -> Self {
        counts.into_iter().fold(
            Self {
                files: file_count as u64,
                ..Self::default()
            },
            |totals, (additions, deletions)| Self {
                additions: totals.additions.saturating_add(additions),
                deletions: totals.deletions.saturating_add(deletions),
                ..totals
            },
        )
    }
}

/// Computes the final retained length and truncation flag after path-length
/// filtering reduced `before_filter_len` entries to `after_filter_len`.
pub const fn cap_and_truncation(
    before_filter_len: usize,
    after_filter_len: usize,
    already_truncated: bool,
    max_listed_files: usize,
) -> (usize, bool) {
    let truncated =
        already_truncated || after_filter_len < before_filter_len || after_filter_len > max_listed_files;
    let retained = if after_filter_len > max_listed_files {
        max_listed_files
    } else {
        after_filter_len
    };
    (retained, truncated)
}

/// Normalizes listing entries in place: sorts by path, deduplicates by path,
/// filters out entries whose path or old path exceeds `max_path_bytes`, and
/// caps the result to `max_listed_files`.
///
/// Returns `true` if `already_truncated` was set or any entry was dropped by
/// path-length filtering or the `max_listed_files` cap.
pub fn normalize_entries_with_bounds<T>(
    files: &mut Vec<T>,
    already_truncated: bool,
    max_path_bytes: usize,
    max_listed_files: usize,
    path_of: impl Fn(&T) -> &str,
    old_path_of: impl Fn(&T) -> Option<&str>,
) -> bool {
    files.sort_by(|a, b| path_of(a).cmp(path_of(b)));
    files.dedup_by(|later, earlier| path_of(later) == path_of(earlier));
    let before = files.len();
    files.retain(|file| {
        path_of(file).len() <= max_path_bytes
            && old_path_of(file).is_none_or(|old| old.len() <= max_path_bytes)
    });
    let (retained, truncated) =
        cap_and_truncation(before, files.len(), already_truncated, max_listed_files);
    files.truncate(retained);
    truncated
}

/// Normalizes listing entries using the standard [`MAX_PATH_BYTES`] and
/// [`MAX_LISTED_FILES`] bounds.
pub fn normalize_entries<T>(
    files: &mut Vec<T>,
    already_truncated: bool,
    path_of: impl Fn(&T) -> &str,
    old_path_of: impl Fn(&T) -> Option<&str>,
) -> bool {
    normalize_entries_with_bounds(
        files,
        already_truncated,
        MAX_PATH_BYTES,
        MAX_LISTED_FILES,
        path_of,
        old_path_of,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn totals_saturates_instead_of_overflowing() {
        let totals = Totals::accumulate(2, [(u64::MAX - 5, 10), (100, u64::MAX)]);
        assert_eq!(totals.files, 2);
        assert_eq!(totals.additions, u64::MAX);
        assert_eq!(totals.deletions, u64::MAX);
    }

    #[test]
    fn normalize_entries_sorts_dedups_filters_and_caps() {
        let mut entries = vec![
            ("b.rs", None),
            ("a.rs", None),
            ("a.rs", Some("old.rs")),
            ("toolong.rs", None),
            ("c.rs", None),
        ];
        let truncated = normalize_entries_with_bounds(
            &mut entries,
            false,
            6,
            2,
            |e| e.0,
            |e| e.1,
        );
        assert!(truncated);
        assert_eq!(entries, vec![("a.rs", None), ("b.rs", None)]);
    }
}
