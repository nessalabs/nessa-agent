use super::session_journal::SocketJournal;
use super::state::{ProductDependencies, ProductRouteState};
use super::{guest_dial, org_attest, org_link, second_right, share_offers, shares};
use crate::agents::application::{AgentProbe, AgentProbeEvidence};
use nessa_auth::adapters::cedar::CedarPolicyEvaluator;
use nessa_auth::application::dto::CredentialTransitionDto;
use nessa_auth::application::origin::CredentialOrigin;
use nessa_auth::application::pairing::{OwnerPhonePurpose, OwnerPhonePurposeSource};
use nessa_auth::application::ports::{
    AccessError, AccessReader, AccessSnapshot, Clock, CredentialEvidence, CredentialVerifier,
    PersonStanding, PortFuture, VerifiedCredential,
};
use nessa_auth::application::session::{
    AuthenticateSession, AuthenticatedSession, SessionKind, GUEST_CREDENTIAL_PREFIX,
    VISITOR_CREDENTIAL_PREFIX,
};
use nessa_auth::domain::{
    Action, AudienceId, Credential, CredentialId, Grant, Initiator, IssuanceCause, Membership,
    MembershipId, MembershipRole, MembershipStatus, OrganizationId, PrincipalId, PrincipalKind,
    Resource, ResourceId,
};
use nessa_protocol::product::generated::ProductMethod;
use nessa_protocol::product_contract::generated::SessionCloseReason;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_types::agents::AgentId;
use std::collections::HashMap;
use std::sync::Arc;

struct FixedClock;

impl Clock for FixedClock {
    fn unix_milliseconds(&self) -> u64 {
        150_000
    }
}

struct NoopProbe;

impl AgentProbe for NoopProbe {
    fn evidence(&self, _agent: AgentId) -> Option<AgentProbeEvidence> {
        None
    }
}

struct IdVerifier;

impl CredentialVerifier for IdVerifier {
    fn verify<'a>(
        &'a self,
        evidence: &'a CredentialEvidence,
        _audience: &'a AudienceId,
    ) -> PortFuture<'a, VerifiedCredential> {
        let id = std::str::from_utf8(evidence.expose_bytes())
            .map_err(|_| AccessError::InvalidCredential)
            .and_then(|text| CredentialId::new(text).map_err(|_| AccessError::InvalidCredential));
        Box::pin(async move {
            Ok(VerifiedCredential {
                credential_id: id?,
                expires_at: Some(500),
            })
        })
    }
}

struct NoopPhonePurpose;

impl OwnerPhonePurposeSource for NoopPhonePurpose {
    fn owner_phone_purpose<'a>(
        &'a self,
        _session: &'a AuthenticatedSession,
        _clock: &'a dyn Clock,
    ) -> PortFuture<'a, Option<OwnerPhonePurpose>> {
        Box::pin(async { Ok(None) })
    }
}

struct MapAccess {
    snapshots: HashMap<String, Result<AccessSnapshot, AccessError>>,
}

impl AccessReader for MapAccess {
    fn read<'a>(&'a self, credential: &'a CredentialId) -> PortFuture<'a, AccessSnapshot> {
        let entry = self
            .snapshots
            .get(credential.as_str())
            .cloned()
            .unwrap_or(Err(AccessError::InvalidCredential));
        Box::pin(async move { entry })
    }
}

fn snapshot_for(credential_id: &str, cause: IssuanceCause, grants: &[&str]) -> AccessSnapshot {
    let org = OrganizationId::new("org-1").unwrap();
    let principal = PrincipalId::new("owner-1").unwrap();
    let membership_id = MembershipId::new("member-1").unwrap();
    let cred_id = CredentialId::new(credential_id).unwrap();
    let audience = AudienceId::new("gateway-1").unwrap();
    let resource = Resource::new(org.clone(), ResourceId::new("gateway-1").unwrap());
    let grant_list = grants
        .iter()
        .map(|action| Grant::new(Action::new(*action).unwrap(), resource.clone()))
        .collect();
    let credential = Credential::new(
        cred_id,
        principal.clone(),
        org.clone(),
        audience,
        100,
        500,
        grant_list,
    )
    .unwrap();
    let issued = credential.issued(cause, Initiator::LocalOperator).unwrap();
    let origin = CredentialOrigin::restore(
        CredentialTransitionDto::record(&issued, 1, 1, None),
        &credential,
    )
    .unwrap();
    let membership = Membership::new(
        membership_id,
        principal,
        org,
        MembershipRole::Admin,
        MembershipStatus::Active,
    );
    AccessSnapshot {
        revocation: None,
        credential,
        membership,
        principal_kind: PrincipalKind::Human,
        standing: PersonStanding::Active,
        view_revision: None,
        revision: 1,
        origin,
    }
}

async fn authenticate(credential_id: &str, snapshot: AccessSnapshot) -> AuthenticatedSession {
    let policy = CedarPolicyEvaluator::new().unwrap();
    let verifier = IdVerifier;
    let clock = FixedClock;
    let mut map = HashMap::new();
    map.insert(credential_id.to_owned(), Ok(snapshot));
    let access = MapAccess { snapshots: map };
    AuthenticateSession {
        policy: &policy,
        verifier: &verifier,
        access: &access,
        clock: &clock,
    }
    .execute(
        &CredentialEvidence::new(credential_id.as_bytes().to_vec()).unwrap(),
        &AudienceId::new("gateway-1").unwrap(),
    )
    .await
    .unwrap()
}

fn route_state(
    snapshots: HashMap<String, Result<AccessSnapshot, AccessError>>,
) -> ProductRouteState {
    ProductRouteState::new(
        ResourceId::new("gateway-1").unwrap(),
        OrganizationId::new("org-1").unwrap(),
        AudienceId::new("gateway-1").unwrap(),
        ProductDependencies {
            verifier: Arc::new(IdVerifier),
            access: Arc::new(MapAccess { snapshots }),
            clock: Arc::new(FixedClock),
            policy: Arc::new(CedarPolicyEvaluator::new().unwrap()),
            owner_phone_purpose: Arc::new(NoopPhonePurpose),
            owner_phone_policy: Arc::new(
                nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new()
                    .unwrap(),
            ),
            owner_phone_receivers: None,
            uptime_clock: crate::app::dependencies::RuntimeDependencies::default().clock,
            agent_probe: Arc::new(NoopProbe),
        },
    )
}

fn frame(method: &str, params: serde_json::Value) -> RequestFrame {
    RequestFrame {
        kind: "req".to_owned(),
        id: "req-1".to_owned(),
        method: method.to_owned(),
        params,
    }
}

fn error_code(message: &OutgoingMessage) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(&message.to_wire_text().unwrap()).unwrap();
    value
        .get("error")
        .and_then(|err| err.get("code"))
        .and_then(|code| code.as_str())
        .map(str::to_owned)
}

#[tokio::test]
async fn paired_device_is_denied_via_cedar_at_all_five_owner_surface_sites() {
    let grants = &nessa_types::permissions::work_and(&[
        "sessions.history",
        "artifacts.read",
        "credential.manage",
    ]);
    let paired_snap = snapshot_for("cred-paired", IssuanceCause::DevicePairing, grants);
    let owner_snap = snapshot_for("cred-owner", IssuanceCause::Bootstrap, grants);
    let unavail_snap = snapshot_for("cred-unavail", IssuanceCause::Bootstrap, grants);

    let paired = authenticate("cred-paired", paired_snap.clone()).await;
    let owner = authenticate("cred-owner", owner_snap.clone()).await;
    let unavailable = authenticate("cred-unavail", unavail_snap).await;

    let mut snapshots = HashMap::new();
    snapshots.insert("cred-paired".to_owned(), Ok(paired_snap));
    snapshots.insert("cred-owner".to_owned(), Ok(owner_snap));
    snapshots.insert("cred-unavail".to_owned(), Err(AccessError::Unavailable));
    let state = route_state(snapshots);

    let anyone_signed_in = ["enterprise.status", "enterprise.leave"];
    let search = serde_json::json!({ "query": "" });
    let guarded = ProductMethod::ALL
        .iter()
        .map(|method| method.as_str())
        .filter(|name| {
            let enterprise = name.starts_with("enterprise.") && !anyone_signed_in.contains(name);
            enterprise || ["directory.search", "directory.teams"].contains(name)
        });
    for method in guarded {
        let paired = second_right::admit(&state, &paired, method, &search).await;
        assert_eq!(paired, Err("forbidden"), "{method}");
        let owner = second_right::admit(&state, &owner, method, &search).await;
        assert_eq!(owner, Ok(()), "{method}");
        let away = second_right::admit(&state, &unavailable, method, &search).await;
        assert_eq!(away, Err("temporarily_unavailable"), "{method}");
    }

    let paired_shares = shares::dispatch(
        &state,
        &paired,
        frame("share.received", serde_json::json!({})),
    )
    .await;
    assert_eq!(error_code(&paired_shares).as_deref(), Some("forbidden"));
    let owner_shares = shares::dispatch(
        &state,
        &owner,
        frame("share.received", serde_json::json!({})),
    )
    .await;
    assert_ne!(error_code(&owner_shares).as_deref(), Some("forbidden"));
    assert_ne!(error_code(&owner_shares).as_deref(), Some("unauthorized"));

    let paired_org_link = org_link::dispatch(
        &state,
        &paired,
        frame("org.linkStatus", serde_json::json!({})),
    )
    .await;
    assert_eq!(error_code(&paired_org_link).as_deref(), Some("forbidden"));
    let owner_org_link = org_link::dispatch(
        &state,
        &owner,
        frame("org.linkStatus", serde_json::json!({})),
    )
    .await;
    assert_ne!(error_code(&owner_org_link).as_deref(), Some("forbidden"));

    let paired_org = org_attest::dispatch(
        &state,
        &paired,
        ProductMethod::OrgKeys,
        frame("org.keys", serde_json::json!({})),
    )
    .await;
    assert_eq!(error_code(&paired_org).as_deref(), Some("not_a_member"));
    let paired_offers = share_offers::dispatch(
        &state,
        &paired,
        ProductMethod::ShareOffers,
        frame("share.offers", serde_json::json!({})),
    )
    .await;
    assert_eq!(error_code(&paired_offers).as_deref(), Some("not_a_member"));
    let owner_org = org_attest::dispatch(
        &state,
        &owner,
        ProductMethod::OrgKeys,
        frame("org.keys", serde_json::json!({})),
    )
    .await;
    assert_eq!(error_code(&owner_org).as_deref(), Some("org_unavailable"));
    let unavail_org = org_attest::dispatch(
        &state,
        &unavailable,
        ProductMethod::OrgKeys,
        frame("org.keys", serde_json::json!({})),
    )
    .await;
    assert_eq!(error_code(&unavail_org).as_deref(), Some("org_unavailable"));

    let paired_dial = guest_dial::dispatch(
        &state,
        &paired,
        ProductMethod::GuestKey,
        frame("guest.key", serde_json::json!({})),
    )
    .await;
    assert_eq!(error_code(&paired_dial).as_deref(), Some("forbidden"));
    let owner_dial = guest_dial::dispatch(
        &state,
        &owner,
        ProductMethod::GuestKey,
        frame("guest.key", serde_json::json!({})),
    )
    .await;
    assert_ne!(error_code(&owner_dial).as_deref(), Some("forbidden"));

    let paired_journal = SocketJournal::enter(&state, SessionKind::Person, paired.clone())
        .await
        .unwrap();
    assert_eq!(
        guest_dial::bridge_admits(&state, &paired, &paired_journal).await,
        Err(SessionCloseReason::AuthorizationLost)
    );
    let owner_journal = SocketJournal::enter(&state, SessionKind::Person, owner.clone())
        .await
        .unwrap();
    assert_eq!(
        guest_dial::bridge_admits(&state, &owner, &owner_journal).await,
        Ok(())
    );
    let unavail_journal = SocketJournal::enter(&state, SessionKind::Person, unavailable.clone())
        .await
        .unwrap();
    assert_eq!(
        guest_dial::bridge_admits(&state, &unavailable, &unavail_journal).await,
        Err(SessionCloseReason::TemporaryUnavailable)
    );
}

#[tokio::test]
async fn guest_and_visitor_sessions_bypass_owner_surface_check_on_shares_dispatch() {
    let guest_id = format!("{GUEST_CREDENTIAL_PREFIX}slot-1");
    let visitor_id = format!("{VISITOR_CREDENTIAL_PREFIX}slot-1");
    let guest = authenticate(
        &guest_id,
        snapshot_for(&guest_id, IssuanceCause::Bootstrap, &[]),
    )
    .await;
    let visitor = authenticate(
        &visitor_id,
        snapshot_for(&visitor_id, IssuanceCause::Bootstrap, &[]),
    )
    .await;
    let state = route_state(HashMap::new());

    for session in [guest, visitor] {
        let answer = shares::dispatch(
            &state,
            &session,
            frame("share.received", serde_json::json!({})),
        )
        .await;
        let code = error_code(&answer);
        assert_ne!(code.as_deref(), Some("forbidden"));
        assert_ne!(code.as_deref(), Some("unauthorized"));
    }
}

#[tokio::test]
async fn spec_artstore_029_a_guest_follows_nothing() {
    let guest_id = format!("{GUEST_CREDENTIAL_PREFIX}slot-1");
    let guest = snapshot_for(&guest_id, IssuanceCause::Bootstrap, &[]);
    let guest = authenticate(&guest_id, guest).await;
    let state = route_state(HashMap::new());
    let own = super::artifacts::own_session(&state, &guest).await;
    assert_eq!(own, Err("invalid_request"));
    assert!(!ProductMethod::ArtifactFollow.guest());
}
