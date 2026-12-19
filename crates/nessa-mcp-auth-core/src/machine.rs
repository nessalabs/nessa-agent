//! The authorization chart for one server. Values are replaced, not mutated.
use std::borrow::Borrow;

/// How long a browser attempt stays acceptable, from the moment it is bound.
pub const CONSENT_DEADLINE_MS: u64 = 10 * 60 * 1000;

/// Whether the current generation may be sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum TokenAvailability {
    /// A stored token may be sent until it expires or is rejected.
    Usable,
    /// No token of this generation may be sent.
    Unavailable,
}

/// Whether a refresh of the current generation is in flight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum RefreshActivity {
    Idle,
    Refreshing,
}

/// What an incomplete authorization still owes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Obligation {
    /// The token request was sent and its answer was not retained.
    ExchangeUnknown,
    /// A candidate may have been written; the store did not say.
    StoreUnknown,
    /// The secret is stored and the outcome record is not acknowledged.
    EvidencePending,
    /// A refresh was sent and may have rotated the secret.
    RefreshUnknown,
}

/// Why admission was sealed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum RevokeCause {
    Revoke,
    Removed,
    ResourceChanged,
    InvalidGrant,
}

/// What the authorization server did with a revocation request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum RemoteObservation {
    /// A 2xx from an advertised revocation endpoint.
    Acknowledged,
    /// The metadata advertised no revocation endpoint.
    Unsupported,
    /// The endpoint was missing its answer, or the call failed.
    Unconfirmed,
}

/// Whether a private write was confirmed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Publication {
    Acknowledged,
    /// The store refused before a write.
    Refused,
    /// The store did not say whether the write landed.
    Unknown,
}

/// Whether private material is gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Deletion {
    Deleted,
    Failed,
    Unknown,
}

/// What revoke still has to show before consent can start again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Settlement {
    pub local_drained: bool,
    pub secret_deleted: bool,
    pub remote: Option<RemoteObservation>,
    pub evidence_acked: bool,
}

impl Settlement {
    fn empty() -> Self {
        Self {
            local_drained: false,
            secret_deleted: false,
            remote: None,
            evidence_acked: false,
        }
    }

    pub fn settled(self) -> bool {
        self.local_drained && self.secret_deleted && self.remote.is_some() && self.evidence_acked
    }
}

/// The browser attempt bound to one authorize.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct AttemptCore<Text = String> {
    pub id: u64,
    pub state: Text,
    pub deadline_ms: u64,
    pub consumed: bool,
}

pub type Attempt = AttemptCore<String>;

/// Where this server's authorization is.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Phase {
    /// The probe found no authentication requirement.
    Unauthenticated,
    ConsentNeeded,
    Discovering {
        attempt: u64,
    },
    PendingConsent {
        attempt: u64,
    },
    Exchanging {
        attempt: u64,
    },
    Ready {
        availability: TokenAvailability,
        refresh: RefreshActivity,
        scope_required: bool,
    },
    AuthorizationIncomplete {
        obligation: Obligation,
    },
    Revoking {
        cause: RevokeCause,
        settlement: Settlement,
    },
    RevocationIncomplete {
        cause: RevokeCause,
        settlement: Settlement,
    },
}

/// One server's non-secret authorization facts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerAuthCore<ServerId, Text = String, Scopes = Vec<Text>> {
    pub server: ServerId,
    pub name: Text,
    pub resource: Text,
    pub phase: Phase,
    pub generation: u64,
    pub issuer: Option<Text>,
    pub client_id: Option<Text>,
    pub scopes: Scopes,
    pub expires_at_ms: Option<u64>,
    pub secret_present: bool,
    pub candidate_retained: bool,
    pub refresh_dispatched: bool,
    pub dispatch_fenced: bool,
    pub attempt: Option<AttemptCore<Text>>,
    pub next_attempt: u64,
    pub pkce_s256: bool,
    pub registration_offered: bool,
    pub revocation_offered: bool,
    pub token_endpoint: Option<Text>,
    pub revocation_endpoint: Option<Text>,
    pub authorization_endpoint: Option<Text>,
    pub acknowledged_domains: Option<Text>,
}

impl<ServerId, Text, Scopes: Default> ServerAuthCore<ServerId, Text, Scopes> {
    /// A server with no authorization yet. Its resource is the stored URL.
    pub fn consent_needed(
        server: ServerId,
        name: impl Into<Text>,
        resource: impl Into<Text>,
    ) -> Self {
        Self {
            server,
            name: name.into(),
            resource: resource.into(),
            phase: Phase::ConsentNeeded,
            generation: 0,
            issuer: None,
            client_id: None,
            scopes: Scopes::default(),
            expires_at_ms: None,
            secret_present: false,
            candidate_retained: false,
            refresh_dispatched: false,
            dispatch_fenced: false,
            attempt: None,
            next_attempt: 1,
            pkce_s256: false,
            registration_offered: false,
            revocation_offered: false,
            token_endpoint: None,
            revocation_endpoint: None,
            authorization_endpoint: None,
            acknowledged_domains: None,
        }
    }
}

impl<ServerId, Text, Scopes> ServerAuthCore<ServerId, Text, Scopes> {
    /// What a bearer call may do with this record against `resource` at `now_ms`.
    pub fn admission<R>(&self, now_ms: u64, resource: &R) -> Admission
    where
        Text: Borrow<R>,
        R: PartialEq + ?Sized,
    {
        if matches!(self.phase, Phase::Unauthenticated) {
            return Admission::NoneRequired;
        }
        if self.dispatch_fenced || resource != self.resource.borrow() {
            return Admission::Unauthorized;
        }
        match self.phase {
            Phase::Ready {
                availability: TokenAvailability::Usable,
                refresh: RefreshActivity::Idle,
                scope_required: false,
            } if self.secret_present && !expired(self.expires_at_ms, now_ms) => Admission::Bearer {
                generation: self.generation,
            },
            Phase::Ready {
                scope_required: true,
                ..
            } => Admission::InsufficientScope,
            Phase::Ready { .. } => Admission::NeedsRefresh,
            _ => Admission::Unauthorized,
        }
    }

    /// The exchange that produced a token reply is still the one in this record.
    pub fn exchange_reply_current<R>(&self, attempt: u64, resource: &R) -> bool
    where
        Text: Borrow<R>,
        R: PartialEq + ?Sized,
    {
        matches!(self.phase, Phase::Exchanging { attempt: current } if current == attempt)
            && self.resource.borrow() == resource
    }

    /// The refresh that produced a token reply is still the one in this record.
    pub fn refresh_reply_current<R>(&self, generation: u64, resource: &R) -> bool
    where
        Text: Borrow<R>,
        R: PartialEq + ?Sized,
    {
        matches!(
            self.phase,
            Phase::Ready {
                refresh: RefreshActivity::Refreshing,
                ..
            }
        ) && self.generation == generation
            && self.resource.borrow() == resource
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct StepEffects {
    items: [Option<Effect>; 5],
    len: usize,
}

impl StepEffects {
    const fn empty() -> Self {
        Self {
            items: [None; 5],
            len: 0,
        }
    }

    const fn one(a: Effect) -> Self {
        Self {
            items: [Some(a), None, None, None, None],
            len: 1,
        }
    }

    const fn two(a: Effect, b: Effect) -> Self {
        Self {
            items: [Some(a), Some(b), None, None, None],
            len: 2,
        }
    }

    const fn three(a: Effect, b: Effect, c: Effect) -> Self {
        Self {
            items: [Some(a), Some(b), Some(c), None, None],
            len: 3,
        }
    }

    const fn four(a: Effect, b: Effect, c: Effect, d: Effect) -> Self {
        Self {
            items: [Some(a), Some(b), Some(c), Some(d), None],
            len: 4,
        }
    }

    const fn five(a: Effect, b: Effect, c: Effect, d: Effect, e: Effect) -> Self {
        Self {
            items: [Some(a), Some(b), Some(c), Some(d), Some(e)],
            len: 5,
        }
    }

    #[cfg(kani)]
    pub(crate) const fn is_empty(&self) -> bool {
        self.len == 0
    }

    fn into_vec(self) -> Vec<Effect> {
        let mut out = Vec::with_capacity(self.len);
        for item in self.items.into_iter().take(self.len).flatten() {
            out.push(item);
        }
        out
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StepResult<ServerId, Text = String, Scopes = Vec<Text>> {
    pub(crate) auth: ServerAuthCore<ServerId, Text, Scopes>,
    pub(crate) effects: StepEffects,
    pub(crate) refusal: Option<Refusal>,
}

impl<ServerId: Clone, Text: Clone + PartialEq, Scopes: Clone>
    ServerAuthCore<ServerId, Text, Scopes>
{
    /// The next value after `command`, and the effects that follow it.
    pub fn step(&self, command: CommandCore<Text, Scopes>) -> DecisionCore<ServerId, Text, Scopes> {
        let result = self.step_core(command);
        DecisionCore {
            auth: result.auth,
            effects: result.effects.into_vec(),
            refusal: result.refusal,
        }
    }

    pub(crate) fn step_core(
        &self,
        command: CommandCore<Text, Scopes>,
    ) -> StepResult<ServerId, Text, Scopes> {
        match command {
            CommandCore::Authorize { store_available } => self.authorize(store_available),
            CommandCore::ProbedNoAuth => self.no_auth(),
            CommandCore::DiscoveryAccepted(accepted) => self.discovery_accepted(accepted),
            CommandCore::DiscoveryFailed {
                unsupported_registration,
            } => self.discovery_failed(unsupported_registration),
            CommandCore::Registered { client_id } => self.registered(client_id),
            CommandCore::ConsentReady { state, deadline_ms } => {
                self.consent_ready(state, deadline_ms)
            }
            CommandCore::Callback {
                state,
                now_ms,
                denied,
                resource,
            } => self.callback(&state, now_ms, denied, &resource),
            CommandCore::ExchangeRefused => self.exchange_refused(),
            CommandCore::ExchangeUncertain => self.exchange_uncertain(),
            CommandCore::SecretPublication {
                publication,
                generation,
                expires_at_ms,
                attempt,
                resource,
            } => {
                self.secret_publication(publication, generation, expires_at_ms, attempt, &resource)
            }
            CommandCore::Evidence { acked } => self.evidence(acked),
            CommandCore::RefreshRequested { now_ms, rejected } => {
                self.refresh_requested(now_ms, rejected)
            }
            CommandCore::RefreshNotDispatched => self.refresh_not_dispatched(),
            CommandCore::RefreshLost => self.refresh_lost(),
            CommandCore::RefreshPublication {
                from_generation,
                publication,
                expires_at_ms,
                resource,
            } => self.refresh_publication(from_generation, publication, expires_at_ms, &resource),
            CommandCore::InvalidGrant => self.begin_revoke(RevokeCause::InvalidGrant),
            CommandCore::InsufficientScope => self.insufficient_scope(),
            CommandCore::Revoke => self.begin_revoke(RevokeCause::Revoke),
            CommandCore::ResourceChanged { url: _ } => {
                self.begin_revoke(RevokeCause::ResourceChanged)
            }
            CommandCore::Removed => self.begin_revoke(RevokeCause::Removed),
            CommandCore::RemoteObserved(observation) => self.remote_observed(observation),
            CommandCore::SecretDeletion { deletion } => self.secret_deletion(deletion),
            CommandCore::LocalDrained => self.local_drained(),
            CommandCore::AcknowledgeDomains { digest } => self.acknowledge_domains(digest),
            CommandCore::Restart {
                now_ms,
                secret_present,
                resource_now,
            } => self.restart(now_ms, secret_present, resource_now),
        }
    }

    fn authorize(&self, store_available: bool) -> StepResult<ServerId, Text, Scopes> {
        if !store_available {
            return self.same(Refusal::StoreUnavailable);
        }
        if matches!(self.phase, Phase::AuthorizationIncomplete { .. }) {
            return self.same(Refusal::ReconciliationRequired);
        }
        if matches!(
            self.phase,
            Phase::Revoking { .. } | Phase::RevocationIncomplete { .. } | Phase::Exchanging { .. }
        ) {
            return self.same(Refusal::Busy);
        }
        if let Phase::Ready {
            availability: TokenAvailability::Usable,
            scope_required: false,
            refresh: RefreshActivity::Idle,
        } = self.phase
        {
            if self.secret_present && !self.dispatch_fenced {
                return self.same(Refusal::AlreadyReady);
            }
        }
        let Some(following) = self.next_attempt.checked_add(1) else {
            return self.same(Refusal::Busy);
        };
        let mut next = self.clone();
        let attempt = next.next_attempt;
        next.next_attempt = following;
        next.attempt = None;
        next.phase = Phase::Discovering { attempt };
        next.dispatch_fenced = false;
        StepResult {
            auth: next,
            effects: StepEffects::three(
                Effect::AbandonAttempt,
                Effect::RecordIntent {
                    action: "authorize",
                },
                Effect::Discover,
            ),
            refusal: None,
        }
    }

    fn no_auth(&self) -> StepResult<ServerId, Text, Scopes> {
        if !matches!(self.phase, Phase::Discovering { .. }) {
            return self.same(Refusal::Stale);
        }
        let mut next = self.clone();
        next.phase = Phase::Unauthenticated;
        next.attempt = None;
        StepResult {
            auth: next,
            effects: StepEffects::one(Effect::RecordOutcome {
                action: "authorize",
            }),
            refusal: None,
        }
    }

    fn discovery_accepted(
        &self,
        accepted: AcceptedDiscoveryCore<Text, Scopes>,
    ) -> StepResult<ServerId, Text, Scopes> {
        let Phase::Discovering { .. } = self.phase else {
            return self.same(Refusal::Stale);
        };
        if !accepted.pkce_s256 || !accepted.resource_matches || !accepted.issuer_matches {
            return self.back_to_consent(Refusal::BindingRejected);
        }
        if !accepted.registration_offered {
            return self.back_to_consent(Refusal::RegistrationUnsupported);
        }
        let mut next = self.clone();
        next.issuer = Some(accepted.issuer);
        next.scopes = accepted.scopes;
        next.pkce_s256 = true;
        next.registration_offered = true;
        next.revocation_offered = accepted.revocation_offered;
        StepResult {
            auth: next,
            effects: StepEffects::one(Effect::Register),
            refusal: None,
        }
    }

    fn discovery_failed(
        &self,
        unsupported_registration: bool,
    ) -> StepResult<ServerId, Text, Scopes> {
        if !matches!(self.phase, Phase::Discovering { .. }) {
            return self.same(Refusal::Stale);
        }
        self.back_to_consent(if unsupported_registration {
            Refusal::RegistrationUnsupported
        } else {
            Refusal::DiscoveryFailed
        })
    }

    fn registered(&self, client_id: Text) -> StepResult<ServerId, Text, Scopes> {
        if !matches!(self.phase, Phase::Discovering { .. }) {
            return self.same(Refusal::Stale);
        }
        let mut next = self.clone();
        next.client_id = Some(client_id);
        StepResult {
            auth: next,
            effects: StepEffects::one(Effect::PrepareConsent),
            refusal: None,
        }
    }

    fn consent_ready(&self, state: Text, deadline_ms: u64) -> StepResult<ServerId, Text, Scopes> {
        let Phase::Discovering { attempt } = self.phase else {
            return self.same(Refusal::Stale);
        };
        let mut next = self.clone();
        next.attempt = Some(AttemptCore {
            id: attempt,
            state,
            deadline_ms,
            consumed: false,
        });
        next.phase = Phase::PendingConsent { attempt };
        StepResult {
            auth: next,
            effects: StepEffects::one(Effect::RecordOutcome {
                action: "authorize",
            }),
            refusal: None,
        }
    }

    fn callback(
        &self,
        state: &Text,
        now_ms: u64,
        denied: bool,
        resource: &Text,
    ) -> StepResult<ServerId, Text, Scopes> {
        let Phase::PendingConsent { attempt } = self.phase else {
            return self.same(Refusal::StaleCallback);
        };
        let Some(current) = &self.attempt else {
            return self.same(Refusal::StaleCallback);
        };
        if current.consumed
            || current.id != attempt
            || current.state != *state
            || self.resource != *resource
        {
            return self.same(Refusal::StaleCallback);
        }
        if now_ms > current.deadline_ms {
            return self.back_to_consent(Refusal::Expired);
        }
        if denied {
            return self.back_to_consent(Refusal::Denied);
        }
        let mut next = self.clone();
        if let Some(attempt) = next.attempt.as_mut() {
            attempt.consumed = true;
        }
        next.phase = Phase::Exchanging { attempt };
        StepResult {
            auth: next,
            effects: StepEffects::two(
                Effect::RecordIntent { action: "exchange" },
                Effect::Exchange,
            ),
            refusal: None,
        }
    }

    fn exchange_refused(&self) -> StepResult<ServerId, Text, Scopes> {
        if !matches!(self.phase, Phase::Exchanging { .. }) {
            return self.same(Refusal::Stale);
        }
        let mut next = self.back_to_consent(Refusal::ExchangeRefused);
        next.auth.candidate_retained = false;
        next
    }

    fn exchange_uncertain(&self) -> StepResult<ServerId, Text, Scopes> {
        if !matches!(self.phase, Phase::Exchanging { .. }) {
            return self.same(Refusal::Stale);
        }
        self.incomplete(Obligation::ExchangeUnknown)
    }

    fn secret_publication(
        &self,
        publication: Publication,
        generation: u64,
        expires_at_ms: Option<u64>,
        attempt: u64,
        resource: &Text,
    ) -> StepResult<ServerId, Text, Scopes> {
        if !self.exchange_reply_current(attempt, resource) || generation < self.generation {
            return self.stale_publication();
        }
        self.note_publication(publication, generation, expires_at_ms)
    }

    fn note_publication(
        &self,
        publication: Publication,
        generation: u64,
        expires_at_ms: Option<u64>,
    ) -> StepResult<ServerId, Text, Scopes> {
        let exchanging = matches!(self.phase, Phase::Exchanging { .. });
        match publication {
            Publication::Refused if exchanging && !self.candidate_retained => {
                self.back_to_consent(Refusal::StoreRefused)
            }
            Publication::Refused => self.incomplete(Obligation::StoreUnknown),
            Publication::Unknown => self.incomplete(Obligation::StoreUnknown),
            Publication::Acknowledged => {
                let mut next = self.clone();
                next.secret_present = true;
                next.candidate_retained = true;
                next.generation = generation;
                next.expires_at_ms = expires_at_ms;
                next.refresh_dispatched = false;
                if exchanging {
                    next.phase = Phase::Exchanging {
                        attempt: match self.phase {
                            Phase::Exchanging { attempt } => attempt,
                            _ => 0,
                        },
                    };
                }
                StepResult {
                    auth: next,
                    effects: StepEffects::one(Effect::RecordOutcome { action: "store" }),
                    refusal: None,
                }
            }
        }
    }

    fn evidence(&self, acked: bool) -> StepResult<ServerId, Text, Scopes> {
        if let Phase::Revoking {
            cause,
            mut settlement,
        } = self.phase
        {
            if !acked {
                return self.incomplete_revoke(cause, settlement);
            }
            settlement.evidence_acked = true;
            return self.settle(cause, settlement, true);
        }
        if !acked {
            if self.candidate_retained || self.secret_present {
                return self.incomplete(Obligation::EvidencePending);
            }
            return self.same(Refusal::AuditUnavailable);
        }
        if self.secret_present
            && matches!(
                self.phase,
                Phase::Exchanging { .. }
                    | Phase::Ready {
                        refresh: RefreshActivity::Refreshing,
                        ..
                    }
            )
        {
            let mut next = self.clone();
            next.phase = Phase::Ready {
                availability: TokenAvailability::Usable,
                refresh: RefreshActivity::Idle,
                scope_required: false,
            };
            next.dispatch_fenced = false;
            next.candidate_retained = false;
            next.attempt = None;
            return StepResult {
                auth: next,
                effects: StepEffects::empty(),
                refusal: None,
            };
        }
        self.same(Refusal::Stale)
    }

    fn refresh_requested(&self, now_ms: u64, rejected: bool) -> StepResult<ServerId, Text, Scopes> {
        match self.phase {
            Phase::Ready {
                refresh: RefreshActivity::Refreshing,
                ..
            } => self.same(Refusal::JoinRefresh),
            Phase::Ready {
                refresh: RefreshActivity::Idle,
                scope_required: false,
                ..
            } if self.secret_present && !self.dispatch_fenced => {
                let mut next = self.clone();
                next.phase = Phase::Ready {
                    availability: if rejected || expired(self.expires_at_ms, now_ms) {
                        TokenAvailability::Unavailable
                    } else {
                        TokenAvailability::Usable
                    },
                    refresh: RefreshActivity::Refreshing,
                    scope_required: false,
                };
                next.refresh_dispatched = false;
                StepResult {
                    auth: next,
                    effects: StepEffects::two(
                        Effect::RecordIntent { action: "refresh" },
                        Effect::Refresh {
                            generation: self.generation,
                        },
                    ),
                    refusal: None,
                }
            }
            _ => self.same(Refusal::Unauthorized),
        }
    }

    fn refresh_not_dispatched(&self) -> StepResult<ServerId, Text, Scopes> {
        let Phase::Ready {
            availability,
            refresh: RefreshActivity::Refreshing,
            scope_required,
        } = self.phase
        else {
            return self.same(Refusal::Stale);
        };
        if self.refresh_dispatched {
            return self.refresh_lost();
        }
        let mut next = self.clone();
        next.phase = Phase::Ready {
            availability,
            refresh: RefreshActivity::Idle,
            scope_required,
        };
        StepResult {
            auth: next,
            effects: StepEffects::empty(),
            refusal: None,
        }
    }

    fn refresh_lost(&self) -> StepResult<ServerId, Text, Scopes> {
        if !matches!(
            self.phase,
            Phase::Ready {
                refresh: RefreshActivity::Refreshing,
                ..
            }
        ) {
            return self.same(Refusal::Stale);
        }
        self.incomplete(Obligation::RefreshUnknown)
    }

    fn refresh_publication(
        &self,
        from_generation: u64,
        publication: Publication,
        expires_at_ms: Option<u64>,
        resource: &Text,
    ) -> StepResult<ServerId, Text, Scopes> {
        if !self.refresh_reply_current(from_generation, resource) {
            return self.stale_publication();
        }
        let Some(next_generation) = self.generation.checked_add(1) else {
            return self.incomplete(Obligation::StoreUnknown);
        };
        self.note_publication(publication, next_generation, expires_at_ms)
    }

    /// A reply whose attempt or resource is no longer current. A live exchange
    /// or refresh owns the secret; deleting it would drop that replacement.
    fn stale_publication(&self) -> StepResult<ServerId, Text, Scopes> {
        let replacement_owns_secret = matches!(
            self.phase,
            Phase::Exchanging { .. }
                | Phase::Ready {
                    refresh: RefreshActivity::Refreshing,
                    ..
                }
        );
        StepResult {
            auth: self.clone(),
            effects: if replacement_owns_secret {
                StepEffects::empty()
            } else {
                StepEffects::one(Effect::DeleteCandidate)
            },
            refusal: Some(Refusal::Stale),
        }
    }

    fn insufficient_scope(&self) -> StepResult<ServerId, Text, Scopes> {
        let Phase::Ready { refresh, .. } = self.phase else {
            return self.same(Refusal::Stale);
        };
        let mut next = self.clone();
        next.phase = Phase::Ready {
            availability: TokenAvailability::Unavailable,
            refresh,
            scope_required: true,
        };
        StepResult {
            auth: next,
            effects: StepEffects::one(Effect::RecordOutcome { action: "scope" }),
            refusal: None,
        }
    }

    fn begin_revoke(&self, cause: RevokeCause) -> StepResult<ServerId, Text, Scopes> {
        match self.phase {
            Phase::Revoking { .. } => self.same(Refusal::JoinRevoke),
            Phase::RevocationIncomplete { cause, settlement } => {
                self.settle(cause, settlement, false)
            }
            _ => {
                let mut next = self.clone();
                next.dispatch_fenced = true;
                next.attempt = None;
                next.refresh_dispatched = false;
                next.phase = Phase::Revoking {
                    cause,
                    settlement: Settlement::empty(),
                };
                StepResult {
                    auth: next,
                    effects: StepEffects::five(
                        Effect::AbandonAttempt,
                        Effect::RecordIntent { action: "revoke" },
                        Effect::DrainSessions,
                        Effect::RevokeRemote,
                        Effect::DeleteSecret,
                    ),
                    refusal: None,
                }
            }
        }
    }

    fn remote_observed(
        &self,
        observation: RemoteObservation,
    ) -> StepResult<ServerId, Text, Scopes> {
        match self.phase {
            Phase::Revoking {
                cause,
                mut settlement,
            } => {
                settlement.remote = Some(observation);
                self.settle(cause, settlement, true)
            }
            _ => self.same(Refusal::Stale),
        }
    }

    fn secret_deletion(&self, deletion: Deletion) -> StepResult<ServerId, Text, Scopes> {
        let Phase::Revoking {
            cause,
            mut settlement,
        } = self.phase
        else {
            return self.same(Refusal::Stale);
        };
        match deletion {
            Deletion::Deleted => {
                settlement.secret_deleted = true;
                let mut decided = self.settle(cause, settlement, true);
                decided.auth.secret_present = false;
                decided.auth.candidate_retained = false;
                decided
            }
            Deletion::Failed | Deletion::Unknown => {
                settlement.secret_deleted = false;
                self.incomplete_revoke(cause, settlement)
            }
        }
    }

    fn local_drained(&self) -> StepResult<ServerId, Text, Scopes> {
        let Phase::Revoking {
            cause,
            mut settlement,
        } = self.phase
        else {
            return self.same(Refusal::Stale);
        };
        settlement.local_drained = true;
        self.settle(cause, settlement, true)
    }

    fn acknowledge_domains(&self, digest: Text) -> StepResult<ServerId, Text, Scopes> {
        let mut next = self.clone();
        next.acknowledged_domains = Some(digest);
        StepResult {
            auth: next,
            effects: StepEffects::one(Effect::RecordOutcome { action: "domains" }),
            refusal: None,
        }
    }

    fn restart(
        &self,
        now_ms: u64,
        secret_present: bool,
        resource_now: Option<Text>,
    ) -> StepResult<ServerId, Text, Scopes> {
        let mut next = self.clone();
        next.secret_present = secret_present;
        match self.phase {
            Phase::Discovering { .. } | Phase::PendingConsent { .. } => {
                next.phase = Phase::ConsentNeeded;
                next.attempt = None;
            }
            Phase::Exchanging { .. } => {
                next.phase = Phase::AuthorizationIncomplete {
                    obligation: Obligation::ExchangeUnknown,
                };
                next.dispatch_fenced = true;
                next.candidate_retained = true;
            }
            Phase::Ready { .. } if self.refresh_dispatched => {
                next.phase = Phase::AuthorizationIncomplete {
                    obligation: Obligation::RefreshUnknown,
                };
                next.dispatch_fenced = true;
                next.candidate_retained = true;
            }
            Phase::Ready {
                refresh: RefreshActivity::Refreshing,
                scope_required,
                ..
            } => {
                next.phase = Phase::Ready {
                    availability: TokenAvailability::Unavailable,
                    refresh: RefreshActivity::Idle,
                    scope_required,
                };
            }
            Phase::Ready { scope_required, .. } => {
                let matches_resource = resource_now.as_ref() == Some(&self.resource);
                if !matches_resource || !secret_present || self.dispatch_fenced {
                    next.dispatch_fenced = true;
                    next.phase = Phase::ConsentNeeded;
                } else if scope_required {
                    next.phase = Phase::Ready {
                        availability: TokenAvailability::Unavailable,
                        refresh: RefreshActivity::Idle,
                        scope_required: true,
                    };
                } else if expired(self.expires_at_ms, now_ms) {
                    next.phase = Phase::Ready {
                        availability: TokenAvailability::Unavailable,
                        refresh: RefreshActivity::Idle,
                        scope_required: false,
                    };
                } else {
                    next.phase = Phase::Ready {
                        availability: TokenAvailability::Usable,
                        refresh: RefreshActivity::Idle,
                        scope_required: false,
                    };
                }
            }
            Phase::Unauthenticated => {}
            Phase::ConsentNeeded => {
                next.dispatch_fenced = secret_present || self.dispatch_fenced;
            }
            Phase::AuthorizationIncomplete { .. }
            | Phase::Revoking { .. }
            | Phase::RevocationIncomplete { .. } => {
                next.dispatch_fenced = true;
            }
        }
        StepResult {
            auth: next,
            effects: StepEffects::empty(),
            refusal: None,
        }
    }

    fn settle(
        &self,
        cause: RevokeCause,
        settlement: Settlement,
        already_revoking: bool,
    ) -> StepResult<ServerId, Text, Scopes> {
        let mut next = self.clone();
        next.dispatch_fenced = true;
        if settlement.settled() {
            next.phase = Phase::ConsentNeeded;
            next.dispatch_fenced = false;
            next.attempt = None;
            next.secret_present = false;
            next.candidate_retained = false;
            next.refresh_dispatched = false;
            StepResult {
                auth: next,
                effects: StepEffects::empty(),
                refusal: None,
            }
        } else if already_revoking {
            next.phase = Phase::Revoking { cause, settlement };
            StepResult {
                auth: next,
                effects: StepEffects::empty(),
                refusal: None,
            }
        } else {
            next.phase = Phase::Revoking { cause, settlement };
            StepResult {
                auth: next,
                effects: StepEffects::four(
                    Effect::RecordIntent { action: "revoke" },
                    Effect::DrainSessions,
                    Effect::RevokeRemote,
                    Effect::DeleteSecret,
                ),
                refusal: None,
            }
        }
    }

    fn incomplete_revoke(
        &self,
        cause: RevokeCause,
        settlement: Settlement,
    ) -> StepResult<ServerId, Text, Scopes> {
        let mut next = self.clone();
        next.dispatch_fenced = true;
        next.phase = Phase::RevocationIncomplete { cause, settlement };
        StepResult {
            auth: next,
            effects: StepEffects::empty(),
            refusal: None,
        }
    }

    fn incomplete(&self, obligation: Obligation) -> StepResult<ServerId, Text, Scopes> {
        let mut next = self.clone();
        next.dispatch_fenced = true;
        next.candidate_retained = true;
        next.phase = Phase::AuthorizationIncomplete { obligation };
        next.refresh_dispatched = false;
        StepResult {
            auth: next,
            effects: StepEffects::one(Effect::RecordOutcome {
                action: "incomplete",
            }),
            refusal: None,
        }
    }

    fn back_to_consent(&self, refusal: Refusal) -> StepResult<ServerId, Text, Scopes> {
        let mut next = self.clone();
        next.phase = Phase::ConsentNeeded;
        next.attempt = None;
        StepResult {
            auth: next,
            effects: StepEffects::one(Effect::AbandonAttempt),
            refusal: Some(refusal),
        }
    }

    fn same(&self, refusal: Refusal) -> StepResult<ServerId, Text, Scopes> {
        StepResult {
            auth: self.clone(),
            effects: StepEffects::empty(),
            refusal: Some(refusal),
        }
    }
}

pub(crate) fn expired(expires_at_ms: Option<u64>, now_ms: u64) -> bool {
    expires_at_ms.is_some_and(|expires| now_ms >= expires)
}

/// What `bearer` may do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Admission {
    /// The server needs no token.
    NoneRequired,
    /// Send the secret at this generation.
    Bearer { generation: u64 },
    /// Consent is required, or the token must not be sent.
    Unauthorized,
    /// A broader scope needs a new consent. Do not refresh or replay.
    InsufficientScope,
    /// Join or start the one refresh of the current generation.
    NeedsRefresh,
}

/// A discovery the owner checked against the configured resource.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AcceptedDiscoveryCore<Text = String, Scopes = Vec<Text>> {
    pub issuer: Text,
    pub scopes: Scopes,
    pub pkce_s256: bool,
    pub registration_offered: bool,
    pub revocation_offered: bool,
    pub resource_matches: bool,
    pub issuer_matches: bool,
}

pub type AcceptedDiscovery = AcceptedDiscoveryCore<String>;

/// What the owner asked the chart to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandCore<Text = String, Scopes = Vec<Text>> {
    Authorize {
        store_available: bool,
    },
    ProbedNoAuth,
    DiscoveryAccepted(AcceptedDiscoveryCore<Text, Scopes>),
    DiscoveryFailed {
        unsupported_registration: bool,
    },
    Registered {
        client_id: Text,
    },
    ConsentReady {
        state: Text,
        deadline_ms: u64,
    },
    Callback {
        state: Text,
        now_ms: u64,
        denied: bool,
        /// Resource URL of the attempt that issued this state.
        resource: Text,
    },
    ExchangeRefused,
    ExchangeUncertain,
    SecretPublication {
        publication: Publication,
        generation: u64,
        expires_at_ms: Option<u64>,
        attempt: u64,
        resource: Text,
    },
    Evidence {
        acked: bool,
    },
    RefreshRequested {
        now_ms: u64,
        rejected: bool,
    },
    RefreshNotDispatched,
    RefreshLost,
    RefreshPublication {
        from_generation: u64,
        publication: Publication,
        expires_at_ms: Option<u64>,
        resource: Text,
    },
    InvalidGrant,
    InsufficientScope,
    Revoke,
    ResourceChanged {
        url: Text,
    },
    Removed,
    RemoteObserved(RemoteObservation),
    SecretDeletion {
        deletion: Deletion,
    },
    LocalDrained,
    AcknowledgeDomains {
        digest: Text,
    },
    Restart {
        now_ms: u64,
        secret_present: bool,
        resource_now: Option<Text>,
    },
}

pub type Command = CommandCore<String>;

/// Work the owner performs after a step. Order is the order to run them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    RecordIntent { action: &'static str },
    RecordOutcome { action: &'static str },
    Discover,
    Register,
    PrepareConsent,
    Exchange,
    Refresh { generation: u64 },
    RevokeRemote,
    DeleteSecret,
    DeleteCandidate,
    DrainSessions,
    AbandonAttempt,
}

/// Why a command did not move the chart the way the caller hoped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Refusal {
    StoreUnavailable,
    AlreadyReady,
    ReconciliationRequired,
    Busy,
    BindingRejected,
    RegistrationUnsupported,
    DiscoveryFailed,
    Stale,
    StaleCallback,
    Expired,
    Denied,
    ExchangeRefused,
    StoreRefused,
    AuditUnavailable,
    JoinRefresh,
    Unauthorized,
    JoinRevoke,
}

/// The chart's answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionCore<ServerId, Text = String, Scopes = Vec<Text>> {
    pub auth: ServerAuthCore<ServerId, Text, Scopes>,
    pub effects: Vec<Effect>,
    pub refusal: Option<Refusal>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authorize_at_max_attempt_counter_refuses_without_overflow() {
        let mut auth = ServerAuthCore::<u8, &str>::consent_needed(1, "docs", "https://mcp.example");
        auth.next_attempt = u64::MAX;
        let decision = auth.step(CommandCore::Authorize {
            store_available: true,
        });
        assert_eq!(decision.refusal, Some(Refusal::Busy));
        assert_eq!(decision.auth.next_attempt, u64::MAX);
        assert!(matches!(decision.auth.phase, Phase::ConsentNeeded));
    }

    #[test]
    fn refresh_publication_at_max_generation_fences_without_overflow() {
        let mut auth = ServerAuthCore::<u8, &str>::consent_needed(1, "docs", "https://mcp.example");
        auth.phase = Phase::Ready {
            availability: TokenAvailability::Unavailable,
            refresh: RefreshActivity::Refreshing,
            scope_required: false,
        };
        auth.generation = u64::MAX;
        auth.secret_present = true;
        let decision = auth.step(CommandCore::RefreshPublication {
            from_generation: u64::MAX,
            publication: Publication::Acknowledged,
            expires_at_ms: None,
            resource: "https://mcp.example",
        });
        assert!(matches!(
            decision.auth.phase,
            Phase::AuthorizationIncomplete {
                obligation: Obligation::StoreUnknown
            }
        ));
        assert!(decision.auth.dispatch_fenced);
        assert_eq!(decision.auth.generation, u64::MAX);
    }

    #[test]
    fn secret_publication_rejects_regressing_generation() {
        let mut auth = ServerAuthCore::<u8, &str>::consent_needed(1, "docs", "https://mcp.example");
        auth.phase = Phase::Exchanging { attempt: 2 };
        auth.generation = 5;
        let decision = auth.step(CommandCore::SecretPublication {
            publication: Publication::Acknowledged,
            generation: 4,
            expires_at_ms: None,
            attempt: 2,
            resource: "https://mcp.example",
        });
        assert_eq!(decision.refusal, Some(Refusal::Stale));
        assert_eq!(decision.auth.generation, 5);
        assert!(!decision.auth.secret_present);
    }
}
