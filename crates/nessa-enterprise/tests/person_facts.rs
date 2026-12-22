use nessa_auth::application::ports::Clock;
use nessa_auth::domain::pairing::DeviceKey;
use nessa_auth::domain::{OrganizationId, PersonName};
use nessa_enterprise::application::{
    Authority, AuthorityDirectorySync, BindAnswer, DirectoryPersonFact, DirectoryResyncPerson,
    EnterpriseDirectorySync, EnterpriseIdSource, EnterpriseStore, StoreAnswer,
};
use nessa_enterprise::domain::{
    view_for, Actor, Binding, Change, ClientId, EnterpriseId, EnterpriseName, EnterpriseOfOne,
    EnterpriseRecord, FeedCursor, Founder, IdentitySource, InviteId, Issuer, MembershipSource,
    Milliseconds, OrgKeys, OrgName, PersonId, ProviderListing, ProviderRole, Revision,
    ServedEnterprise, Standing, Subject, VerifiedEmail, DEFAULT_MAX_AGE_MS,
};
use nessa_enterprise::infrastructure::cedar::CedarEnterprisePolicy;
use nessa_enterprise::infrastructure::memory::MemoryAuthority;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

struct FixedClock(u64);

impl Clock for FixedClock {
    fn unix_milliseconds(&self) -> u64 {
        self.0
    }
}

struct SeqIds(AtomicU64);

impl EnterpriseIdSource for SeqIds {
    fn person_id(&self) -> PersonId {
        let n = self.0.fetch_add(1, Ordering::SeqCst);
        let mut raw = [0u8; 17];
        raw[..8].copy_from_slice(&n.to_le_bytes());
        PersonId::from_random(raw)
    }

    fn enterprise_id(&self) -> EnterpriseId {
        let n = self.0.fetch_add(1, Ordering::SeqCst);
        EnterpriseId::new(format!("ent-{n}")).unwrap()
    }

    fn invite_id(&self) -> InviteId {
        let n = self.0.fetch_add(1, Ordering::SeqCst);
        InviteId::new(format!("inv-{n}")).unwrap()
    }
}

fn identity(membership: MembershipSource) -> IdentitySource {
    IdentitySource {
        issuer: Issuer::new("https://idp.example").unwrap(),
        client: ClientId::new("nessa").unwrap(),
        membership,
    }
}

fn binding(subject: &str) -> Binding {
    Binding {
        issuer: Issuer::new("https://idp.example").unwrap(),
        client: ClientId::new("nessa").unwrap(),
        subject: Subject::new(subject).unwrap(),
    }
}

fn pid(seed: u8) -> PersonId {
    PersonId::from_random([seed; 17])
}

fn org(id: &str) -> OrganizationId {
    OrganizationId::new(id).unwrap()
}

fn name(value: &str) -> PersonName {
    PersonName::new(value).unwrap()
}

fn email(value: &str) -> VerifiedEmail {
    VerifiedEmail::parse(value).unwrap()
}

#[tokio::test]
async fn prop_entid_010_admin_decisions_survive_provider_sync_and_resync() {
    let store = Arc::new(MemoryAuthority::new(
        DEFAULT_MAX_AGE_MS,
        Arc::new(FixedClock(1_000)),
    ));
    let policy = Arc::new(CedarEnterprisePolicy::new().unwrap());
    let ids = Arc::new(SeqIds(AtomicU64::new(10)));
    let authority = Arc::new(Authority::new(store.clone(), policy, ids.clone()));
    let sync = AuthorityDirectorySync::new(authority.clone(), ids);

    let enterprise = EnterpriseId::new("ent-pf").unwrap();
    let founder_id = pid(1);
    let record = EnterpriseRecord::served(ServedEnterprise {
        id: enterprise.clone(),
        name: EnterpriseName::new("Acme").unwrap(),
        identity: identity(MembershipSource::Feed),
        founder: Founder {
            person: founder_id.clone(),
            binding: binding("founder"),
            email: Some(email("founder@example.com")),
            display_name: name("Founder"),
        },
    });
    assert!(matches!(
        store
            .found(record, &Actor::Person(founder_id.clone()))
            .await,
        StoreAnswer::Committed(_)
    ));

    assert!(matches!(
        sync.sync_person(
            &enterprise,
            DirectoryPersonFact {
                binding: binding("alice"),
                listed: true,
                provider_role: Some(ProviderRole::Member),
                email: Some(email("alice@example.com")),
                display_name: name("Alice Provider"),
            },
            Some(FeedCursor::new("c1").unwrap()),
        )
        .await,
        StoreAnswer::Committed(_)
    ));
    let alice = store
        .read(&enterprise)
        .await
        .unwrap()
        .unwrap()
        .resolve(&binding("alice"))
        .unwrap()
        .id()
        .clone();

    assert!(matches!(
        authority
            .apply_current(
                &enterprise,
                &Actor::Person(founder_id.clone()),
                &Change::Rename {
                    person: alice.clone(),
                    display_name: name("Alice Admin"),
                },
            )
            .await,
        StoreAnswer::Committed(_)
    ));
    assert!(matches!(
        authority
            .apply_current(
                &enterprise,
                &Actor::Person(founder_id.clone()),
                &Change::Suspend {
                    person: alice.clone(),
                },
            )
            .await,
        StoreAnswer::Committed(_)
    ));

    assert!(matches!(
        sync.sync_person(
            &enterprise,
            DirectoryPersonFact {
                binding: binding("alice"),
                listed: true,
                provider_role: Some(ProviderRole::Admin),
                email: Some(email("alice2@example.com")),
                display_name: name("Alice New Provider"),
            },
            Some(FeedCursor::new("c2").unwrap()),
        )
        .await,
        StoreAnswer::Committed(_)
    ));
    let after_sync = store.read(&enterprise).await.unwrap().unwrap();
    let alice_rec = after_sync.person(&alice).unwrap();
    assert_eq!(alice_rec.standing(), Standing::Suspended);
    assert_eq!(alice_rec.admin_standing(), Standing::Suspended);
    assert_eq!(alice_rec.provider_listing(), ProviderListing::Listed);
    assert_eq!(alice_rec.provider_role(), Some(ProviderRole::Admin));
    assert_eq!(alice_rec.display_name().as_str(), "Alice Admin");
    assert_eq!(
        alice_rec.email().map(VerifiedEmail::as_str),
        Some("alice2@example.com")
    );

    assert!(matches!(
        sync.resync(
            &enterprise,
            vec![DirectoryResyncPerson {
                binding: binding("founder"),
                provider_role: Some(ProviderRole::Admin),
                email: Some(email("founder@example.com")),
                display_name: name("Founder"),
            }],
            Some(FeedCursor::new("c3").unwrap()),
            Milliseconds::new(2_000).unwrap(),
        )
        .await,
        StoreAnswer::Committed(_)
    ));
    assert!(matches!(
        authority
            .apply_current(
                &enterprise,
                &Actor::Person(founder_id.clone()),
                &Change::Restore {
                    person: alice.clone(),
                },
            )
            .await,
        StoreAnswer::Committed(_)
    ));
    let after_restore = store.read(&enterprise).await.unwrap().unwrap();
    let alice_rec = after_restore.person(&alice).unwrap();
    assert_eq!(alice_rec.admin_standing(), Standing::Active);
    assert_eq!(alice_rec.provider_listing(), ProviderListing::Delisted);
    assert_eq!(alice_rec.standing(), Standing::Suspended);

    assert!(matches!(
        sync.sync_person(
            &enterprise,
            DirectoryPersonFact {
                binding: binding("alice"),
                listed: true,
                provider_role: Some(ProviderRole::Member),
                email: Some(email("alice2@example.com")),
                display_name: name("Alice Relisted"),
            },
            Some(FeedCursor::new("c4").unwrap()),
        )
        .await,
        StoreAnswer::Committed(_)
    ));
    let after_relist = store.read(&enterprise).await.unwrap().unwrap();
    let alice_rec = after_relist.person(&alice).unwrap();
    assert_eq!(alice_rec.standing(), Standing::Active);
    assert_eq!(alice_rec.display_name().as_str(), "Alice Admin");

    assert!(matches!(
        authority
            .apply_current(
                &enterprise,
                &Actor::Person(founder_id.clone()),
                &Change::Remove {
                    person: alice.clone(),
                },
            )
            .await,
        StoreAnswer::Committed(_)
    ));
    assert!(matches!(
        sync.sync_person(
            &enterprise,
            DirectoryPersonFact {
                binding: binding("alice"),
                listed: true,
                provider_role: Some(ProviderRole::Admin),
                email: Some(email("alice3@example.com")),
                display_name: name("Alice After Remove"),
            },
            Some(FeedCursor::new("c5").unwrap()),
        )
        .await,
        StoreAnswer::Committed(_)
    ));
    let after_remove = store.read(&enterprise).await.unwrap().unwrap();
    assert_eq!(
        after_remove.person(&alice).unwrap().standing(),
        Standing::Removed
    );
}

#[tokio::test]
async fn prop_entid_010_sync_unlisting_last_admin_is_not_refused_and_bind_waits_for_catch_up() {
    let store = Arc::new(MemoryAuthority::new(
        DEFAULT_MAX_AGE_MS,
        Arc::new(FixedClock(1_000)),
    ));
    let policy = Arc::new(CedarEnterprisePolicy::new().unwrap());
    let ids = Arc::new(SeqIds(AtomicU64::new(100)));
    let authority = Arc::new(Authority::new(store.clone(), policy, ids.clone()));
    let sync = AuthorityDirectorySync::new(authority.clone(), ids);

    let enterprise = EnterpriseId::new("solo-o1").unwrap();
    let o1 = org("o1");
    let record = EnterpriseRecord::of_one(EnterpriseOfOne {
        id: enterprise.clone(),
        name: EnterpriseName::new("Solo").unwrap(),
        identity: identity(MembershipSource::Feed),
        organization: o1.clone(),
        organization_name: OrgName::new("Org One").unwrap(),
        keys: OrgKeys::new(vec![DeviceKey::new([1u8; DeviceKey::LENGTH])]).unwrap(),
        origin: None,
    });
    assert!(matches!(
        store.found(record, &Actor::Authority).await,
        StoreAnswer::Committed(_)
    ));

    assert!(matches!(
        sync.set_caught_up(&enterprise, false).await,
        StoreAnswer::Committed(_)
    ));

    assert_eq!(
        authority
            .bind(
                &enterprise,
                &Actor::Organization(o1.clone()),
                binding("bob"),
                Some(email("bob@example.com")),
                name("Bob"),
            )
            .await,
        Err(BindAnswer::Busy)
    );

    assert!(matches!(
        sync.resync(
            &enterprise,
            vec![DirectoryResyncPerson {
                binding: binding("bob"),
                provider_role: Some(ProviderRole::Admin),
                email: Some(email("bob@example.com")),
                display_name: name("Bob"),
            }],
            Some(FeedCursor::new("c1").unwrap()),
            Milliseconds::new(1_500).unwrap(),
        )
        .await,
        StoreAnswer::Committed(_)
    ));

    assert!(matches!(
        sync.set_caught_up(&enterprise, true).await,
        StoreAnswer::Committed(_)
    ));

    let (bob, rev) = authority
        .bind(
            &enterprise,
            &Actor::Organization(o1.clone()),
            binding("bob"),
            Some(email("bob@example.com")),
            name("Bob"),
        )
        .await
        .expect("bind succeeds once directory is caught up");
    assert!(rev >= Revision::FIRST);

    assert!(matches!(
        sync.sync_person(
            &enterprise,
            DirectoryPersonFact {
                binding: binding("bob"),
                listed: false,
                provider_role: Some(ProviderRole::Member),
                email: Some(email("bob@example.com")),
                display_name: name("Bob"),
            },
            Some(FeedCursor::new("c2").unwrap()),
        )
        .await,
        StoreAnswer::Committed(_)
    ));
    let rec = store.read(&enterprise).await.unwrap().unwrap();
    assert_eq!(rec.person(&bob).unwrap().standing(), Standing::Suspended);
    assert_eq!(
        rec.person(&bob).unwrap().provider_role(),
        Some(ProviderRole::Member)
    );
}

#[tokio::test]
async fn prop_entid_009_view_lists_carried_without_membership_and_of_one_lists_everyone() {
    let store = Arc::new(MemoryAuthority::new(
        DEFAULT_MAX_AGE_MS,
        Arc::new(FixedClock(1_000)),
    ));
    let policy = Arc::new(CedarEnterprisePolicy::new().unwrap());
    let ids = Arc::new(SeqIds(AtomicU64::new(200)));
    let authority = Arc::new(Authority::new(store.clone(), policy, ids.clone()));
    let sync = AuthorityDirectorySync::new(authority.clone(), ids);

    let solo = EnterpriseId::new("solo-o1").unwrap();
    let o1 = org("o1");
    let record = EnterpriseRecord::of_one(EnterpriseOfOne {
        id: solo.clone(),
        name: EnterpriseName::new("Solo").unwrap(),
        identity: identity(MembershipSource::Feed),
        organization: o1.clone(),
        organization_name: OrgName::new("Org One").unwrap(),
        keys: OrgKeys::new(vec![DeviceKey::new([2u8; DeviceKey::LENGTH])]).unwrap(),
        origin: None,
    });
    assert!(matches!(
        store.found(record, &Actor::Authority).await,
        StoreAnswer::Committed(_)
    ));
    assert!(matches!(
        sync.resync(
            &solo,
            vec![DirectoryResyncPerson {
                binding: binding("unpub"),
                provider_role: Some(ProviderRole::Admin),
                email: Some(email("unpub@example.com")),
                display_name: name("Unpublished"),
            }],
            None,
            Milliseconds::new(1_100).unwrap(),
        )
        .await,
        StoreAnswer::Committed(_)
    ));
    let solo_record = store.read(&solo).await.unwrap().unwrap();
    let solo_view = view_for(&solo_record, &o1, 1_200, DEFAULT_MAX_AGE_MS).unwrap();
    assert!(solo_view.of_one());
    assert!(solo_view.directory_caught_up());
    assert_eq!(solo_view.people().len(), 1);
    assert!(solo_view.memberships().is_empty());
    assert!(solo_view.carried().is_empty());
    assert_eq!(
        solo_view.people()[0].provider_role(),
        Some(ProviderRole::Admin)
    );
}

#[tokio::test]
async fn follower_backed_first_time_bind_does_not_mark_unlisted_person_active() {
    let store = Arc::new(MemoryAuthority::new(
        DEFAULT_MAX_AGE_MS,
        Arc::new(FixedClock(1_000)),
    ));
    let policy = Arc::new(CedarEnterprisePolicy::new().unwrap());
    let ids = Arc::new(SeqIds(AtomicU64::new(10)));
    let authority = Arc::new(Authority::new(store.clone(), policy, ids.clone()));
    let sync = AuthorityDirectorySync::new(authority.clone(), ids);
    let solo = EnterpriseId::new("ent-solo-bind").unwrap();
    let o1 = org("org-solo-bind");
    let record = EnterpriseRecord::of_one(EnterpriseOfOne {
        id: solo.clone(),
        name: EnterpriseName::new("Solo Bind").unwrap(),
        identity: identity(MembershipSource::Feed),
        organization: o1.clone(),
        organization_name: OrgName::new("Org Solo").unwrap(),
        keys: OrgKeys::new(vec![DeviceKey::new([3u8; DeviceKey::LENGTH])]).unwrap(),
        origin: None,
    });
    assert!(matches!(
        store.found(record, &Actor::Authority).await,
        StoreAnswer::Committed(_)
    ));
    assert!(matches!(
        sync.resync(&solo, vec![], None, Milliseconds::new(1_000).unwrap())
            .await,
        StoreAnswer::Committed(_)
    ));
    let (person, _) = authority
        .bind(
            &solo,
            &Actor::Organization(o1.clone()),
            binding("unlisted-user"),
            Some(email("unlisted@example.com")),
            name("Spoofed Name"),
        )
        .await
        .unwrap();
    let rec = store.read(&solo).await.unwrap().unwrap();
    let p = rec.person(&person).unwrap();
    assert_eq!(p.provider_listing(), ProviderListing::Awaited);
    assert!(p.awaits_listing());
    assert_eq!(p.standing(), Standing::Suspended);
    assert_eq!(p.email(), None);
    assert_ne!(p.display_name().as_str(), "Spoofed Name");
    let view = view_for(&rec, &o1, 1_100, DEFAULT_MAX_AGE_MS).unwrap();
    assert_eq!(
        view.person(&person).unwrap().standing(),
        Standing::Suspended
    );
}

#[tokio::test]
async fn admin_rename_to_current_provider_name_persists_override() {
    let store = Arc::new(MemoryAuthority::new(
        DEFAULT_MAX_AGE_MS,
        Arc::new(FixedClock(1_000)),
    ));
    let policy = Arc::new(CedarEnterprisePolicy::new().unwrap());
    let ids = Arc::new(SeqIds(AtomicU64::new(10)));
    let authority = Arc::new(Authority::new(store.clone(), policy, ids.clone()));
    let sync = AuthorityDirectorySync::new(authority.clone(), ids);
    let enterprise = EnterpriseId::new("ent-rename-keep").unwrap();
    let founder_id = pid(1);
    let record = EnterpriseRecord::served(ServedEnterprise {
        id: enterprise.clone(),
        name: EnterpriseName::new("Rename Keep").unwrap(),
        identity: identity(MembershipSource::Feed),
        founder: Founder {
            person: founder_id.clone(),
            binding: binding("founder"),
            email: Some(email("founder@example.com")),
            display_name: name("Founder"),
        },
    });
    assert!(matches!(
        store
            .found(record, &Actor::Person(founder_id.clone()))
            .await,
        StoreAnswer::Committed(_)
    ));
    assert!(matches!(
        sync.sync_person(
            &enterprise,
            DirectoryPersonFact {
                binding: binding("bob"),
                listed: true,
                provider_role: Some(ProviderRole::Member),
                email: Some(email("bob@example.com")),
                display_name: name("Bob Provider"),
            },
            None,
        )
        .await,
        StoreAnswer::Committed(_)
    ));
    let rec = store.read(&enterprise).await.unwrap().unwrap();
    let bob = rec.resolve(&binding("bob")).unwrap().id().clone();
    assert!(matches!(
        authority
            .apply_current(
                &enterprise,
                &Actor::Person(founder_id),
                &Change::Rename {
                    person: bob.clone(),
                    display_name: name("Bob Provider"),
                },
            )
            .await,
        StoreAnswer::Committed(_)
    ));
    assert!(matches!(
        sync.sync_person(
            &enterprise,
            DirectoryPersonFact {
                binding: binding("bob"),
                listed: true,
                provider_role: Some(ProviderRole::Member),
                email: Some(email("bob@example.com")),
                display_name: name("Bob Changed"),
            },
            None,
        )
        .await,
        StoreAnswer::Committed(_)
    ));
    let after = store.read(&enterprise).await.unwrap().unwrap();
    assert_eq!(
        after.person(&bob).unwrap().display_name().as_str(),
        "Bob Provider"
    );
    assert_eq!(
        after.person(&bob).unwrap().admin_name().map(|n| n.as_str()),
        Some("Bob Provider")
    );
}

#[tokio::test]
async fn disabling_follower_reconciles_unlisted_people() {
    let store = Arc::new(MemoryAuthority::new(
        DEFAULT_MAX_AGE_MS,
        Arc::new(FixedClock(1_000)),
    ));
    let policy = Arc::new(CedarEnterprisePolicy::new().unwrap());
    let ids = Arc::new(SeqIds(AtomicU64::new(10)));
    let authority = Arc::new(Authority::new(store.clone(), policy, ids.clone()));
    let sync = AuthorityDirectorySync::new(authority.clone(), ids);
    let solo = EnterpriseId::new("ent-reconcile").unwrap();
    let o1 = org("org-reconcile");
    let record = EnterpriseRecord::of_one(EnterpriseOfOne {
        id: solo.clone(),
        name: EnterpriseName::new("Reconcile").unwrap(),
        identity: identity(MembershipSource::Feed),
        organization: o1.clone(),
        organization_name: OrgName::new("Org Reconcile").unwrap(),
        keys: OrgKeys::new(vec![DeviceKey::new([4u8; DeviceKey::LENGTH])]).unwrap(),
        origin: None,
    });
    assert!(matches!(
        store.found(record, &Actor::Authority).await,
        StoreAnswer::Committed(_)
    ));
    assert!(matches!(
        sync.sync_person(
            &solo,
            DirectoryPersonFact {
                binding: binding("carol"),
                listed: false,
                provider_role: Some(ProviderRole::Admin),
                email: Some(email("carol@example.com")),
                display_name: name("Carol"),
            },
            None,
        )
        .await,
        StoreAnswer::Committed(_)
    ));
    let before = store.read(&solo).await.unwrap().unwrap();
    let carol = before.resolve(&binding("carol")).unwrap().id().clone();
    assert_eq!(
        before.person(&carol).unwrap().standing(),
        Standing::Suspended
    );

    assert!(matches!(
        authority
            .apply_current(
                &solo,
                &Actor::Authority,
                &Change::SetOwnIdentity {
                    identity: identity(MembershipSource::Roster),
                },
            )
            .await,
        StoreAnswer::Committed(_)
    ));
    let after = store.read(&solo).await.unwrap().unwrap();
    let carol_after = after.person(&carol).unwrap();
    assert_eq!(carol_after.provider_listing(), ProviderListing::Listed);
    assert_eq!(carol_after.provider_role(), None);
    assert_eq!(carol_after.standing(), Standing::Active);
}
