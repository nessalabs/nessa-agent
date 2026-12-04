use super::super::tests::{bootstrap, open_store, ready};
use super::*;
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
        issued_at,
        expires_at: issued_at + 300,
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
    ready(store.admit(who, &audience(), epoch))
}

fn fact(subject: &str, organization: &str, change: MembershipChange, at: &str) -> DirectoryFact {
    DirectoryFact {
        issuer: ISSUER.into(),
        subject: subject.into(),
        organization: organization.into(),
        change,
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
    ready(store.apply(expected.as_ref(), fact, ORG, epoch)).unwrap()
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
    // The token's role is read only at the create; the feed owns it after.
    assert_eq!(member.role(), MembershipRole::Admin);
    // Another gateway's audience is not this store's.
    assert_eq!(
        ready(store.admit(
            &identity("user_2", ExternalRole::Member, 100),
            &AudienceId::new("gateway-2").unwrap(),
            1
        )),
        Err(AccessError::InvalidCredential)
    );
    // The registry reopens with the hosted person in it.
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
    // Applying the same fact again from the same read is refused, not doubled.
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
    // A person the feed added before they signed in gets the feed's role.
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
fn a_resync_rebuilds_from_the_list_and_refuses_older_tokens_of_strangers() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    let kept = admit(&store, &identity("user_1", ExternalRole::Member, 100), 1).unwrap();
    let dropped = admit(&store, &identity("user_2", ExternalRole::Member, 100), 1).unwrap();
    let snapshot = DirectorySnapshot {
        issuer: ISSUER.into(),
        organization: ORG.into(),
        members: vec![("user_1".into(), ExternalRole::Admin)],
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
    // Someone the list could not show as removed: a token from before the
    // resync (plus skew) is not admitted yet (the client tries again); a
    // fresh one is.
    assert_eq!(
        admit(&store, &identity("user_3", ExternalRole::Member, 1_050), 1),
        Err(AccessError::Unavailable)
    );
    assert!(admit(&store, &identity("user_3", ExternalRole::Member, 1_060), 1).is_ok());
}
