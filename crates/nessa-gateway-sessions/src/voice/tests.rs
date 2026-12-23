//! `VoiceCalls` over a memory secret, a scripted provider and a recording
//! audit: rows K1–K9 of `docs/design/voice-chat.md`.
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use zeroize::Zeroizing;

use crate::voice::application::{
    AuditUnavailable, MintFailure, RealtimeProvider, VoiceAudit, VoiceCaller, VoiceCalls,
    VoiceError, VoiceEvent, VoiceRecord,
};
use crate::voice::decision::CallSetup;
use crate::voice::domain::{CallGrant, CallTransport, VoiceKey};
use nessa_vault::application::{SecretStore, SecretUnavailable};

struct Stopped;

impl nessa_auth::application::ports::Clock for Stopped {
    fn unix_milliseconds(&self) -> u64 {
        1_766_466_000_000
    }
}

#[derive(Default)]
struct MemorySecret {
    value: Mutex<Option<Vec<u8>>>,
    locked: Mutex<bool>,
    writes_fail: Mutex<bool>,
    deletes_fail: Mutex<bool>,
}

impl SecretStore for MemorySecret {
    fn read(&self) -> Result<Option<Zeroizing<Vec<u8>>>, SecretUnavailable> {
        if *self.locked.lock().unwrap() {
            return Err(SecretUnavailable::Locked);
        }
        Ok(self.value.lock().unwrap().clone().map(Zeroizing::new))
    }
    fn write(&self, bytes: &[u8]) -> Result<(), SecretUnavailable> {
        if *self.writes_fail.lock().unwrap() {
            return Err(SecretUnavailable::Unavailable);
        }
        *self.value.lock().unwrap() = Some(bytes.to_vec());
        Ok(())
    }
    fn delete(&self) -> Result<(), SecretUnavailable> {
        if *self.deletes_fail.lock().unwrap() {
            return Err(SecretUnavailable::Unavailable);
        }
        *self.value.lock().unwrap() = None;
        Ok(())
    }
}

struct Scripted {
    answer: Mutex<Result<CallGrant, MintFailure>>,
    keys_seen: Mutex<Vec<String>>,
}

impl Scripted {
    fn answering(answer: Result<CallGrant, MintFailure>) -> Arc<Self> {
        Arc::new(Self {
            answer: Mutex::new(answer),
            keys_seen: Mutex::new(Vec::new()),
        })
    }
}

#[async_trait]
impl RealtimeProvider for Scripted {
    async fn mint(&self, key: &VoiceKey, _setup: &CallSetup) -> Result<CallGrant, MintFailure> {
        self.keys_seen.lock().unwrap().push(key.expose().to_owned());
        self.answer.lock().unwrap().clone()
    }
}

#[derive(Default)]
struct Recording {
    records: Mutex<Vec<VoiceRecord>>,
    refuses: Mutex<bool>,
}

impl VoiceAudit for Recording {
    fn record(&self, record: &VoiceRecord) -> Result<(), AuditUnavailable> {
        if *self.refuses.lock().unwrap() {
            return Err(AuditUnavailable);
        }
        self.records.lock().unwrap().push(record.clone());
        Ok(())
    }
}

impl Recording {
    fn events(&self) -> Vec<VoiceEvent> {
        self.records
            .lock()
            .unwrap()
            .iter()
            .map(|record| record.event.clone())
            .collect()
    }
}

fn grant() -> CallGrant {
    CallGrant {
        transport: CallTransport::WebRtc,
        call_url: "https://api.openai.com/v1/realtime/calls".into(),
        client_secret: "ek_1".into(),
        expires_at_ms: 60_000,
        model: "gpt-realtime".into(),
    }
}

fn caller() -> VoiceCaller {
    VoiceCaller {
        organization_id: "org".into(),
        principal_id: "owner".into(),
        credential_id: "panel".into(),
    }
}

struct Fixture {
    secret: Arc<MemorySecret>,
    provider: Arc<Scripted>,
    audit: Arc<Recording>,
    calls: VoiceCalls,
}

fn fixture(answer: Result<CallGrant, MintFailure>) -> Fixture {
    let secret = Arc::new(MemorySecret::default());
    let provider = Scripted::answering(answer);
    let audit = Arc::new(Recording::default());
    let calls = VoiceCalls::new(secret.clone(), provider.clone(), audit.clone());
    Fixture {
        secret,
        provider,
        audit,
        calls,
    }
}

fn key(text: &str) -> VoiceKey {
    VoiceKey::parse(text.as_bytes()).unwrap()
}

const CONVERSATION: &str = "00000000-0000-4000-8000-000000000001";

#[tokio::test]
async fn k1_a_locked_vault_refuses_every_method() {
    let f = fixture(Ok(grant()));
    *f.secret.locked.lock().unwrap() = true;
    assert_eq!(f.calls.status(), Err(VoiceError::VaultLocked));
    assert_eq!(
        f.calls.save_key(caller(), key("sk-1")).await,
        Err(VoiceError::VaultLocked)
    );
    assert_eq!(
        f.calls.forget_key(caller()).await,
        Err(VoiceError::VaultLocked)
    );
    assert_eq!(
        f.calls.start_call(caller(), CONVERSATION.into()).await,
        Err(VoiceError::VaultLocked)
    );
    assert!(f.audit.events().is_empty());
}

#[tokio::test]
async fn k3_a_save_is_recorded_first_and_says_whether_it_replaced_one() {
    let f = fixture(Ok(grant()));
    assert!(!f.calls.status().unwrap().key_saved);
    assert!(
        f.calls
            .save_key(caller(), key("sk-1"))
            .await
            .unwrap()
            .key_saved
    );
    assert!(
        f.calls
            .save_key(caller(), key("sk-2"))
            .await
            .unwrap()
            .key_saved
    );
    assert_eq!(
        f.audit.events(),
        [
            VoiceEvent::KeySaveRequested { replacing: false },
            VoiceEvent::KeySaved,
            VoiceEvent::KeySaveRequested { replacing: true },
            VoiceEvent::KeySaved,
        ]
    );
    assert_eq!(
        f.secret.value.lock().unwrap().as_deref(),
        Some(&b"sk-2"[..])
    );
    // The record names who asked.
    assert_eq!(f.audit.records.lock().unwrap()[0].caller, caller());
}

#[tokio::test]
async fn k3_a_save_that_cannot_be_recorded_changes_nothing() {
    let f = fixture(Ok(grant()));
    *f.audit.refuses.lock().unwrap() = true;
    assert_eq!(
        f.calls.save_key(caller(), key("sk-1")).await,
        Err(VoiceError::AuditUnavailable)
    );
    assert!(f.secret.value.lock().unwrap().is_none());
}

#[tokio::test]
async fn k3_a_failed_write_is_recorded_and_leaves_the_old_key() {
    let f = fixture(Ok(grant()));
    f.calls.save_key(caller(), key("sk-1")).await.unwrap();
    *f.secret.writes_fail.lock().unwrap() = true;
    assert_eq!(
        f.calls.save_key(caller(), key("sk-2")).await,
        Err(VoiceError::StorageUnavailable)
    );
    assert_eq!(f.audit.events().last(), Some(&VoiceEvent::KeySaveFailed));
    assert_eq!(
        f.secret.value.lock().unwrap().as_deref(),
        Some(&b"sk-1"[..])
    );
}

#[tokio::test]
async fn k4_k5_forget_deletes_a_saved_key_and_is_quiet_without_one() {
    let f = fixture(Ok(grant()));
    assert!(!f.calls.forget_key(caller()).await.unwrap().key_saved);
    assert!(f.audit.events().is_empty());
    f.calls.save_key(caller(), key("sk-1")).await.unwrap();
    assert!(!f.calls.forget_key(caller()).await.unwrap().key_saved);
    assert_eq!(
        f.audit.events()[2..],
        [VoiceEvent::KeyForgetRequested, VoiceEvent::KeyForgotten]
    );
    assert!(f.secret.value.lock().unwrap().is_none());
}

#[tokio::test]
async fn k4_a_failed_delete_is_recorded_and_the_key_stays() {
    let f = fixture(Ok(grant()));
    f.calls.save_key(caller(), key("sk-1")).await.unwrap();
    *f.secret.deletes_fail.lock().unwrap() = true;
    assert_eq!(
        f.calls.forget_key(caller()).await,
        Err(VoiceError::StorageUnavailable)
    );
    assert_eq!(f.audit.events().last(), Some(&VoiceEvent::KeyForgetFailed));
    assert!(f.calls.status().unwrap().key_saved);
}

#[tokio::test]
async fn k6_no_key_starts_no_call() {
    let f = fixture(Ok(grant()));
    assert_eq!(
        f.calls.start_call(caller(), CONVERSATION.into()).await,
        Err(VoiceError::KeyMissing)
    );
    assert!(f.provider.keys_seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn k6_a_malformed_entry_is_no_key_and_is_never_sent() {
    let f = fixture(Ok(grant()));
    *f.secret.value.lock().unwrap() = Some(b"not a key".to_vec());
    assert!(!f.calls.status().unwrap().key_saved);
    assert_eq!(
        f.calls.start_call(caller(), CONVERSATION.into()).await,
        Err(VoiceError::KeyMissing)
    );
    assert!(f.provider.keys_seen.lock().unwrap().is_empty());
    // It can still be deleted.
    f.calls.forget_key(caller()).await.unwrap();
    assert!(f.secret.value.lock().unwrap().is_none());
}

#[tokio::test]
async fn k7_a_call_is_recorded_then_minted_with_the_saved_key() {
    let f = fixture(Ok(grant()));
    f.calls.save_key(caller(), key("sk-1")).await.unwrap();
    assert_eq!(
        f.calls.start_call(caller(), CONVERSATION.into()).await,
        Ok(grant())
    );
    assert_eq!(*f.provider.keys_seen.lock().unwrap(), ["sk-1"]);
    assert_eq!(
        f.audit.events()[2..],
        [
            VoiceEvent::CallRequested {
                conversation_id: CONVERSATION.into()
            },
            VoiceEvent::CallMinted {
                conversation_id: CONVERSATION.into()
            },
        ]
    );
    // Request and outcome are one operation.
    let records = f.audit.records.lock().unwrap();
    assert_eq!(records[2].operation_id, records[3].operation_id);
}

/// A provider that answers only once let go.
struct Gated {
    gate: tokio::sync::Notify,
}

#[async_trait::async_trait]
impl RealtimeProvider for Gated {
    async fn mint(&self, _key: &VoiceKey, _setup: &CallSetup) -> Result<CallGrant, MintFailure> {
        self.gate.notified().await;
        Ok(grant())
    }
}

#[tokio::test]
async fn k7_a_caller_gone_mid_mint_still_leaves_the_outcome_on_record() {
    let secret = Arc::new(MemorySecret::default());
    let provider = Arc::new(Gated {
        gate: tokio::sync::Notify::new(),
    });
    let audit = Arc::new(Recording::default());
    let calls = VoiceCalls::new(secret, provider.clone(), audit.clone());
    calls.save_key(caller(), key("sk-1")).await.unwrap();
    // The caller gives up (its socket closed) while the provider is asked.
    let gave_up = tokio::time::timeout(
        std::time::Duration::from_millis(50),
        calls.start_call(caller(), CONVERSATION.into()),
    )
    .await;
    assert!(gave_up.is_err());
    provider.gate.notify_one();
    for _ in 0..100 {
        if audit.events().len() == 4 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert_eq!(
        audit.events().last(),
        Some(&VoiceEvent::CallMinted {
            conversation_id: CONVERSATION.into()
        })
    );
}

#[tokio::test]
async fn spec_devrun_010_a_call_and_its_answer_are_told_in_one_run() {
    let folder = tempfile::tempdir().unwrap();
    let secret = Arc::new(MemorySecret::default());
    secret.write(b"sk-1").unwrap();
    let audit = crate::voice::infrastructure::DurableVoiceAudit::new(
        folder.path().join("voice"),
        Arc::new(Stopped),
    );
    let calls = VoiceCalls::new(secret, Scripted::answering(Ok(grant())), Arc::new(audit));
    let told = nessa_telemetry::testing::told_in(async {
        calls
            .start_call(caller(), CONVERSATION.into())
            .await
            .unwrap();
    })
    .await;
    assert_eq!(told, ["voice.call_requested", "voice.call_allowed"]);
}

#[tokio::test]
async fn k7_a_call_that_cannot_be_recorded_is_not_minted() {
    let f = fixture(Ok(grant()));
    f.calls.save_key(caller(), key("sk-1")).await.unwrap();
    *f.audit.refuses.lock().unwrap() = true;
    assert_eq!(
        f.calls.start_call(caller(), CONVERSATION.into()).await,
        Err(VoiceError::AuditUnavailable)
    );
    assert!(f.provider.keys_seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn k8_k9_a_refused_mint_is_recorded_with_its_reason() {
    for (failure, error, reason) in [
        (
            MintFailure::Rejected,
            VoiceError::KeyRejected,
            MintFailure::Rejected,
        ),
        (
            MintFailure::Unreachable,
            VoiceError::Unreachable,
            MintFailure::Unreachable,
        ),
    ] {
        let f = fixture(Err(failure));
        f.calls.save_key(caller(), key("sk-1")).await.unwrap();
        assert_eq!(
            f.calls.start_call(caller(), CONVERSATION.into()).await,
            Err(error)
        );
        let records = f.audit.records.lock().unwrap().clone();
        let [.., requested, refused] = records.as_slice() else {
            panic!("expected a request and a refusal");
        };
        assert_eq!(requested.operation_id, refused.operation_id);
        assert_eq!(
            refused.event,
            VoiceEvent::CallRefused {
                conversation_id: CONVERSATION.into(),
                reason,
            }
        );
    }
}

/// An audit that keeps every record but the `nth` (counting from 1).
struct RefuseNth {
    nth: usize,
    seen: Mutex<usize>,
}

impl RefuseNth {
    fn new(nth: usize) -> Arc<Self> {
        Arc::new(Self {
            nth,
            seen: Mutex::new(0),
        })
    }
}

impl VoiceAudit for RefuseNth {
    fn record(&self, _: &VoiceRecord) -> Result<(), AuditUnavailable> {
        let mut seen = self.seen.lock().unwrap();
        *seen += 1;
        if *seen == self.nth {
            Err(AuditUnavailable)
        } else {
            Ok(())
        }
    }
}

#[tokio::test]
async fn k8_a_refusal_that_cannot_be_recorded_is_still_answered() {
    let f = fixture(Err(MintFailure::Rejected));
    f.calls.save_key(caller(), key("sk-1")).await.unwrap();
    // The request is kept; the refusal's record is the one that fails.
    let calls = VoiceCalls::new(f.secret.clone(), f.provider.clone(), RefuseNth::new(2));
    assert_eq!(
        calls.start_call(caller(), CONVERSATION.into()).await,
        Err(VoiceError::KeyRejected)
    );
}

#[tokio::test]
async fn a_grant_whose_minting_cannot_be_recorded_is_not_handed_out() {
    let f = fixture(Ok(grant()));
    f.calls.save_key(caller(), key("sk-1")).await.unwrap();
    let calls = VoiceCalls::new(f.secret.clone(), f.provider.clone(), RefuseNth::new(2));
    assert_eq!(
        calls.start_call(caller(), CONVERSATION.into()).await,
        Err(VoiceError::AuditUnavailable)
    );
}

#[tokio::test]
async fn a_key_change_whose_outcome_cannot_be_recorded_is_not_answered_as_done() {
    let f = fixture(Ok(grant()));
    let calls = VoiceCalls::new(f.secret.clone(), f.provider.clone(), RefuseNth::new(2));
    assert_eq!(
        calls.save_key(caller(), key("sk-1")).await,
        Err(VoiceError::AuditUnavailable)
    );
    // The change was made; the answer does not pretend it was undone.
    assert!(calls.status().unwrap().key_saved);
    let calls = VoiceCalls::new(f.secret.clone(), f.provider.clone(), RefuseNth::new(2));
    assert_eq!(
        calls.forget_key(caller()).await,
        Err(VoiceError::AuditUnavailable)
    );
    assert!(!calls.status().unwrap().key_saved);
}

fn setup() -> CallSetup {
    CallSetup {
        instructions: "brief".into(),
        tools: crate::voice::decision::decisions_tools(),
    }
}

#[tokio::test]
async fn a_decision_grant_belongs_to_its_caller_only() {
    let f = fixture(Ok(grant()));
    f.calls.save_key(caller(), key("sk-1")).await.unwrap();
    let (_, grant_id, lease_expires_at) = f
        .calls
        .start_decisions_call(caller(), setup())
        .await
        .unwrap();
    assert!(lease_expires_at > 0);
    assert!(f.calls.has_decisions_grant(&caller(), &grant_id));
    let other = VoiceCaller {
        principal_id: "someone".into(),
        ..caller()
    };
    assert!(!f.calls.has_decisions_grant(&other, &grant_id));
    assert!(!f
        .calls
        .has_decisions_grant(&caller(), "00000000-0000-4000-8000-00000000ffff"));
    assert!(f.audit.events().contains(&VoiceEvent::DecisionGranted {
        grant_id: grant_id.clone(),
    }));
}

#[tokio::test(start_paused = true)]
async fn a_decision_lease_expires_without_renewal_and_renewal_extends_it() {
    let f = fixture(Ok(grant()));
    f.calls.save_key(caller(), key("sk-1")).await.unwrap();
    let (_, grant_id, _) = f
        .calls
        .start_decisions_call(caller(), setup())
        .await
        .unwrap();
    tokio::time::advance(crate::voice::application::CALL_LEASE_DURATION / 2).await;
    assert!(f.calls.has_decisions_grant(&caller(), &grant_id));
    let renewed = f.calls.renew_decisions_call(&caller(), &grant_id).unwrap();
    assert!(renewed > 0);
    tokio::time::advance(
        crate::voice::application::CALL_LEASE_DURATION / 2 + std::time::Duration::from_secs(1),
    )
    .await;
    assert!(f.calls.has_decisions_grant(&caller(), &grant_id));
    tokio::time::advance(crate::voice::application::CALL_LEASE_DURATION).await;
    assert!(!f.calls.has_decisions_grant(&caller(), &grant_id));
    assert_eq!(
        f.calls.renew_decisions_call(&caller(), &grant_id),
        Err(VoiceError::GrantUnknown)
    );
    let (expired, _) = f.calls.take_expired_leases();
    assert_eq!(expired.len(), 1);
    assert_eq!(expired[0].1.as_str(), caller().principal_id);
    assert!(f.audit.events().contains(&VoiceEvent::DecisionLeaseEnded {
        grant_id: grant_id.clone(),
        cause: crate::voice::application::LeaseEndCause::LeaseExpired,
        auto_pick_restarted: true,
    }));
}

#[tokio::test]
async fn ending_a_decisions_call_releases_its_grant_and_lease() {
    let f = fixture(Ok(grant()));
    f.calls.save_key(caller(), key("sk-1")).await.unwrap();
    let (_, grant_id, _) = f
        .calls
        .start_decisions_call(caller(), setup())
        .await
        .unwrap();
    let ended = f.calls.end_decisions_call(&caller(), &grant_id).unwrap();
    assert!(ended.pause_ended_at_ms.is_some());
    assert!(!ended.audit_failed);
    assert!(!f.calls.has_decisions_grant(&caller(), &grant_id));
    assert!(f.audit.events().contains(&VoiceEvent::DecisionLeaseEnded {
        grant_id: grant_id.clone(),
        cause: crate::voice::application::LeaseEndCause::ExplicitEnd,
        auto_pick_restarted: true,
    }));
    assert_eq!(
        f.calls.end_decisions_call(&caller(), &grant_id),
        Err(VoiceError::GrantUnknown)
    );
}

#[tokio::test(start_paused = true)]
async fn audit_failure_still_cleans_up_decisions_lease_on_end_and_expiry() {
    let secret = Arc::new(MemorySecret::default());
    secret.write(b"sk-1").unwrap();
    let calls = VoiceCalls::new(
        secret.clone(),
        Scripted::answering(Ok(grant())),
        RefuseNth::new(4),
    );
    let (_, grant_id, _) = calls.start_decisions_call(caller(), setup()).await.unwrap();
    let ended = calls.end_decisions_call(&caller(), &grant_id).unwrap();
    assert!(ended.pause_ended_at_ms.is_some());
    assert!(ended.audit_failed);
    assert!(!calls.has_decisions_grant(&caller(), &grant_id));

    let expiring = VoiceCalls::new(secret, Scripted::answering(Ok(grant())), RefuseNth::new(4));
    let (_, expiring_id, _) = expiring
        .start_decisions_call(caller(), setup())
        .await
        .unwrap();
    tokio::time::advance(crate::voice::application::CALL_LEASE_DURATION).await;
    let (expired, _) = expiring.take_expired_leases();
    assert_eq!(expired.len(), 1);
    assert!(!expiring.has_decisions_grant(&caller(), &expiring_id));
}

#[tokio::test]
async fn a_grant_not_on_record_is_not_handed_out() {
    let audit = RefuseNth::new(3);
    let secret = Arc::new(MemorySecret::default());
    secret.write(b"sk-1").unwrap();
    let calls = VoiceCalls::new(secret, Scripted::answering(Ok(grant())), audit);
    assert_eq!(
        calls
            .start_decisions_call(caller(), setup())
            .await
            .map(|(_, id, _)| id),
        Err(VoiceError::AuditUnavailable)
    );
}

#[tokio::test]
async fn the_oldest_grant_is_let_go_past_the_cap() {
    let f = fixture(Ok(grant()));
    f.calls.save_key(caller(), key("sk-1")).await.unwrap();
    let other = VoiceCaller {
        principal_id: "someone".into(),
        ..caller()
    };
    let (_, theirs, _) = f
        .calls
        .start_decisions_call(other.clone(), setup())
        .await
        .unwrap();
    let mut ids = Vec::new();
    for _ in 0..=crate::voice::application::MAX_GRANTS {
        let (_, id, _) = f
            .calls
            .start_decisions_call(caller(), setup())
            .await
            .unwrap();
        ids.push(id);
    }
    let live = ids
        .iter()
        .filter(|id| f.calls.has_decisions_grant(&caller(), id))
        .count();
    assert_eq!(live, crate::voice::application::MAX_GRANTS);
    assert!(f.calls.has_decisions_grant(&caller(), ids.last().unwrap()));
    assert!(
        f.calls.has_decisions_grant(&other, &theirs),
        "one person's calls never let another's go"
    );
}
