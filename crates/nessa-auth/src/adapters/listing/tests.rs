use super::test_support::{listed, FixedClock, MemoryList, Scripted, LIST_ISSUER};
use super::*;
use crate::adapters::local::contract_store::{fresh_store, shared_stores, FreshStore};
use crate::adapters::local::LocalCredentialStore;
use crate::application::directory_feed::{FollowDirectory, PollReport};
use crate::application::identity_verifier::{
    Admission, Admitted, ExternalIdentity, ExternalMembers, MembershipSource,
};
use crate::application::ports::AccessReader;
use std::sync::atomic::Ordering;

const ORG: &str = "acme-pool";
const NOW: u64 = 50_000;

struct Listing {
    list: Arc<MemoryList>,
    feed: ListingFeed<Arc<MemoryList>>,
    fresh: FreshStore,
}

fn listing(members: &[(&str, ExternalRole)]) -> Listing {
    let list = Arc::new(MemoryList::default());
    for (subject, role) in members {
        list.set(listed(subject, *role, None));
    }
    Listing {
        feed: ListingFeed::new(list.clone(), ORG, Arc::new(FixedClock(NOW))),
        list,
        fresh: fresh_store(),
    }
}

impl Listing {
    fn follow(&self, epoch: u64) -> FollowDirectory<'_> {
        FollowDirectory {
            feed: &self.feed,
            members: self.fresh.store.as_ref(),
            organization: ORG,
            epoch,
        }
    }

    async fn poll(&self, epoch: u64) -> PollReport {
        self.follow(epoch).poll(NOW).await.unwrap()
    }

    async fn admit(&self, subject: &str, epoch: u64) -> Result<Admitted, AccessError> {
        let identity = ExternalIdentity {
            issuer: LIST_ISSUER.into(),
            subject: subject.into(),
            organization: ORG.into(),
            role: ExternalRole::Admin,
            profile: ExternalProfile::default(),
            issued_at: NOW - 10,
            expires_at: NOW + 300,
        };
        let admission = Admission {
            epoch,
            source: MembershipSource::Listing,
            at: NOW,
            enterprise_person: None,
        };
        self.fresh
            .store
            .admit(&identity, &self.fresh.hosted().audience, &admission)
            .await
    }

    async fn active(&self, subject: &str, epoch: u64) -> bool {
        match self.admit(subject, epoch).await {
            Ok(Admitted::Credential(credential)) => self
                .fresh
                .store
                .read(&credential)
                .await
                .unwrap()
                .membership
                .is_active(),
            Ok(Admitted::Unlisted) | Err(_) => false,
        }
    }

    async fn cursor(&self) -> Option<FeedCursor> {
        self.fresh.store.feed_state().await.unwrap().cursor
    }
}

#[tokio::test]
async fn spec_idp_003_an_unchanged_list_is_read_once_and_writes_nothing() {
    let world = listing(&[("a", ExternalRole::Member), ("b", ExternalRole::Admin)]);
    let first = world.poll(1).await;
    assert!(first.resynced);
    let cursor = world.cursor().await.unwrap();
    assert!(cursor.is_listing());
    assert_eq!(cursor.as_str().len(), "list:".len() + 64);
    let reads = world.list.reads.load(Ordering::SeqCst);
    let revision = world.fresh.store.identity().unwrap().revision;
    assert_eq!(world.poll(1).await, PollReport::default());
    assert_eq!(world.list.reads.load(Ordering::SeqCst), reads + 1);
    assert_eq!(world.fresh.store.identity().unwrap().revision, revision);
    assert_eq!(world.cursor().await, Some(cursor));
}

#[tokio::test]
async fn spec_idp_003_a_changed_list_is_read_twice_the_same_and_written_whole() {
    let world = listing(&[("a", ExternalRole::Member), ("b", ExternalRole::Member)]);
    world.poll(1).await;
    assert!(world.active("a", 1).await);
    assert!(world.active("b", 1).await);
    let before = world.cursor().await;
    world.list.remove("a");
    world
        .list
        .set(listed("b", ExternalRole::Admin, Some("Bea")));
    world.list.set(listed("c", ExternalRole::Member, None));
    let report = world.poll(1).await;
    assert!(report.resynced);
    assert_ne!(world.cursor().await, before);
    assert!(!world.active("a", 1).await);
    assert!(world.active("b", 1).await);
    assert!(world.active("c", 1).await);
    assert_eq!(world.poll(1).await, PollReport::default());
}

#[tokio::test]
async fn spec_idp_003_a_member_missing_from_only_one_read_is_not_removed() {
    let world = listing(&[("a", ExternalRole::Member), ("b", ExternalRole::Member)]);
    world.poll(1).await;
    assert!(world.active("b", 1).await);
    let before = world.cursor().await;
    let revision = world.fresh.store.identity().unwrap().revision;
    world.list.script(vec![Scripted::Torn(vec![listed(
        "a",
        ExternalRole::Member,
        None,
    )])]);
    let report = world.poll(1).await;
    assert!(report.resynced, "the torn read asked for the list again");
    assert_eq!(world.cursor().await, before);
    assert!(world.active("b", 1).await);

    world.list.set(listed("c", ExternalRole::Member, None));
    world.list.script(vec![
        Scripted::Current,
        Scripted::Torn(vec![
            listed("a", ExternalRole::Member, None),
            listed("c", ExternalRole::Member, None),
        ]),
    ]);
    assert!(world.poll(1).await.resynced);
    assert!(world.active("b", 1).await);
    assert!(world.active("c", 1).await);
    let registry_revision = world.fresh.store.identity().unwrap().revision;
    assert!(registry_revision > revision);

    let torn = |subject: &str| Scripted::Torn(vec![listed(subject, ExternalRole::Member, None)]);
    world
        .list
        .script(vec![torn("p"), torn("q"), torn("r"), torn("s"), torn("t")]);
    assert_eq!(
        world.follow(1).poll(NOW).await,
        Err(AccessError::Unavailable),
        "a list that never reads the same twice is not written"
    );
    assert!(world.active("b", 1).await);
    world.list.script(vec![Scripted::Failing]);
    assert_eq!(
        world.follow(1).poll(NOW).await,
        Err(AccessError::Unavailable)
    );
}

#[tokio::test]
async fn no_cursor_or_another_sources_cursor_counts_as_expired() {
    let world = listing(&[("a", ExternalRole::Member)]);
    assert_eq!(
        world.feed.read(None).await.unwrap(),
        DirectoryRead::CursorExpired
    );
    for foreign in ["evt_01", "since:2026-12-06T00:00:00Z", "list:stale"] {
        let cursor = FeedCursor::new(foreign).unwrap();
        assert_eq!(
            world.feed.read(Some(&cursor)).await.unwrap(),
            DirectoryRead::CursorExpired,
            "{foreign}"
        );
    }
    let snapshot = world.feed.snapshot(ORG, NOW).await.unwrap();
    assert_eq!(snapshot.kind, SnapshotKind::Listing);
    assert_eq!(snapshot.issuer, LIST_ISSUER);
    assert_eq!(snapshot.taken_at, NOW);
    assert_eq!(
        world.feed.read(snapshot.cursor.as_ref()).await.unwrap(),
        DirectoryRead::Facts(vec![])
    );
}

fn leader<'a>(
    feed: &'a ListingFeed<Arc<MemoryList>>,
    store: &'a Arc<LocalCredentialStore>,
    epoch: u64,
) -> FollowDirectory<'a> {
    FollowDirectory {
        feed,
        members: store.as_ref(),
        organization: ORG,
        epoch,
    }
}

#[tokio::test]
async fn spec_idp_003_a_list_that_returned_to_an_earlier_content_does_not_let_a_deposed_leader_write(
) {
    let list = Arc::new(MemoryList::default());
    list.set(listed("a", ExternalRole::Member, None));
    let feed = ListingFeed::new(list.clone(), ORG, Arc::new(FixedClock(NOW)));
    let stores = shared_stores();
    let old = stores.lead(1);
    let feed = &feed;
    assert!(leader(feed, &old, 1).poll(NOW).await.unwrap().resynced);
    let read_by_old_leader = old.feed_state().await.unwrap().cursor;
    list.set(listed("b", ExternalRole::Admin, None));
    let held_by_old_leader = feed.snapshot(ORG, NOW).await.unwrap();
    list.remove("b");

    let new = stores.lead(2);
    assert_eq!(
        leader(feed, &new, 2).poll(NOW).await.unwrap(),
        PollReport::default(),
        "the new leader finds the list unchanged and writes no list"
    );
    assert_eq!(new.feed_state().await.unwrap().cursor, read_by_old_leader);
    assert!(
        old.resync(read_by_old_leader.as_ref(), &held_by_old_leader, 1)
            .await
            .is_err(),
        "the cursor is the one the old leader read, and the store still refuses its write"
    );
    list.set(listed("c", ExternalRole::Member, None));
    assert!(
        leader(feed, &old, 1).poll(NOW).await.is_err(),
        "the old leader's next changed list is refused too"
    );
    assert!(leader(feed, &new, 2).poll(NOW).await.unwrap().resynced);
    let members = new.feed_state().await.unwrap();
    assert!(members.cursor.is_some_and(|cursor| cursor.is_listing()));
}

#[tokio::test]
async fn spec_idp_003_an_empty_list_is_unreadable_and_removes_nobody() {
    let world = listing(&[("a", ExternalRole::Member)]);
    world.poll(1).await;
    assert!(world.active("a", 1).await);
    world.list.remove("a");
    assert_eq!(
        world.follow(1).poll(NOW).await,
        Err(AccessError::Unavailable)
    );
    assert_eq!(
        world.feed.snapshot(ORG, NOW).await,
        Err(AccessError::Unavailable)
    );
    assert!(world.active("a", 1).await);
}

#[tokio::test]
async fn spec_idp_003_a_person_created_and_removed_between_polls_is_never_admitted() {
    let world = listing(&[("a", ExternalRole::Member)]);
    world.poll(1).await;
    world.list.set(listed("ghost", ExternalRole::Admin, None));
    world.list.remove("ghost");
    assert_eq!(world.admit("ghost", 1).await, Ok(Admitted::Unlisted));
    assert_eq!(world.poll(1).await, PollReport::default());
    assert_eq!(world.admit("ghost", 1).await, Ok(Admitted::Unlisted));
    assert!(world.active("a", 1).await);
}

#[test]
fn the_digest_ignores_order_and_separates_every_field() {
    let a = listed("a", ExternalRole::Member, Some("Ann"));
    let b = listed("b", ExternalRole::Admin, None);
    let base = digest(&[a.clone(), b.clone()]).unwrap();
    assert_eq!(digest(&[b.clone(), a.clone()]).unwrap(), base);
    let mut emailed = a.clone();
    emailed.profile.email = Some("ann@example.com".into());
    let mut swapped = listed("a", ExternalRole::Member, None);
    swapped.profile.email = Some("Ann".into());
    for other in [
        vec![a.clone()],
        vec![listed("a", ExternalRole::Admin, Some("Ann")), b.clone()],
        vec![listed("a", ExternalRole::Member, Some("Anne")), b.clone()],
        vec![listed("a", ExternalRole::Member, None), b.clone()],
        vec![emailed, b.clone()],
        vec![swapped, b.clone()],
        vec![listed("ab", ExternalRole::Member, Some("Ann")), b.clone()],
    ] {
        assert_ne!(digest(&other).unwrap(), base);
    }
    assert_eq!(
        digest(&[a.clone(), a]),
        Err(AccessError::Unavailable),
        "a list that names one subject twice is not a list"
    );
}
