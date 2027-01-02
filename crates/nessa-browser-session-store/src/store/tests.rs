use super::*;
use nessa_auth_ports::{
    application::{
        ports::{
            AccessReader, AccessSnapshot, Clock, CredentialEvidence, CredentialVerifier,
            PortFuture, VerifiedCredential,
        },
        session::AuthenticateSession,
    },
    domain::{
        AudienceId, Credential, CredentialId, Membership, MembershipId, MembershipRole,
        MembershipStatus, OrganizationId, PrincipalId,
    },
};
use nessa_browser_sessions::{
    application::{invalidation_reason, ReadBrowserSession},
    domain::value_objects::{
        BrowserSessionOrigin, RemovalReason, FUTURE_TOLERANCE_SECONDS, IDLE_SECONDS,
    },
};

use super::journal_fixture::{
    journal, journal_len, journal_text, private_directory, write_journal,
};

struct Authority {
    snapshot: AccessSnapshot,
    expires_at: Option<u64>,
}
impl CredentialVerifier for Authority {
    fn verify<'a>(
        &'a self,
        evidence: &'a CredentialEvidence,
        _: &'a AudienceId,
    ) -> PortFuture<'a, VerifiedCredential> {
        Box::pin(async move {
            if evidence.expose_bytes() != b"secret" {
                return Err(AccessError::InvalidCredential);
            }
            Ok(VerifiedCredential {
                credential_id: CredentialId::new("credential").unwrap(),
                expires_at: self.expires_at,
            })
        })
    }
}
impl AccessReader for Authority {
    fn read<'a>(&'a self, _: &'a CredentialId) -> PortFuture<'a, AccessSnapshot> {
        Box::pin(async move { Ok(self.snapshot.clone()) })
    }
}
impl Clock for Authority {
    fn unix_milliseconds(&self) -> u64 {
        100_000
    }
}
const REPLAY_NOW: u64 = 100 + 2 * IDLE_SECONDS;
fn reopen(path: &std::path::Path) -> Result<PersistentSessions, JournalOpenError> {
    PersistentSessions::open(journal(path), REPLAY_NOW)
}
fn reopen_bounded(
    path: &std::path::Path,
    bound: u64,
) -> Result<PersistentSessions, JournalOpenError> {
    PersistentSessions::open_bounded(journal(path), bound, REPLAY_NOW)
}
fn credential_id() -> CredentialId {
    CredentialId::new("credential").unwrap()
}
fn session_origin(value: &str) -> BrowserSessionOrigin {
    BrowserSessionOrigin::new(value.to_owned()).unwrap()
}
async fn session(expires_at: Option<u64>) -> BrowserSessionState {
    let principal = PrincipalId::new("person").unwrap();
    let organization = OrganizationId::new("org").unwrap();
    let audience = AudienceId::new("gateway").unwrap();
    let authority = Authority {
        snapshot: {
            let credential = Credential::new(
                credential_id(),
                principal.clone(),
                organization.clone(),
                audience.clone(),
                100,
                expires_at,
                vec![],
            )
            .unwrap();
            let membership = Membership::new(
                MembershipId::new("member").unwrap(),
                principal,
                organization,
                MembershipRole::Member,
                MembershipStatus::Active,
            );
            let revision = 1;
            let original = nessa_auth_ports::domain::CredentialTransition::new(
                credential.id().clone(),
                None,
                nessa_auth_ports::domain::CredentialLifecycle {
                    issued_at: credential.issued_at(),
                    expires_at: credential.expires_at(),
                    revoked_at: None,
                },
                nessa_auth_ports::domain::TransitionCause::Issued(
                    nessa_auth_ports::domain::IssuanceCause::AdminIssue,
                ),
                nessa_auth_ports::domain::Initiator::LocalOperator,
                credential.issued_at(),
            )
            .unwrap();
            let origin = nessa_auth_ports::application::origin::CredentialOrigin::restore(
                nessa_auth_ports::application::dto::CredentialTransitionDto::record(
                    &original, 1, 1, None,
                ),
                &credential,
            )
            .unwrap();
            AccessSnapshot {
                revocation: None,
                credential,
                membership,
                principal_kind: nessa_auth_ports::domain::PrincipalKind::Human,
                standing: nessa_auth_ports::application::ports::PersonStanding::Active,
                view_revision: None,
                revision,
                origin,
            }
        },
        expires_at,
    };
    let authenticated = AuthenticateSession {
        policy: &nessa_auth_adapters::cedar::CedarPolicyEvaluator::new().unwrap(),
        verifier: &authority,
        access: &authority,
        clock: &authority,
    }
    .execute(
        &CredentialEvidence::new(b"secret".to_vec()).unwrap(),
        &audience,
    )
    .await
    .unwrap();
    BrowserSessionState::new(
        authenticated.context().credential_id().clone(),
        session_origin("https://127.0.0.1:1443"),
        100,
    )
    .unwrap()
}
#[tokio::test]
async fn renewal_crosses_original_deadline_and_restart_then_logout_is_durable() {
    let dir = private_directory();
    let path = dir.path().join("sessions.jsonl");
    let id = "a".repeat(64);
    let store = reopen(&path).unwrap();
    store
        .insert(id.clone(), session(None).await, None, 100)
        .await
        .unwrap();
    let renewed = store
        .renew(id.clone(), 100 + 20 * 86400, credential_id())
        .await
        .unwrap();
    assert_eq!(renewed.idle_expires_at(), 100 + 50 * 86400);
    drop(store);
    let store = reopen(&path).unwrap();
    assert_eq!(store.get(id.clone()).await.unwrap().unwrap(), renewed);
    store
        .remove(
            id.clone(),
            100 + 35 * 86400,
            RemovalReason::SignOut,
            Some(credential_id()),
        )
        .await
        .unwrap();
    assert!(store
        .renew(id.clone(), 100 + 35 * 86400, credential_id())
        .await
        .is_err());
    drop(store);
    let store = reopen(&path).unwrap();
    assert!(store.get(id).await.unwrap().is_none());
    drop(store);
    let records = journal_text(path).unwrap();
    let last: StoredRecord = serde_json::from_str(records.lines().last().unwrap()).unwrap();
    assert!(matches!(last.changes[0].reason, Reason::SignOut));
    assert_eq!(last.changes[0].initiator.as_deref(), Some("credential"));
    assert_eq!(
        last.changes[0].before.as_ref().unwrap(),
        &StoredSession::from(&renewed)
    );
    assert!(last.changes[0].after.is_none());
}

#[tokio::test]
async fn transitions_cannot_precede_the_session_state_they_replace_live_or_on_replay() {
    let dir = private_directory();
    let path = dir.path().join("causal-time.jsonl");
    let id = "9".repeat(64);
    let store = reopen(&path).unwrap();
    store
        .insert(id.clone(), session(None).await, None, 100)
        .await
        .unwrap();
    store
        .renew(id.clone(), 4_000, credential_id())
        .await
        .unwrap();
    assert_eq!(
        store
            .remove(
                id.clone(),
                3_999,
                RemovalReason::SignOut,
                Some(credential_id()),
            )
            .await,
        Err(AccessError::Unavailable)
    );
    assert!(store.get(id.clone()).await.unwrap().is_some());
    store
        .remove(id, 4_001, RemovalReason::SignOut, Some(credential_id()))
        .await
        .unwrap();
    drop(store);

    let contents = journal_text(&path).unwrap();
    let mut records = contents
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .collect::<Vec<_>>();
    records.last_mut().unwrap()["at"] = serde_json::json!(3_999);
    let corrupted = records
        .into_iter()
        .map(|record| format!("{record}\n"))
        .collect::<String>();
    write_journal(&path, corrupted).unwrap();
    assert!(matches!(
        reopen(&path),
        Err(JournalOpenError::Unreadable { .. })
    ));
}

#[tokio::test]
async fn explicit_transitions_require_the_verified_matching_credential() {
    let directory = private_directory();
    let store = reopen(&directory.path().join("initiator.jsonl")).unwrap();
    let id = "6".repeat(64);
    store
        .insert(id.clone(), session(None).await, None, 100)
        .await
        .unwrap();
    let other = CredentialId::new("other").unwrap();

    assert_eq!(
        store.renew(id.clone(), 4_000, other.clone()).await,
        Err(AccessError::IdentityMismatch)
    );
    assert_eq!(
        store
            .remove(id.clone(), 101, RemovalReason::SignOut, None)
            .await,
        Err(AccessError::IdentityMismatch)
    );
    assert_eq!(
        store
            .remove(
                id.clone(),
                101,
                RemovalReason::CredentialRevoked,
                Some(other),
            )
            .await,
        Err(AccessError::IdentityMismatch)
    );
    assert!(store.get(id.clone()).await.unwrap().is_some());
    store
        .remove(
            id.clone(),
            101,
            RemovalReason::SignOut,
            Some(credential_id()),
        )
        .await
        .unwrap();
    assert!(store.get(id).await.unwrap().is_none());
}

#[tokio::test]
async fn abandoned_replacement_restores_prior_session_in_one_durable_audit_record() {
    let directory = private_directory();
    let path = directory.path().join("abandoned-login.jsonl");
    let prior_id = "1".repeat(64);
    let replacement_id = "2".repeat(64);
    let prior = session(None).await;
    let store = reopen(&path).unwrap();
    store
        .insert(prior_id.clone(), prior.clone(), None, 100)
        .await
        .unwrap();
    store
        .insert(
            replacement_id.clone(),
            session(None).await,
            Some(prior_id.clone()),
            100,
        )
        .await
        .unwrap();
    store
        .abandon_login(
            replacement_id.clone(),
            Some((prior_id.clone(), prior.clone())),
            100,
        )
        .await
        .unwrap();
    assert_eq!(store.get(prior_id.clone()).await.unwrap(), Some(prior));
    assert!(store.get(replacement_id.clone()).await.unwrap().is_none());
    drop(store);

    let store = reopen(&path).unwrap();
    assert!(store.get(prior_id).await.unwrap().is_some());
    assert!(store.get(replacement_id).await.unwrap().is_none());
    drop(store);
    let records = journal_text(path).unwrap();
    let record: StoredRecord = serde_json::from_str(records.lines().last().unwrap()).unwrap();
    assert_eq!(record.changes.len(), 2);
    assert_eq!(record.changes[0].reason, Reason::AbandonedLogin);
    assert_eq!(
        record.changes[1].reason,
        Reason::RestoredAfterAbandonedLogin
    );
    assert!(record
        .changes
        .iter()
        .all(|change| change.initiator.is_none()));
}

#[tokio::test]
async fn abandoned_replacement_restores_the_exact_prior_state_removed_by_insert() {
    let directory = private_directory();
    let store = reopen(&directory.path().join("renewed-prior.jsonl")).unwrap();
    let prior_id = "4".repeat(64);
    let replacement_id = "5".repeat(64);
    store
        .insert(prior_id.clone(), session(None).await, None, 100)
        .await
        .unwrap();
    let stale_capture = store.get(prior_id.clone()).await.unwrap().unwrap();
    store
        .renew(prior_id.clone(), 3_700, credential_id())
        .await
        .unwrap();
    let replaced = store
        .insert(
            replacement_id.clone(),
            BrowserSessionState::new(
                credential_id(),
                session_origin("https://127.0.0.1:1443"),
                3_701,
            )
            .unwrap(),
            Some(prior_id.clone()),
            3_701,
        )
        .await
        .unwrap()
        .expect("active prior was replaced");
    assert_ne!(replaced.1, stale_capture);
    assert_eq!(replaced.1.renewed_at(), 3_700);

    store
        .abandon_login(replacement_id, Some(replaced.clone()), 3_701)
        .await
        .unwrap();
    assert_eq!(store.get(prior_id).await.unwrap(), Some(replaced.1));
}

#[tokio::test]
async fn abandoned_replacement_is_reclaimed_after_its_prior_expires() {
    let directory = private_directory();
    let path = directory.path().join("expired-prior.jsonl");
    let prior_id = "6".repeat(64);
    let replacement_id = "7".repeat(64);
    let store = reopen(&path).unwrap();
    store
        .insert(prior_id.clone(), session(None).await, None, 100)
        .await
        .unwrap();
    let replaced_at = 100 + IDLE_SECONDS - 1;
    let replaced = store
        .insert(
            replacement_id.clone(),
            BrowserSessionState::new(
                credential_id(),
                session_origin("https://127.0.0.1:1443"),
                replaced_at,
            )
            .unwrap(),
            Some(prior_id.clone()),
            replaced_at,
        )
        .await
        .unwrap()
        .expect("active prior was replaced");

    store
        .abandon_login(
            replacement_id.clone(),
            Some(replaced.clone()),
            100 + IDLE_SECONDS,
        )
        .await
        .unwrap();

    assert!(store.get(replacement_id.clone()).await.unwrap().is_none());
    assert!(store.get(prior_id.clone()).await.unwrap().is_none());
    drop(store);

    let store = reopen(&path).unwrap();
    assert!(store.get(replacement_id).await.unwrap().is_none());
    assert!(store.get(prior_id).await.unwrap().is_none());
    drop(store);
    let records = journal_text(path).unwrap();
    let record: StoredRecord = serde_json::from_str(records.lines().last().unwrap()).unwrap();
    assert_eq!(record.changes.len(), 1);
    assert_eq!(record.changes[0].reason, Reason::AbandonedLogin);
    assert!(record.changes[0].initiator.is_none());
}

#[tokio::test]
async fn abandoned_replacement_restores_a_prior_active_for_one_more_second() {
    let directory = private_directory();
    let store = reopen(&directory.path().join("just-active-prior.jsonl")).unwrap();
    let prior_id = "8".repeat(64);
    let replacement_id = "9".repeat(64);
    store
        .insert(prior_id.clone(), session(None).await, None, 100)
        .await
        .unwrap();
    let replaced_at = 100 + IDLE_SECONDS - 1;
    let replaced = store
        .insert(
            replacement_id.clone(),
            BrowserSessionState::new(
                credential_id(),
                session_origin("https://127.0.0.1:1443"),
                replaced_at,
            )
            .unwrap(),
            Some(prior_id.clone()),
            replaced_at,
        )
        .await
        .unwrap()
        .expect("active prior was replaced");

    store
        .abandon_login(replacement_id.clone(), Some(replaced.clone()), replaced_at)
        .await
        .unwrap();

    assert!(store.get(replacement_id).await.unwrap().is_none());
    assert_eq!(store.get(prior_id).await.unwrap(), Some(replaced.1));
}

#[tokio::test]
async fn abandoned_replacement_leaves_a_prior_id_a_later_login_now_owns() {
    let directory = private_directory();
    let store = reopen(&directory.path().join("competing-prior.jsonl")).unwrap();
    let prior_id = "a".repeat(64);
    let replacement_id = "b".repeat(64);
    store
        .insert(prior_id.clone(), session(None).await, None, 100)
        .await
        .unwrap();
    let replaced = store
        .insert(
            replacement_id.clone(),
            BrowserSessionState::new(
                credential_id(),
                session_origin("https://127.0.0.1:1443"),
                101,
            )
            .unwrap(),
            Some(prior_id.clone()),
            101,
        )
        .await
        .unwrap()
        .expect("active prior was replaced");
    let competing = BrowserSessionState::new(
        credential_id(),
        session_origin("https://127.0.0.1:1443"),
        102,
    )
    .unwrap();
    store
        .insert(prior_id.clone(), competing.clone(), None, 102)
        .await
        .unwrap();

    store
        .abandon_login(replacement_id.clone(), Some(replaced), 103)
        .await
        .unwrap();

    assert!(store.get(replacement_id).await.unwrap().is_none());
    assert_eq!(store.get(prior_id).await.unwrap(), Some(competing));
}

#[tokio::test]
async fn abandoned_replacement_must_still_restore_a_prior_that_can_be_restored() {
    let directory = private_directory();
    let store = reopen(&directory.path().join("omitted-caller.jsonl")).unwrap();
    let prior_id = "c".repeat(64);
    let replacement_id = "d".repeat(64);
    store
        .insert(prior_id.clone(), session(None).await, None, 100)
        .await
        .unwrap();
    store
        .insert(
            replacement_id.clone(),
            BrowserSessionState::new(
                credential_id(),
                session_origin("https://127.0.0.1:1443"),
                101,
            )
            .unwrap(),
            Some(prior_id.clone()),
            101,
        )
        .await
        .unwrap()
        .expect("active prior was replaced");

    assert_eq!(
        store.abandon_login(replacement_id.clone(), None, 101).await,
        Err(AccessError::IdentityMismatch)
    );
    assert!(store.get(replacement_id).await.unwrap().is_some());
    assert!(store.get(prior_id).await.unwrap().is_none());
}

#[tokio::test]
async fn replay_rejects_dropping_a_prior_that_was_still_restorable() {
    let directory = private_directory();
    let path = directory.path().join("dropped-restorable-prior.jsonl");
    let store = reopen(&path).unwrap();
    let prior_id = "4".repeat(64);
    let replacement_id = "5".repeat(64);
    store
        .insert(prior_id.clone(), session(None).await, None, 100)
        .await
        .unwrap();
    let replaced = store
        .insert(
            replacement_id.clone(),
            BrowserSessionState::new(
                credential_id(),
                session_origin("https://127.0.0.1:1443"),
                101,
            )
            .unwrap(),
            Some(prior_id),
            101,
        )
        .await
        .unwrap();
    store
        .abandon_login(replacement_id, replaced, 101)
        .await
        .unwrap();
    drop(store);

    let contents = journal_text(&path).unwrap();
    let mut records: Vec<serde_json::Value> = contents
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let changes = records.last_mut().unwrap()["changes"]
        .as_array_mut()
        .unwrap();
    changes.retain(|change| change["reason"] != "RestoredAfterAbandonedLogin");
    let corrupted = records
        .into_iter()
        .map(|record| serde_json::to_string(&record).unwrap())
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    write_journal(&path, corrupted).unwrap();

    assert!(matches!(
        reopen(&path),
        Err(JournalOpenError::Unreadable { .. })
    ));
}

#[tokio::test]
async fn replay_accepts_dropping_a_prior_that_had_expired_by_the_record() {
    let directory = private_directory();
    let path = directory.path().join("dropped-expired-prior.jsonl");
    let store = reopen(&path).unwrap();
    let prior_id = "6".repeat(64);
    let replacement_id = "7".repeat(64);
    store
        .insert(prior_id.clone(), session(None).await, None, 100)
        .await
        .unwrap();
    let replaced_at = 100 + IDLE_SECONDS - 1;
    let replaced = store
        .insert(
            replacement_id.clone(),
            BrowserSessionState::new(
                credential_id(),
                session_origin("https://127.0.0.1:1443"),
                replaced_at,
            )
            .unwrap(),
            Some(prior_id.clone()),
            replaced_at,
        )
        .await
        .unwrap();
    store
        .abandon_login(replacement_id.clone(), replaced, 100 + IDLE_SECONDS)
        .await
        .unwrap();
    drop(store);

    let store = reopen(&path).unwrap();
    assert!(store.get(replacement_id).await.unwrap().is_none());
    assert!(store.get(prior_id).await.unwrap().is_none());
}

#[tokio::test]
async fn abandoned_replacement_rejects_a_fabricated_same_origin_prior() {
    let directory = private_directory();
    let store = reopen(&directory.path().join("fabricated-prior.jsonl")).unwrap();
    let prior_id = "4".repeat(64);
    let replacement_id = "5".repeat(64);
    store
        .insert(prior_id.clone(), session(None).await, None, 100)
        .await
        .unwrap();
    let replaced = store
        .insert(
            replacement_id.clone(),
            BrowserSessionState::new(
                credential_id(),
                session_origin("https://127.0.0.1:1443"),
                101,
            )
            .unwrap(),
            Some(prior_id.clone()),
            101,
        )
        .await
        .unwrap()
        .unwrap();
    let fabricated = BrowserSessionState::new(
        credential_id(),
        session_origin("https://127.0.0.1:1443"),
        101,
    )
    .unwrap();

    assert_eq!(
        store
            .abandon_login(
                replacement_id.clone(),
                Some(("9".repeat(64), fabricated)),
                101,
            )
            .await,
        Err(AccessError::IdentityMismatch)
    );
    assert!(store.get(replacement_id.clone()).await.unwrap().is_some());
    assert!(store.get(prior_id.clone()).await.unwrap().is_none());

    store
        .abandon_login(replacement_id, Some(replaced.clone()), 101)
        .await
        .unwrap();
    assert_eq!(store.get(prior_id).await.unwrap(), Some(replaced.1));
}

#[tokio::test]
async fn replay_rejects_restoration_that_does_not_match_the_replaced_prior() {
    let directory = private_directory();
    for tamper in ["id", "state"] {
        let path = directory
            .path()
            .join(format!("wrong-restored-{tamper}.jsonl"));
        let store = reopen(&path).unwrap();
        let prior_id = "4".repeat(64);
        let replacement_id = "5".repeat(64);
        store
            .insert(prior_id, session(None).await, None, 100)
            .await
            .unwrap();
        let replaced = store
            .insert(
                replacement_id.clone(),
                BrowserSessionState::new(
                    credential_id(),
                    session_origin("https://127.0.0.1:1443"),
                    101,
                )
                .unwrap(),
                Some("4".repeat(64)),
                101,
            )
            .await
            .unwrap();
        store
            .abandon_login(replacement_id, replaced, 101)
            .await
            .unwrap();
        drop(store);

        let contents = journal_text(&path).unwrap();
        let mut records: Vec<serde_json::Value> = contents
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let restored = records.last_mut().unwrap()["changes"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|change| change["reason"] == "RestoredAfterAbandonedLogin")
            .unwrap();
        match tamper {
            "id" => restored["id"] = serde_json::json!("9".repeat(64)),
            _ => restored["after"]["credential_id"] = serde_json::json!("other-credential"),
        }
        let corrupted = records
            .into_iter()
            .map(|record| serde_json::to_string(&record).unwrap())
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        write_journal(&path, corrupted).unwrap();
        assert!(matches!(
            reopen(&path),
            Err(JournalOpenError::Unreadable { .. })
        ));
    }
}

#[tokio::test]
async fn replay_rejects_replacing_a_session_with_the_same_id() {
    let directory = private_directory();
    let path = directory.path().join("same-id-replacement.jsonl");
    let store = reopen(&path).unwrap();
    let prior_id = "4".repeat(64);
    store
        .insert(prior_id.clone(), session(None).await, None, 100)
        .await
        .unwrap();
    store
        .insert(
            "5".repeat(64),
            BrowserSessionState::new(
                credential_id(),
                session_origin("https://127.0.0.1:1443"),
                101,
            )
            .unwrap(),
            Some(prior_id.clone()),
            101,
        )
        .await
        .unwrap();
    drop(store);

    let contents = journal_text(&path).unwrap();
    let mut records: Vec<serde_json::Value> = contents
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let sign_in = records[1]["changes"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|change| change["reason"] == "SignIn")
        .unwrap();
    sign_in["id"] = serde_json::json!(prior_id);
    let corrupted = records
        .into_iter()
        .map(|record| serde_json::to_string(&record).unwrap())
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    write_journal(&path, corrupted).unwrap();
    assert!(matches!(
        reopen(&path),
        Err(JournalOpenError::Unreadable { .. })
    ));
}

#[tokio::test]
async fn competing_replacements_admit_one_owner_and_restore_prior_only_when_it_is_abandoned() {
    let directory = private_directory();
    let path = directory.path().join("competing-abandoned-login.jsonl");
    let prior_id = "1".repeat(64);
    let first_id = "2".repeat(64);
    let second_id = "3".repeat(64);
    let prior = session(None).await;
    let store = reopen(&path).unwrap();
    store
        .insert(prior_id.clone(), prior.clone(), None, 100)
        .await
        .unwrap();
    store
        .insert(
            first_id.clone(),
            session(None).await,
            Some(prior_id.clone()),
            100,
        )
        .await
        .unwrap();
    assert_eq!(
        store
            .insert(
                second_id.clone(),
                session(None).await,
                Some(prior_id.clone()),
                100,
            )
            .await,
        Err(AccessError::InvalidCredential)
    );
    assert!(store.get(prior_id.clone()).await.unwrap().is_none());
    assert!(store.get(first_id.clone()).await.unwrap().is_some());
    assert!(store.get(second_id.clone()).await.unwrap().is_none());

    store
        .abandon_login(
            first_id.clone(),
            Some((prior_id.clone(), prior.clone())),
            100,
        )
        .await
        .unwrap();
    assert!(store.get(first_id).await.unwrap().is_none());
    assert!(store.get(second_id).await.unwrap().is_none());
    assert_eq!(store.get(prior_id.clone()).await.unwrap(), Some(prior));
    drop(store);
    let reopened = reopen(&path).unwrap();
    assert!(reopened.get(prior_id).await.unwrap().is_some());
}
#[tokio::test]
async fn expiry_and_failed_audit_writes_never_report_success_or_resurrect_sessions() {
    let dir = private_directory();
    let path = dir.path().join("sessions.jsonl");
    let id = "b".repeat(64);
    let store = reopen(&path).unwrap();
    store
        .insert(id.clone(), session(None).await, None, 100)
        .await
        .unwrap();
    assert!((ReadBrowserSession { store: &store })
        .execute(&id, 100 + IDLE_SECONDS)
        .await
        .unwrap()
        .is_none());
    assert!(store
        .renew(id.clone(), 100 + IDLE_SECONDS, credential_id())
        .await
        .is_err());
    drop(store);
    let record: StoredRecord =
        serde_json::from_str(journal_text(&path).unwrap().lines().last().unwrap()).unwrap();
    assert!(matches!(record.changes[0].reason, Reason::IdleExpired));
    assert!(record.changes[0].initiator.is_none());
    for operation in ["insert", "renew", "remove"] {
        let path = dir.path().join(format!("{operation}.jsonl"));
        let store = reopen(&path).unwrap();
        store
            .insert(id.clone(), session(None).await, None, 100)
            .await
            .unwrap();
        drop(SqlStore::sqlite(&path, SCHEMA, nessa_data::Epoch::new(2).unwrap()).unwrap());
        let result = match operation {
            "insert" => store
                .insert("c".repeat(64), session(None).await, Some(id.clone()), 100)
                .await
                .map(|_| ()),
            "renew" => store
                .renew(id.clone(), 4000, credential_id())
                .await
                .map(|_| ()),
            _ => {
                store
                    .remove(
                        id.clone(),
                        4000,
                        RemovalReason::SignOut,
                        Some(credential_id()),
                    )
                    .await
            }
        };
        assert_eq!(result, Err(AccessError::Unavailable));
        assert_eq!(store.get(id.clone()).await, Err(AccessError::Unavailable));
    }
}

#[tokio::test]
async fn invalid_journal_correlations_fail_closed() {
    let dir = private_directory();
    for field in ["sequence", "initiator", "deadline"] {
        let path = dir.path().join(format!("{field}.jsonl"));
        let store = reopen(&path).unwrap();
        store
            .insert("a".repeat(64), session(None).await, None, 100)
            .await
            .unwrap();
        drop(store);
        let mut record: serde_json::Value =
            serde_json::from_str(&journal_text(&path).unwrap()).unwrap();
        let mut sequence = 1;
        match field {
            "sequence" => sequence = 2,
            "initiator" => record["changes"][0]["initiator"] = serde_json::json!("other"),
            _ => record["changes"][0]["after"]["idle_expires_at"] = serde_json::json!(99999999),
        }
        let line = record.to_string();
        super::journal_fixture::write_rows(&path, &[(sequence, &line)]).unwrap();
        assert!(matches!(
            reopen(&path),
            Err(JournalOpenError::Unreadable { .. })
        ));
    }
}

#[tokio::test]
async fn journal_total_byte_bound_is_exact_durable_and_checked_before_replay() {
    let directory = private_directory();
    let sample_path = directory.path().join("sample-bound.jsonl");
    let sample = reopen(&sample_path).unwrap();
    sample
        .insert("a".repeat(64), session(None).await, None, 100)
        .await
        .unwrap();
    drop(sample);
    let exact_bound = journal_len(&sample_path);

    let path = directory.path().join("bounded.jsonl");
    let store = reopen_bounded(&path, exact_bound).unwrap();
    let id = "b".repeat(64);
    let original = session(None).await;
    store
        .insert(id.clone(), original.clone(), None, 100)
        .await
        .unwrap();
    assert_eq!(journal_len(&path), exact_bound);
    assert_eq!(
        store.renew(id.clone(), 3_700, credential_id()).await,
        Err(AccessError::Unavailable)
    );
    assert_eq!(store.get(id.clone()).await.unwrap(), Some(original.clone()));
    drop(store);

    let reopened = reopen_bounded(&path, exact_bound).unwrap();
    assert_eq!(reopened.get(id).await.unwrap(), Some(original));
    drop(reopened);
    assert_eq!(
        reopen_bounded(&path, exact_bound - 1).err(),
        Some(JournalOpenError::Unreadable {
            line: None,
            problem: "larger than a journal may grow",
        })
    );
}

#[tokio::test]
async fn every_automatic_invalidation_retains_its_typed_cause_without_an_initiator() {
    let dir = private_directory();
    for (error, expected) in [
        (AccessError::CredentialRevoked, Reason::CredentialRevoked),
        (AccessError::CredentialExpired, Reason::CredentialExpired),
        (AccessError::InactiveMembership, Reason::InactiveMembership),
        (AccessError::IdentityMismatch, Reason::IdentityMismatch),
        (AccessError::InvalidCredential, Reason::InvalidCredential),
    ] {
        let path = dir.path().join(format!("{error:?}.jsonl"));
        let store = reopen(&path).unwrap();
        let id = "d".repeat(64);
        store
            .insert(id.clone(), session(None).await, None, 100)
            .await
            .unwrap();
        store
            .remove(id, 101, invalidation_reason(error).unwrap(), None)
            .await
            .unwrap();
        drop(store);
        let record: StoredRecord =
            serde_json::from_str(journal_text(path).unwrap().lines().last().unwrap()).unwrap();
        assert_eq!(record.changes[0].reason, expected);
        assert!(record.changes[0].initiator.is_none());
        assert!(record.changes[0].before.is_some());
        assert!(record.changes[0].after.is_none());
    }
    assert!(invalidation_reason(AccessError::Unavailable).is_none());
    assert!(invalidation_reason(AccessError::Denied).is_none());
    let path = dir.path().join("policy-denial.jsonl");
    let store = reopen(&path).unwrap();
    let id = "e".repeat(64);
    let original = session(None).await;
    store
        .insert(id.clone(), original.clone(), None, 100)
        .await
        .unwrap();
    assert_eq!(
        ReadBrowserSession { store: &store }
            .execute(&id, 101)
            .await
            .unwrap(),
        Some(original.clone())
    );
    drop(store);
    let restored = reopen(&path).unwrap();
    assert_eq!(restored.get(id).await.unwrap(), Some(original));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn blocked_journal_work_does_not_block_the_async_runtime() {
    use std::{
        sync::{mpsc, Arc},
        time::Duration,
    };

    let store = Arc::new(PersistentSessions::memory());
    let locked_state = store.0.clone();
    let (locked_tx, locked_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let holder = std::thread::spawn(move || {
        let _guard = locked_state.lock().unwrap();
        locked_tx.send(()).unwrap();
        release_rx.recv().unwrap();
    });
    locked_rx.recv().unwrap();

    let blocked_store = store.clone();
    let mut blocked = tokio::spawn(async move { blocked_store.get("e".repeat(64)).await });
    tokio::task::yield_now().await;
    assert_eq!(
        tokio::time::timeout(Duration::from_millis(100), async { 7_u8 })
            .await
            .unwrap(),
        7
    );
    assert!(
        tokio::time::timeout(Duration::from_millis(20), &mut blocked)
            .await
            .is_err()
    );

    release_tx.send(()).unwrap();
    holder.join().unwrap();
    assert!(blocked.await.unwrap().unwrap().is_none());
}

fn origin_session(now: u64) -> BrowserSessionState {
    BrowserSessionState::new(
        credential_id(),
        session_origin("https://127.0.0.1:1443"),
        now,
    )
    .unwrap()
}

#[tokio::test]
async fn structurally_valid_historical_origin_replays_without_current_trust() {
    let directory = private_directory();
    let path = directory.path().join("historical-origin.jsonl");
    let id = "9".repeat(64);
    let exact_origin = "https://Historical.Example:443";
    let store = reopen(&path).unwrap();
    store
        .insert(
            id.clone(),
            BrowserSessionState::new(credential_id(), session_origin(exact_origin), 100).unwrap(),
            None,
            100,
        )
        .await
        .unwrap();
    store
        .renew(id.clone(), 3_701, credential_id())
        .await
        .unwrap();
    drop(store);

    let reopened = reopen(&path).unwrap();
    assert_eq!(
        reopened.get(id.clone()).await.unwrap().unwrap().origin(),
        exact_origin
    );
    drop(reopened);
    let record = last_record(&path);
    assert_eq!(
        record.changes[0].before.as_ref().unwrap().origin,
        exact_origin
    );
    assert_eq!(
        record.changes[0].after.as_ref().unwrap().origin,
        exact_origin
    );
    let replacement_id = "a".repeat(64);
    let store = reopen(&path).unwrap();
    let prior = store
        .insert(
            replacement_id.clone(),
            BrowserSessionState::new(credential_id(), session_origin(exact_origin), 3_702).unwrap(),
            Some(id.clone()),
            3_702,
        )
        .await
        .unwrap()
        .unwrap();
    drop(store);

    let store = reopen(&path).unwrap();
    store
        .abandon_login(replacement_id.clone(), Some(prior), 3_703)
        .await
        .unwrap();
    drop(store);

    let reopened = reopen(&path).unwrap();
    assert_eq!(
        reopened.get(id).await.unwrap().unwrap().origin(),
        exact_origin
    );
    assert!(reopened.get(replacement_id).await.unwrap().is_none());
    drop(reopened);
    let record = last_record(&path);
    assert_eq!(record.changes[0].reason, Reason::AbandonedLogin);
    assert_eq!(
        record.changes[0].before.as_ref().unwrap().origin,
        exact_origin
    );
    assert_eq!(
        record.changes[1].reason,
        Reason::RestoredAfterAbandonedLogin
    );
    assert_eq!(
        record.changes[1].after.as_ref().unwrap().origin,
        exact_origin
    );
}

#[tokio::test]
async fn structurally_invalid_stored_origin_fails_replay_mapping() {
    let directory = private_directory();
    for (index, invalid) in [
        "https://127.0.0.1:1443/path",
        "https://@example.com",
        "https://:@example.com",
        "https://example.com\\",
    ]
    .into_iter()
    .enumerate()
    {
        let path = directory
            .path()
            .join(format!("invalid-origin-{index}.jsonl"));
        let store = reopen(&path).unwrap();
        store
            .insert("8".repeat(64), origin_session(100), None, 100)
            .await
            .unwrap();
        drop(store);

        let mut record: serde_json::Value =
            serde_json::from_str(journal_text(&path).unwrap().trim()).unwrap();
        record["changes"][0]["after"]["origin"] = serde_json::Value::String(invalid.to_owned());
        write_journal(&path, format!("{record}\n")).unwrap();

        assert!(reopen(&path).is_err(), "replayed invalid origin {invalid}");
    }
}

fn last_record(path: &std::path::Path) -> StoredRecord {
    serde_json::from_str(journal_text(path).unwrap().lines().last().unwrap()).unwrap()
}

#[tokio::test]
async fn a_renewal_no_clock_can_vouch_for_is_retired_at_the_next_open() {
    let directory = private_directory();
    let path = directory.path().join("forged-renewal.jsonl");
    let store = reopen(&path).unwrap();
    let id = "a".repeat(64);
    store
        .insert(id.clone(), origin_session(100), None, 100)
        .await
        .unwrap();
    let forged_at = 100 + IDLE_SECONDS - 1;
    let extended = store
        .renew(id.clone(), forged_at, credential_id())
        .await
        .unwrap();
    assert_eq!(extended.idle_expires_at(), forged_at + IDLE_SECONDS);
    drop(store);

    let store = PersistentSessions::open(journal(&path), 200).unwrap();
    assert!(store.get(id.clone()).await.unwrap().is_none());
    drop(store);
    let record = last_record(&path);
    assert_eq!(record.at, 200);
    assert_eq!(record.changes.len(), 1);
    assert_eq!(record.changes[0].reason, Reason::FutureRenewal);
    assert!(record.changes[0].initiator.is_none());
    assert!(record.changes[0].before.is_some());
    assert!(record.changes[0].after.is_none());

    let store = PersistentSessions::open(journal(&path), forged_at + IDLE_SECONDS).unwrap();
    assert!(store.get(id).await.unwrap().is_none());
}

#[tokio::test]
async fn a_forward_clock_excursion_costs_a_sign_in_and_never_wedges_the_store() {
    let directory = private_directory();
    let path = directory.path().join("clock-excursion.jsonl");
    let excursion = 10_000_000;
    let store = reopen(&path).unwrap();
    let stranded = "b".repeat(64);
    store
        .insert(stranded.clone(), origin_session(excursion), None, excursion)
        .await
        .unwrap();
    drop(store);

    let store = PersistentSessions::open(journal(&path), 100).unwrap();
    assert!(store.get(stranded).await.unwrap().is_none());
    let fresh = "c".repeat(64);
    store
        .insert(fresh.clone(), origin_session(100), None, 100)
        .await
        .unwrap();
    store
        .remove(
            fresh.clone(),
            101,
            RemovalReason::SignOut,
            Some(credential_id()),
        )
        .await
        .unwrap();
    assert!(store.get(fresh).await.unwrap().is_none());
}

#[tokio::test]
async fn renewals_within_the_tolerance_survive_and_the_next_second_does_not() {
    let directory = private_directory();
    let renewed_at = 100_000;
    for (now, survives) in [
        (renewed_at - FUTURE_TOLERANCE_SECONDS, true),
        (renewed_at - FUTURE_TOLERANCE_SECONDS - 1, false),
    ] {
        let path = directory.path().join(format!("tolerance-{now}.jsonl"));
        let store = reopen(&path).unwrap();
        let id = "e".repeat(64);
        store
            .insert(id.clone(), origin_session(renewed_at), None, renewed_at)
            .await
            .unwrap();
        drop(store);
        let store = PersistentSessions::open(journal(&path), now).unwrap();
        assert_eq!(store.get(id).await.unwrap().is_some(), survives);
    }
}

#[tokio::test]
async fn a_login_cannot_replace_a_prior_whose_renewal_the_record_precedes() {
    let directory = private_directory();
    let path = directory.path().join("preceded-prior.jsonl");
    let store = reopen(&path).unwrap();
    let prior_id = "f".repeat(64);
    let excursion = 10_000_000;
    store
        .insert(prior_id.clone(), origin_session(excursion), None, excursion)
        .await
        .unwrap();
    assert_eq!(
        store
            .insert(
                "9".repeat(64),
                origin_session(100),
                Some(prior_id.clone()),
                100,
            )
            .await,
        Err(AccessError::Unavailable)
    );
    drop(store);

    let store = PersistentSessions::open(journal(&path), 100).unwrap();
    assert!(store.get(prior_id).await.unwrap().is_none());
}

#[tokio::test]
async fn a_journal_at_its_bound_cannot_retire_implausible_state_and_fails_closed() {
    let directory = private_directory();
    let path = directory.path().join("bounded-sweep.jsonl");
    let excursion = 10_000_000;
    let store = reopen(&path).unwrap();
    store
        .insert("7".repeat(64), origin_session(excursion), None, excursion)
        .await
        .unwrap();
    drop(store);
    let exact_bound = journal_len(&path);

    let refused = PersistentSessions::open_bounded(journal(&path), exact_bound, 100).err();
    assert_eq!(
        refused,
        Some(JournalOpenError::SweepRefused {
            problem: "the journal has no room left for it",
        })
    );
    assert_eq!(journal_len(&path), exact_bound);
    assert!(PersistentSessions::open_bounded(journal(&path), exact_bound, excursion).is_ok());
}

#[tokio::test]
async fn what_replay_refuses_is_unreadable_and_names_its_line() {
    let directory = private_directory();
    let path = directory.path().join("sessions.jsonl");
    let store = reopen(&path).unwrap();
    store
        .insert("a".repeat(64), session(None).await, None, 100)
        .await
        .unwrap();
    drop(store);
    let valid = journal_text(&path).unwrap();
    for (contents, line, problem) in [
        (format!("{valid}not json\n"), 2, "is not a journal record"),
        (format!("{valid}{valid}"), 2, "is not a legal next step"),
    ] {
        write_journal(&path, &contents).unwrap();
        assert_eq!(
            reopen(&path).err(),
            Some(JournalOpenError::Unreadable {
                line: Some(line),
                problem,
            }),
            "{contents}"
        );
        assert_eq!(journal_text(&path).unwrap(), contents);
    }
}

#[tokio::test]
async fn a_successor_on_the_shared_store_replays_and_its_zombie_is_refused() {
    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        return;
    };
    let target = nessa_data::PostgresTarget {
        database: nessa_data::BlockingDatabase::open(&url, nessa_data::PoolOptions::default())
            .unwrap(),
        schema: format!("browser_sessions_{}", std::process::id()),
    };
    let at = |epoch| SqlStore::postgres(&target, SCHEMA, nessa_data::Epoch::new(epoch).unwrap());
    let zombie = PersistentSessions::open(at(1).unwrap(), REPLAY_NOW).unwrap();
    let kept = "a".repeat(64);
    zombie
        .insert(kept.clone(), session(None).await, None, 100)
        .await
        .unwrap();
    let successor = PersistentSessions::open(at(2).unwrap(), REPLAY_NOW).unwrap();
    assert!(successor.get(kept.clone()).await.unwrap().is_some());
    successor
        .remove(
            kept.clone(),
            200,
            RemovalReason::SignOut,
            Some(credential_id()),
        )
        .await
        .unwrap();
    assert_eq!(
        zombie.renew(kept.clone(), 4000, credential_id()).await,
        Err(AccessError::Unavailable)
    );
    let reopened = PersistentSessions::open(at(2).unwrap(), REPLAY_NOW).unwrap();
    assert_eq!(reopened.get(kept).await.unwrap(), None);
}

#[test]
fn an_older_builds_jsonl_journal_is_removed_once() {
    let directory = private_directory();
    let old = directory.path().join("browser-sessions.jsonl");
    std::fs::write(&old, "{}\n").unwrap();
    let retire = super::retire_older_journal;
    assert!(retire(directory.path()).unwrap());
    assert!(!old.exists());
    assert!(!retire(directory.path()).unwrap());
}

#[test]
fn a_stored_record_longer_than_a_write_may_be_is_refused_before_replay_parses_it() {
    let directory = private_directory();
    let path = directory.path().join("oversized.sqlite3");
    let oversized = format!(
        "{{\"padding\":\"{}\"}}",
        "x".repeat(super::MAX_RECORD_BYTES)
    );
    write_journal(&path, oversized).unwrap();
    assert!(matches!(
        reopen(&path),
        Err(JournalOpenError::Unreadable {
            line: None,
            problem: "holds a record longer than a record may be"
        })
    ));
}

fn raw(path: &std::path::Path) -> nessa_data::local::rusqlite::Connection {
    nessa_data::local::rusqlite::Connection::open(path).unwrap()
}
fn refuse_writes(path: &std::path::Path) {
    raw(path)
        .execute_batch(
            "CREATE TRIGGER refused BEFORE INSERT ON records BEGIN SELECT RAISE(ABORT, 'full'); END;",
        )
        .unwrap();
}
fn allow_writes(path: &std::path::Path) {
    raw(path).execute_batch("DROP TRIGGER refused").unwrap();
}

#[tokio::test]
async fn spec_storerec_002_a_failed_write_is_refused_and_the_next_call_reads_the_journal_again() {
    let dir = private_directory();
    let path = dir.path().join("sessions.sqlite3");
    let store = reopen(&path).unwrap();
    let (first, second) = ("b".repeat(64), "c".repeat(64));
    store
        .insert(first.clone(), session(None).await, None, 100)
        .await
        .unwrap();
    refuse_writes(&path);
    for _ in 0..2 {
        assert_eq!(
            store
                .insert(second.clone(), session(None).await, None, 100)
                .await,
            Err(AccessError::Unavailable)
        );
        assert!(store.get(first.clone()).await.unwrap().is_some());
        assert!(store.get(second.clone()).await.unwrap().is_none());
    }
    allow_writes(&path);
    store
        .insert(second.clone(), session(None).await, None, 100)
        .await
        .unwrap();
    drop(store);
    let store = reopen(&path).unwrap();
    assert!(store.get(first).await.unwrap().is_some());
    assert!(store.get(second).await.unwrap().is_some());
}

#[tokio::test]
async fn spec_storerec_002_a_write_that_was_kept_although_it_answered_failure_is_found_again() {
    let dir = private_directory();
    let (path, twin) = (dir.path().join("a.sqlite3"), dir.path().join("b.sqlite3"));
    let id = "b".repeat(64);
    let kept = reopen(&twin).unwrap();
    let store = reopen(&path).unwrap();
    for store in [&store, &kept] {
        store
            .insert(id.clone(), session(None).await, None, 100)
            .await
            .unwrap();
    }
    let sign_out = |store: PersistentSessions| {
        let id = id.clone();
        async move {
            let out = store
                .remove(id, 200, RemovalReason::SignOut, Some(credential_id()))
                .await;
            (store, out)
        }
    };
    let (_kept, out) = sign_out(kept).await;
    out.unwrap();
    refuse_writes(&path);
    let (store, out) = sign_out(store).await;
    assert_eq!(out, Err(AccessError::Unavailable));
    allow_writes(&path);
    let line: String = raw(&twin)
        .query_row("SELECT record FROM records WHERE sequence = 2", [], |row| {
            row.get(0)
        })
        .unwrap();
    raw(&path)
        .execute(
            "INSERT INTO records(sequence, record) VALUES(2, ?1)",
            [line],
        )
        .unwrap();
    assert!(
        store.get(id.clone()).await.unwrap().is_none(),
        "a sign-out that was written is not taken back"
    );
    store
        .insert("d".repeat(64), session(None).await, None, 100)
        .await
        .unwrap();
}

#[tokio::test]
async fn spec_storerec_002_sign_in_stays_off_while_the_journal_can_not_be_read() {
    let dir = private_directory();
    let path = dir.path().join("sessions.sqlite3");
    let store = reopen(&path).unwrap();
    let id = "b".repeat(64);
    store
        .insert(id.clone(), session(None).await, None, 100)
        .await
        .unwrap();
    refuse_writes(&path);
    assert!(store
        .insert("c".repeat(64), session(None).await, None, 100)
        .await
        .is_err());
    allow_writes(&path);
    raw(&path)
        .execute("INSERT INTO records(sequence, record) VALUES(2, '{}')", [])
        .unwrap();
    for _ in 0..2 {
        assert_eq!(store.get(id.clone()).await, Err(AccessError::Unavailable));
    }
    let left: i64 = raw(&path)
        .query_row("SELECT count(*) FROM records", [], |row| row.get(0))
        .unwrap();
    assert_eq!(left, 2, "what cannot be read is left as it is");
    raw(&path)
        .execute("DELETE FROM records WHERE sequence = 2", [])
        .unwrap();
    assert!(store.get(id).await.unwrap().is_some());
}

#[tokio::test]
async fn spec_storerec_002_a_panic_inside_one_call_does_not_turn_sign_in_off() {
    let dir = private_directory();
    let path = dir.path().join("sessions.sqlite3");
    let store = reopen(&path).unwrap();
    let id = "b".repeat(64);
    store
        .insert(id.clone(), session(None).await, None, 100)
        .await
        .unwrap();
    let panicked: Result<(), AccessError> = store
        .run(|state| {
            state.sessions.clear();
            panic!("one crash inside a call")
        })
        .await;
    assert_eq!(panicked, Err(AccessError::Unavailable));
    assert!(store.get(id).await.unwrap().is_some());
}
