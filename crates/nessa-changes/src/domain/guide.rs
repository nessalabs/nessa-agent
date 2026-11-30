use super::listing::{ChangeVersion, ChangedStatus, Listing};
use std::collections::HashSet;

pub const MIN_GUIDE_PARTS: usize = 1;
pub const MAX_GUIDE_PARTS: usize = 6;
/// The most bytes the `changes.guide.read` answer carrying a guide takes as
/// JSON, so it reads back in one frame.
pub const MAX_GUIDE_BYTES: usize = 61_440;
/// The most missing paths `guide_incomplete` names.
pub const MAX_MISSING_NAMED: usize = 20;

/// A file a guide names, and the lines it points at (1-based, inclusive).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideRef {
    pub path: String,
    pub lines: Option<(u64, u64)>,
}

/// A sequence diagram as the checks see it: the actor ids it declares and
/// the `(from, to)` of each step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SequenceOutline {
    pub actors: Vec<String>,
    pub steps: Vec<(String, String)>,
}

/// What the checks need of a guide: how many core parts, every file it
/// names (parts and smaller groups), and its sequences.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideOutline {
    pub parts: usize,
    pub refs: Vec<GuideRef>,
    pub sequences: Vec<SequenceOutline>,
    /// `smaller.rest` is there: every listed file no part or group names
    /// is covered by it.
    pub rest: bool,
}

/// Why a guide is refused. Each is one `guide_*` code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuideRefusal {
    Stale { current: ChangeVersion },
    UnknownPath(String),
    Incomplete(Vec<String>),
    PartsOutOfRange(usize),
    BadRange(String),
    BadSequence(String),
    TooLarge(usize),
}

impl GuideRefusal {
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
            Self::UnknownPath(path) => format!("{path} is not a file of this version of the change."),
            Self::Incomplete(missing) => format!(
                "Every changed file must be in a part or a smaller group. Missing: {}.",
                missing.join(", ")
            ),
            Self::PartsOutOfRange(parts) => format!(
                "A guide has {MIN_GUIDE_PARTS} to {MAX_GUIDE_PARTS} core parts, not {parts}."
            ),
            Self::BadRange(path) => format!("The lines named for {path} are not inside the file."),
            Self::BadSequence(step) => format!("A sequence step names an actor it does not declare: {step}."),
            Self::TooLarge(bytes) => format!(
                "The guide would read back as {bytes} bytes of JSON; at most {MAX_GUIDE_BYTES}. Name the files that matter and leave the rest to smaller.rest."
            ),
        }
    }
}

/// Which side of a file a range is read against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Old,
    New,
}

/// A range the guide names, to be checked against that side's line count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeCheck {
    pub path: String,
    pub side: Side,
    pub start: u64,
    pub end: u64,
}

impl GuideOutline {
    /// The checks that need only the guide: its size, its part count and
    /// its sequences.
    /// Check 4: 1 to 6 core parts.
    pub fn check_parts(&self) -> Result<(), GuideRefusal> {
        if !(MIN_GUIDE_PARTS..=MAX_GUIDE_PARTS).contains(&self.parts) {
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

    /// The checks against a fresh listing: the version, that every named
    /// path is a file of it, and that every listed file is named. Answers
    /// the ranges left to check against line counts.
    pub fn check_against(
        &self,
        written_for: &ChangeVersion,
        listing: &Listing,
    ) -> Result<Vec<RangeCheck>, GuideRefusal> {
        if written_for != listing.version() {
            return Err(GuideRefusal::Stale {
                current: listing.version().clone(),
            });
        }
        let mut ranges = Vec::new();
        for named in &self.refs {
            let Some(file) = listing.file(&named.path) else {
                return Err(GuideRefusal::UnknownPath(named.path.clone()));
            };
            if let Some((start, end)) = named.lines {
                ranges.push(RangeCheck {
                    path: named.path.clone(),
                    side: if file.status == ChangedStatus::Deleted {
                        Side::Old
                    } else {
                        Side::New
                    },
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
            .files()
            .iter()
            .map(|file| file.path.as_str())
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
    let inside = lines
        .is_some_and(|lines| 1 <= range.start && range.start <= range.end && range.end <= lines);
    if inside {
        Ok(())
    } else {
        Err(GuideRefusal::BadRange(range.path.clone()))
    }
}
