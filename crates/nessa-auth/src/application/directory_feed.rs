use super::identity_verifier::{ExternalMembers, ExternalProfile, ExternalRole};
use super::ports::{AccessError, PortFuture};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MembershipChange {
    Active(ExternalRole),
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectoryFact {
    pub issuer: String,
    pub subject: String,
    pub organization: String,
    pub change: MembershipChange,
    pub profile: ExternalProfile,
    pub cursor: FeedCursor,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DirectoryRead {
    Facts(Vec<DirectoryFact>),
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectorySnapshot {
    pub issuer: String,
    pub organization: String,
    pub kind: SnapshotKind,
    pub members: Vec<DirectoryMember>,
    pub cursor: Option<FeedCursor>,
    pub taken_at: u64,
}

pub trait DirectoryFeed: Send + Sync {
    fn read<'a>(&'a self, after: Option<&'a FeedCursor>) -> PortFuture<'a, DirectoryRead>;
    fn snapshot<'a>(&'a self, organization: &'a str, now: u64)
        -> PortFuture<'a, DirectorySnapshot>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplyOutcome {
    Applied,
    Stale,
    Deposed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FeedState {
    pub cursor: Option<FeedCursor>,
    pub resynced_at: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PollReport {
    pub applied: usize,
    pub resynced: bool,
    pub refused: Option<ApplyOutcome>,
}

pub struct FollowDirectory<'a> {
    pub feed: &'a dyn DirectoryFeed,
    pub members: &'a dyn ExternalMembers,
    pub organization: &'a str,
    pub epoch: u64,
}

impl FollowDirectory<'_> {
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
