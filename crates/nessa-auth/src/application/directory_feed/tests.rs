use super::*;
use crate::application::identity_verifier::{Admission, Admitted, ExternalIdentity};
use crate::domain::AudienceId;
use std::collections::BTreeMap;
use std::sync::Mutex;

const ORG: &str = "org_acme";

fn cursor(value: &str) -> FeedCursor {
    FeedCursor::new(value).unwrap()
}

fn fact(subject: &str, organization: &str, change: MembershipChange, at: &str) -> DirectoryFact {
    DirectoryFact {
        issuer: "https://idp.example".into(),
        subject: subject.into(),
        organization: organization.into(),
        change,
        profile: ExternalProfile::default(),
        cursor: cursor(at),
    }
}

struct Feed {
    facts: Vec<DirectoryFact>,
    expired: bool,
    members: Vec<DirectoryMember>,
}

impl DirectoryFeed for Feed {
    fn read<'a>(&'a self, after: Option<&'a FeedCursor>) -> PortFuture<'a, DirectoryRead> {
        Box::pin(async move {
            if self.expired {
                return Ok(DirectoryRead::CursorExpired);
            }
            let start = match after {
                None => 0,
                Some(after) => {
                    self.facts
                        .iter()
                        .position(|fact| &fact.cursor == after)
                        .ok_or(AccessError::Unavailable)?
                        + 1
                }
            };
            Ok(DirectoryRead::Facts(self.facts[start..].to_vec()))
        })
    }
    fn snapshot<'a>(
        &'a self,
        organization: &'a str,
        now: u64,
    ) -> PortFuture<'a, DirectorySnapshot> {
        Box::pin(async move {
            Ok(DirectorySnapshot {
                issuer: "https://idp.example".into(),
                organization: organization.into(),
                kind: SnapshotKind::Resync,
                members: self.members.clone(),
                cursor: self.facts.last().map(|fact| fact.cursor.clone()),
                taken_at: now,
            })
        })
    }
}

/// The registry's guards as the model states them: a cursor check on every
/// feed write, a fence on every write.
#[derive(Default)]
struct Registry {
    state: Mutex<(FeedState, BTreeMap<String, MembershipChange>, u64)>,
    /// When set, the next apply finds the cursor moved under it.
    race: Mutex<bool>,
}

impl ExternalMembers for Registry {
    fn admit<'a>(
        &'a self,
        _identity: &'a ExternalIdentity,
        _audience: &'a AudienceId,
        _admission: &'a Admission,
    ) -> PortFuture<'a, Admitted> {
        Box::pin(async { Err(AccessError::Unavailable) })
    }
    fn claim(&self, epoch: u64) -> PortFuture<'_, ApplyOutcome> {
        Box::pin(async move {
            let mut state = self.state.lock().unwrap();
            if epoch < state.2 {
                return Ok(ApplyOutcome::Deposed);
            }
            state.2 = epoch;
            Ok(ApplyOutcome::Applied)
        })
    }
    fn feed_state(&self) -> PortFuture<'_, FeedState> {
        Box::pin(async { Ok(self.state.lock().unwrap().0.clone()) })
    }
    fn apply<'a>(
        &'a self,
        expected: Option<&'a FeedCursor>,
        fact: &'a DirectoryFact,
        organization: &'a str,
        epoch: u64,
        _at: u64,
    ) -> PortFuture<'a, ApplyOutcome> {
        Box::pin(async move {
            let mut state = self.state.lock().unwrap();
            if epoch < state.2 {
                return Ok(ApplyOutcome::Deposed);
            }
            if std::mem::take(&mut *self.race.lock().unwrap()) {
                state.0.cursor = Some(cursor("moved"));
            }
            if state.0.cursor.as_ref() != expected {
                return Ok(ApplyOutcome::Stale);
            }
            if fact.organization == organization {
                state.1.insert(fact.subject.clone(), fact.change);
            }
            state.0.cursor = Some(fact.cursor.clone());
            Ok(ApplyOutcome::Applied)
        })
    }
    fn resync<'a>(
        &'a self,
        expected: Option<&'a FeedCursor>,
        snapshot: &'a DirectorySnapshot,
        epoch: u64,
    ) -> PortFuture<'a, ApplyOutcome> {
        Box::pin(async move {
            let mut state = self.state.lock().unwrap();
            if epoch < state.2 {
                return Ok(ApplyOutcome::Deposed);
            }
            if state.0.cursor.as_ref() != expected {
                return Ok(ApplyOutcome::Stale);
            }
            for change in state.1.values_mut() {
                *change = MembershipChange::Removed;
            }
            for member in &snapshot.members {
                state.1.insert(
                    member.subject.clone(),
                    MembershipChange::Active(member.role),
                );
            }
            state.0 = FeedState {
                cursor: snapshot.cursor.clone(),
                resynced_at: Some(snapshot.taken_at),
            };
            Ok(ApplyOutcome::Applied)
        })
    }
}

fn follow<'a>(feed: &'a Feed, registry: &'a Registry, epoch: u64) -> FollowDirectory<'a> {
    FollowDirectory {
        feed,
        members: registry,
        organization: ORG,
        epoch,
    }
}

#[tokio::test]
async fn facts_land_in_order_and_other_organizations_move_only_the_cursor() {
    let feed = Feed {
        facts: vec![
            fact(
                "u1",
                ORG,
                MembershipChange::Active(ExternalRole::Admin),
                "e1",
            ),
            fact("u9", "org_other", MembershipChange::Removed, "e2"),
            fact("u1", ORG, MembershipChange::Removed, "e3"),
        ],
        expired: false,
        members: vec![],
    };
    let registry = Registry::default();
    let report = follow(&feed, &registry, 1).poll(10).await.unwrap();
    assert_eq!(report.applied, 3);
    {
        let state = registry.state.lock().unwrap();
        assert_eq!(state.0.cursor, Some(cursor("e3")));
        assert_eq!(state.1.get("u1"), Some(&MembershipChange::Removed));
        assert!(!state.1.contains_key("u9"));
    }
    assert_eq!(
        follow(&feed, &registry, 1).poll(11).await.unwrap(),
        PollReport::default()
    );
}

#[tokio::test]
async fn a_refused_write_ends_the_poll_and_the_next_poll_reads_again() {
    let feed = Feed {
        facts: vec![
            fact(
                "u1",
                ORG,
                MembershipChange::Active(ExternalRole::Member),
                "e1",
            ),
            fact("u1", ORG, MembershipChange::Removed, "e2"),
        ],
        expired: false,
        members: vec![],
    };
    let registry = Registry::default();
    *registry.race.lock().unwrap() = true;
    let report = follow(&feed, &registry, 1).poll(10).await.unwrap();
    assert_eq!(report.refused, Some(ApplyOutcome::Stale));
    assert_eq!(report.applied, 0);
    registry.state.lock().unwrap().2 = 2;
    registry.state.lock().unwrap().0.cursor = None;
    let report = follow(&feed, &registry, 1).poll(11).await.unwrap();
    assert_eq!(report.refused, Some(ApplyOutcome::Deposed));
    assert!(registry.state.lock().unwrap().1.is_empty());
    let report = follow(&feed, &registry, 2).poll(12).await.unwrap();
    assert_eq!(report.applied, 2);
    assert_eq!(
        registry.state.lock().unwrap().1.get("u1"),
        Some(&MembershipChange::Removed)
    );
}

#[tokio::test]
async fn an_expired_cursor_reconciles_with_a_snapshot_and_records_when() {
    let feed = Feed {
        facts: vec![fact(
            "u2",
            ORG,
            MembershipChange::Active(ExternalRole::Member),
            "e7",
        )],
        expired: true,
        members: vec![DirectoryMember {
            subject: "u2".into(),
            role: ExternalRole::Admin,
            profile: ExternalProfile::default(),
        }],
    };
    let registry = Registry::default();
    registry
        .state
        .lock()
        .unwrap()
        .1
        .insert("u1".into(), MembershipChange::Active(ExternalRole::Member));
    let report = follow(&feed, &registry, 1).poll(50).await.unwrap();
    assert!(report.resynced);
    let state = registry.state.lock().unwrap();
    assert_eq!(state.1.get("u1"), Some(&MembershipChange::Removed));
    assert_eq!(
        state.1.get("u2"),
        Some(&MembershipChange::Active(ExternalRole::Admin))
    );
    assert_eq!(state.0.cursor, Some(cursor("e7")));
    assert_eq!(state.0.resynced_at, Some(50));
}

#[test]
fn a_cursor_is_never_empty_or_unbounded() {
    assert!(FeedCursor::new("").is_err());
    assert!(FeedCursor::new("x".repeat(513)).is_err());
    assert_eq!(FeedCursor::new("evt_1").unwrap().as_str(), "evt_1");
}

#[tokio::test]
async fn a_deposed_leaders_write_is_refused_after_a_claim_though_the_cursor_never_moved() {
    let feed = Feed {
        facts: vec![fact("u1", ORG, MembershipChange::Removed, "e1")],
        expired: false,
        members: vec![],
    };
    let registry = Registry::default();
    assert_eq!(
        follow(&feed, &registry, 1).claim().await,
        Ok(ApplyOutcome::Applied)
    );
    assert_eq!(
        follow(&feed, &registry, 2).claim().await,
        Ok(ApplyOutcome::Applied)
    );
    assert_eq!(registry.state.lock().unwrap().0.cursor, None);
    assert_eq!(
        follow(&feed, &registry, 1).claim().await,
        Ok(ApplyOutcome::Deposed)
    );
    let report = follow(&feed, &registry, 1).poll(10).await.unwrap();
    assert_eq!(report.refused, Some(ApplyOutcome::Deposed));
    let expired = Feed {
        facts: vec![],
        expired: true,
        members: vec![],
    };
    let report = follow(&expired, &registry, 1).poll(11).await.unwrap();
    assert_eq!(report.refused, Some(ApplyOutcome::Deposed));
    assert!(registry.state.lock().unwrap().1.is_empty());
    assert_eq!(
        follow(&feed, &registry, 2).poll(12).await.unwrap().applied,
        1
    );
}
