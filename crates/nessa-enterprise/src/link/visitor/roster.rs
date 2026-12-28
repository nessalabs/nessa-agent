use super::offers::OfferLedger;
use crate::application::{VisitorDecision, VisitorPolicyEvaluator};
use crate::domain::{
    fresh, is_visitor_past_age, keys_of, sibling_facts, subject_reaches, visitor_facts,
    visitor_session_deadline_ms, EnterpriseView, GateFastPath, HeldStatements, ShareSubject,
    Sharing, VisitorAdmitFacts, VisitorCallFacts, VisitorClaim, VisitorEndSlot, VisitorGateState,
};
use crate::link::application::{LinkedOrganization, ViewCache};
use nessa_auth::application::ports::Clock;
use nessa_auth::{
    application::session::AuthenticatedSession, application::session::SessionEnd,
    application::session::SessionEvent, application::session::SessionJournal,
    application::session::SessionKind, application::session::SessionRecord,
    application::session::VisitorRecordFacts, application::session::VISITOR_CREDENTIAL_PREFIX,
};
use nessa_auth::{
    domain::org_statement::open_visitor, domain::org_statement::statement_current,
    domain::org_statement::StatementRefusal, domain::org_statement::VerifiedStatement,
    domain::org_statement::CLOCK_SKEW_MS, domain::org_statement::MAX_SESSION_LIFE_MS,
};
use nessa_auth::{
    domain::AudienceId, domain::CredentialId, domain::OrganizationId, domain::PrincipalId,
};
use nessa_auth_pairing::domain::pairing::DeviceKey;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::{oneshot, watch, Mutex};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VisitorSlot {
    pub roster_id: Uuid,
    pub window_key: DeviceKey,
    pub generation: u64,
}

impl Ord for VisitorSlot {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.roster_id, self.window_key.bytes(), self.generation).cmp(&(
            other.roster_id,
            other.window_key.bytes(),
            other.generation,
        ))
    }
}

impl PartialOrd for VisitorSlot {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl VisitorSlot {
    pub fn credential_id(&self) -> Result<CredentialId, &'static str> {
        CredentialId::new(format!(
            "{VISITOR_CREDENTIAL_PREFIX}{}.{}.{}",
            self.roster_id.simple(),
            self.window_key.hex(),
            self.generation
        ))
        .map_err(|_| "invalid_credential")
    }
}

#[derive(Clone, Debug)]
pub struct VisitorSession {
    pub slot: VisitorSlot,
    pub identity: AuthenticatedSession,
    pub claim: VisitorClaim,
    pub subject: ShareSubject,
    pub dialed_revision: u64,
    pub b_view_revision: u64,
    end_slot: VisitorEndSlot,
    end_tx: watch::Sender<Option<SessionEnd>>,
    end_rx: watch::Receiver<Option<SessionEnd>>,
}

impl VisitorSession {
    pub fn end_watch(&self) -> watch::Receiver<Option<SessionEnd>> {
        self.end_rx.clone()
    }

    pub fn is_ended(&self) -> bool {
        !self.end_slot.can_call() || self.end_rx.borrow().is_some()
    }
}

#[derive(Clone, Debug)]
pub struct ReleasedVisitor {
    pub session: VisitorSession,
    pub cause: SessionEnd,
    pub initiator: Option<PrincipalId>,
    pub rule: Option<&'static str>,
    pub journaled: bool,
}

pub type VisitorGate = VisitorGateState;

#[derive(Clone, Debug)]
pub struct AdmittedVisitor {
    pub session: VisitorSession,
    pub gate: VisitorGate,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum VisitorAdmitError {
    Refused(String),
    Statement(StatementRefusal),
    Unavailable,
}

impl VisitorAdmitError {
    pub fn is_momentary(&self) -> bool {
        match self {
            Self::Unavailable => true,
            Self::Refused(rule) => {
                matches!(
                    rule.as_str(),
                    "roster_warming" | "view_too_old" | "dial_ahead"
                )
            }
            Self::Statement(_) => false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SweepResult {
    pub released: Vec<ReleasedVisitor>,
    pub next_deadline_ms: Option<u64>,
}

#[derive(Clone, Debug)]
struct VisitorClosureSnapshot {
    revision: u64,
    until_ms: u64,
    groups: Vec<nessa_auth::domain::GroupId>,
}

struct RosterInner {
    sessions: BTreeMap<VisitorSlot, VisitorSession>,
    held: HeldStatements,
    next_generation: u64,
}

const DEFAULT_JOURNAL_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

pub struct VisitorRoster {
    roster_id: Uuid,
    view_cache: Arc<ViewCache>,
    offers: Arc<OfferLedger>,
    policy: Arc<dyn VisitorPolicyEvaluator>,
    journal: Option<Arc<dyn SessionJournal>>,
    clock: Arc<dyn Clock>,
    audience: AudienceId,
    organization: OrganizationId,
    started_at_ms: u64,
    journal_wait: std::time::Duration,
    inner: Mutex<RosterInner>,
    closures: std::sync::RwLock<BTreeMap<PrincipalId, VisitorClosureSnapshot>>,
    roster_gen: AtomicU64,
    sweep_wake: watch::Sender<u64>,
}

pub struct VisitorRosterConfig {
    pub view_cache: Arc<ViewCache>,
    pub offers: Arc<OfferLedger>,
    pub policy: Arc<dyn VisitorPolicyEvaluator>,
    pub journal: Option<Arc<dyn SessionJournal>>,
    pub clock: Arc<dyn Clock>,
    pub audience: AudienceId,
    pub organization: OrganizationId,
    pub started_at_ms: u64,
}

impl VisitorRoster {
    pub fn new(config: VisitorRosterConfig) -> Self {
        let (sweep_wake, _) = watch::channel(0u64);
        Self {
            roster_id: Uuid::new_v4(),
            view_cache: config.view_cache,
            offers: config.offers,
            policy: config.policy,
            journal: config.journal,
            clock: config.clock,
            audience: config.audience,
            organization: config.organization,
            started_at_ms: config.started_at_ms,
            journal_wait: DEFAULT_JOURNAL_WAIT,
            inner: Mutex::new(RosterInner {
                sessions: BTreeMap::new(),
                held: HeldStatements::default(),
                next_generation: 1,
            }),
            closures: std::sync::RwLock::new(BTreeMap::new()),
            roster_gen: AtomicU64::new(0),
            sweep_wake,
        }
    }

    #[cfg(test)]
    pub(super) fn with_journal_wait(mut self, wait: std::time::Duration) -> Self {
        self.journal_wait = wait;
        self
    }

    pub fn warm_up_until_ms(&self) -> u64 {
        self.started_at_ms
            .saturating_add(MAX_SESSION_LIFE_MS)
            .saturating_add(CLOCK_SKEW_MS)
    }

    pub fn combined_generation(&self, b_sharing_out: bool) -> u64 {
        let view_rev = self
            .view_cache
            .held()
            .map_or(0, |view| view.revision().get());
        let offer_gen = self.offers.generation();
        let roster_gen = self.roster_gen.load(Ordering::Acquire);
        let sharing_bit = u64::from(b_sharing_out);
        view_rev
            .wrapping_mul(1_000_003)
            .wrapping_add(offer_gen.wrapping_mul(1_009))
            .wrapping_add(roster_gen.wrapping_mul(2))
            .wrapping_add(sharing_bit)
    }

    pub fn subscribe_wake(&self) -> watch::Receiver<u64> {
        self.sweep_wake.subscribe()
    }

    pub fn wake_sweep(&self) {
        self.sweep_wake
            .send_modify(|gen| *gen = gen.saturating_add(1));
    }

    pub async fn mark_started(&self) {
        if self.journal.is_none() {
            return;
        }
        let record = SessionRecord {
            event: SessionEvent::RosterStarted,
            kind: SessionKind::Visitor,
            session: format!("roster:{}", self.started_at_ms),
            credential: None,
            principal: None,
            organization: Some(self.organization.clone()),
            initiator: None,
            method: None,
            target: None,
            asked_by: None,
            guest: None,
            visitor: None,
            bridge: None,
            app: None,
        };
        let _ = self
            .record_with_bounded_wait(record, "roster_started")
            .await;
    }

    pub async fn admit(
        &self,
        verified: &VerifiedStatement,
        proved_key: &DeviceKey,
        subject: ShareSubject,
        dialed_revision: u64,
        b_sharing_out: bool,
    ) -> Result<AdmittedVisitor, VisitorAdmitError> {
        let mut guard = self.inner.lock().await;
        let now_ms = self.clock.unix_milliseconds();
        let Some(view) = self.view_cache.held() else {
            drop(guard);
            self.journal_validation_refusal(ValidationRefusalInput {
                event: SessionEvent::Refused("view_too_old"),
                existing: None,
                method: None,
                verified,
                proved_key,
                subject: &subject,
                dialed_revision,
                b_view_revision: 0,
                rule: "view_too_old",
            })
            .await;
            return Err(VisitorAdmitError::Refused("view_too_old".to_owned()));
        };
        let signer = verified.statement().organization();
        let keys = keys_of(&view, signer);
        let proof = match open_visitor(verified, &keys, proved_key) {
            Ok(proof) => proof,
            Err(refusal) => {
                let code = refusal.as_str();
                drop(guard);
                self.journal_validation_refusal(ValidationRefusalInput {
                    event: SessionEvent::Refused(code),
                    existing: None,
                    method: None,
                    verified,
                    proved_key,
                    subject: &subject,
                    dialed_revision,
                    b_view_revision: view.revision().get(),
                    rule: code,
                })
                .await;
                return Err(VisitorAdmitError::Statement(refusal));
            }
        };
        let Ok(claim) = VisitorClaim::from_proof(&proof) else {
            drop(guard);
            self.journal_validation_refusal(ValidationRefusalInput {
                event: SessionEvent::Refused("statement_malformed"),
                existing: None,
                method: None,
                verified,
                proved_key,
                subject: &subject,
                dialed_revision,
                b_view_revision: view.revision().get(),
                rule: "statement_malformed",
            })
            .await;
            return Err(VisitorAdmitError::Statement(StatementRefusal::Malformed));
        };

        guard.held = guard.held.prune(now_ms);
        let offer = self.offers.get(&subject);
        let vf = visitor_facts(&view, &guard.held, &claim, now_ms);
        let groups = guard
            .held
            .newest(&claim.signer, &claim.person)
            .filter(|held| held.registry_revision > claim.registry_revision)
            .map(|held| held.groups.as_slice())
            .unwrap_or(claim.groups.as_slice());
        let facts = VisitorAdmitFacts {
            same_enterprise: vf.same_enterprise,
            signer_joined: vf.signer_joined,
            active_member_of_signer: vf.active_member_of_signer,
            toward_here: vf.toward_here,
            current: vf.current,
            view_fresh: vf.view_fresh,
            signer_sharing_in: vf.signer_sharing_in,
            sharing_out: b_sharing_out,
            offer_live: offer.is_some_and(|entry| entry.live),
            not_withdrawn_since_dial: offer.is_some_and(|entry| entry.mark < dialed_revision),
            not_dial_ahead: offer.is_some_and(|entry| dialed_revision <= entry.revision),
            subject_reaches: subject_reaches(&subject, &claim.signer, &claim.person, groups),
            not_older_statement: vf.newest,
            roster_ready: now_ms >= self.warm_up_until_ms(),
            same_key: true,
            same_person: true,
            newer_in_window: true,
        };
        if let VisitorDecision::Deny(code) = self.policy.evaluate_admit(&facts) {
            let static_code = static_rule_code(&code);
            let session_id = format!("visitor:{}", proved_key.hex());
            let record = build_visitor_record(VisitorRecordInput {
                event: SessionEvent::Refused(static_code),
                session_id: &session_id,
                credential: None,
                principal: None,
                organization: &self.organization,
                initiator: None,
                method: None,
                claim: &claim,
                b_view_revision: view.revision().get(),
                subject: &subject,
                dialed_revision,
                rule: Some(static_code),
            });
            drop(guard);
            let _ = self.record_with_bounded_wait(record, static_code).await;
            return Err(VisitorAdmitError::Refused(code));
        }

        let generation = guard.next_generation;
        let slot = VisitorSlot {
            roster_id: self.roster_id,
            window_key: *proved_key,
            generation,
        };
        let credential_id = slot
            .credential_id()
            .map_err(|_| VisitorAdmitError::Unavailable)?;
        let identity = AuthenticatedSession::visitor(
            verified,
            self.organization.clone(),
            self.audience.clone(),
            credential_id.clone(),
            view.revision().get(),
        )
        .map_err(|_| VisitorAdmitError::Statement(StatementRefusal::Malformed))?;

        let entered_record = build_visitor_record(VisitorRecordInput {
            event: SessionEvent::Entered,
            session_id: credential_id.as_str(),
            credential: Some(credential_id.clone()),
            principal: Some(identity.context().principal_id().clone()),
            organization: &self.organization,
            initiator: None,
            method: None,
            claim: &claim,
            b_view_revision: view.revision().get(),
            subject: &subject,
            dialed_revision,
            rule: None,
        });
        guard.next_generation = generation.saturating_add(1);
        let mut admit_committed_tx = None;
        if let Some(journal) = self.journal.as_ref() {
            let cancel_end_record = build_visitor_record(VisitorRecordInput {
                event: SessionEvent::Ended(SessionEnd::Closed),
                session_id: credential_id.as_str(),
                credential: Some(credential_id.clone()),
                principal: Some(identity.context().principal_id().clone()),
                organization: &self.organization,
                initiator: None,
                method: None,
                claim: &claim,
                b_view_revision: view.revision().get(),
                subject: &subject,
                dialed_revision,
                rule: None,
            });
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                let (result_tx, result_rx) = oneshot::channel();
                let (committed_tx, committed_rx) = oneshot::channel::<()>();
                let journal_owned = journal.clone();
                handle.spawn(async move {
                    let recorded = journal_owned.record(entered_record).await.is_ok();
                    let _ = result_tx.send(recorded);
                    if recorded && committed_rx.await.is_err() {
                        let _ = journal_owned.record(cancel_end_record).await;
                    }
                });
                admit_committed_tx = Some(committed_tx);
                match nessa_timer::clock::timeout(self.journal_wait, result_rx).await {
                    Ok(Ok(true)) => {}
                    Ok(Ok(false)) => return Err(VisitorAdmitError::Unavailable),
                    Ok(Err(_)) => {
                        tracing::error!(
                            cause = "admit",
                            "visitor session journal task exited without reporting outcome"
                        );
                        return Err(VisitorAdmitError::Unavailable);
                    }
                    Err(_) => {
                        tracing::error!(
                            cause = "admit",
                            wait_ms =
                                u64::try_from(self.journal_wait.as_millis()).unwrap_or(u64::MAX),
                            "visitor session journal wait timed out; persistence continues in background"
                        );
                        return Err(VisitorAdmitError::Unavailable);
                    }
                }
            } else if journal.record(entered_record).await.is_err() {
                return Err(VisitorAdmitError::Unavailable);
            }
        }

        guard.held = guard.held.keep(&claim);
        let (end_tx, end_rx) = watch::channel(None);
        let session = VisitorSession {
            slot,
            identity,
            claim,
            subject,
            dialed_revision,
            b_view_revision: view.revision().get(),
            end_slot: VisitorEndSlot::admitted(),
            end_tx,
            end_rx,
        };
        guard.sessions.insert(slot, session.clone());
        self.sync_closures_locked(&guard);
        if let Some(committed_tx) = admit_committed_tx {
            let _ = committed_tx.send(());
        }
        drop(guard);
        self.roster_gen.fetch_add(1, Ordering::AcqRel);
        self.wake_sweep();
        Ok(AdmittedVisitor {
            session,
            gate: VisitorGate::default(),
        })
    }

    pub async fn refresh(
        &self,
        slot: &VisitorSlot,
        verified: &VerifiedStatement,
        proved_key: &DeviceKey,
        b_sharing_out: bool,
    ) -> Result<VisitorSession, VisitorAdmitError> {
        let mut guard = self.inner.lock().await;
        let now_ms = self.clock.unix_milliseconds();
        guard.held = guard.held.prune(now_ms);
        let Some(existing) = guard.sessions.get(slot).cloned() else {
            return Err(VisitorAdmitError::Refused("session_closed".to_owned()));
        };
        let Some(view) = self.view_cache.held() else {
            drop(guard);
            self.journal_validation_refusal(ValidationRefusalInput {
                event: SessionEvent::Denied,
                existing: Some(&existing),
                method: Some("guests.refresh"),
                verified,
                proved_key,
                subject: &existing.subject,
                dialed_revision: existing.dialed_revision,
                b_view_revision: 0,
                rule: "view_too_old",
            })
            .await;
            return Err(VisitorAdmitError::Refused("view_too_old".to_owned()));
        };

        let current_call_facts =
            self.call_facts_locked(&view, &guard.held, &existing, now_ms, b_sharing_out);
        if let VisitorDecision::Deny(code) = self.policy.evaluate_call(&current_call_facts) {
            let cause = end_cause_for_rule(&code);
            let static_code = static_rule_code(&code);
            if let Some(mut removed) = guard.sessions.remove(slot) {
                if removed.end_slot.end_once() {
                    self.sync_closures_locked(&guard);
                    let _ = removed.end_tx.send(Some(cause));
                    drop(guard);
                    let _ = self
                        .journal_release(&ReleasedVisitor {
                            session: removed,
                            cause,
                            initiator: None,
                            rule: Some(static_code),
                            journaled: false,
                        })
                        .await;
                }
            }
            return Err(VisitorAdmitError::Refused(code));
        }

        let signer = verified.statement().organization();
        let keys = keys_of(&view, signer);
        let proof = match open_visitor(verified, &keys, proved_key) {
            Ok(proof) => proof,
            Err(refusal) => {
                let code = refusal.as_str();
                drop(guard);
                self.journal_validation_refusal(ValidationRefusalInput {
                    event: SessionEvent::Denied,
                    existing: Some(&existing),
                    method: Some("guests.refresh"),
                    verified,
                    proved_key,
                    subject: &existing.subject,
                    dialed_revision: existing.dialed_revision,
                    b_view_revision: view.revision().get(),
                    rule: code,
                })
                .await;
                return Err(VisitorAdmitError::Statement(refusal));
            }
        };
        let Ok(claim) = VisitorClaim::from_proof(&proof) else {
            drop(guard);
            self.journal_validation_refusal(ValidationRefusalInput {
                event: SessionEvent::Denied,
                existing: Some(&existing),
                method: Some("guests.refresh"),
                verified,
                proved_key,
                subject: &existing.subject,
                dialed_revision: existing.dialed_revision,
                b_view_revision: view.revision().get(),
                rule: "statement_malformed",
            })
            .await;
            return Err(VisitorAdmitError::Statement(StatementRefusal::Malformed));
        };

        let offer = self.offers.get(&existing.subject);
        let vf = visitor_facts(&view, &guard.held, &claim, now_ms);
        let groups = guard
            .held
            .newest(&claim.signer, &claim.person)
            .filter(|held| held.registry_revision > claim.registry_revision)
            .map(|held| held.groups.as_slice())
            .unwrap_or(claim.groups.as_slice());
        let facts = VisitorAdmitFacts {
            same_enterprise: vf.same_enterprise,
            signer_joined: vf.signer_joined,
            active_member_of_signer: vf.active_member_of_signer,
            toward_here: vf.toward_here,
            current: vf.current,
            view_fresh: vf.view_fresh,
            signer_sharing_in: vf.signer_sharing_in,
            sharing_out: b_sharing_out,
            offer_live: offer.is_some_and(|entry| entry.live),
            not_withdrawn_since_dial: offer
                .is_some_and(|entry| entry.mark < existing.dialed_revision),
            not_dial_ahead: offer.is_some_and(|entry| existing.dialed_revision <= entry.revision),
            subject_reaches: subject_reaches(
                &existing.subject,
                &claim.signer,
                &claim.person,
                groups,
            ),
            not_older_statement: vf.newest,
            roster_ready: now_ms >= self.warm_up_until_ms(),
            same_key: claim.window_key == existing.claim.window_key,
            same_person: claim.person == existing.claim.person
                && claim.signer == existing.claim.signer,
            newer_in_window: claim.stamp().is_strictly_newer_than(existing.claim.stamp()),
        };
        if let VisitorDecision::Deny(code) = self.policy.evaluate_refresh(&facts) {
            let static_code = static_rule_code(&code);
            let record = build_visitor_record(VisitorRecordInput {
                event: SessionEvent::Denied,
                session_id: existing.identity.context().credential_id().as_str(),
                credential: Some(existing.identity.context().credential_id().clone()),
                principal: Some(existing.identity.context().principal_id().clone()),
                organization: &self.organization,
                initiator: Some(existing.identity.context().principal_id().clone()),
                method: Some("guests.refresh".to_owned()),
                claim: &claim,
                b_view_revision: view.revision().get(),
                subject: &existing.subject,
                dialed_revision: existing.dialed_revision,
                rule: Some(static_code),
            });
            drop(guard);
            let _ = self.record_with_bounded_wait(record, static_code).await;
            return Err(VisitorAdmitError::Refused(code));
        }

        let credential_id = slot
            .credential_id()
            .map_err(|_| VisitorAdmitError::Unavailable)?;
        let identity = AuthenticatedSession::visitor(
            verified,
            self.organization.clone(),
            self.audience.clone(),
            credential_id.clone(),
            view.revision().get(),
        )
        .map_err(|_| VisitorAdmitError::Statement(StatementRefusal::Malformed))?;
        let refreshed_record = build_visitor_record(VisitorRecordInput {
            event: SessionEvent::Refreshed,
            session_id: credential_id.as_str(),
            credential: Some(credential_id.clone()),
            principal: Some(identity.context().principal_id().clone()),
            organization: &self.organization,
            initiator: Some(existing.identity.context().principal_id().clone()),
            method: None,
            claim: &claim,
            b_view_revision: view.revision().get(),
            subject: &existing.subject,
            dialed_revision: existing.dialed_revision,
            rule: None,
        });
        let Some(existing) = guard.sessions.remove(slot) else {
            return Err(VisitorAdmitError::Refused("session_closed".to_owned()));
        };
        let (existing, mut guard) = if let Some(journal) = self.journal.as_ref() {
            let cancel_end_record = build_visitor_record(VisitorRecordInput {
                event: SessionEvent::Ended(SessionEnd::Closed),
                session_id: credential_id.as_str(),
                credential: Some(credential_id.clone()),
                principal: Some(identity.context().principal_id().clone()),
                organization: &self.organization,
                initiator: None,
                method: None,
                claim: &claim,
                b_view_revision: view.revision().get(),
                subject: &existing.subject,
                dialed_revision: existing.dialed_revision,
                rule: None,
            });
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                let (result_tx, result_rx) = oneshot::channel();
                let (committed_tx, committed_rx) = oneshot::channel::<()>();
                let journal_owned = journal.clone();
                handle.spawn(async move {
                    let outcome = journal_owned.record(refreshed_record).await;
                    if outcome.is_err() {
                        tracing::error!(
                            cause = "refresh",
                            "visitor session record was not journaled"
                        );
                    }
                    let _ = result_tx.send(outcome.is_ok());
                    if committed_rx.await.is_err()
                        && journal_owned.record(cancel_end_record).await.is_err()
                    {
                        tracing::error!(
                            cause = "closed",
                            "visitor session record was not journaled"
                        );
                    }
                });
                let end_guard = RefreshEndGuard {
                    roster: self,
                    guard: Some(guard),
                    session: Some(existing),
                    committed_tx: Some(committed_tx),
                };
                match nessa_timer::clock::timeout(self.journal_wait, result_rx).await {
                    Ok(Ok(true)) => end_guard.disarm(),
                    Ok(Ok(false)) => {
                        let (existing, mut guard) = end_guard.disarm();
                        guard.sessions.insert(*slot, existing);
                        drop(guard);
                        return Err(VisitorAdmitError::Unavailable);
                    }
                    Ok(Err(_)) => {
                        tracing::error!(
                            cause = "refresh",
                            "visitor session journal task exited without reporting outcome"
                        );
                        drop(end_guard);
                        self.roster_gen.fetch_add(1, Ordering::AcqRel);
                        self.wake_sweep();
                        return Err(VisitorAdmitError::Unavailable);
                    }
                    Err(_) => {
                        tracing::error!(
                            cause = "refresh",
                            wait_ms =
                                u64::try_from(self.journal_wait.as_millis()).unwrap_or(u64::MAX),
                            "visitor session journal wait timed out; closing session and reconciling in background"
                        );
                        drop(end_guard);
                        self.roster_gen.fetch_add(1, Ordering::AcqRel);
                        self.wake_sweep();
                        return Err(VisitorAdmitError::Unavailable);
                    }
                }
            } else if journal.record(refreshed_record).await.is_err() {
                tracing::error!(
                    cause = "refresh",
                    "visitor session record was not journaled"
                );
                guard.sessions.insert(*slot, existing);
                drop(guard);
                return Err(VisitorAdmitError::Unavailable);
            } else {
                (existing, guard)
            }
        } else {
            (existing, guard)
        };

        guard.held = guard.held.keep(&claim);
        let updated = VisitorSession {
            slot: existing.slot,
            identity,
            claim,
            subject: existing.subject,
            dialed_revision: existing.dialed_revision,
            b_view_revision: view.revision().get(),
            end_slot: existing.end_slot,
            end_tx: existing.end_tx,
            end_rx: existing.end_rx,
        };
        guard.sessions.insert(*slot, updated.clone());
        self.sync_closures_locked(&guard);
        drop(guard);
        self.roster_gen.fetch_add(1, Ordering::AcqRel);
        self.wake_sweep();
        Ok(updated)
    }

    pub async fn release(
        &self,
        slot: &VisitorSlot,
        cause: SessionEnd,
        initiator: Option<PrincipalId>,
        rule: Option<&'static str>,
    ) -> Option<ReleasedVisitor> {
        let mut removed = {
            let mut guard = self.inner.lock().await;
            let removed = guard.sessions.remove(slot);
            if removed.is_some() {
                self.sync_closures_locked(&guard);
            }
            removed
        }?;
        if !removed.end_slot.end_once() {
            return None;
        }
        let _ = removed.end_tx.send(Some(cause));
        let mut released = ReleasedVisitor {
            session: removed,
            cause,
            initiator,
            rule,
            journaled: false,
        };
        released.journaled = self.journal_release(&released).await;
        Some(released)
    }

    pub async fn sweep(&self, b_sharing_out: bool) -> SweepResult {
        let mut released = Vec::new();
        let mut earliest_deadline: Option<u64> = None;

        {
            let mut guard = self.inner.lock().await;
            let now_ms = self.clock.unix_milliseconds();
            let view = self.view_cache.held();
            guard.held = guard.held.prune(now_ms);
            let slots: Vec<VisitorSlot> = guard.sessions.keys().copied().collect();
            for slot in slots {
                let Some(session) = guard.sessions.get(&slot).cloned() else {
                    continue;
                };
                let deny_code = match view.as_ref() {
                    None => Some("view_too_old".to_owned()),
                    Some(view) => {
                        let facts = self.call_facts_locked(
                            view,
                            &guard.held,
                            &session,
                            now_ms,
                            b_sharing_out,
                        );
                        match self.policy.evaluate_call(&facts) {
                            VisitorDecision::Allow => {
                                if is_visitor_past_age(
                                    now_ms,
                                    session.claim.until_ms,
                                    view.issued_at_ms(),
                                    view.max_age_ms(),
                                ) {
                                    Some("view_too_old".to_owned())
                                } else {
                                    None
                                }
                            }
                            VisitorDecision::Deny(code) => Some(code),
                        }
                    }
                };
                if let Some(code) = deny_code {
                    let cause = end_cause_for_rule(&code);
                    let static_code = static_rule_code(&code);
                    if let Some(mut removed) = guard.sessions.remove(&slot) {
                        if removed.end_slot.end_once() {
                            let _ = removed.end_tx.send(Some(cause));
                            released.push(ReleasedVisitor {
                                session: removed,
                                cause,
                                initiator: None,
                                rule: Some(static_code),
                                journaled: false,
                            });
                        }
                    }
                } else if let Some(view) = view.as_ref() {
                    let deadline = visitor_session_deadline_ms(
                        session.claim.until_ms,
                        view.issued_at_ms(),
                        view.max_age_ms(),
                    );
                    earliest_deadline = Some(match earliest_deadline {
                        Some(prev) => prev.min(deadline),
                        None => deadline,
                    });
                }
            }
            if !released.is_empty() {
                self.sync_closures_locked(&guard);
            }
        }

        for item in &mut released {
            item.journaled = self.journal_release(item).await;
        }

        SweepResult {
            released,
            next_deadline_ms: earliest_deadline,
        }
    }

    pub async fn check_call(
        &self,
        slot: &VisitorSlot,
        gate: &mut VisitorGate,
        method: impl Into<Option<&str>>,
        b_sharing_out: bool,
    ) -> Result<VisitorSession, String> {
        let method = method.into().map(str::to_owned);
        let (now_ms, gen_now, view, session, facts) = {
            let guard = self.inner.lock().await;
            let now_ms = self.clock.unix_milliseconds();
            let gen_now = self.combined_generation(b_sharing_out);
            let Some(session) = guard.sessions.get(slot).cloned() else {
                return Err("session_closed".to_owned());
            };
            if !session.end_slot.can_call() {
                return Err("session_closed".to_owned());
            }
            if gate.decide_fast_path(gen_now, now_ms) == GateFastPath::AllowCached {
                return Ok(session);
            }
            let view = self.view_cache.held();
            let facts = view
                .as_ref()
                .map(|v| self.call_facts_locked(v, &guard.held, &session, now_ms, b_sharing_out));
            (now_ms, gen_now, view, session, facts)
        };
        let visitor = session.identity.context().principal_id();
        let caller = method.as_ref().map(|_| visitor.clone());
        let _ = now_ms;

        let (Some(view), Some(facts)) = (view, facts) else {
            if gate.record_deny(gen_now) && self.journal.is_some() {
                let record = build_visitor_record(VisitorRecordInput {
                    event: SessionEvent::Denied,
                    session_id: session.identity.context().credential_id().as_str(),
                    credential: Some(session.identity.context().credential_id().clone()),
                    principal: Some(session.identity.context().principal_id().clone()),
                    organization: &self.organization,
                    initiator: caller.clone(),
                    method: method.clone(),
                    claim: &session.claim,
                    b_view_revision: 0,
                    subject: &session.subject,
                    dialed_revision: session.dialed_revision,
                    rule: Some("view_too_old"),
                });
                let _ = self.record_with_bounded_wait(record, "view_too_old").await;
            }
            let _ = self
                .release(slot, SessionEnd::ViewAged, None, Some("view_too_old"))
                .await;
            self.wake_sweep();
            return Err("view_too_old".to_owned());
        };
        match self.policy.evaluate_call(&facts) {
            VisitorDecision::Allow => {
                let until_ms = visitor_session_deadline_ms(
                    session.claim.until_ms,
                    view.issued_at_ms(),
                    view.max_age_ms(),
                );
                gate.record_allow(gen_now, until_ms);
                Ok(session)
            }
            VisitorDecision::Deny(code) => {
                let static_code = static_rule_code(&code);
                if gate.record_deny(gen_now) && self.journal.is_some() {
                    let record = build_visitor_record(VisitorRecordInput {
                        event: SessionEvent::Denied,
                        session_id: session.identity.context().credential_id().as_str(),
                        credential: Some(session.identity.context().credential_id().clone()),
                        principal: Some(session.identity.context().principal_id().clone()),
                        organization: &self.organization,
                        initiator: caller.clone(),
                        method: method.clone(),
                        claim: &session.claim,
                        b_view_revision: view.revision().get(),
                        subject: &session.subject,
                        dialed_revision: session.dialed_revision,
                        rule: Some(static_code),
                    });
                    let _ = self.record_with_bounded_wait(record, static_code).await;
                }
                let cause = end_cause_for_rule(&code);
                let _ = self.release(slot, cause, None, Some(static_code)).await;
                self.wake_sweep();
                Err(code)
            }
        }
    }

    pub async fn journal_forbidden_call(&self, admitted: &VisitorSession, method: &str) {
        if self.journal.is_none() {
            return;
        }
        let current = {
            let inner = self.inner.lock().await;
            inner.sessions.get(&admitted.slot).cloned()
        };
        let session = current.as_ref().unwrap_or(admitted);
        let b_view_rev = self
            .view_cache
            .held()
            .map_or(session.b_view_revision, |v| v.revision().get());
        let record = build_visitor_record(VisitorRecordInput {
            event: SessionEvent::Denied,
            session_id: session.identity.context().credential_id().as_str(),
            credential: Some(session.identity.context().credential_id().clone()),
            principal: Some(session.identity.context().principal_id().clone()),
            organization: &self.organization,
            initiator: Some(session.identity.context().principal_id().clone()),
            method: Some(method.to_owned()),
            claim: &session.claim,
            b_view_revision: b_view_rev,
            subject: &session.subject,
            dialed_revision: session.dialed_revision,
            rule: Some("forbidden"),
        });
        let _ = self.record_with_bounded_wait(record, "forbidden").await;
    }

    pub async fn slot_of(&self, credential: &CredentialId) -> Option<VisitorSlot> {
        let inner = self.inner.lock().await;
        let mut sessions = inner.sessions.values();
        sessions
            .find(|session| session.identity.context().credential_id() == credential)
            .map(|session| session.slot)
    }

    pub async fn live_count(&self) -> usize {
        self.inner.lock().await.sessions.len()
    }

    fn call_facts_locked(
        &self,
        view: &EnterpriseView,
        held: &HeldStatements,
        session: &VisitorSession,
        now_ms: u64,
        b_sharing_out: bool,
    ) -> VisitorCallFacts {
        let sibling = sibling_facts(view, &session.claim.signer, &session.claim.person, now_ms);
        let signer_entry = view.org(&session.claim.signer);
        let offer = self.offers.get(&session.subject);
        let groups = held
            .newest(&session.claim.signer, &session.claim.person)
            .map(|entry| entry.groups.as_slice())
            .unwrap_or(session.claim.groups.as_slice());
        VisitorCallFacts {
            same_enterprise: session.claim.enterprise == *view.enterprise(),
            signer_joined: sibling.signer_joined,
            active_member_of_signer: sibling.active_member_of_signer,
            current: statement_current(session.claim.issued_at_ms, session.claim.until_ms, now_ms)
                .is_ok(),
            view_fresh: fresh(view, now_ms),
            signer_sharing_in: signer_entry
                .is_some_and(|entry| entry.effective_policy.sharing_in == Sharing::On),
            sharing_out: b_sharing_out,
            offer_live: offer.is_some_and(|entry| entry.live),
            not_withdrawn_since_dial: offer
                .is_some_and(|entry| entry.mark < session.dialed_revision),
            subject_reaches: subject_reaches(
                &session.subject,
                &session.claim.signer,
                &session.claim.person,
                groups,
            ),
        }
    }

    async fn journal_release(&self, released: &ReleasedVisitor) -> bool {
        if self.journal.is_none() {
            return true;
        }
        let b_view_rev = self
            .view_cache
            .held()
            .map_or(released.session.b_view_revision, |v| v.revision().get());
        let record = build_visitor_record(VisitorRecordInput {
            event: SessionEvent::Ended(released.cause),
            session_id: released.session.identity.context().credential_id().as_str(),
            credential: Some(released.session.identity.context().credential_id().clone()),
            principal: Some(released.session.identity.context().principal_id().clone()),
            organization: &self.organization,
            initiator: released.initiator.clone(),
            method: None,
            claim: &released.session.claim,
            b_view_revision: b_view_rev,
            subject: &released.session.subject,
            dialed_revision: released.session.dialed_revision,
            rule: released.rule,
        });
        self.record_with_bounded_wait(record, released.cause.as_str())
            .await
    }

    async fn record_with_bounded_wait(&self, record: SessionRecord, cause: &'static str) -> bool {
        let Some(journal) = self.journal.as_ref() else {
            return true;
        };
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            let (result_tx, result_rx) = oneshot::channel();
            let journal_owned = journal.clone();
            handle.spawn(async move {
                let outcome = journal_owned.record(record).await;
                if outcome.is_err() {
                    tracing::error!(cause, "visitor session record was not journaled");
                }
                let _ = result_tx.send(outcome.is_ok());
            });
            match nessa_timer::clock::timeout(self.journal_wait, result_rx).await {
                Ok(Ok(true)) => true,
                Ok(Ok(false)) => false,
                Ok(Err(_)) => {
                    tracing::error!(
                        cause,
                        "visitor session journal task exited without reporting outcome"
                    );
                    false
                }
                Err(_) => {
                    tracing::error!(
                        cause,
                        wait_ms = u64::try_from(self.journal_wait.as_millis()).unwrap_or(u64::MAX),
                        "visitor session journal wait timed out; persistence continues in background"
                    );
                    false
                }
            }
        } else if journal.record(record).await.is_err() {
            tracing::error!(cause, "visitor session record was not journaled");
            false
        } else {
            true
        }
    }

    async fn journal_validation_refusal(&self, input: ValidationRefusalInput<'_>) {
        if self.journal.is_none() {
            return;
        }
        let statement = input.verified.statement();
        let (person, enterprise, statement_view_revision, registry_revision) = match statement
            .body()
        {
            nessa_auth::domain::org_statement::StatementBody::VisitorSession {
                person,
                enterprise,
                view_revision,
                registry_revision,
                ..
            } => (
                person.clone(),
                enterprise.clone(),
                *view_revision,
                *registry_revision,
            ),
            _ => {
                let fallback = input
                    .existing
                    .map(|s| s.identity.context().principal_id().clone())
                    .or_else(|| PrincipalId::new("unknown").ok())
                    .unwrap_or_else(|| PrincipalId::new("visitor").expect("static principal id"));
                (fallback, String::new(), 0, 0)
            }
        };
        let (session_id, credential, principal) = match input.existing {
            Some(existing) => (
                existing
                    .identity
                    .context()
                    .credential_id()
                    .as_str()
                    .to_owned(),
                Some(existing.identity.context().credential_id().clone()),
                Some(existing.identity.context().principal_id().clone()),
            ),
            None => (
                format!("{VISITOR_CREDENTIAL_PREFIX}{}", input.proved_key.hex()),
                None,
                None,
            ),
        };
        let record = SessionRecord {
            event: input.event,
            kind: SessionKind::Visitor,
            session: session_id,
            credential,
            principal: principal.clone(),
            organization: Some(self.organization.clone()),
            initiator: principal,
            method: input.method.map(str::to_owned),
            target: None,
            asked_by: None,
            guest: None,
            visitor: Some(VisitorRecordFacts {
                signer: statement.organization().clone(),
                person,
                window_key: *input.proved_key,
                enterprise,
                statement_view_revision,
                registry_revision,
                b_view_revision: input.b_view_revision,
                subject: format_subject(input.subject),
                dialed_revision: input.dialed_revision,
                rule: Some(input.rule),
                until_ms: statement.until_ms(),
            }),
            bridge: None,
            app: None,
        };
        let _ = self.record_with_bounded_wait(record, input.rule).await;
    }
}

struct RefreshEndGuard<'a> {
    roster: &'a VisitorRoster,
    guard: Option<tokio::sync::MutexGuard<'a, RosterInner>>,
    session: Option<VisitorSession>,
    committed_tx: Option<oneshot::Sender<()>>,
}

impl<'a> RefreshEndGuard<'a> {
    fn disarm(mut self) -> (VisitorSession, tokio::sync::MutexGuard<'a, RosterInner>) {
        if let Some(tx) = self.committed_tx.take() {
            let _ = tx.send(());
        }
        let session = self
            .session
            .take()
            .expect("refresh end guard disarmed with active session");
        let guard = self
            .guard
            .take()
            .expect("refresh end guard disarmed with active lock");
        (session, guard)
    }
}

impl Drop for RefreshEndGuard<'_> {
    fn drop(&mut self) {
        if let Some(mut session) = self.session.take() {
            if session.end_slot.end_once() {
                let _ = session.end_tx.send(Some(SessionEnd::Closed));
            }
            if let Some(guard) = self.guard.as_ref() {
                self.roster.sync_closures_locked(guard);
            }
        }
        drop(self.committed_tx.take());
    }
}

struct ValidationRefusalInput<'a> {
    event: SessionEvent,
    existing: Option<&'a VisitorSession>,
    method: Option<&'static str>,
    verified: &'a VerifiedStatement,
    proved_key: &'a DeviceKey,
    subject: &'a ShareSubject,
    dialed_revision: u64,
    b_view_revision: u64,
    rule: &'static str,
}

struct VisitorRecordInput<'a> {
    event: SessionEvent,
    session_id: &'a str,
    credential: Option<CredentialId>,
    principal: Option<PrincipalId>,
    organization: &'a OrganizationId,
    initiator: Option<PrincipalId>,
    method: Option<String>,
    claim: &'a VisitorClaim,
    b_view_revision: u64,
    subject: &'a ShareSubject,
    dialed_revision: u64,
    rule: Option<&'static str>,
}

fn build_visitor_record(input: VisitorRecordInput<'_>) -> SessionRecord {
    let person = PrincipalId::new(input.claim.person.as_str())
        .unwrap_or_else(|_| PrincipalId::new("unknown").expect("static principal is valid"));
    SessionRecord {
        event: input.event,
        kind: SessionKind::Visitor,
        session: input.session_id.to_owned(),
        credential: input.credential,
        principal: input.principal,
        organization: Some(input.organization.clone()),
        initiator: input.initiator,
        method: input.method,
        target: None,
        asked_by: None,
        guest: None,
        visitor: Some(VisitorRecordFacts {
            signer: input.claim.signer.clone(),
            person,
            window_key: input.claim.window_key,
            enterprise: input.claim.enterprise.as_str().to_owned(),
            statement_view_revision: input.claim.view_revision.get(),
            registry_revision: input.claim.registry_revision,
            b_view_revision: input.b_view_revision,
            subject: format_subject(input.subject),
            dialed_revision: input.dialed_revision,
            rule: input.rule,
            until_ms: input.claim.until_ms,
        }),
        bridge: None,
        app: None,
    }
}

fn format_subject(subject: &ShareSubject) -> String {
    match subject {
        ShareSubject::Person(person) => format!("person:{}", person.as_str()),
        ShareSubject::Team {
            organization,
            group,
        } => format!("team:{}/{}", organization.as_str(), group.as_str()),
    }
}

fn end_cause_for_rule(rule: &str) -> SessionEnd {
    match rule {
        "expired" => SessionEnd::Expired,
        "view_too_old" => SessionEnd::ViewAged,
        "no_offer" | "withdrawn_since_dial" => SessionEnd::OfferWithdrawn,
        "not_sibling" | "other_enterprise" | "not_member_of_signer" => SessionEnd::HomeLeft,
        "signer_sharing_in_off" | "sharing_out_off" => SessionEnd::SharingOff,
        "subject_not_reaching" => SessionEnd::SubjectGone,
        _ => SessionEnd::Closed,
    }
}

fn static_rule_code(code: &str) -> &'static str {
    match code {
        "other_enterprise" => "other_enterprise",
        "not_sibling" => "not_sibling",
        "not_member_of_signer" => "not_member_of_signer",
        "not_toward_here" => "not_toward_here",
        "expired" => "expired",
        "view_too_old" => "view_too_old",
        "signer_sharing_in_off" => "signer_sharing_in_off",
        "sharing_out_off" => "sharing_out_off",
        "no_offer" => "no_offer",
        "withdrawn_since_dial" => "withdrawn_since_dial",
        "dial_ahead" => "dial_ahead",
        "subject_not_reaching" => "subject_not_reaching",
        "older_statement" => "older_statement",
        "roster_warming" => "roster_warming",
        "other_key" => "other_key",
        "other_person" => "other_person",
        "not_newer_in_window" => "not_newer_in_window",
        "not_person_session" => "not_person_session",
        "grant_missing" => "grant_missing",
        "target_not_joined" => "target_not_joined",
        "not_active_member" => "not_active_member",
        "sharing_in_off" => "sharing_in_off",
        "target_has_no_origin" => "target_has_no_origin",
        _ => "denied",
    }
}

pub async fn run_age_timer<F, Fut>(
    roster: Arc<VisitorRoster>,
    view_cache: Arc<ViewCache>,
    clock: Arc<dyn Clock>,
    sharing_out: F,
) where
    F: Fn() -> Fut + Send + Sync,
    Fut: std::future::Future<Output = bool> + Send,
{
    let mut wake_rx = roster.subscribe_wake();
    let mut view_rx = view_cache.subscribe_views();
    let mut offer_rx = roster.offers.subscribe();
    roster.mark_started().await;
    loop {
        let b_sharing_out = sharing_out().await;
        let result = roster.sweep(b_sharing_out).await;
        let now_ms = clock.unix_milliseconds();
        let sleep_dur = result.next_deadline_ms.map(|deadline| {
            let remaining = deadline.saturating_sub(now_ms);
            std::time::Duration::from_millis(remaining.max(1))
        });
        match sleep_dur {
            Some(dur) => {
                tokio::select! {
                    _ = nessa_timer::clock::sleep(dur) => {}
                    changed = wake_rx.changed() => {
                        if changed.is_err() {
                            break;
                        }
                    }
                    changed = view_rx.changed() => {
                        if changed.is_err() {
                            break;
                        }
                    }
                    changed = offer_rx.changed() => {
                        if changed.is_err() {
                            break;
                        }
                    }
                }
            }
            None => {
                tokio::select! {
                    changed = wake_rx.changed() => {
                        if changed.is_err() {
                            break;
                        }
                    }
                    changed = view_rx.changed() => {
                        if changed.is_err() {
                            break;
                        }
                    }
                    changed = offer_rx.changed() => {
                        if changed.is_err() {
                            break;
                        }
                    }
                }
            }
        }
    }
}

pub async fn sharing_out_now(linked: &LinkedOrganization) -> bool {
    if let Ok(snapshot) = linked.registry.snapshot(linked.link.organization()).await {
        if let Some(rule) = snapshot.rule {
            return rule.sharing_out;
        }
    }
    linked
        .link
        .cache()
        .held()
        .is_some_and(|view| view.policy().sharing_out == Sharing::On)
}

impl VisitorRoster {
    fn sync_closures_locked(&self, guard: &RosterInner) {
        let mut next: BTreeMap<PrincipalId, VisitorClosureSnapshot> = BTreeMap::new();
        for session in guard.sessions.values() {
            if !session.end_slot.can_call() {
                continue;
            }
            let principal = session.identity.context().principal_id().clone();
            let raw_groups = guard
                .held
                .newest(&session.claim.signer, &session.claim.person)
                .map(|held| held.groups.as_slice())
                .unwrap_or(session.claim.groups.as_slice());
            let groups: Vec<nessa_auth::domain::GroupId> = raw_groups
                .iter()
                .filter_map(|g| {
                    nessa_auth::domain::org_statement::org_qualified(
                        &session.claim.signer,
                        g.as_str(),
                    )
                    .and_then(|q| nessa_auth::domain::GroupId::new(q).ok())
                })
                .collect();
            let entry = VisitorClosureSnapshot {
                revision: session.claim.registry_revision,
                until_ms: session.claim.until_ms,
                groups,
            };
            match next.get_mut(&principal) {
                Some(existing) => {
                    if entry.until_ms > existing.until_ms {
                        existing.until_ms = entry.until_ms;
                    }
                    if entry.revision >= existing.revision {
                        existing.revision = entry.revision;
                        existing.groups = entry.groups;
                    }
                }
                None => {
                    next.insert(principal, entry);
                }
            }
        }
        let mut closures = self.closures.write().unwrap_or_else(|e| e.into_inner());
        *closures = next;
    }

    pub fn visitor_closure(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
    ) -> Option<
        Result<
            nessa_auth::application::group_admin::GroupClosure,
            nessa_auth::application::ports::AccessError,
        >,
    > {
        if organization != &self.organization {
            return None;
        }
        let now = self.clock.unix_milliseconds();
        let closures = self.closures.read().unwrap_or_else(|e| e.into_inner());
        let snap = closures.get(principal)?;
        if now >= snap.until_ms {
            return Some(Err(
                nessa_auth::application::ports::AccessError::InactiveMembership,
            ));
        }
        Some(Ok(nessa_auth::application::group_admin::GroupClosure {
            revision: snap.revision,
            groups: snap.groups.clone(),
            stands_for: None,
        }))
    }
}

pub struct VisitorGroupClosures {
    inner: Arc<dyn nessa_auth::application::group_admin::GroupClosureReader>,
    roster: std::sync::OnceLock<Arc<VisitorRoster>>,
}

impl VisitorGroupClosures {
    pub fn new(inner: Arc<dyn nessa_auth::application::group_admin::GroupClosureReader>) -> Self {
        Self {
            inner,
            roster: std::sync::OnceLock::new(),
        }
    }

    pub fn attach(&self, roster: Arc<VisitorRoster>) {
        let _ = self.roster.set(roster);
    }
}

impl nessa_auth::application::group_admin::GroupClosureReader for VisitorGroupClosures {
    fn closure(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
    ) -> Result<
        nessa_auth::application::group_admin::GroupClosure,
        nessa_auth::application::ports::AccessError,
    > {
        if nessa_auth::domain::org_statement::is_org_qualified(principal.as_str()) {
            if let Some(roster) = self.roster.get() {
                if let Some(result) = roster.visitor_closure(organization, principal) {
                    return result;
                }
            }
        }
        self.inner.closure(organization, principal)
    }
}
