// The product route state the socket tests and composition's host-cleanup
// tests build on: a fixed credential authority, its access snapshots, and
// the passive-read substitutes.
use super::*;
use crate::conversation::application::{
    ConversationRepository, ReceiverAuthority, ReceiverBinding, RecordReadError, RecordReadFuture,
    RecordReadOperation, RecordReadResponse, RecordReadSource, ReviewNoticeAuditor,
};
use crate::conversation::domain::Conversation;
use crate::product::ProductDependencies;
use nessa_auth_adapters::cedar::CedarPolicyEvaluator;
use nessa_auth::application::ports::{
    AccessReader, AccessSnapshot, Clock, CredentialEvidence, CredentialVerifier, PortFuture,
    VerifiedCredential,
};
use nessa_auth::domain::{
    Action, AudienceId, Credential, CredentialId, Grant, Membership, MembershipId, MembershipRole,
    MembershipStatus, OrganizationId, PrincipalId, Resource, ResourceId,
};
use nessa_contract_desk::shapes::{
    GatewayDrainResult, GatewayGetActivityResult, GatewayGetReachResult, GatewayRuntimeStatus,
    ServerHealthResult,
};
use nessa_conversation_stores::infrastructure::{
    LocalConversationStore, MonotonicReviewNoticeClock,
};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::shapes::EmptyResult;
use nessa_product_values::NoParams;
use nessa_protocol::clock::Clock as UptimeClock;
use nessa_types::agents::AgentId;

use crate::conversation_test_support::RecordStorage;
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_ports::agent_execution::providers::ProviderIdentity;
use nessa_agent_ports::agent_execution::sessions::{
    ProviderContext, SessionChange, SessionSaveUnit, SessionStorage,
};
use nessa_session_view::domain::ConversationId;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_session_view::read_scope::{ReadRefusal, ReceiverReadScope};
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

pub struct RecordBinding;

impl ReceiverAuthority for RecordBinding {
    fn resolve<'a>(
        &'a self,
        _: &'a CredentialId,
    ) -> Pin<Box<dyn Future<Output = Result<Option<ReceiverBinding>, ReadRefusal>> + Send + 'a>>
    {
        Box::pin(async {
            Ok(Some(ReceiverBinding {
                receiver_id: "receiver".into(),
                credential_id: CredentialId::new("credential").unwrap(),
                organization_id: OrganizationId::new("organization").unwrap(),
                owner_id: PrincipalId::new("principal").unwrap(),
                access_epoch: 3,
                active: true,
            }))
        })
    }
}

pub struct RecordAdmissionSpy(pub AtomicU64);

impl RecordReadSource for RecordAdmissionSpy {
    fn read<'a>(
        &'a self,
        _: ReceiverReadScope,
        _: RecordReadOperation,
        _: RecordReadLease,
    ) -> RecordReadFuture<'a, RecordReadResponse> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { Err(RecordReadError::TemporarilyUnavailable) })
    }
}

pub struct Authority {
    pub snapshot: Mutex<AccessSnapshot>,
    pub now: AtomicU64,
    pub proof_expires_at: Mutex<Option<u64>>,
    /// A share target's principal, by credential id, when it is not the
    /// session's. Absent, every read is the session's actor.
    pub target_principal: Mutex<std::collections::HashMap<String, PrincipalId>>,
}

impl CredentialVerifier for Authority {
    fn verify<'a>(
        &'a self,
        evidence: &'a CredentialEvidence,
        audience: &'a AudienceId,
    ) -> PortFuture<'a, VerifiedCredential> {
        Box::pin(async move {
            if evidence.expose_bytes() != b"secret" || audience.as_str() != "gateway" {
                return Err(AccessError::InvalidCredential);
            }
            Ok(VerifiedCredential {
                credential_id: CredentialId::new("credential").unwrap(),
                expires_at: *self.proof_expires_at.lock().unwrap(),
            })
        })
    }
}

impl AccessReader for Authority {
    /// The one configured snapshot, answered about the credential asked
    /// for: a share target reads as the session's own actor.
    fn read<'a>(&'a self, credential: &'a CredentialId) -> PortFuture<'a, AccessSnapshot> {
        Box::pin(async move {
            let mut snapshot = self
                .snapshot
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .clone();
            let named = &snapshot.credential;
            let principal = self
                .target_principal
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .get(credential.as_str())
                .cloned()
                .unwrap_or_else(|| named.principal_id().clone());
            if named.id() != credential || principal != *named.principal_id() {
                snapshot.credential = Credential::new(
                    credential.clone(),
                    principal.clone(),
                    named.organization_id().clone(),
                    named.audience_id().clone(),
                    named.issued_at(),
                    named.expires_at(),
                    named.grants().to_vec(),
                )
                .unwrap();
                let membership = snapshot.membership.clone();
                snapshot.membership = Membership::new(
                    membership.id().clone(),
                    principal,
                    membership.organization_id().clone(),
                    membership.role(),
                    membership.status(),
                );
            }
            Ok(snapshot)
        })
    }
}

impl Clock for Authority {
    fn unix_milliseconds(&self) -> u64 {
        self.now.load(Ordering::SeqCst) * 1000
    }
}

impl UptimeClock for Authority {
    fn elapsed_ms(&self) -> u64 {
        42
    }
}

/// Original issuance of a newly constructed synthetic product credential.
pub fn test_product_origin(
    credential: &Credential,
) -> nessa_auth::application::origin::CredentialOrigin {
    let original = credential
        .issued(
            nessa_auth::domain::IssuanceCause::AdminIssue,
            nessa_auth::domain::Initiator::LocalOperator,
        )
        .unwrap();
    nessa_auth::application::origin::CredentialOrigin::restore(
        nessa_auth::application::dto::CredentialTransitionDto::record(&original, 1, 1, None),
        credential,
    )
    .unwrap()
}

pub fn snapshot(role: MembershipRole, status: MembershipStatus) -> AccessSnapshot {
    snapshot_with(
        role,
        status,
        &nessa_types::permissions::manage_and(&["machines.read", "agents.read"]),
    )
}

#[cfg(test)]
pub fn owner_without(left_out: &str) -> Vec<&'static str> {
    let owner = nessa_types::permissions::owner().into_iter();
    let held: Vec<_> = owner.filter(|permission| *permission != left_out).collect();
    assert_eq!(held.len() + 1, nessa_types::permissions::owner().len());
    held
}

pub fn snapshot_with(
    role: MembershipRole,
    status: MembershipStatus,
    actions: &[&str],
) -> AccessSnapshot {
    let organization = OrganizationId::new("organization").unwrap();
    let resource = Resource::new(
        organization.clone(),
        ResourceId::new("gateway-resource").unwrap(),
    );
    {
        let credential = Credential::new(
            CredentialId::new("credential").unwrap(),
            PrincipalId::new("principal").unwrap(),
            organization.clone(),
            AudienceId::new("gateway").unwrap(),
            100,
            200,
            actions
                .iter()
                .map(|action| Grant::new(Action::new(*action).unwrap(), resource.clone()))
                .collect(),
        )
        .unwrap();
        let membership = Membership::new(
            MembershipId::new("membership").unwrap(),
            PrincipalId::new("principal").unwrap(),
            organization,
            role,
            status,
        );
        let revision = 1;
        let origin = test_product_origin(&credential);
        AccessSnapshot {
            revocation: None,
            credential,
            membership,
            principal_kind: nessa_auth::domain::PrincipalKind::Human,
            standing: nessa_auth::application::ports::PersonStanding::Active,
            view_revision: None,
            revision,
            origin,
        }
    }
}

impl nessa_auth::application::pairing::OwnerPhonePurposeSource for Authority {
    fn owner_phone_purpose<'a>(
        &'a self,
        _: &'a AuthenticatedSession,
        _: &'a dyn nessa_auth::application::ports::Clock,
    ) -> nessa_auth::application::ports::PortFuture<
        'a,
        Option<nessa_auth::application::pairing::OwnerPhonePurpose>,
    > {
        // This substitute models ordinary credentials without a pairing ledger.
        Box::pin(async { Ok(None) })
    }
}

struct AnswersForTheGateway(Arc<dyn UptimeClock>);

const IDLE: GatewayGetActivityResult = GatewayGetActivityResult {
    busy: false,
    running_sessions: 0,
    background_commands: 0,
    app_calls: 0,
    open_terminals: 0,
};

#[async_trait::async_trait]
impl Handle<nessa_contract_desk::methods::GatewayGetHealth> for AnswersForTheGateway {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<ServerHealthResult, Refused<nessa_contract_desk::methods::GatewayGetHealthError>>
    {
        Ok(ServerHealthResult {
            ok: true,
            runtime_status: GatewayRuntimeStatus::Ready,
            uptime_ms: self.0.elapsed_ms(),
            webhook: None,
        })
    }
}

#[async_trait::async_trait]
impl Handle<nessa_contract_desk::methods::GatewayGetReach> for AnswersForTheGateway {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<GatewayGetReachResult, Refused<nessa_contract_desk::methods::GatewayGetReachError>>
    {
        Ok(GatewayGetReachResult {
            tunnel: None,
            relay: None,
        })
    }
}

#[async_trait::async_trait]
impl Handle<nessa_contract_desk::methods::GatewayGetActivity> for AnswersForTheGateway {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<GatewayGetActivityResult, Refused<nessa_contract_desk::methods::GatewayGetActivityError>>
    {
        Ok(IDLE)
    }
}

#[async_trait::async_trait]
impl Handle<nessa_contract_desk::methods::GatewayDrain> for AnswersForTheGateway {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<GatewayDrainResult, Refused<nessa_contract_desk::methods::GatewayDrainError>> {
        Ok(GatewayDrainResult {
            drained: true,
            activity: IDLE,
        })
    }
}

#[async_trait::async_trait]
impl Handle<nessa_contract_desk::methods::GatewayReopen> for AnswersForTheGateway {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<EmptyResult, Refused<nessa_contract_desk::methods::GatewayReopenError>> {
        Ok(EmptyResult {})
    }
}

pub fn about_this_gateway(clock: Arc<dyn UptimeClock>) -> Routes {
    let area = Arc::new(AnswersForTheGateway(clock));
    Routes::new()
        .on::<nessa_contract_desk::methods::GatewayGetHealth, _>(&area)
        .on::<nessa_contract_desk::methods::GatewayGetReach, _>(&area)
        .on::<nessa_contract_desk::methods::GatewayGetActivity, _>(&area)
        .on::<nessa_contract_desk::methods::GatewayDrain, _>(&area)
        .on::<nessa_contract_desk::methods::GatewayReopen, _>(&area)
}

pub fn fixture(role: MembershipRole) -> (ProductRouteState, Arc<Authority>) {
    let authority = Arc::new(Authority {
        snapshot: Mutex::new(snapshot(role, MembershipStatus::Active)),
        now: AtomicU64::new(100),
        proof_expires_at: Mutex::new(Some(200)),
        target_principal: Mutex::new(std::collections::HashMap::new()),
    });
    let state = ProductRouteState::new(
        ResourceId::new("gateway-resource").unwrap(),
        OrganizationId::new("organization").unwrap(),
        AudienceId::new("gateway").unwrap(),
        ProductDependencies {
            verifier: authority.clone(),
            owner_phone_purpose: authority.clone(),
            owner_phone_policy: Arc::new(
                nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new()
                    .unwrap(),
            ),
            owner_phone_receivers: None,
            access: authority.clone(),
            clock: authority.clone(),
            policy: Arc::new(CedarPolicyEvaluator::new().unwrap()),
            uptime_clock: authority.clone(),
            agents: Arc::new(crate::product::shown_agents::stand_in::ListedAgents::default()),
        },
    )
    .with_build_version("0.0.0-test")
    .with_review_notice_auditor(Arc::new(ReviewNoticeAuditor::new(
        Arc::new(conversation_support::RecordingReviewNoticeAudit::default()),
        Arc::new(MonotonicReviewNoticeClock::new()),
    )))
    .with_areas(about_this_gateway(authority.clone()));
    (state, authority)
}
