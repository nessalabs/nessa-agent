//! Pure change-guide validation invariants.

use crate::listing::{ChangeVersion, ChangedStatus};
use std::collections::HashSet;

/// Minimum number of core parts a valid guide must contain.
pub const MIN_GUIDE_PARTS: usize = 1;
/// Maximum number of core parts a valid guide may contain.
pub const MAX_GUIDE_PARTS: usize = 6;
/// The most bytes the `changes.guide.read` answer carrying a guide takes as
/// JSON, so it reads back in one frame.
pub const MAX_GUIDE_BYTES: usize = 61_440;
/// The most missing paths `guide_incomplete` names.
pub const MAX_MISSING_NAMED: usize = 20;

/// Read-only view of a change listing needed to check a [`GuideOutline`].
pub trait ListingView {
    /// Current version of the listing.
    fn version(&self) -> &ChangeVersion;
    /// Status of `path` if it is present in the listing.
    fn status_of(&self, path: &str) -> Option<ChangedStatus>;
    /// Iterator over every listed file path in canonical order.
    fn file_paths(&self) -> impl Iterator<Item = &str>;
}

/// A file a guide names, and the lines it points at (1-based, inclusive).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideRef {
    /// Repository-relative path named in the guide.
    pub path: String,
    /// Optional 1-based inclusive `(start, end)` line range.
    pub lines: Option<(u64, u64)>,
}

/// A sequence diagram as the checks see it: the actor ids it declares and
/// the `(from, to)` of each step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SequenceOutline {
    /// Declared actor ids.
    pub actors: Vec<String>,
    /// `(from, to)` actor pairs referenced by steps.
    pub steps: Vec<(String, String)>,
}

/// What the checks need of a guide: how many core parts, every file it
/// names (parts and smaller groups), and its sequences.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideOutline {
    /// Number of core parts in the guide.
    pub parts: usize,
    /// Every file reference named across parts and smaller groups.
    pub refs: Vec<GuideRef>,
    /// Sequence diagrams declared in the guide.
    pub sequences: Vec<SequenceOutline>,
    /// `smaller.rest` is present: every listed file no part or group names
    /// is covered by it.
    pub rest: bool,
}

/// Why a guide is refused. Each is one `guide_*` code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuideRefusal {
    /// Guide was written for a different listing version.
    Stale {
        /// Current version of the listing.
        current: ChangeVersion,
    },
    /// Guide referenced a path not present in this version of the listing.
    UnknownPath(String),
    /// Guide omitted one or more changed files without `smaller.rest`.
    Incomplete(Vec<String>),
    /// Core part count fell outside `MIN_GUIDE_PARTS..=MAX_GUIDE_PARTS`.
    PartsOutOfRange(usize),
    /// Named line range did not fall within the file's line count.
    BadRange(String),
    /// Sequence step referenced an undeclared actor.
    BadSequence(String),
    /// Serialized guide exceeded [`MAX_GUIDE_BYTES`].
    TooLarge(usize),
}

impl GuideRefusal {
    /// Machine-readable refusal code.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Stale { .. } => "guide_stale",
            Self::UnknownPath(_) => "guide_unknown_path",
            Self::Incomplete(_) => "guide_incomplete",
            Self::PartsOutOfRange(_) => "guide_parts_out_of_range",
            Self::BadRange(_) => "guide_bad_range",
            Self::BadSequence(_) => "guide_bad_sequence",
            Self::TooLarge(_) => "guide_too_large",
        }
    }

    /// What to fix, in one sentence.
    pub fn message(&self) -> String {
        match self {
            Self::Stale { current } => format!(
                "The guide was written for another version; the change is now at version {current}. Read the changes again and write the guide for it."
            ),
            Self::UnknownPath(path) => {
                format!("{path} is not a file of this version of the change.")
            }
            Self::Incomplete(missing) => format!(
                "Every changed file must be in a part or a smaller group. Missing: {}.",
                missing.join(", ")
            ),
            Self::PartsOutOfRange(parts) => format!(
                "A guide has {MIN_GUIDE_PARTS} to {MAX_GUIDE_PARTS} core parts, not {parts}."
            ),
            Self::BadRange(path) => {
                format!("The lines named for {path} are not inside the file.")
            }
            Self::BadSequence(step) => {
                format!("A sequence step names an actor it does not declare: {step}.")
            }
            Self::TooLarge(bytes) => format!(
                "The guide would read back as {bytes} bytes of JSON; at most {MAX_GUIDE_BYTES}. Name the files that matter and leave the rest to smaller.rest."
            ),
        }
    }
}

/// Which side of a file a range is read against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Base (pre-change) side, used for deleted files.
    Old,
    /// Working-tree (post-change) side, used for non-deleted files.
    New,
}

/// A range the guide names, to be checked against that side's line count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeCheck {
    /// Path of the file.
    pub path: String,
    /// Which side of the file the range refers to.
    pub side: Side,
    /// 1-based inclusive start line.
    pub start: u64,
    /// 1-based inclusive end line.
    pub end: u64,
}

/// Pure numeric check for whether a 1-based inclusive `[start, end]` range lies
/// inside a file side of `lines` lines (`None` means no text).
pub const fn range_in_bounds(start: u64, end: u64, lines: Option<u64>) -> bool {
    match lines {
        Some(lines) => 1 <= start && start <= end && end <= lines,
        None => false,
    }
}

/// Which side of a changed file a guide line range targets.
pub const fn range_side_for_status(status: ChangedStatus) -> Side {
    match status {
        ChangedStatus::Deleted => Side::Old,
        ChangedStatus::Added
        | ChangedStatus::Modified
        | ChangedStatus::Renamed
        | ChangedStatus::Submodule => Side::New,
    }
}

/// Whether `parts` falls within `MIN_GUIDE_PARTS..=MAX_GUIDE_PARTS`.
pub const fn parts_in_range(parts: usize) -> bool {
    parts >= MIN_GUIDE_PARTS && parts <= MAX_GUIDE_PARTS
}

impl GuideOutline {
    /// Check 4: `MIN_GUIDE_PARTS` to `MAX_GUIDE_PARTS` core parts.
    pub fn check_parts(&self) -> Result<(), GuideRefusal> {
        if !parts_in_range(self.parts) {
            return Err(GuideRefusal::PartsOutOfRange(self.parts));
        }
        Ok(())
    }

    /// Check 6: every sequence step names declared actors.
    pub fn check_sequences(&self) -> Result<(), GuideRefusal> {
        for sequence in &self.sequences {
            let declared: HashSet<&str> = sequence.actors.iter().map(String::as_str).collect();
            if let Some((from, to)) = sequence.steps.iter().find(|(from, to)| {
                !declared.contains(from.as_str()) || !declared.contains(to.as_str())
            }) {
                return Err(GuideRefusal::BadSequence(format!("{from} -> {to}")));
            }
        }
        Ok(())
    }

    /// Checks against a fresh listing: the version, that every named path is a
    /// file of it, and that every listed file is named (unless `rest` is set).
    /// Returns the ranges left to check against line counts.
    pub fn check_against<L: ListingView>(
        &self,
        written_for: &ChangeVersion,
        listing: &L,
    ) -> Result<Vec<RangeCheck>, GuideRefusal> {
        if written_for != listing.version() {
            return Err(GuideRefusal::Stale {
                current: listing.version().clone(),
            });
        }
        let mut ranges = Vec::new();
        for named in &self.refs {
            let Some(status) = listing.status_of(&named.path) else {
                return Err(GuideRefusal::UnknownPath(named.path.clone()));
            };
            if let Some((start, end)) = named.lines {
                ranges.push(RangeCheck {
                    path: named.path.clone(),
                    side: range_side_for_status(status),
                    start,
                    end,
                });
            }
        }
        if self.rest {
            return Ok(ranges);
        }
        let named: HashSet<&str> = self.refs.iter().map(|named| named.path.as_str()).collect();
        let missing: Vec<String> = listing
            .file_paths()
            .filter(|path| !named.contains(path))
            .take(MAX_MISSING_NAMED)
            .map(str::to_owned)
            .collect();
        if !missing.is_empty() {
            return Err(GuideRefusal::Incomplete(missing));
        }
        Ok(ranges)
    }
}

/// Whether `range` lies inside a side of `lines` lines; `None` lines means
/// the side has no text to point into.
pub fn check_range(range: &RangeCheck, lines: Option<u64>) -> Result<(), GuideRefusal> {
    if range_in_bounds(range.start, range.end, lines) {
        Ok(())
    } else {
        Err(GuideRefusal::BadRange(range.path.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_in_bounds_enforces_one_based_inclusive() {
        assert!(!range_in_bounds(0, 1, Some(10)));
        assert!(!range_in_bounds(5, 4, Some(10)));
        assert!(!range_in_bounds(1, 11, Some(10)));
        assert!(!range_in_bounds(1, 1, None));
        assert!(!range_in_bounds(1, 1, Some(0)));
        assert!(range_in_bounds(1, 1, Some(1)));
        assert!(range_in_bounds(2, 10, Some(10)));
    }
}
