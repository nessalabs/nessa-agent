use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use async_trait::async_trait;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_telemetry::Run;
use tokio::sync::Notify;
use uuid::Uuid;

use super::decision::CallSetup;
use super::domain::{CallGrant, VoiceKey, MODEL};
use nessa_conversation::application::{ConversationError, VoiceLeaseAuthority};
use nessa_vault::application::{SecretStore, SecretUnavailable};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceCaller {
    pub organization_id: String,
    pub principal_id: String,
    pub credential_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MintFailure {
    Rejected,
    Unreachable,
}

#[async_trait]
pub trait RealtimeProvider: Send + Sync {
    async fn mint(&self, key: &VoiceKey, setup: &CallSetup) -> Result<CallGrant, MintFailure>;
}

#[async_trait]
pub trait AutoPickPause: Send + Sync {
    async fn began(&self, organization: &OrganizationId, person: &PrincipalId);

    async fn ended(
        &self,
        organization: &OrganizationId,
        person: &PrincipalId,
        at_ms: u64,
    ) -> Result<(), ConversationError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuditUnavailable;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaseEndCause {
    ExplicitEnd,
    LeaseExpired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EndDecisionsOutcome {
    pub pause_ended_at_ms: Option<u64>,
    pub audit_failed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceEvent {
    KeySaveRequested {
        replacing: bool,
    },
    KeySaveFailed,
    KeySaved,
    KeyForgetRequested,
    KeyForgetFailed,
    KeyForgotten,
    CallRequested {
        conversation_id: String,
    },
    CallMinted {
        conversation_id: String,
    },
    CallRefused {
        conversation_id: String,
        reason: MintFailure,
    },
    DecisionGranted {
        grant_id: String,
    },
    DecisionLeaseEnded {
        grant_id: String,
        cause: LeaseEndCause,
        auto_pick_restarted: bool,
    },
    DecisionRead {
        grant_id: String,
        conversation_id: Option<String>,
        ask_id: String,
        tool: &'static str,
        target: Option<String>,
        offset: Option<u64>,
        outcome: ReadOutcome,
    },
}

#[derive(Debug, Clone, Copy)]
pub struct ReadNamed<'a> {
    pub tool: &'static str,
    pub target: Option<&'a str>,
    pub offset: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadOutcome {
    Answered,
    NoGrant,
    Refused(&'static str),
    Unavailable,
}

pub const GRANT_LIFETIME: Duration =
    Duration::from_millis(nessa_conversation::application::decision_voice_lease::GRANT_LIFETIME_MS);
pub const CALL_LEASE_DURATION: Duration = Duration::from_millis(
    nessa_conversation::application::decision_voice_lease::CALL_LEASE_DURATION_MS,
);
pub const MAX_GRANTS: usize = 64;

const DECISIONS_CALL_TARGET: &str = "decisions";
const LEASE_SWEEP_IDLE: Duration = Duration::from_secs(60);
const LEASE_STAMP_RETRY: Duration = Duration::from_secs(5);

struct Grant {
    organization_id: String,
    principal_id: String,
    grant_expires_at: nessa_timer::clock::Instant,
    lease_expires_at: nessa_timer::clock::Instant,
    grant_expires_at_ms: u64,
    lease_expires_at_ms: u64,
    minted: u64,
}

#[derive(Default)]
struct Grants {
    minted: u64,
    live: HashMap<String, Grant>,
    pending_pause_end: HashMap<(String, String), u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceRecord {
    pub operation_id: String,
    pub caller: VoiceCaller,
    pub event: VoiceEvent,
}

pub trait VoiceAudit: Send + Sync {
    fn record(&self, record: &VoiceRecord) -> Result<(), AuditUnavailable>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceError {
    VaultLocked,
    KeyMissing,
    DecisionNotWaiting,
    GrantUnknown,
    KeyRejected,
    Unreachable,
    StorageUnavailable,
    AuditUnavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceStatus {
    pub key_saved: bool,
    pub model: &'static str,
}

pub struct VoiceCalls {
    key: Arc<dyn SecretStore>,
    provider: Arc<dyn RealtimeProvider>,
    audit: Arc<dyn VoiceAudit>,
    changes: tokio::sync::Mutex<()>,
    grants: Mutex<Grants>,
    lease_wakeup: Notify,
}

fn wall_ms() -> u64 {
    nessa_timer::clock::wall_now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since| u64::try_from(since.as_millis()).ok())
        .unwrap_or(0)
}

fn lease_ms() -> u64 {
    nessa_conversation::application::decision_voice_lease::CALL_LEASE_DURATION_MS
}

fn grant_ms() -> u64 {
    nessa_conversation::application::decision_voice_lease::GRANT_LIFETIME_MS
}

impl VoiceCalls {
    pub fn new(
        key: Arc<dyn SecretStore>,
        provider: Arc<dyn RealtimeProvider>,
        audit: Arc<dyn VoiceAudit>,
    ) -> Self {
        Self {
            key,
            provider,
            audit,
            changes: tokio::sync::Mutex::new(()),
            grants: Mutex::new(Grants::default()),
            lease_wakeup: Notify::new(),
        }
    }

    fn saved(&self) -> Result<Option<VoiceKey>, VoiceError> {
        match self.key.read() {
            Ok(bytes) => Ok(bytes.and_then(|bytes| VoiceKey::parse(&bytes))),
            Err(SecretUnavailable::Locked) => Err(VoiceError::VaultLocked),
            Err(SecretUnavailable::Unavailable) => Err(VoiceError::StorageUnavailable),
        }
    }

    fn record(
        &self,
        operation_id: &str,
        caller: &VoiceCaller,
        event: VoiceEvent,
    ) -> Result<(), VoiceError> {
        record_in(self.audit.as_ref(), operation_id, caller, event)
    }

    fn record_failure(&self, operation_id: &str, caller: &VoiceCaller, event: VoiceEvent) {
        record_failure_in(self.audit.as_ref(), operation_id, caller, event)
    }

    fn status_with(&self, key_saved: bool) -> VoiceStatus {
        VoiceStatus {
            key_saved,
            model: MODEL,
        }
    }

    pub fn status(&self) -> Result<VoiceStatus, VoiceError> {
        Ok(self.status_with(self.saved()?.is_some()))
    }

    pub async fn save_key(
        &self,
        caller: VoiceCaller,
        key: VoiceKey,
    ) -> Result<VoiceStatus, VoiceError> {
        let _change = self.changes.lock().await;
        let replacing = self.saved()?.is_some();
        let operation_id = Uuid::new_v4().to_string();
        self.record(
            &operation_id,
            &caller,
            VoiceEvent::KeySaveRequested { replacing },
        )?;
        if let Err(problem) = self.key.write(key.as_bytes()) {
            self.record_failure(&operation_id, &caller, VoiceEvent::KeySaveFailed);
            return Err(match problem {
                SecretUnavailable::Locked => VoiceError::VaultLocked,
                SecretUnavailable::Unavailable => VoiceError::StorageUnavailable,
            });
        }
        self.record(&operation_id, &caller, VoiceEvent::KeySaved)?;
        Ok(self.status_with(true))
    }

    pub async fn forget_key(&self, caller: VoiceCaller) -> Result<VoiceStatus, VoiceError> {
        let _change = self.changes.lock().await;
        let present = match self.key.read() {
            Ok(bytes) => bytes.is_some(),
            Err(SecretUnavailable::Locked) => return Err(VoiceError::VaultLocked),
            Err(SecretUnavailable::Unavailable) => return Err(VoiceError::StorageUnavailable),
        };
        if !present {
            return Ok(self.status_with(false));
        }
        let operation_id = Uuid::new_v4().to_string();
        self.record(&operation_id, &caller, VoiceEvent::KeyForgetRequested)?;
        if let Err(problem) = self.key.delete() {
            self.record_failure(&operation_id, &caller, VoiceEvent::KeyForgetFailed);
            return Err(match problem {
                SecretUnavailable::Locked => VoiceError::VaultLocked,
                SecretUnavailable::Unavailable => VoiceError::StorageUnavailable,
            });
        }
        self.record(&operation_id, &caller, VoiceEvent::KeyForgotten)?;
        Ok(self.status_with(false))
    }

    pub async fn start_call(
        &self,
        caller: VoiceCaller,
        conversation_id: String,
    ) -> Result<CallGrant, VoiceError> {
        self.mint(caller, conversation_id, CallSetup::chat()).await
    }

    pub async fn start_decisions_call(
        &self,
        caller: VoiceCaller,
        setup: CallSetup,
    ) -> Result<(CallGrant, String, u64), VoiceError> {
        let grant = self
            .mint(caller.clone(), DECISIONS_CALL_TARGET.to_owned(), setup)
            .await?;
        let grant_id = Uuid::new_v4().to_string();
        self.record(
            &grant_id,
            &caller,
            VoiceEvent::DecisionGranted {
                grant_id: grant_id.clone(),
            },
        )?;
        let now = wall_ms();
        let mono_now = nessa_timer::clock::now();
        let lease_expires_at = mono_now + CALL_LEASE_DURATION;
        let grant_expires_at = mono_now + GRANT_LIFETIME;
        let lease_expires_at_ms = now.saturating_add(lease_ms());
        let grant_expires_at_ms = now.saturating_add(grant_ms());
        let mut grants = self
            .grants
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let own = |kept: &Grant| {
            kept.organization_id == caller.organization_id
                && kept.principal_id == caller.principal_id
        };
        if grants
            .live
            .values()
            .filter(|kept| own(kept) && kept.lease_expires_at > mono_now)
            .count()
            >= MAX_GRANTS
        {
            if let Some(oldest) = grants
                .live
                .iter()
                .filter(|(_, kept)| own(kept))
                .min_by_key(|(_, kept)| kept.minted)
                .map(|(id, _)| id.clone())
            {
                grants.live.remove(&oldest);
            }
        }
        grants.minted += 1;
        let minted = grants.minted;
        grants.live.insert(
            grant_id.clone(),
            Grant {
                organization_id: caller.organization_id,
                principal_id: caller.principal_id,
                grant_expires_at,
                lease_expires_at,
                grant_expires_at_ms,
                lease_expires_at_ms,
                minted,
            },
        );
        drop(grants);
        self.lease_wakeup.notify_one();
        Ok((grant, grant_id, lease_expires_at_ms))
    }

    pub fn has_decisions_grant(&self, caller: &VoiceCaller, grant_id: &str) -> bool {
        let mono_now = nessa_timer::clock::now();
        let grants = self
            .grants
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        grants.live.get(grant_id).is_some_and(|kept| {
            kept.organization_id == caller.organization_id
                && kept.principal_id == caller.principal_id
                && kept.grant_expires_at > mono_now
                && kept.lease_expires_at > mono_now
        })
    }

    pub fn renew_decisions_call(
        &self,
        caller: &VoiceCaller,
        grant_id: &str,
    ) -> Result<u64, VoiceError> {
        let now = wall_ms();
        let mono_now = nessa_timer::clock::now();
        let mut grants = self
            .grants
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(kept) = grants.live.get_mut(grant_id) else {
            return Err(VoiceError::GrantUnknown);
        };
        if kept.organization_id != caller.organization_id
            || kept.principal_id != caller.principal_id
            || kept.grant_expires_at <= mono_now
            || kept.lease_expires_at <= mono_now
        {
            return Err(VoiceError::GrantUnknown);
        }
        let next_mono = (mono_now + CALL_LEASE_DURATION).min(kept.grant_expires_at);
        let next = nessa_conversation::application::decision_voice_lease::renew_deadline_ms(
            now,
            kept.grant_expires_at_ms,
        );
        kept.lease_expires_at = next_mono;
        kept.lease_expires_at_ms = next;
        drop(grants);
        self.lease_wakeup.notify_one();
        Ok(next)
    }

    pub fn end_decisions_call(
        &self,
        caller: &VoiceCaller,
        grant_id: &str,
    ) -> Result<EndDecisionsOutcome, VoiceError> {
        let now = wall_ms();
        let mono_now = nessa_timer::clock::now();
        let mut grants = self
            .grants
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let matches = grants.live.get(grant_id).is_some_and(|kept| {
            kept.organization_id == caller.organization_id
                && kept.principal_id == caller.principal_id
        });
        if !matches {
            return Err(VoiceError::GrantUnknown);
        }
        grants.live.remove(grant_id);
        let still_live = grants.live.values().any(|kept| {
            kept.organization_id == caller.organization_id
                && kept.principal_id == caller.principal_id
                && kept.lease_expires_at > mono_now
                && kept.grant_expires_at > mono_now
        });
        if !still_live {
            let key = (caller.organization_id.clone(), caller.principal_id.clone());
            let entry = grants.pending_pause_end.entry(key).or_insert(0);
            *entry = (*entry).max(now);
        }
        drop(grants);
        self.lease_wakeup.notify_one();
        let audit_failed = self
            .record(
                &Uuid::new_v4().to_string(),
                caller,
                VoiceEvent::DecisionLeaseEnded {
                    grant_id: grant_id.to_owned(),
                    cause: LeaseEndCause::ExplicitEnd,
                    auto_pick_restarted: !still_live,
                },
            )
            .is_err();
        if audit_failed {
            tracing::error!(
                grant_id,
                organization_id = caller.organization_id,
                principal_id = caller.principal_id,
                "failed to record explicit voice decisions lease end in audit"
            );
        }
        Ok(EndDecisionsOutcome {
            pause_ended_at_ms: (!still_live).then_some(now),
            audit_failed,
        })
    }

    pub fn confirm_pause_ended(
        &self,
        organization_id: &OrganizationId,
        principal_id: &PrincipalId,
        stamped_ms: u64,
    ) {
        let mut grants = self
            .grants
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let key = (
            organization_id.as_str().to_owned(),
            principal_id.as_str().to_owned(),
        );
        if grants
            .pending_pause_end
            .get(&key)
            .is_some_and(|pending| *pending <= stamped_ms)
        {
            grants.pending_pause_end.remove(&key);
        }
    }

    pub fn take_expired_leases(&self) -> (Vec<(OrganizationId, PrincipalId, u64)>, Duration) {
        let mono_now = nessa_timer::clock::now();
        let mut grants = self
            .grants
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut expired: HashMap<(String, String), u64> = HashMap::new();
        let mut expired_grants: Vec<(String, String, String)> = Vec::new();
        grants.live.retain(|grant_id, kept| {
            let deadline = kept.lease_expires_at.min(kept.grant_expires_at);
            if deadline <= mono_now {
                let ended_ms = kept.lease_expires_at_ms.min(kept.grant_expires_at_ms);
                let key = (kept.organization_id.clone(), kept.principal_id.clone());
                let entry = expired.entry(key).or_insert(0);
                *entry = (*entry).max(ended_ms);
                expired_grants.push((
                    grant_id.clone(),
                    kept.organization_id.clone(),
                    kept.principal_id.clone(),
                ));
                false
            } else {
                true
            }
        });
        for (key, ended_ms) in expired {
            let entry = grants.pending_pause_end.entry(key).or_insert(0);
            *entry = (*entry).max(ended_ms);
        }
        let live_owners: std::collections::HashSet<(String, String)> = grants
            .live
            .values()
            .filter(|kept| kept.lease_expires_at.min(kept.grant_expires_at) > mono_now)
            .map(|kept| (kept.organization_id.clone(), kept.principal_id.clone()))
            .collect();
        let mut ended = Vec::new();
        for ((org, principal), ended_at_ms) in &grants.pending_pause_end {
            if !live_owners.contains(&(org.clone(), principal.clone())) {
                if let (Ok(org), Ok(principal)) =
                    (OrganizationId::new(org), PrincipalId::new(principal))
                {
                    ended.push((org, principal, *ended_at_ms));
                }
            }
        }
        let next_wait = grants
            .live
            .values()
            .map(|kept| {
                kept.lease_expires_at
                    .min(kept.grant_expires_at)
                    .saturating_duration_since(mono_now)
            })
            .min()
            .unwrap_or(LEASE_SWEEP_IDLE);
        drop(grants);
        for (grant_id, organization_id, principal_id) in expired_grants {
            let auto_pick_restarted =
                !live_owners.contains(&(organization_id.clone(), principal_id.clone()));
            let caller = VoiceCaller {
                organization_id: organization_id.clone(),
                principal_id: principal_id.clone(),
                credential_id: String::new(),
            };
            if self
                .record(
                    &Uuid::new_v4().to_string(),
                    &caller,
                    VoiceEvent::DecisionLeaseEnded {
                        grant_id: grant_id.clone(),
                        cause: LeaseEndCause::LeaseExpired,
                        auto_pick_restarted,
                    },
                )
                .is_err()
            {
                tracing::error!(
                    grant_id,
                    organization_id,
                    principal_id,
                    "failed to record voice decisions lease expiry in audit"
                );
            }
        }
        (ended, next_wait)
    }

    pub async fn run_lease_sweeper(self: Arc<Self>, pause: Arc<dyn AutoPickPause>) {
        loop {
            let wakeup = self.lease_wakeup.notified();
            let (ended, mut wait) = self.take_expired_leases();
            for (org, principal, ended_at_ms) in ended {
                match pause.ended(&org, &principal, ended_at_ms).await {
                    Ok(()) => self.confirm_pause_ended(&org, &principal, ended_at_ms),
                    Err(error) => {
                        tracing::warn!(
                            ?error,
                            "could not stamp callPauseEndedAtMs after voice lease expired"
                        );
                        wait = wait.min(LEASE_STAMP_RETRY);
                    }
                }
            }
            tokio::select! {
                () = wakeup => {}
                () = nessa_timer::clock::sleep(wait) => {}
            }
        }
    }

    pub fn record_read(
        &self,
        caller: &VoiceCaller,
        grant_id: &str,
        conversation_id: Option<&str>,
        ask_id: &str,
        read: ReadNamed<'_>,
        outcome: ReadOutcome,
    ) -> Result<(), VoiceError> {
        self.record(
            &Uuid::new_v4().to_string(),
            caller,
            VoiceEvent::DecisionRead {
                grant_id: grant_id.to_owned(),
                conversation_id: conversation_id.map(ToOwned::to_owned),
                ask_id: ask_id.to_owned(),
                tool: read.tool,
                target: read.target.map(ToOwned::to_owned),
                offset: read.offset,
                outcome,
            },
        )
    }

    async fn mint(
        &self,
        caller: VoiceCaller,
        conversation_id: String,
        setup: CallSetup,
    ) -> Result<CallGrant, VoiceError> {
        let Some(key) = self.saved()? else {
            return Err(VoiceError::KeyMissing);
        };
        let operation_id = Uuid::new_v4().to_string();
        self.record(
            &operation_id,
            &caller,
            VoiceEvent::CallRequested {
                conversation_id: conversation_id.clone(),
            },
        )?;
        let provider = self.provider.clone();
        let audit = self.audit.clone();
        let mint = tokio::spawn(Run::here().carry(async move {
            let outcome = provider.mint(&key, &setup).await;
            let event = match &outcome {
                Ok(_) => VoiceEvent::CallMinted { conversation_id },
                Err(reason) => VoiceEvent::CallRefused {
                    conversation_id,
                    reason: *reason,
                },
            };
            match outcome {
                Ok(grant) => {
                    record_in(audit.as_ref(), &operation_id, &caller, event).map(|()| grant)
                }
                Err(reason) => {
                    record_failure_in(audit.as_ref(), &operation_id, &caller, event);
                    Err(match reason {
                        MintFailure::Rejected => VoiceError::KeyRejected,
                        MintFailure::Unreachable => VoiceError::Unreachable,
                    })
                }
            }
        }));
        mint.await.unwrap_or(Err(VoiceError::Unreachable))
    }
}

impl VoiceLeaseAuthority for VoiceCalls {
    fn grant_live(
        &self,
        organization_id: &OrganizationId,
        principal_id: &PrincipalId,
        grant_id: &str,
    ) -> bool {
        let mono_now = nessa_timer::clock::now();
        let grants = self
            .grants
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        grants.live.get(grant_id).is_some_and(|kept| {
            kept.organization_id == organization_id.as_str()
                && kept.principal_id == principal_id.as_str()
                && kept.grant_expires_at > mono_now
                && kept.lease_expires_at > mono_now
        })
    }

    fn lease_live(&self, organization_id: &OrganizationId, principal_id: &PrincipalId) -> bool {
        let mono_now = nessa_timer::clock::now();
        let grants = self
            .grants
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        grants.live.values().any(|kept| {
            kept.organization_id == organization_id.as_str()
                && kept.principal_id == principal_id.as_str()
                && kept.grant_expires_at > mono_now
                && kept.lease_expires_at > mono_now
        })
    }

    fn expired_lease_end_ms(
        &self,
        organization_id: &OrganizationId,
        principal_id: &PrincipalId,
    ) -> Option<u64> {
        let mono_now = nessa_timer::clock::now();
        let grants = self
            .grants
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut max_ended: Option<u64> = None;
        for kept in grants.live.values() {
            if kept.organization_id == organization_id.as_str()
                && kept.principal_id == principal_id.as_str()
            {
                let deadline = kept.lease_expires_at.min(kept.grant_expires_at);
                if deadline > mono_now {
                    return None;
                }
                let ended_ms = kept.lease_expires_at_ms.min(kept.grant_expires_at_ms);
                max_ended = Some(max_ended.unwrap_or(0).max(ended_ms));
            }
        }
        let key = (
            organization_id.as_str().to_owned(),
            principal_id.as_str().to_owned(),
        );
        if let Some(pending) = grants.pending_pause_end.get(&key) {
            max_ended = Some(max_ended.unwrap_or(0).max(*pending));
        }
        max_ended
    }
}

fn record_in(
    audit: &dyn VoiceAudit,
    operation_id: &str,
    caller: &VoiceCaller,
    event: VoiceEvent,
) -> Result<(), VoiceError> {
    audit
        .record(&VoiceRecord {
            operation_id: operation_id.to_owned(),
            caller: caller.clone(),
            event,
        })
        .map_err(|AuditUnavailable| VoiceError::AuditUnavailable)
}

fn record_failure_in(
    audit: &dyn VoiceAudit,
    operation_id: &str,
    caller: &VoiceCaller,
    event: VoiceEvent,
) {
    if record_in(audit, operation_id, caller, event).is_err() {
        tracing::warn!(
            operation_id,
            "a voice failure could not be recorded in the audit"
        );
    }
}
