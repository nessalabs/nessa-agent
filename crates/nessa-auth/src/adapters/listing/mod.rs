#[cfg(any(test, feature = "contract-tests"))]
pub mod test_support;
#[cfg(test)]
mod tests;

use crate::application::directory_feed::{
    DirectoryFeed, DirectoryMember, DirectoryRead, DirectorySnapshot, FeedCursor, SnapshotKind,
};
use crate::application::identity_verifier::{ExternalProfile, ExternalRole};
use crate::application::ports::{AccessError, Clock, PortFuture};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::sync::Arc;

const AGREEING_READS: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedMember {
    pub subject: String,
    pub role: ExternalRole,
    pub profile: ExternalProfile,
}

pub trait MemberList: Send + Sync {
    fn list<'a>(&'a self, organization: &'a str, now: u64) -> PortFuture<'a, Vec<ListedMember>>;
    fn issuer(&self) -> &str;
}

impl<L: MemberList + ?Sized> MemberList for Arc<L> {
    fn list<'a>(&'a self, organization: &'a str, now: u64) -> PortFuture<'a, Vec<ListedMember>> {
        self.as_ref().list(organization, now)
    }

    fn issuer(&self) -> &str {
        self.as_ref().issuer()
    }
}

pub struct ListingFeed<L> {
    list: L,
    organization: String,
    clock: Arc<dyn Clock>,
}

impl<L: MemberList> ListingFeed<L> {
    pub fn new(list: L, organization: impl Into<String>, clock: Arc<dyn Clock>) -> Self {
        Self {
            list,
            organization: organization.into(),
            clock,
        }
    }

    pub fn members(&self) -> &L {
        &self.list
    }
}

fn field(hash: &mut Sha256, value: Option<&str>) {
    match value {
        Some(value) => {
            hash.update([1]);
            hash.update((value.len() as u64).to_be_bytes());
            hash.update(value.as_bytes());
        }
        None => hash.update([0]),
    }
}

async fn listed(
    list: &dyn MemberList,
    organization: &str,
    now: u64,
) -> Result<Vec<ListedMember>, AccessError> {
    let members = list.list(organization, now).await?;
    if members.is_empty() {
        return Err(AccessError::Unavailable);
    }
    Ok(members)
}

pub fn digest(members: &[ListedMember]) -> Result<String, AccessError> {
    let mut sorted: Vec<&ListedMember> = members.iter().collect();
    sorted.sort_by(|left, right| left.subject.cmp(&right.subject));
    let subjects: HashSet<&str> = sorted
        .iter()
        .map(|member| member.subject.as_str())
        .collect();
    if subjects.len() != sorted.len() {
        return Err(AccessError::Unavailable);
    }
    let mut hash = Sha256::new();
    for member in sorted {
        field(&mut hash, Some(&member.subject));
        hash.update([match member.role {
            ExternalRole::Admin => 1,
            ExternalRole::Member => 0,
        }]);
        field(&mut hash, member.profile.display_name.as_deref());
        field(&mut hash, member.profile.email.as_deref());
    }
    Ok(hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

async fn read_listing(
    list: &dyn MemberList,
    organization: &str,
    now: u64,
    after: Option<&FeedCursor>,
) -> Result<DirectoryRead, AccessError> {
    let members = listed(list, organization, now).await?;
    let current = FeedCursor::listing(&digest(&members)?)?;
    if after == Some(&current) {
        Ok(DirectoryRead::Facts(Vec::new()))
    } else {
        Ok(DirectoryRead::CursorExpired)
    }
}

async fn agreed_listing(
    list: &dyn MemberList,
    organization: &str,
    now: u64,
) -> Result<DirectorySnapshot, AccessError> {
    let mut held_digest = digest(&listed(list, organization, now).await?)?;
    for _ in 0..AGREEING_READS {
        let again = listed(list, organization, now).await?;
        let again_digest = digest(&again)?;
        if again_digest == held_digest {
            return Ok(DirectorySnapshot {
                issuer: list.issuer().to_owned(),
                organization: organization.to_owned(),
                kind: SnapshotKind::Listing,
                members: again
                    .into_iter()
                    .map(|member| DirectoryMember {
                        subject: member.subject,
                        role: member.role,
                        profile: member.profile,
                    })
                    .collect(),
                cursor: Some(FeedCursor::listing(&again_digest)?),
                taken_at: now,
            });
        }
        held_digest = again_digest;
    }
    Err(AccessError::Unavailable)
}

impl<L: MemberList> DirectoryFeed for ListingFeed<L> {
    fn read<'a>(&'a self, after: Option<&'a FeedCursor>) -> PortFuture<'a, DirectoryRead> {
        Box::pin(read_listing(
            &self.list,
            &self.organization,
            self.clock.unix_seconds(),
            after,
        ))
    }

    fn snapshot<'a>(
        &'a self,
        organization: &'a str,
        now: u64,
    ) -> PortFuture<'a, DirectorySnapshot> {
        Box::pin(agreed_listing(&self.list, organization, now))
    }
}
