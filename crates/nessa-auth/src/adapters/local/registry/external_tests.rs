use super::super::tests::{bootstrap, open_store, ready};
use super::*;
use crate::application::directory_feed::DirectoryMember;
use crate::domain::MembershipRole;

const ISSUER: &str = "https://idp.example";
const ORG: &str = "org_acme";

fn store(directory: &tempfile::TempDir) -> LocalCredentialStore {
    let store = open_store(directory.path().join("auth/credentials.v1.json")).unwrap();
    store.bootstrap(bootstrap()).unwrap();
    store
}

fn identity(subject: &str, role: ExternalRole, issued_at: u64) -> ExternalIdentity {
    ExternalIdentity {
        issuer: ISSUER.into(),
        subject: subject.into(),
        organization: ORG.into(),
        role,
        profile: ExternalProfile::default(),
        issued_at,
        expires_at: issued_at + 300,
    }
}

fn listed(subject: &str, role: ExternalRole, name: Option<&str>) -> DirectoryMember {
    DirectoryMember {
        subject: subject.into(),
        role,
        profile: ExternalProfile {
            display_name: name.map(str::to_owned),
            email: None,
        },
    }
}

fn audience() -> AudienceId {
    AudienceId::new("gateway-1").unwrap()
}

fn admit(
    store: &LocalCredentialStore,
    who: &ExternalIdentity,
    epoch: u64,
) -> Result<CredentialId, AccessError> {
    admit_as(store, who, epoch, MembershipSource::Feed)
}

fn admit_as(
    store: &LocalCredentialStore,
    who: &ExternalIdentity,
    epoch: u64,
    source: MembershipSource,
) -> Result<CredentialId, AccessError> {
    match admit_at(store, who, epoch, source, 7_000)? {
        Admitted::Credential(credential) => Ok(credential),
        Admitted::Unlisted => panic!("only a listing answers unlisted"),
    }
}

fn admit_at(
    store: &LocalCredentialStore,
    who: &ExternalIdentity,
    epoch: u64,
    source: MembershipSource,
    at: u64,
) -> Result<Admitted, AccessError> {
    ready(store.admit(who, &audience(), &Admission { epoch, source, at }))
}

fn fact(subject: &str, organization: &str, change: MembershipChange, at: &str) -> DirectoryFact {
    DirectoryFact {
        issuer: ISSUER.into(),
        subject: subject.into(),
        organization: organization.into(),
        change,
        profile: ExternalProfile::default(),
        cursor: FeedCursor::new(at).unwrap(),
    }
}

fn apply(
    store: &LocalCredentialStore,
    expected: Option<&str>,
    fact: &DirectoryFact,
    epoch: u64,
) -> ApplyOutcome {
    let expected = expected.map(|at| FeedCursor::new(at).unwrap());
    ready(store.apply(expected.as_ref(), fact, ORG, epoch, 8_000)).unwrap()
}

fn membership(store: &LocalCredentialStore, credential: &CredentialId) -> Membership {
    ready(AccessReader::read(store, credential))
        .unwrap()
        .membership
}

#[test]
fn a_first_sign_in_creates_the_person_once_with_the_tokens_role() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    let first = admit(&store, &identity("user_1", ExternalRole::Admin, 100), 1).unwrap();
    let again = admit(&store, &identity("user_1", ExternalRole::Member, 200), 1).unwrap();
    assert_eq!(first, again, "one credential per (issuer, subject)");
    let member = membership(&store, &first);
    assert!(member.is_active());
    assert_eq!(member.role(), MembershipRole::Admin);
    assert_eq!(
        ready(store.admit(
            &identity("user_2", ExternalRole::Member, 100),
            &AudienceId::new("gateway-2").unwrap(),
            &Admission {
                epoch: 1,
                source: MembershipSource::Feed,
                at: 7_000,
            }
        )),
        Err(AccessError::InvalidCredential)
    );
    drop(store);
    let reopened = open_store(directory.path().join("auth/credentials.v1.json")).unwrap();
    assert!(membership(&reopened, &first).is_active());
}

#[test]
fn the_feed_removes_and_adds_back_and_a_token_never_revives() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    let credential = admit(&store, &identity("user_1", ExternalRole::Member, 100), 1).unwrap();
    let removed = fact("user_1", ORG, MembershipChange::Removed, "e1");
    assert_eq!(apply(&store, None, &removed, 1), ApplyOutcome::Applied);
    assert!(!membership(&store, &credential).is_active());
    assert_eq!(
        admit(&store, &identity("user_1", ExternalRole::Member, 300), 1),
        Err(AccessError::InactiveMembership)
    );
    assert_eq!(apply(&store, None, &removed, 1), ApplyOutcome::Stale);
    let back = fact(
        "user_1",
        ORG,
        MembershipChange::Active(ExternalRole::Admin),
        "e2",
    );
    assert_eq!(apply(&store, Some("e1"), &back, 1), ApplyOutcome::Applied);
    let member = membership(&store, &credential);
    assert!(member.is_active());
    assert_eq!(member.role(), MembershipRole::Admin);
    assert_eq!(
        admit(&store, &identity("user_1", ExternalRole::Member, 400), 1),
        Ok(credential)
    );
}

#[test]
fn a_removal_of_someone_never_seen_refuses_their_first_sign_in() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    let removed = fact("user_9", ORG, MembershipChange::Removed, "e1");
    assert_eq!(apply(&store, None, &removed, 1), ApplyOutcome::Applied);
    assert_eq!(
        admit(&store, &identity("user_9", ExternalRole::Admin, 100), 1),
        Err(AccessError::InactiveMembership)
    );
    let added = fact(
        "user_8",
        ORG,
        MembershipChange::Active(ExternalRole::Member),
        "e2",
    );
    assert_eq!(apply(&store, Some("e1"), &added, 1), ApplyOutcome::Applied);
    let credential = admit(&store, &identity("user_8", ExternalRole::Admin, 100), 1).unwrap();
    assert_eq!(
        membership(&store, &credential).role(),
        MembershipRole::Member
    );
}

#[test]
fn another_organizations_fact_moves_only_the_cursor() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    let other = fact("user_1", "org_other", MembershipChange::Removed, "e1");
    assert_eq!(apply(&store, None, &other, 1), ApplyOutcome::Applied);
    assert!(admit(&store, &identity("user_1", ExternalRole::Member, 100), 1).is_ok());
    let state = ready(store.feed_state()).unwrap();
    assert_eq!(state.cursor.unwrap().as_str(), "e1");
}

#[test]
fn a_write_below_the_fence_is_refused_whichever_writer() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    let first = fact(
        "user_1",
        ORG,
        MembershipChange::Active(ExternalRole::Member),
        "e1",
    );
    assert_eq!(apply(&store, None, &first, 2), ApplyOutcome::Applied);
    let late = fact("user_1", ORG, MembershipChange::Removed, "e2");
    assert_eq!(apply(&store, Some("e1"), &late, 1), ApplyOutcome::Deposed);
    assert_eq!(
        admit(&store, &identity("user_2", ExternalRole::Member, 100), 1),
        Err(AccessError::Unavailable)
    );
    assert!(admit(&store, &identity("user_2", ExternalRole::Member, 100), 2).is_ok());
}

#[test]
fn a_resync_reconciles_with_the_list_and_refuses_older_tokens_of_strangers() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    let kept = admit(&store, &identity("user_1", ExternalRole::Member, 100), 1).unwrap();
    let dropped = admit(&store, &identity("user_2", ExternalRole::Member, 100), 1).unwrap();
    let snapshot = DirectorySnapshot {
        issuer: ISSUER.into(),
        organization: ORG.into(),
        kind: SnapshotKind::Resync,
        members: vec![listed("user_1", ExternalRole::Admin, None)],
        cursor: Some(FeedCursor::new("e9").unwrap()),
        taken_at: 1_000,
    };
    assert_eq!(
        ready(store.resync(None, &snapshot, 1)).unwrap(),
        ApplyOutcome::Applied
    );
    assert_eq!(membership(&store, &kept).role(), MembershipRole::Admin);
    assert!(!membership(&store, &dropped).is_active());
    assert_eq!(ready(store.feed_state()).unwrap().resynced_at, Some(1_000));
    assert_eq!(
        admit(&store, &identity("user_3", ExternalRole::Member, 1_050), 1),
        Err(AccessError::Unavailable)
    );
    assert!(admit(&store, &identity("user_3", ExternalRole::Member, 1_060), 1).is_ok());
}

fn external(store: &LocalCredentialStore) -> ExternalState {
    store.registry().unwrap().as_ref().unwrap().external.clone()
}

fn changes(
    store: &LocalCredentialStore,
) -> Vec<(String, Option<Standing>, Standing, ExternalCause)> {
    external(store)
        .transitions
        .into_iter()
        .map(|change| (change.subject, change.before, change.after, change.cause))
        .collect()
}

fn snapshot(members: &[(&str, ExternalRole)], cursor: &str, taken_at: u64) -> DirectorySnapshot {
    DirectorySnapshot {
        issuer: ISSUER.into(),
        organization: ORG.into(),
        kind: SnapshotKind::Resync,
        members: members
            .iter()
            .map(|(subject, role)| listed(subject, *role, None))
            .collect(),
        cursor: Some(FeedCursor::new(cursor).unwrap()),
        taken_at,
    }
}

#[test]
fn every_change_of_standing_is_recorded_with_its_cause_initiator_and_time() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    admit(&store, &identity("user_1", ExternalRole::Member, 100), 1).unwrap();
    admit(&store, &identity("user_1", ExternalRole::Member, 200), 1).unwrap();
    let demoted = fact(
        "user_1",
        ORG,
        MembershipChange::Active(ExternalRole::Admin),
        "e1",
    );
    assert_eq!(apply(&store, None, &demoted, 1), ApplyOutcome::Applied);
    let again = fact(
        "user_1",
        ORG,
        MembershipChange::Active(ExternalRole::Admin),
        "e2",
    );
    assert_eq!(apply(&store, Some("e1"), &again, 1), ApplyOutcome::Applied);
    let listed = snapshot(&[("user_2", ExternalRole::Member)], "e9", 9_000);
    let expected = FeedCursor::new("e2").unwrap();
    assert_eq!(
        ready(store.resync(Some(&expected), &listed, 1)).unwrap(),
        ApplyOutcome::Applied
    );
    assert_eq!(
        changes(&store),
        vec![
            (
                "user_1".into(),
                None,
                Standing::Member,
                ExternalCause::SignIn
            ),
            (
                "user_1".into(),
                Some(Standing::Member),
                Standing::Admin,
                ExternalCause::Directory {
                    cursor: "e1".into()
                }
            ),
            (
                "user_1".into(),
                Some(Standing::Admin),
                Standing::Removed,
                ExternalCause::Resync {
                    cursor: Some("e9".into())
                }
            ),
            (
                "user_2".into(),
                None,
                Standing::Member,
                ExternalCause::Resync {
                    cursor: Some("e9".into())
                }
            ),
        ],
        "a fact or sign-in that changes nothing records nothing"
    );
    let kept = external(&store).transitions;
    let (principal, _, _) = ids(ISSUER, "user_1");
    assert_eq!(
        kept[0].initiator,
        ExternalInitiator::Principal { id: principal }
    );
    assert_eq!(kept[0].at, 7_000);
    assert_eq!(
        kept[1].initiator,
        ExternalInitiator::Provider {
            issuer: ISSUER.into()
        }
    );
    assert_eq!(kept[1].at, 8_000);
    assert_eq!(kept[2].at, 9_000);
    assert!(kept
        .windows(2)
        .all(|pair| pair[1].sequence == pair[0].sequence + 1));
    assert!(kept
        .windows(2)
        .all(|pair| pair[1].revision >= pair[0].revision));
    drop(store);
    let reopened = open_store(directory.path().join("auth/credentials.v1.json")).unwrap();
    assert_eq!(
        external(&reopened).transitions,
        kept,
        "the evidence is durable"
    );
}

#[test]
fn without_a_feed_the_newest_token_owns_the_role_and_an_older_one_changes_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    let token = MembershipSource::Token;
    let credential = admit_as(
        &store,
        &identity("user_1", ExternalRole::Admin, 100),
        1,
        token,
    )
    .unwrap();
    assert_eq!(
        membership(&store, &credential).role(),
        MembershipRole::Admin
    );
    let demoted = admit_as(
        &store,
        &identity("user_1", ExternalRole::Member, 200),
        1,
        token,
    );
    assert_eq!(demoted, Ok(credential.clone()), "the same credential");
    assert_eq!(
        membership(&store, &credential).role(),
        MembershipRole::Member
    );
    admit_as(
        &store,
        &identity("user_1", ExternalRole::Admin, 150),
        1,
        token,
    )
    .unwrap();
    assert_eq!(
        membership(&store, &credential).role(),
        MembershipRole::Member,
        "a token from before the demotion, handed in late"
    );
    admit_as(
        &store,
        &identity("user_1", ExternalRole::Member, 300),
        1,
        token,
    )
    .unwrap();
    admit_as(
        &store,
        &identity("user_1", ExternalRole::Admin, 250),
        1,
        token,
    )
    .unwrap();
    assert_eq!(
        membership(&store, &credential).role(),
        MembershipRole::Member,
        "a newer token with the same role still sets how new a token must be"
    );
    assert_eq!(
        admit_as(
            &store,
            &identity("user_1", ExternalRole::Admin, 400),
            2,
            token
        ),
        Ok(credential.clone())
    );
    assert_eq!(
        membership(&store, &credential).role(),
        MembershipRole::Admin
    );
    assert_eq!(
        admit_as(
            &store,
            &identity("user_1", ExternalRole::Member, 500),
            1,
            token
        ),
        Err(AccessError::Unavailable),
        "a deposed leader writes nothing"
    );
    assert_eq!(
        membership(&store, &credential).role(),
        MembershipRole::Admin
    );
    assert_eq!(
        changes(&store)
            .into_iter()
            .map(|(_, _, after, cause)| (after, cause))
            .collect::<Vec<_>>(),
        vec![
            (Standing::Admin, ExternalCause::SignIn),
            (Standing::Member, ExternalCause::Token { issued_at: 200 }),
            (Standing::Admin, ExternalCause::Token { issued_at: 400 }),
        ]
    );
}

#[test]
fn with_a_feed_no_token_changes_a_known_role() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    let credential = admit(&store, &identity("user_1", ExternalRole::Admin, 100), 1).unwrap();
    admit(&store, &identity("user_1", ExternalRole::Member, 900), 1).unwrap();
    assert_eq!(
        membership(&store, &credential).role(),
        MembershipRole::Admin
    );
    assert_eq!(changes(&store).len(), 1);
}

#[test]
fn the_recorded_changes_replay_to_every_persons_standing_whatever_the_order() {
    let subjects = ["user_1", "user_2", "user_3"];
    let roles = [ExternalRole::Admin, ExternalRole::Member];
    let mut seed: u64 = 0x5eed;
    let mut next = |below: usize| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((seed >> 33) as usize) % below
    };
    for round in 0..60 {
        let directory = tempfile::tempdir().unwrap();
        let store = store(&directory);
        let roles_owner = if round % 2 == 0 {
            MembershipSource::Feed
        } else {
            MembershipSource::Token
        };
        let mut cursor: Option<String> = None;
        let mut position = 0u64;
        for _ in 0..24 {
            position += 1;
            let subject = subjects[next(subjects.len())];
            let role = roles[next(roles.len())];
            match next(4) {
                0 | 1 => {
                    let _ = admit_as(
                        &store,
                        &identity(subject, role, 10_000 + 10 * position - next(30) as u64),
                        1,
                        roles_owner,
                    );
                }
                2 => {
                    let change = if next(3) == 0 {
                        MembershipChange::Removed
                    } else {
                        MembershipChange::Active(role)
                    };
                    let at = format!("e{position}");
                    let written = fact(subject, ORG, change, &at);
                    assert_eq!(
                        apply(&store, cursor.as_deref(), &written, 1),
                        ApplyOutcome::Applied
                    );
                    cursor = Some(at);
                }
                _ => {
                    let mut listed: Vec<(&str, ExternalRole)> = Vec::new();
                    for subject in subjects {
                        if next(2) == 0 {
                            listed.push((subject, roles[next(roles.len())]));
                        }
                    }
                    let at = format!("e{position}");
                    let expected = cursor.as_deref().map(|at| FeedCursor::new(at).unwrap());
                    assert_eq!(
                        ready(store.resync(
                            expected.as_ref(),
                            &snapshot(&listed, &at, position),
                            1
                        ))
                        .unwrap(),
                        ApplyOutcome::Applied
                    );
                    cursor = Some(at);
                }
            }
            let state = external(&store);
            let mut replayed: std::collections::HashMap<String, Standing> =
                std::collections::HashMap::new();
            for change in &state.transitions {
                assert_eq!(
                    change.before,
                    replayed.get(&change.subject).copied(),
                    "round {round}: a change recorded from a standing nobody recorded"
                );
                assert_ne!(change.before, Some(change.after));
                replayed.insert(change.subject.clone(), change.after);
            }
            for person in &state.people {
                assert_eq!(
                    replayed.get(&person.subject),
                    Some(&person.standing),
                    "round {round}: {} changed without evidence",
                    person.subject
                );
            }
        }
    }
}

fn named(subject: &str, name: Option<&str>, issued_at: u64) -> ExternalIdentity {
    ExternalIdentity {
        profile: ExternalProfile {
            display_name: name.map(str::to_owned),
            email: None,
        },
        ..identity(subject, ExternalRole::Admin, issued_at)
    }
}

fn listing(members: Vec<DirectoryMember>, digest: &str, taken_at: u64) -> DirectorySnapshot {
    DirectorySnapshot {
        issuer: ISSUER.into(),
        organization: ORG.into(),
        kind: SnapshotKind::Listing,
        members,
        cursor: Some(FeedCursor::listing(digest).unwrap()),
        taken_at,
    }
}

fn display_name(store: &LocalCredentialStore, credential: &CredentialId) -> Option<String> {
    let member = membership(store, credential);
    let registry = store.registry().unwrap();
    people::name_of(registry.as_ref().unwrap(), member.principal_id().as_str())
        .map(|name| name.as_str().to_owned())
}

#[test]
fn under_a_listing_a_sign_in_never_creates_standing_and_a_listed_row_admits_with_its_standing() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    let source = MembershipSource::Listing;
    let stranger = identity("user_1", ExternalRole::Admin, 5_000);
    assert_eq!(
        admit_at(&store, &stranger, 1, source, 7_000),
        Ok(Admitted::Unlisted)
    );
    assert!(external(&store).is_empty(), "nothing was written");
    let list = listing(
        vec![
            listed("user_1", ExternalRole::Member, Some("Listed Name")),
            listed("user_2", ExternalRole::Admin, None),
        ],
        "aa",
        6_000,
    );
    assert_eq!(
        ready(store.resync(None, &list, 1)).unwrap(),
        ApplyOutcome::Applied
    );
    let credential = admit_as(
        &store,
        &identity("user_1", ExternalRole::Admin, 100),
        1,
        source,
    )
    .expect("the resync time does not gate a listing");
    let member = membership(&store, &credential);
    assert!(member.is_active());
    assert_eq!(
        member.role(),
        MembershipRole::Member,
        "the row's standing, never the token's role"
    );
    assert_eq!(
        display_name(&store, &credential).as_deref(),
        Some("Listed Name"),
        "the listed name is kept on the row for the principal made later"
    );
    assert_eq!(
        admit_as(
            &store,
            &identity("user_1", ExternalRole::Admin, 9_000),
            1,
            source
        ),
        Ok(credential.clone())
    );
    assert_eq!(
        membership(&store, &credential).role(),
        MembershipRole::Member
    );
    let expected = FeedCursor::listing("aa").unwrap();
    let shorter = listing(
        vec![listed("user_2", ExternalRole::Admin, None)],
        "bb",
        6_500,
    );
    assert_eq!(
        ready(store.resync(Some(&expected), &shorter, 1)).unwrap(),
        ApplyOutcome::Applied
    );
    assert_eq!(
        admit_as(
            &store,
            &identity("user_1", ExternalRole::Admin, 9_500),
            1,
            source
        ),
        Err(AccessError::InactiveMembership)
    );
    assert_eq!(
        changes(&store)
            .into_iter()
            .map(|(subject, _, after, cause)| (subject, after, cause))
            .collect::<Vec<_>>(),
        vec![
            (
                "user_1".into(),
                Standing::Member,
                ExternalCause::Listing {
                    cursor: Some("list:aa".into())
                }
            ),
            (
                "user_2".into(),
                Standing::Admin,
                ExternalCause::Listing {
                    cursor: Some("list:aa".into())
                }
            ),
            (
                "user_1".into(),
                Standing::Removed,
                ExternalCause::Listing {
                    cursor: Some("list:bb".into())
                }
            ),
        ]
    );
}

#[test]
fn a_claim_raises_the_fence_so_a_deposed_write_is_refused_though_the_cursor_is_unchanged() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    let list = listing(
        vec![listed("user_1", ExternalRole::Member, None)],
        "aa",
        1_000,
    );
    assert_eq!(ready(store.claim(1)).unwrap(), ApplyOutcome::Applied);
    assert_eq!(
        ready(store.resync(None, &list, 1)).unwrap(),
        ApplyOutcome::Applied
    );
    let cursor = FeedCursor::listing("aa").unwrap();
    let revision = store.registry().unwrap().as_ref().unwrap().revision;
    assert_eq!(ready(store.claim(1)).unwrap(), ApplyOutcome::Applied);
    assert_eq!(
        store.registry().unwrap().as_ref().unwrap().revision,
        revision,
        "claiming the epoch already held writes nothing"
    );
    assert_eq!(ready(store.claim(2)).unwrap(), ApplyOutcome::Applied);
    assert_eq!(
        ready(store.feed_state()).unwrap().cursor,
        Some(cursor.clone()),
        "the claim moved no cursor"
    );
    assert_eq!(ready(store.claim(1)).unwrap(), ApplyOutcome::Deposed);
    let stale = listing(vec![], "bb", 900);
    assert_eq!(
        ready(store.resync(Some(&cursor), &stale, 1)).unwrap(),
        ApplyOutcome::Deposed
    );
    let late = fact("user_1", ORG, MembershipChange::Removed, "e1");
    assert_eq!(
        ready(store.apply(Some(&cursor), &late, ORG, 1, 8_000)).unwrap(),
        ApplyOutcome::Deposed
    );
    let credential = admit_as(
        &store,
        &identity("user_1", ExternalRole::Member, 100),
        2,
        MembershipSource::Listing,
    )
    .unwrap();
    assert!(membership(&store, &credential).is_active());
    drop(store);
    let reopened = open_store(directory.path().join("auth/credentials.v1.json")).unwrap();
    assert_eq!(ready(reopened.claim(1)).unwrap(), ApplyOutcome::Deposed);
}

#[test]
fn a_first_name_comes_from_the_profile_and_is_never_overwritten() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    let credential = admit(&store, &named("user_1", None, 100), 1).unwrap();
    assert_eq!(display_name(&store, &credential), None);
    admit(
        &store,
        &named("user_1", Some("x".repeat(65).as_str()), 200),
        1,
    )
    .unwrap();
    assert_eq!(
        display_name(&store, &credential),
        None,
        "an invalid name is no name"
    );
    admit(&store, &named("user_1", Some("Ada"), 300), 1).unwrap();
    assert_eq!(display_name(&store, &credential).as_deref(), Some("Ada"));
    admit(&store, &named("user_1", Some("Eve"), 400), 1).unwrap();
    assert_eq!(display_name(&store, &credential).as_deref(), Some("Ada"));
    let created = admit(&store, &named("user_2", Some("Grace"), 100), 1).unwrap();
    assert_eq!(display_name(&store, &created).as_deref(), Some("Grace"));
    let mut added = fact(
        "user_3",
        ORG,
        MembershipChange::Active(ExternalRole::Member),
        "e1",
    );
    added.profile.display_name = Some("From The Feed".into());
    assert_eq!(apply(&store, None, &added, 1), ApplyOutcome::Applied);
    let fed = admit(&store, &named("user_3", None, 100), 1).unwrap();
    assert_eq!(display_name(&store, &fed).as_deref(), Some("From The Feed"));
    drop(store);
    let reopened = open_store(directory.path().join("auth/credentials.v1.json")).unwrap();
    assert_eq!(display_name(&reopened, &credential).as_deref(), Some("Ada"));
}

#[test]
fn a_resync_of_many_people_indexes_the_rows_once() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    let everyone: Vec<DirectoryMember> = (0..3_000)
        .map(|at| listed(&format!("user_{at}"), ExternalRole::Member, None))
        .collect();
    assert_eq!(
        ready(store.resync(None, &listing(everyone.clone(), "aa", 1_000), 1)).unwrap(),
        ApplyOutcome::Applied
    );
    let half: Vec<DirectoryMember> = everyone.into_iter().step_by(2).collect();
    let expected = FeedCursor::listing("aa").unwrap();
    assert_eq!(
        ready(store.resync(Some(&expected), &listing(half, "bb", 2_000), 1)).unwrap(),
        ApplyOutcome::Applied
    );
    let state = external(&store);
    assert_eq!(state.people.len(), 3_000);
    assert_eq!(
        state
            .people
            .iter()
            .filter(|person| person.standing == Standing::Removed)
            .count(),
        1_500
    );
    assert_eq!(state.transitions.len(), KEPT_EXTERNAL_TRANSITIONS);
}
