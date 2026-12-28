#[path = "support/world.rs"]
mod support;

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_auth::{
    application::credential_admin::CredentialAdmin,
    application::credential_admin::CredentialAdminError,
    application::credential_admin::CredentialListing,
    application::credential_admin::IssueCredentialOutcome,
    application::credential_admin::IssueCredentialRequest,
    application::credential_admin::IssueWindowRequest,
    application::credential_admin::ListCredentialsRequest,
    application::credential_admin::RevokeCredentialOutcome,
    application::credential_admin::RevokeCredentialRequest,
    application::credential_admin::WindowCredentials,
};
use nessa_auth::{
    application::dto::CredentialGrantDto, application::dto::CredentialMetadataDto,
    application::dto::MembershipInputDto, application::dto::MembershipRoleDto,
    application::dto::MembershipStateDto, application::dto::OrganizationInputDto,
    application::dto::PrincipalInputDto, application::dto::PrincipalKindDto,
    application::dto::ResourceDto,
};
use nessa_auth::{application::ports::Clock, application::ports::PortFuture};
use nessa_auth::{domain::AudienceId, domain::CredentialId};
use nessa_auth_adapters::cedar::CedarPolicyEvaluator;
use nessa_auth_adapters::local::{BootstrapRequest, SignInStore};
use nessa_contract_people::methods::{
    CredentialsCreateLoginCode, CredentialsIssue, CredentialsIssueForWindow, CredentialsList,
    CredentialsRevoke,
};
use nessa_contract_people::{limits::MAX_LISTED_CREDENTIALS, shapes::CredentialsListResult};
use nessa_gateway_frame::testing::{ask, Happened, Said};
use nessa_gateway_frame::testing::{owner, person};
use nessa_gateway_frame::Caller;
use nessa_gateway_people::{
    BrowserLoginCodes, CredentialsArea, MintedCode, NotMinted, StillKept, TunnelSecrets, Withdrawn,
};
use serde_json::{json, Value};

const NOW: u64 = 1_000;

struct Now;

impl Clock for Now {
    fn unix_seconds(&self) -> u64 {
        NOW
    }

    fn unix_milliseconds(&self) -> u64 {
        NOW * 1_000
    }
}

fn caller() -> Caller {
    owner(person("kai", "org"))
}

struct Faulty {
    store: Arc<SignInStore>,
    codes: Arc<Codes>,
    claimable: Mutex<Vec<bool>>,
    fails: Mutex<Option<CredentialAdminError>>,
    listing: Mutex<Option<CredentialListing>>,
}

impl Faulty {
    fn fault(&self) -> Result<(), CredentialAdminError> {
        self.fails.lock().unwrap().map_or(Ok(()), Err)
    }
}

impl CredentialAdmin for Faulty {
    fn issue<'a>(
        &'a self,
        request: IssueCredentialRequest,
    ) -> PortFuture<'a, IssueCredentialOutcome, CredentialAdminError> {
        Box::pin(async move {
            self.fault()?;
            self.store.issue(request).await
        })
    }

    fn list<'a>(
        &'a self,
        request: ListCredentialsRequest,
    ) -> PortFuture<'a, CredentialListing, CredentialAdminError> {
        Box::pin(async move {
            self.fault()?;
            let listing = self.listing.lock().unwrap().clone();
            if let Some(listing) = listing {
                return Ok(listing);
            }
            self.store.list(request).await
        })
    }

    fn revoke<'a>(
        &'a self,
        request: RevokeCredentialRequest,
    ) -> PortFuture<'a, RevokeCredentialOutcome, CredentialAdminError> {
        Box::pin(async move {
            let held = self.codes.held.load(Ordering::SeqCst);
            self.claimable.lock().unwrap().push(!held);
            self.fault()?;
            self.store.revoke(request).await
        })
    }
}

#[derive(Default)]
struct Windows {
    fails: Mutex<Option<CredentialAdminError>>,
    asked: Mutex<Vec<IssueWindowRequest>>,
}

impl WindowCredentials for Windows {
    fn issue_window<'a>(
        &'a self,
        request: IssueWindowRequest,
    ) -> PortFuture<'a, IssueCredentialOutcome, CredentialAdminError> {
        Box::pin(async move {
            self.fails.lock().unwrap().map_or(Ok(()), Err)?;
            let metadata = CredentialMetadataDto {
                id: request.credential_id.clone(),
                principal_id: "surface:nessa-panel".to_owned(),
                organization_id: "org".to_owned(),
                audience_id: "gateway".to_owned(),
                issued_at: NOW,
                expires_at: None,
                revoked_at: None,
                grants: Vec::new(),
            };
            self.asked.lock().unwrap().push(request);
            Ok(IssueCredentialOutcome::Issued {
                metadata,
                evidence: nessa_auth::application::ports::CredentialEvidence::new(
                    b"s3cret".to_vec(),
                )
                .unwrap(),
                transitions: Vec::new(),
            })
        })
    }
}

#[derive(Default)]
struct Codes {
    waiting: Mutex<Vec<(String, CredentialId)>>,
    refuses: Mutex<Option<NotMinted>>,
    held: Arc<AtomicBool>,
}

struct NoClaim(Arc<AtomicBool>);

impl Drop for NoClaim {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

#[async_trait]
impl BrowserLoginCodes for Codes {
    fn mint(&self, credential: &str, by: &CredentialId, now: u64) -> Result<MintedCode, NotMinted> {
        self.refuses.lock().unwrap().map_or(Ok(()), Err)?;
        let waits = (credential.to_owned(), by.clone());
        self.waiting.lock().unwrap().push(waits);
        Ok(MintedCode {
            code: "c0de".to_owned(),
            expires_at: now + 120,
        })
    }

    async fn withdraw(&self, credential: &CredentialId, by: &CredentialId) -> Withdrawn<'_> {
        let mut waiting = self.waiting.lock().unwrap();
        let before = waiting.len();
        waiting.retain(|(waits, minter)| waits != credential.as_str() || minter != by);
        self.held.store(true, Ordering::SeqCst);
        Withdrawn {
            withdrew: waiting.len() != before,
            no_claim_until_dropped: Box::new(NoClaim(self.held.clone())),
        }
    }
}

#[derive(Default)]
struct Tunnels {
    fails: AtomicBool,
    revoked: Mutex<Vec<(String, String)>>,
}

impl TunnelSecrets for Tunnels {
    fn revoke(&self, credential: &CredentialId, by: &str) -> Result<(), StillKept> {
        if self.fails.load(Ordering::SeqCst) {
            return Err(StillKept);
        }
        let revoked = (credential.as_str().to_owned(), by.to_owned());
        self.revoked.lock().unwrap().push(revoked);
        Ok(())
    }
}

struct World {
    _home: tempfile::TempDir,
    admin: Arc<Faulty>,
    windows: Arc<Windows>,
    codes: Arc<Codes>,
    tunnels: Arc<Tunnels>,
    area: CredentialsArea,
}

fn grant(action: &str) -> CredentialGrantDto {
    CredentialGrantDto {
        action: action.to_owned(),
        resource: ResourceDto {
            organization_id: "org".to_owned(),
            id: "gateway".to_owned(),
        },
    }
}

fn world() -> World {
    let home = tempfile::tempdir().unwrap();
    let auth = home.path().join("auth");
    nessa_local_storage::create_directory(&auth).unwrap();
    let policy = Arc::new(CedarPolicyEvaluator::new().unwrap());
    let store = SignInStore::new(std::sync::Arc::new(
        nessa_auth_adapters::local::RegistryFile::open(&auth, "credentials.json", policy).unwrap(),
    ));
    let kai = PrincipalInputDto {
        id: "kai".to_owned(),
        kind: PrincipalKindDto::Human,
        display_name: Some("Kai".to_owned()),
    };
    store
        .bootstrap(BootstrapRequest {
            gateway_id: "gateway".to_owned(),
            organization: OrganizationInputDto {
                id: "org".to_owned(),
            },
            principal: kai,
            membership: MembershipInputDto {
                id: "membership".to_owned(),
                principal_id: "kai".to_owned(),
                organization_id: "org".to_owned(),
                role: MembershipRoleDto::Admin,
                state: MembershipStateDto::Active,
            },
            credential_id: "first".to_owned(),
            issued_at: 1,
            expires_at: None,
            grants: vec![grant("organization.manage")],
        })
        .unwrap();
    let store = Arc::new(store);
    let (windows, codes) = (Arc::<Windows>::default(), Arc::<Codes>::default());
    let admin = Arc::new(Faulty {
        store: store.clone(),
        codes: codes.clone(),
        claimable: Mutex::default(),
        fails: Mutex::default(),
        listing: Mutex::default(),
    });
    let tunnels = Arc::<Tunnels>::default();
    let area = CredentialsArea {
        admin: Some(admin.clone()),
        windows: Some(windows.clone()),
        access: store,
        audience: AudienceId::new("gateway").unwrap(),
        login_codes: codes.clone(),
        tunnel_secrets: Some(tunnels.clone()),
        linked: None,
        clock: Arc::new(Now),
    };
    World {
        _home: home,
        admin,
        windows,
        codes,
        tunnels,
        area,
    }
}

impl World {
    async fn issue(&self, params: Value) -> Result<Value, Said> {
        ask::<CredentialsIssue>(&self.area, &caller(), params).await
    }

    async fn window(&self, client: &str) -> Result<Value, Said> {
        let params = json!({ "client": client });
        ask::<CredentialsIssueForWindow>(&self.area, &caller(), params).await
    }

    async fn list(&self, params: Value) -> Result<Value, Said> {
        ask::<CredentialsList>(&self.area, &caller(), params).await
    }

    async fn revoke(&self, request: &str, credential: &str) -> Result<Value, Said> {
        let params = json!({ "requestId": request, "credentialId": credential });
        ask::<CredentialsRevoke>(&self.area, &caller(), params).await
    }

    async fn code(&self) -> Result<Value, Said> {
        ask::<CredentialsCreateLoginCode>(&self.area, &caller(), json!({})).await
    }

    fn fail(&self, error: CredentialAdminError) {
        *self.admin.fails.lock().unwrap() = Some(error);
        *self.windows.fails.lock().unwrap() = Some(error);
    }
}

fn nothing(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Nothing, code, None))
}

fn unknown(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Unknown, code, None))
}

fn reader(request: &str) -> Value {
    json!({
        "requestId": request,
        "principal": { "id": "reader", "kind": "integration" },
        "membership": {
            "id": "reader", "principalId": "reader", "organizationId": "org",
            "role": "member", "state": "active",
        },
        "grants": [{
            "action": "machines.read",
            "resource": { "organizationId": "org", "id": "gateway" },
        }],
    })
}

#[tokio::test]
async fn a_credential_is_issued_once_listed_and_revoked() {
    let world = world();
    let issued = world.issue(reader("r-1")).await.unwrap();
    assert!(!issued["secret"].as_str().unwrap().is_empty());
    let id = issued["credential"]["id"].as_str().unwrap().to_owned();
    assert!(id.starts_with("credential-"));

    let again = world.issue(reader("r-1")).await.unwrap();
    assert_eq!(again["credential"]["id"], id);
    assert_eq!(again["secretUnavailable"], true);
    assert!(again.get("secret").is_none());
    let mut other = reader("r-1");
    other["expiresAtSeconds"] = json!(NOW + 60);
    assert_eq!(world.issue(other).await, nothing("credential_conflict"));

    let listed = world.list(json!({})).await.unwrap();
    let ids = |listed: &Value| -> Vec<String> {
        let listed = listed["items"].as_array().unwrap().iter();
        let ids = listed.map(|credential| credential["id"].as_str().unwrap().to_owned());
        ids.collect()
    };
    assert_eq!(ids(&listed), [id.clone(), "first".to_owned()]);
    let after = world.list(json!({ "after": id })).await.unwrap();
    assert_eq!(ids(&after), ["first"]);

    let revoked = world.revoke("r-2", &id).await.unwrap();
    assert_eq!(revoked["credentialId"], id);
    assert_eq!(world.revoke("r-2", &id).await.unwrap(), revoked);
    assert_eq!(
        world.revoke("r-2", "first").await,
        nothing("credential_conflict")
    );
    let told = (id, "kai".to_owned());
    assert_eq!(*world.tunnels.revoked.lock().unwrap(), [told.clone(), told]);
}

fn listed_credential(id: &str) -> CredentialMetadataDto {
    CredentialMetadataDto {
        principal_id: id.to_owned(),
        id: id.to_owned(),
        organization_id: "org".to_owned(),
        audience_id: "gateway".to_owned(),
        issued_at: 100,
        expires_at: None,
        revoked_at: None,
        grants: Vec::new(),
    }
}

#[tokio::test]
async fn spec_authz_009_made_again_is_listed_on_the_page_that_has_the_credential() {
    let world = world();
    let ids: Vec<_> = (0..MAX_LISTED_CREDENTIALS)
        .map(|index| format!("credential-{index:04}-{}", "x".repeat(80)))
        .collect();
    let outdated: BTreeSet<_> = [ids[1].clone(), ids.last().unwrap().clone()].into();
    *world.admin.listing.lock().unwrap() = Some(CredentialListing {
        credentials: ids.iter().map(|id| listed_credential(id)).collect(),
        outdated: outdated.clone(),
    });
    let (mut listed, mut named, mut params) = (Vec::new(), Vec::new(), json!({}));
    loop {
        let page = world.list(params).await.unwrap();
        let page: CredentialsListResult = serde_json::from_value(page).unwrap();
        let on_page: Vec<_> = page.items.into_iter().map(|row| row.id).collect();
        let expected = on_page.iter().filter(|id| outdated.contains(*id));
        let expected: Vec<_> = expected.cloned().collect();
        assert_eq!(page.outdated.clone().unwrap_or_default(), expected);
        named.push(page.outdated);
        listed.extend(on_page);
        let Some(next) = page.next else { break };
        params = json!({ "after": next });
    }
    assert_eq!(listed, ids);
    assert!(named.len() > 2 && named[0].is_some() && named[1].is_none());
    assert!(named.last().unwrap().is_some());
}

#[tokio::test]
async fn what_does_not_hold_together_is_refused_before_the_store() {
    let world = world();
    world.fail(CredentialAdminError::Unavailable);
    let with = |field: &str, value: Value| {
        let mut params = reader("r-1");
        params[field] = value;
        params
    };
    let mut elsewhere = reader("r-1");
    elsewhere["membership"]["organizationId"] = json!("other");
    let mut someone = reader("r-1");
    someone["membership"]["principalId"] = json!("someone");
    let mut disabled = reader("r-1");
    disabled["membership"]["state"] = json!("disabled");
    for params in [
        with("requestId", json!("")),
        with("requestId", json!("x".repeat(201))),
        with("expiresAtSeconds", json!(NOW)),
        with("expiresAtSeconds", json!(9_007_199_254_740_992_u64)),
        with("grants", json!([])),
        elsewhere,
        someone,
        disabled,
    ] {
        assert_eq!(world.issue(params).await, nothing("invalid_request"));
    }
    for client in ["", "bad:key", "a/b", &"x".repeat(65)] {
        assert_eq!(world.window(client).await, nothing("invalid_request"));
    }
    let nobody = world.list(json!({ "after": "" })).await;
    assert_eq!(nobody, nothing("invalid_request"));
    for (request, credential) in [(" ", "first"), (&"x".repeat(201), "first"), ("r-1", "")] {
        let refused = world.revoke(request, credential).await;
        assert_eq!(refused, nothing("invalid_request"));
    }
}

#[tokio::test]
async fn a_store_that_refuses_changed_nothing_and_one_that_fails_may_have() {
    use CredentialAdminError::*;
    let world = world();
    for (error, code) in [
        (Conflict, "credential_conflict"),
        (OriginRecoveryRequired, "credential_conflict"),
        (Capacity, "credential_capacity"),
    ] {
        world.fail(error);
        assert_eq!(world.issue(reader("r-1")).await, nothing(code));
        assert_eq!(world.window("laptop").await, nothing(code));
        assert_eq!(world.revoke("r-1", "first").await, nothing(code));
    }
    world.fail(NotFound);
    let gone = nothing("credential_not_found");
    assert_eq!(world.window("laptop").await, gone);
    assert_eq!(world.revoke("r-1", "first").await, gone);
    world.fail(NameRequired);
    let unnamed = world.issue(reader("r-1")).await;
    assert_eq!(unnamed, nothing("display_name_required"));
    world.fail(Unavailable);
    let lost = unknown("credential_store_unavailable");
    assert_eq!(world.issue(reader("r-1")).await, lost);
    assert_eq!(world.window("laptop").await, lost);
    assert_eq!(world.revoke("r-1", "first").await, lost);
    let (_, code, _) = world.list(json!({})).await.unwrap_err();
    assert_eq!(code, "credential_store_unavailable");
}

#[tokio::test]
async fn a_gateway_without_a_store_says_so() {
    let mut world = world();
    world.area.admin = None;
    world.area.windows = None;
    let refused = nothing("credential_store_unavailable");
    assert_eq!(world.issue(reader("r-1")).await, refused);
    assert_eq!(world.window("laptop").await, refused);
    assert_eq!(world.list(json!({})).await, refused);
    assert_eq!(world.revoke("r-1", "first").await, refused);
}

#[tokio::test]
async fn a_window_credential_names_its_client_and_who_asked() {
    let world = world();
    let issued = world.window("laptop-1").await.unwrap();
    assert_eq!(issued["secret"], "s3cret");
    let id = issued["credential"]["id"].as_str().unwrap();
    assert!(id.starts_with("host-client:laptop-1:"), "{id}");
    let asked = world.windows.asked.lock().unwrap();
    assert_eq!(
        asked[0].minter_credential_id,
        caller().credential().as_str()
    );
    assert_eq!(asked[0].lifetime_seconds, None);
}

#[tokio::test]
async fn a_credential_of_another_gateway_is_not_ours_to_revoke() {
    let mut world = world();
    world.area.audience = AudienceId::new("elsewhere").unwrap();
    assert_eq!(world.revoke("r-1", "first").await, nothing("not_allowed"));
    let elsewhere = support::caller();
    let params = json!({ "requestId": "r-1", "credentialId": "first" });
    let refused = ask::<CredentialsRevoke>(&world.area, &elsewhere, params).await;
    assert_eq!(refused, nothing("not_allowed"));
}

#[tokio::test]
async fn a_revoke_whose_tunnel_secret_stays_says_that_it_happened_in_part() {
    let world = world();
    world.tunnels.fails.store(true, Ordering::SeqCst);
    let revoked = world.revoke("r-1", "first").await;
    assert_eq!(revoked, unknown("audit_unavailable"));
    let listed = world.list(json!({})).await.unwrap();
    assert_eq!(listed["items"][0]["revokedAtSeconds"], NOW);
}

#[tokio::test]
async fn no_code_is_claimed_while_its_credential_is_revoked() {
    let world = world();
    world.revoke("r-1", "first").await.unwrap();
    assert_eq!(*world.admin.claimable.lock().unwrap(), [false]);
    assert!(!world.codes.held.load(Ordering::SeqCst));
}

#[tokio::test]
async fn a_new_person_with_a_credential_is_told_to_the_enterprise() {
    let enterprise = support::World::served();
    let reads = enterprise.registry.reads.clone();
    let mut world = world();
    world.area.linked = enterprise.area().linked;
    world.issue(reader("r-1")).await.unwrap();
    assert_eq!(reads.load(Ordering::SeqCst), 0);
    let mut someone = reader("r-2");
    someone["principal"] = json!({ "id": "sam", "kind": "human", "displayName": "Sam" });
    someone["membership"]["id"] = json!("sam");
    someone["membership"]["principalId"] = json!("sam");
    world.issue(someone).await.unwrap();
    assert_eq!(reads.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_login_code_waits_for_its_credential_until_it_is_withdrawn() {
    let world = world();
    let minted = world.code().await.unwrap();
    assert_eq!(
        (&minted["code"], &minted["expiresAtSeconds"]),
        (&json!("c0de"), &json!(NOW + 120))
    );
    let id = minted["credentialId"].as_str().unwrap();
    assert!(id.starts_with("browser-"));
    let withdrawn = world.revoke("r-1", id).await;
    assert_eq!(withdrawn, unknown("credential_not_found"));
    assert!(world.codes.waiting.lock().unwrap().is_empty());
    let nobody = world.revoke("r-1", id).await;
    assert_eq!(nobody, nothing("credential_not_found"));

    *world.codes.refuses.lock().unwrap() = Some(NotMinted::TooMany);
    assert_eq!(world.code().await, nothing("browser_login_codes_full"));
    *world.codes.refuses.lock().unwrap() = Some(NotMinted::Unavailable);
    assert_eq!(world.code().await, nothing("unavailable"));
}
