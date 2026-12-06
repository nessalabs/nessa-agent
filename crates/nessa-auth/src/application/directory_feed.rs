//! The identity provider's directory feed: an ordered, replayable list of
//! membership facts that the leader copies into the registry (ADR 1705,
//! contracts 10 and 11; `docs/state/services/auth/auth-directory-feed.md`).
//!
//! The leader reads facts after the registry's stored cursor and writes each
//! fact with its cursor in one fenced registry write that lands only while
//! the stored cursor is the one it read. A refused write is dropped and read
//! again; nothing outside the registry remembers progress.
use super::identity_verifier::{ExternalMembers, ExternalProfile, ExternalRole};
use super::ports::{AccessError, PortFuture};

/// An opaque feed position: the provider's own event id or page token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeedCursor(String);

impl FeedCursor {
    pub fn new(value: impl Into<String>) -> Result<Self, AccessError> {
        let value = value.into();
        if value.is_empty() || value.len() > 512 {
            return Err(AccessError::Unavailable);
        }
        Ok(Self(value))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
    pub fn listing(digest: &str) -> Result<Self, AccessError> {
        Self::new(format!("{LISTING_CURSOR}{digest}"))
    }
    pub fn is_listing(&self) -> bool {
        self.0.starts_with(LISTING_CURSOR)
    }
}

const LISTING_CURSOR: &str = "list:";

/// What the provider says about one membership now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MembershipChange {
    /// The person is a member with this role (added, or role changed).
    Active(ExternalRole),
    /// The person is no longer a member.
    Removed,
}

/// One fact, and the feed position just after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectoryFact {
    pub issuer: String,
    /// The provider's user id: the same value as the identity token's `sub`,
    /// so a fact and a sign-in find the same registry row (issuer, subject).
    pub subject: String,
    pub organization: String,
    pub change: MembershipChange,
    pub profile: ExternalProfile,
    pub cursor: FeedCursor,
}

/// What a read after a cursor found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DirectoryRead {
    /// Facts after the cursor, oldest first. Empty means nothing new.
    Facts(Vec<DirectoryFact>),
    /// The provider no longer keeps events that far back: resync.
    CursorExpired,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectoryMember {
    pub subject: String,
    pub role: ExternalRole,
    pub profile: ExternalProfile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapshotKind {
    Resync,
    Listing,
}

/// Every current member of one organization, and the feed position the
/// list is current at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectorySnapshot {
    pub issuer: String,
    pub organization: String,
    pub kind: SnapshotKind,
    pub members: Vec<DirectoryMember>,
    pub cursor: Option<FeedCursor>,
    /// When the list was read (Unix seconds, before the read): a token issued
    /// before it may belong to a person the list cannot show as removed.
    pub taken_at: u64,
}

/// Reads the provider's membership facts. Facts of other organizations may
/// be included; the registry passes over them.
pub trait DirectoryFeed: Send + Sync {
    /// Facts after `after` (from the start when `None`).
    fn read<'a>(&'a self, after: Option<&'a FeedCursor>) -> PortFuture<'a, DirectoryRead>;
    /// Every current member of `organization`, for a resync. The adapter
    /// leaves `taken_at` as the `now` it is given.
    fn snapshot<'a>(&'a self, organization: &'a str, now: u64)
        -> PortFuture<'a, DirectorySnapshot>;
}

/// The registry's answer to one guarded write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplyOutcome {
    Applied,
    /// The stored cursor moved since it was read: read again.
    Stale,
    /// A newer leader raised the fence: this process no longer leads.
    Deposed,
}

/// The registry's feed state: how far it applied the feed, and when it last
/// reconciled the memberships with a snapshot.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FeedState {
    pub cursor: Option<FeedCursor>,
    pub resynced_at: Option<u64>,
}

/// What one poll did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PollReport {
    /// Facts written to the registry (other organizations' included: their
    /// cursor still moves, their membership does not).
    pub applied: usize,
    /// The poll reconciled the memberships with a snapshot.
    pub resynced: bool,
    /// The poll stopped at a refused write.
    pub refused: Option<ApplyOutcome>,
}

/// One poll of the feed by the leader of `epoch`, for `organization`.
/// Each write names the cursor it read; a refused write ends the poll and
/// the next poll reads again (`DirectoryFeed.tla`).
pub struct FollowDirectory<'a> {
    pub feed: &'a dyn DirectoryFeed,
    pub members: &'a dyn ExternalMembers,
    pub organization: &'a str,
    pub epoch: u64,
}

impl FollowDirectory<'_> {
    pub async fn claim(&self) -> Result<ApplyOutcome, AccessError> {
        self.members.claim(self.epoch).await
    }

    pub async fn poll(&self, now: u64) -> Result<PollReport, AccessError> {
        let state = self.members.feed_state().await?;
        let mut report = PollReport::default();
        let facts = match self.feed.read(state.cursor.as_ref()).await? {
            DirectoryRead::Facts(facts) => facts,
            DirectoryRead::CursorExpired => {
                let snapshot = self.feed.snapshot(self.organization, now).await?;
                match self
                    .members
                    .resync(state.cursor.as_ref(), &snapshot, self.epoch)
                    .await?
                {
                    ApplyOutcome::Applied => report.resynced = true,
                    refused => report.refused = Some(refused),
                }
                return Ok(report);
            }
        };
        let mut expected = state.cursor;
        for fact in facts {
            match self
                .members
                .apply(expected.as_ref(), &fact, self.organization, self.epoch, now)
                .await?
            {
                ApplyOutcome::Applied => {
                    report.applied += 1;
                    expected = Some(fact.cursor);
                }
                refused => {
                    report.refused = Some(refused);
                    break;
                }
            }
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests;
