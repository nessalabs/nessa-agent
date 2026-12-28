use super::guest_bridge_route::bridge_admits;
use super::second_right;
use super::session_journal::SocketJournal;
use super::state::{ProductDependencies, ProductRouteState};
use crate::product::method_list::ProductMethod;
use nessa_auth::application::dto::CredentialTransitionDto;
use nessa_auth::application::origin::CredentialOrigin;
use nessa_auth::{
    application::ports::AccessError, application::ports::AccessReader,
    application::ports::AccessSnapshot, application::ports::Clock,
    application::ports::CredentialEvidence, application::ports::CredentialVerifier,
    application::ports::PersonStanding, application::ports::PortFuture,
    application::ports::VerifiedCredential,
};
use nessa_auth::{
    application::session::AuthenticateSession, application::session::AuthenticatedSession,
    application::session::SessionKind, application::session::GUEST_CREDENTIAL_PREFIX,
    application::session::VISITOR_CREDENTIAL_PREFIX,
};
use nessa_auth::{
    domain::Action, domain::AudienceId, domain::Credential, domain::CredentialId, domain::Grant,
    domain::Initiator, domain::IssuanceCause, domain::Membership, domain::MembershipId,
    domain::MembershipRole, domain::MembershipStatus, domain::OrganizationId, domain::PrincipalId,
    domain::PrincipalKind, domain::Resource, domain::ResourceId,
};
use nessa_auth_adapters::cedar::CedarPolicyEvaluator;
use nessa_auth_pairing::{
    application::pairing::OwnerPhonePurpose, application::pairing::OwnerPhonePurposeSource,
};
use nessa_product_values::shapes::ConnectionCloseReason;
use std::collections::HashMap;
use std::sync::Arc;

struct FixedClock;

impl Clock for FixedClock {
    fn unix_milliseconds(&self) -> u64 {
        150_000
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
            agents: Arc::new(crate::product::shown_agents::stand_in::ListedAgents::default()),
        },
    )
}

#[tokio::test]
async fn paired_device_is_denied_via_cedar_at_all_five_owner_surface_sites() {
    let grants = &nessa_types::permissions::work_and(&nessa_types::permissions::manage_and(&[
        "sessions.history",
        "artifacts.read",
    ]));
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

    let anyone_signed_in = ["enterprise.get", "enterprise.leave"];
    let search = serde_json::json!({ "query": "" });
    let guarded = ProductMethod::ALL
        .iter()
        .map(|method| method.as_str())
        .filter(|name| {
            let enterprise = name.starts_with("enterprise.") && !anyone_signed_in.contains(name);
            let others = [
                "enterprise.searchPeople",
                "enterprise.listTeams",
                "organization.listKeys",
                "organization.link",
                "organization.unlink",
                "organization.getLink",
                "organization.proveGateway",
                "guests.getKey",
                "guests.dial",
                "guests.hangUp",
            ];
            enterprise
                || others.contains(name)
                || name.starts_with("organization.attest")
                || name.starts_with("shares.")
                || name.starts_with("shareOffers.")
        });
    for method in guarded {
        let paired = second_right::admit(&state, &paired, method, &search).await;
        assert_eq!(paired, Err("not_allowed"), "{method}");
        let owner = second_right::admit(&state, &owner, method, &search).await;
        assert_eq!(owner, Ok(()), "{method}");
        let away = second_right::admit(&state, &unavailable, method, &search).await;
        assert_eq!(away, Err("busy"), "{method}");
    }

    let paired_journal = SocketJournal::enter(&state, SessionKind::Person, paired.clone())
        .await
        .unwrap();
    assert_eq!(
        bridge_admits(&state, &paired, &paired_journal).await,
        Err(ConnectionCloseReason::AuthorizationLost)
    );
    let owner_journal = SocketJournal::enter(&state, SessionKind::Person, owner.clone())
        .await
        .unwrap();
    assert_eq!(bridge_admits(&state, &owner, &owner_journal).await, Ok(()));
    let unavail_journal = SocketJournal::enter(&state, SessionKind::Person, unavailable.clone())
        .await
        .unwrap();
    assert_eq!(
        bridge_admits(&state, &unavailable, &unavail_journal).await,
        Err(ConnectionCloseReason::TemporaryUnavailable)
    );
}

#[tokio::test]
async fn someone_shared_with_from_elsewhere_needs_no_right_over_this_window() {
    let state = route_state(HashMap::new());
    let methods = ProductMethod::ALL.iter().map(|method| method.as_str());
    let shares = methods.filter(|name| name.starts_with("shares."));
    let shares: Vec<_> = shares.collect();
    assert_eq!(shares.len(), 6);
    for prefix in [GUEST_CREDENTIAL_PREFIX, VISITOR_CREDENTIAL_PREFIX] {
        let id = format!("{prefix}slot-1");
        let session = snapshot_for(&id, IssuanceCause::Bootstrap, &[]);
        let session = authenticate(&id, session).await;
        for method in &shares {
            let admitted =
                second_right::admit(&state, &session, method, &serde_json::Value::Null).await;
            assert_eq!(admitted, Ok(()), "{id} {method}");
        }
        let linking = second_right::admit(
            &state,
            &session,
            "organization.link",
            &serde_json::Value::Null,
        )
        .await;
        assert!(linking.is_err());
    }
}

#[tokio::test]
async fn spec_artstore_029_a_guest_follows_nothing_without_a_chat() {
    let guest_id = format!("{GUEST_CREDENTIAL_PREFIX}slot-1");
    let guest = snapshot_for(&guest_id, IssuanceCause::Bootstrap, &[]);
    let guest = authenticate(&guest_id, guest).await;
    let state = route_state(HashMap::new());
    let own = super::artifacts::own_session(&state, &guest).await;
    assert_eq!(own, Err("invalid_request"));
}
