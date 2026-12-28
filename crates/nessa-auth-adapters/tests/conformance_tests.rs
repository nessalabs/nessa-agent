use nessa_auth::adapters::listing::ListingFeed;
use nessa_auth::application::directory_feed::DirectoryFeed;
use nessa_auth::application::managed_people::ManagedPeople;
use nessa_auth::{
    adapters::listing::test_support::listed, adapters::listing::test_support::FixedClock,
    adapters::listing::test_support::MemoryList,
};
use nessa_auth::{
    adapters::oidc::default_name_claims, adapters::oidc::EmailTrust, adapters::oidc::OidcSettings,
    adapters::oidc::OidcVerifier, adapters::oidc::Tenancy,
};
use nessa_auth::{
    adapters::oidc::test_support::Provider, adapters::oidc::test_support::Signer,
    adapters::oidc::test_support::ISSUER,
};
use nessa_auth::{
    adapters::workos::ApiAnswer, adapters::workos::WorkosApi, adapters::workos::WorkosDirectory,
    adapters::workos::WorkosSettings,
};
use nessa_auth::{
    application::contract_tests::identity_provider_contract,
    application::contract_tests::HostedStore, application::contract_tests::ProviderChange,
    application::contract_tests::ProviderHarness, application::contract_tests::ProviderRole,
    application::contract_tests::Tenant, application::contract_tests::TokenRequest,
    application::contract_tests::CONTRACT_NOW,
};
use nessa_auth::{
    application::identity_verifier::ExternalRole, application::identity_verifier::IdentityVerifier,
    application::identity_verifier::ListingNudge, application::identity_verifier::MembershipSource,
    application::identity_verifier::PresentedToken,
};
use nessa_auth::{
    application::ports::AccessError, application::ports::CredentialEvidence,
    application::ports::PortFuture,
};
use nessa_auth_adapters::local::contract_store::{fresh_store, FreshStore};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const CLIENT: &str = "client-1";
const ORGANIZATION: &str = "org_acme";
const POOL: &str = "acme-pool";

fn oidc(tenancy: Tenancy, role_claim: &str, admin_role: &str) -> OidcSettings {
    OidcSettings {
        issuer: ISSUER.into(),
        client_id: CLIENT.into(),
        token_audience: CLIENT.into(),
        audience: "acme".into(),
        tenancy,
        role_claim: Some(role_claim.into()),
        admin_role: admin_role.into(),
        name_claims: default_name_claims(),
        email_trust: EmailTrust::Claim,
        scopes: vec!["profile".into(), "email".into()],
        authorize_parameters: vec![],
        presented_token: PresentedToken::IdToken,
    }
}

fn identity_claims(request: &TokenRequest<'_>) -> Map<String, Value> {
    let mut claims = Map::new();
    claims.insert("iss".into(), json!(ISSUER));
    claims.insert("aud".into(), json!(CLIENT));
    claims.insert("sub".into(), json!(request.subject));
    claims.insert("iat".into(), json!(request.issued_at));
    claims.insert("exp".into(), json!(request.expires_at));
    if let Some(name) = request.name {
        claims.insert("name".into(), json!(name));
    }
    if let Some(email) = request.email {
        claims.insert("email".into(), json!(email));
        claims.insert("email_verified".into(), json!(true));
    }
    claims
}

fn role_text(role: ProviderRole) -> &'static str {
    match role {
        ProviderRole::Admin => "admin",
        ProviderRole::Member => "member",
        ProviderRole::Unknown => "owner",
    }
}

fn evidence(token: String) -> Option<CredentialEvidence> {
    Some(CredentialEvidence::new(token.into_bytes()).unwrap())
}

struct Base {
    signer: Signer,
    verifier: Arc<OidcVerifier>,
    fresh: FreshStore,
}

impl Base {
    fn new(settings: OidcSettings) -> Self {
        let signer = Signer::new("k1");
        let verifier = Arc::new(OidcVerifier::new(settings, Provider::serving(&[&signer])));
        Self {
            signer,
            verifier,
            fresh: fresh_store(),
        }
    }
}

struct TokenOnly(Base);

impl ProviderHarness for TokenOnly {
    fn source(&self) -> MembershipSource {
        MembershipSource::Token
    }
    fn verifier(&self) -> Arc<dyn IdentityVerifier> {
        self.0.verifier.clone()
    }
    fn feed(&self) -> Option<Arc<dyn DirectoryFeed>> {
        None
    }
    fn organization(&self) -> String {
        ORGANIZATION.into()
    }
    fn mint(&self, request: &TokenRequest<'_>) -> Option<CredentialEvidence> {
        let mut claims = identity_claims(request);
        let organization = match request.tenant {
            Tenant::Own => ORGANIZATION,
            Tenant::Other => "org_other",
        };
        claims.insert("org_id".into(), json!(organization));
        claims.insert("role".into(), json!(role_text(request.role)));
        evidence(self.0.signer.sign(Value::Object(claims)))
    }
    fn change(&self, _subject: &str, _change: ProviderChange<'_>) {
        panic!("a provider that only issues tokens has no directory to change");
    }
    fn store(&self) -> HostedStore {
        self.0.fresh.hosted()
    }
}

struct RosterOnly(Base);

impl ProviderHarness for RosterOnly {
    fn source(&self) -> MembershipSource {
        MembershipSource::Roster
    }
    fn verifier(&self) -> Arc<dyn IdentityVerifier> {
        self.0.verifier.clone()
    }
    fn feed(&self) -> Option<Arc<dyn DirectoryFeed>> {
        None
    }
    fn organization(&self) -> String {
        POOL.into()
    }
    fn mint(&self, request: &TokenRequest<'_>) -> Option<CredentialEvidence> {
        if request.tenant == Tenant::Other {
            return None;
        }
        let mut claims = identity_claims(request);
        claims.insert("role".into(), json!(role_text(request.role)));
        evidence(self.0.signer.sign(Value::Object(claims)))
    }
    fn change(&self, _subject: &str, _change: ProviderChange<'_>) {
        panic!("with a roster the provider only signs people in");
    }
    fn store(&self) -> HostedStore {
        self.0.fresh.hosted()
    }
}

struct Groups {
    base: Base,
    list: Arc<MemoryList>,
    feed: Arc<ListingFeed<Arc<MemoryList>>>,
    managed: bool,
}

struct NoNudge;

impl ListingNudge for NoNudge {
    fn nudge(&self) {}
}

impl ProviderHarness for Groups {
    fn source(&self) -> MembershipSource {
        MembershipSource::Listing
    }
    fn verifier(&self) -> Arc<dyn IdentityVerifier> {
        self.base.verifier.clone()
    }
    fn feed(&self) -> Option<Arc<dyn DirectoryFeed>> {
        Some(self.feed.clone())
    }
    fn organization(&self) -> String {
        POOL.into()
    }
    fn mint(&self, request: &TokenRequest<'_>) -> Option<CredentialEvidence> {
        if request.tenant == Tenant::Other {
            return None;
        }
        let mut claims = identity_claims(request);
        let groups = match request.role {
            ProviderRole::Admin => json!(["staff", "admins"]),
            ProviderRole::Member => json!(["staff"]),
            ProviderRole::Unknown => json!(["owners"]),
        };
        claims.insert("cognito:groups".into(), groups);
        evidence(self.base.signer.sign(Value::Object(claims)))
    }
    fn change(&self, subject: &str, change: ProviderChange<'_>) {
        match change {
            ProviderChange::Member { role, name } => self.list.set(listed(
                subject,
                match role {
                    ProviderRole::Admin => ExternalRole::Admin,
                    ProviderRole::Member | ProviderRole::Unknown => ExternalRole::Member,
                },
                name,
            )),
            ProviderChange::Removed => self.list.remove(subject),
        }
    }
    fn store(&self) -> HostedStore {
        let mut hosted = self.base.fresh.hosted();
        if self.managed {
            hosted.people = Arc::new(ManagedPeople {
                provider: self.list.clone(),
                requests: self.base.fresh.people.clone(),
                nudge: Arc::new(NoNudge),
            });
        }
        hosted
    }
    fn manages_people(&self) -> bool {
        self.managed
    }
    fn accept_invite(&self, email: &str) -> Option<String> {
        self.list.accept(email)
    }
}

#[derive(Default)]
struct WorkosState {
    members: BTreeMap<String, &'static str>,
    names: BTreeMap<String, String>,
    events: Vec<Value>,
    listed_at: usize,
}

#[derive(Default)]
struct FakeWorkos(Mutex<WorkosState>);

fn membership(user: &str, role: &str) -> Value {
    json!({"object": "organization_membership", "id": format!("om_{user}"), "user_id": user,
           "organization_id": ORGANIZATION, "role": {"slug": role}, "status": "active"})
}

fn workos_user(user: &str, name: Option<&String>) -> Value {
    let (first, last) = match name.and_then(|name| name.split_once(' ')) {
        Some((first, last)) => (Some(first), Some(last)),
        None => (name.map(String::as_str), None),
    };
    json!({"object": "user", "id": user, "email": format!("{user}@example.com"),
           "email_verified": true, "first_name": first, "last_name": last})
}

fn query<'a>(path: &'a str, name: &str) -> Option<&'a str> {
    path.split(['?', '&'])
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value)
}

impl WorkosApi for FakeWorkos {
    fn get<'a>(&'a self, path: &'a str) -> PortFuture<'a, ApiAnswer> {
        Box::pin(async move {
            let mut state = self.0.lock().unwrap();
            let body = if path.starts_with("/events?") {
                let from = match query(path, "after") {
                    Some(after) => after
                        .strip_prefix("evt_")
                        .and_then(|number| number.parse::<usize>().ok())
                        .ok_or(AccessError::Unavailable)?,
                    None => state.listed_at,
                };
                json!({"data": state.events[from.min(state.events.len())..], "list_metadata": {}})
            } else if path.starts_with("/user_management/organization_memberships?") {
                state.listed_at = state.events.len();
                let data: Vec<Value> = state
                    .members
                    .iter()
                    .map(|(user, role)| membership(user, role))
                    .collect();
                json!({"data": data, "list_metadata": {"after": null}})
            } else if path.starts_with("/user_management/users?") {
                let data: Vec<Value> = state
                    .members
                    .keys()
                    .map(|user| workos_user(user, state.names.get(user)))
                    .collect();
                json!({"data": data, "list_metadata": {"after": null}})
            } else if let Some(user) = path.strip_prefix("/user_management/users/") {
                workos_user(user, state.names.get(user))
            } else {
                return Err(AccessError::Unavailable);
            };
            Ok(ApiAnswer {
                status: 200,
                body: body.to_string().into_bytes(),
            })
        })
    }
}

struct Workos {
    base: Base,
    api: Arc<FakeWorkos>,
    feed: Arc<WorkosDirectory>,
}

impl ProviderHarness for Workos {
    fn source(&self) -> MembershipSource {
        MembershipSource::Feed
    }
    fn verifier(&self) -> Arc<dyn IdentityVerifier> {
        self.base.verifier.clone()
    }
    fn feed(&self) -> Option<Arc<dyn DirectoryFeed>> {
        Some(self.feed.clone())
    }
    fn organization(&self) -> String {
        ORGANIZATION.into()
    }
    fn mint(&self, request: &TokenRequest<'_>) -> Option<CredentialEvidence> {
        let mut claims = identity_claims(request);
        claims.remove("name");
        claims.remove("email");
        claims.remove("email_verified");
        let organization = match request.tenant {
            Tenant::Own => ORGANIZATION,
            Tenant::Other => "org_other",
        };
        claims.insert("aud".into(), json!("client_environment"));
        claims.insert("client_id".into(), json!(CLIENT));
        claims.insert("org_id".into(), json!(organization));
        claims.insert("role".into(), json!(role_text(request.role)));
        evidence(self.base.signer.sign_with(
            json!({"alg": "ES256", "kid": "k1", "typ": "at+jwt"}),
            Value::Object(claims),
        ))
    }
    fn change(&self, subject: &str, change: ProviderChange<'_>) {
        let mut state = self.api.0.lock().unwrap();
        let (kind, role) = match change {
            ProviderChange::Member { role, name } => {
                if let Some(name) = name {
                    state.names.insert(subject.to_owned(), name.to_owned());
                }
                let kind = if state.members.contains_key(subject) {
                    "organization_membership.updated"
                } else {
                    "organization_membership.created"
                };
                state.members.insert(subject.to_owned(), role_text(role));
                (kind, role_text(role))
            }
            ProviderChange::Removed => {
                state.members.remove(subject);
                ("organization_membership.deleted", "member")
            }
        };
        let id = format!("evt_{}", state.events.len() + 1);
        state
            .events
            .push(json!({"object": "event", "id": id, "event": kind,
            "data": membership(subject, role)}));
    }
    fn store(&self) -> HostedStore {
        self.base.fresh.hosted()
    }
}

#[tokio::test]
async fn spec_idp_001_plain_oidc_with_an_organization_claim_conforms_as_a_token_source() {
    let harness = TokenOnly(Base::new(oidc(
        Tenancy::Claim {
            name: "org_id".into(),
            value: ORGANIZATION.into(),
        },
        "role",
        "admin",
    )));
    identity_provider_contract(&harness).await;
}

#[tokio::test]
async fn spec_idp_001_plain_oidc_for_a_whole_issuer_conforms_with_a_roster() {
    let harness = RosterOnly(Base::new(oidc(
        Tenancy::WholeIssuer {
            organization: POOL.into(),
        },
        "role",
        "admin",
    )));
    identity_provider_contract(&harness).await;
}

#[tokio::test]
async fn spec_idp_001_workos_conforms_as_a_feed_source() {
    let settings = WorkosSettings {
        issuer: ISSUER.into(),
        client_id: CLIENT.into(),
        token_audience: "client_environment".into(),
        audience: "acme".into(),
        organization: ORGANIZATION.into(),
        admin_role: "admin".into(),
        scopes: vec!["profile".into(), "email".into(), "offline_access".into()],
    };
    let api = Arc::new(FakeWorkos::default());
    let harness = Workos {
        base: Base::new(settings.oidc()),
        feed: Arc::new(WorkosDirectory::new(settings, api.clone())),
        api,
    };
    identity_provider_contract(&harness).await;
}

fn groups(managed: bool) -> Groups {
    let list = Arc::new(MemoryList::default());
    list.set(listed("first_admin", ExternalRole::Admin, None));
    Groups {
        base: Base::new(oidc(
            Tenancy::WholeIssuer {
                organization: POOL.into(),
            },
            "cognito:groups",
            "admins",
        )),
        feed: Arc::new(ListingFeed::new(
            list.clone(),
            POOL,
            Arc::new(FixedClock(CONTRACT_NOW)),
        )),
        list,
        managed,
    }
}

#[tokio::test]
async fn spec_idp_001_a_member_list_with_a_list_valued_role_claim_conforms_as_a_listing_source() {
    identity_provider_contract(&groups(false)).await;
}

#[tokio::test]
async fn spec_idp_006_a_member_list_that_manages_people_conforms() {
    identity_provider_contract(&groups(true)).await;
}
