//! What a fetch under an agent lease is recorded as: where it was asked to
//! go, and what it came to.
//!
//! ```text
//! LeaseRecord::FetchAsked{destination} ──▶ the environment asked
//!   ──▶ LeaseRecord::FetchEnded{FetchOutcome}
//!         placed{path} | alreadyPlaced{path} | refused{FetchRefusalReason}
//! ```
//!
//! Arrows are one fetch, in order. The values here only name what was asked
//! and answered; [`super::CurrentLease`] owns which fetch records may follow
//! which.
pub use nessa_agent_domain::agent_execution::artifacts::EnvironmentPath;

/// What a fetch came to, as its end records it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FetchOutcome {
    /// The environment placed the file at `path`, where nothing was before.
    Placed {
        /// Where it is, as the environment resolved it.
        path: EnvironmentPath,
    },
    /// `path` already was exactly this file: nothing was written.
    AlreadyPlaced {
        /// Where it is, as the environment resolved it.
        path: EnvironmentPath,
    },
    /// It is not placed, or not known to be, with why.
    Refused(FetchRefusalReason),
}

/// Why a fetch did not place its file, or does not know whether it did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FetchRefusalReason {
    /// The environment did not place it, with its own reason.
    Environment(EnvironmentFetchRefusal),
    /// The conversation does not hold exactly that file for the person who
    /// asked, or let go of it while it was written. Nothing is placed.
    NotHeld,
    /// The file's bytes could not be read where the conversation keeps it.
    /// Nothing is placed.
    SourceUnavailable,
    /// The bytes could not be written to the environment. Nothing is placed.
    ChannelUnavailable,
    /// No answer came. `delivered` says whether every byte reached the
    /// environment first: only then may it be placed, and whether it is is
    /// not known; otherwise nothing is placed.
    Unanswered {
        /// Whether every byte was delivered before the answer was lost.
        delivered: bool,
    },
    /// Not answered within the call's wait. `delivered` says whether every
    /// byte reached the environment first: only then may it still be
    /// placed. Not delivered covers an environment never asked at all.
    TimedOut {
        /// Whether every byte was delivered before the wait ran out.
        delivered: bool,
    },
    /// The call was cancelled while it waited. `delivered` says whether
    /// every byte reached the environment first: only then may it still be
    /// placed. Not delivered covers an environment never asked at all.
    Cancelled {
        /// Whether every byte was delivered before the call was cancelled.
        delivered: bool,
    },
    /// Its asking could not be saved, so the environment was never asked.
    /// Nothing is placed.
    AuditUnavailable,
}

/// An environment's own reason for not placing a fetched file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvironmentFetchRefusal {
    /// The environment takes no files.
    Unavailable,
    /// The destination is not a place inside the workspace.
    OutsideWorkspace,
    /// The destination's directory does not exist.
    NoDirectory,
    /// Something other than exactly this file is at the destination.
    Occupied,
    /// The file is empty or larger than a file may be.
    Size,
    /// The environment could not read what it was asked.
    Invalid,
    /// The lease already has as many fetches in flight as it may.
    Busy,
    /// The bytes delivered are not the file asked for.
    Mismatch,
    /// The file could not be made, read or linked in place.
    PlacingFailed,
    /// The environment could not record the fetch in its own audit.
    AuditUnavailable,
    /// The lease ended, or is not held there, before the file was placed.
    LeaseEnded,
}
