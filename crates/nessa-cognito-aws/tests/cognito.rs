use std::{sync::Arc, time::Duration};

use nessa_auth::{
    adapters::{
        listing::{ListedMember, ListingFeed, MemberList},
        oidc::{
            default_name_claims,
            test_support::{Provider, Signer},
            EmailTrust, OidcSettings, OidcVerifier, Tenancy,
        },
    },
    application::{
        contract_tests::{
            identity_provider_contract, HostedStore, ProviderChange, ProviderHarness, ProviderRole,
            Tenant, TokenRequest, CONTRACT_NOW,
        },
        directory_feed::{DirectoryFeed, FollowDirectory},
        hosted_people::{HostedPeopleError, InviteRequest, MemberManagement},
        identity_verifier::{
            ExternalRole, IdentityVerifier, ListingNudge, MembershipSource, PresentedToken,
        },
        managed_people::ManagedPeople,
        ports::{AccessError, Clock, CredentialEvidence},
    },
    domain::{NormalizedEmail, PersonName},
};
use nessa_auth_adapters::local::contract_store::{fresh_store, FreshStore};
use nessa_aws::{
    sigv4::{self, Request, Signing},
    AwsKeys, SecretValue, StaticKeys,
};
use nessa_cognito_aws::{
    fake::{FakeCognito, ACCESS_KEY, SECRET_KEY, SERVICE},
    CognitoConfig, CognitoUsers, CALL_SPACING, DEFAULT_CALL_TIMEOUT, MAX_POOL_USERS,
};
use serde_json::{json, Map, Value};

const POOL: &str = "us-test-1_Contract0";
const ISSUER: &str = "https://cognito-idp.us-test-1.amazonaws.com/us-test-1_Contract0";
const CLIENT: &str = "client-1";
const ADMINS: &str = "admins";

fn keys(access_key: &str, secret: &str) -> Arc<StaticKeys> {
    Arc::new(StaticKeys(AwsKeys {
        access_key: access_key.to_owned(),
        secret_key: SecretValue::new(secret),
        session_token: None,
        expires_at_ms: None,
    }))
}

fn config(fake: &FakeCognito) -> CognitoConfig {
    CognitoConfig {
        region: fake.region(),
        user_pool_id: POOL.to_owned(),
        issuer: ISSUER.to_owned(),
        admin_group: ADMINS.to_owned(),
        endpoint: Some(fake.endpoint()),
        call_timeout: DEFAULT_CALL_TIMEOUT,
    }
}

fn pool() -> FakeCognito {
    FakeCognito::start(POOL, &[ADMINS, "owners", "staff"]).unwrap()
}

fn users(fake: &FakeCognito) -> CognitoUsers {
    CognitoUsers::new(config(fake), keys(ACCESS_KEY, SECRET_KEY)).unwrap()
}

fn asks(address: &str, role: ExternalRole, name: Option<&str>) -> InviteRequest {
    InviteRequest {
        email: NormalizedEmail::parse(address).unwrap(),
        role,
        display_name: name.map(|name| PersonName::new(name).unwrap()),
    }
}

fn admin(fake: &FakeCognito, subject: &str) {
    assert!(fake.change_user(subject, |user| {
        user.groups.insert(ADMINS.to_owned());
    }));
}

async fn listed(users: &CognitoUsers) -> Result<Vec<ListedMember>, AccessError> {
    let mut members = users.list(POOL, 0).await?;
    members.sort_by(|left, right| left.subject.cmp(&right.subject));
    Ok(members)
}

async fn subjects(users: &CognitoUsers) -> Vec<String> {
    listed(users)
        .await
        .unwrap()
        .into_iter()
        .map(|member| member.subject)
        .collect()
}

struct FixedClock;

impl Clock for FixedClock {
    fn unix_milliseconds(&self) -> u64 {
        CONTRACT_NOW * 1000
    }
}

struct NoNudge;

impl ListingNudge for NoNudge {
    fn nudge(&self) {}
}

struct Cognito {
    fake: FakeCognito,
    users: Arc<CognitoUsers>,
    feed: Arc<ListingFeed<Arc<CognitoUsers>>>,
    signer: Signer,
    verifier: Arc<OidcVerifier>,
    fresh: FreshStore,
}

fn harness() -> Cognito {
    let fake = pool();
    fake.put_user("first_admin", Some("first@example.com"), None);
    admin(&fake, "first_admin");
    let users = Arc::new(users(&fake));
    let signer = Signer::new("k1");
    let settings = OidcSettings {
        issuer: ISSUER.into(),
        client_id: CLIENT.into(),
        token_audience: CLIENT.into(),
        audience: "acme".into(),
        tenancy: Tenancy::WholeIssuer {
            organization: POOL.into(),
        },
        role_claim: Some("cognito:groups".into()),
        admin_role: ADMINS.into(),
        name_claims: default_name_claims(),
        email_trust: EmailTrust::Claim,
        scopes: vec!["profile".into(), "email".into()],
        authorize_parameters: vec![],
        presented_token: PresentedToken::IdToken,
    };
    Cognito {
        verifier: Arc::new(OidcVerifier::new(
            settings,
            Provider::serving_as(ISSUER, &[&signer]),
        )),
        feed: Arc::new(ListingFeed::new(users.clone(), POOL, Arc::new(FixedClock))),
        users,
        signer,
        fresh: fresh_store(),
        fake,
    }
}

impl ProviderHarness for Cognito {
    fn source(&self) -> MembershipSource {
        MembershipSource::Listing
    }
    fn verifier(&self) -> Arc<dyn IdentityVerifier> {
        self.verifier.clone()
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
        let mut claims = Map::new();
        claims.insert("iss".into(), json!(ISSUER));
        claims.insert("aud".into(), json!(CLIENT));
        claims.insert("token_use".into(), json!("id"));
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
        let groups = match request.role {
            ProviderRole::Admin => json!(["staff", ADMINS]),
            ProviderRole::Member => json!(["staff"]),
            ProviderRole::Unknown => json!(["owners"]),
        };
        claims.insert("cognito:groups".into(), groups);
        Some(CredentialEvidence::new(self.signer.sign(Value::Object(claims)).into_bytes()).unwrap())
    }
    fn change(&self, subject: &str, change: ProviderChange<'_>) {
        match change {
            ProviderChange::Member { role, name } => {
                let email = format!("{subject}@example.com");
                self.fake.put_user(subject, Some(&email), name);
                let group = match role {
                    ProviderRole::Admin => ADMINS,
                    ProviderRole::Member => "staff",
                    ProviderRole::Unknown => "owners",
                };
                assert!(self.fake.change_user(subject, |user| {
                    user.groups.insert(group.to_owned());
                }));
            }
            ProviderChange::Removed => self.fake.delete_user(subject),
        }
    }
    fn store(&self) -> HostedStore {
        let mut hosted = self.fresh.hosted();
        hosted.people = Arc::new(ManagedPeople {
            provider: self.users.clone(),
            requests: self.fresh.people.clone(),
            nudge: Arc::new(NoNudge),
        });
        hosted
    }
    fn manages_people(&self) -> bool {
        true
    }
    fn accept_invite(&self, email: &str) -> Option<String> {
        self.fake.accept_invite(email)
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_idp_004_cognito_conforms_as_a_listing_that_manages_people() {
    identity_provider_contract(&harness()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_idp_004_the_whole_pool_is_read_across_pages() {
    let fake = pool();
    for number in 0..130 {
        let subject = format!("user-{number:03}");
        fake.put_user(&subject, Some(&format!("{subject}@example.com")), None);
        if number % 2 == 0 {
            admin(&fake, &subject);
        }
    }
    let users = users(&fake);
    let expected: Vec<String> = (0..130).map(|number| format!("user-{number:03}")).collect();
    for page_size in [60, 7] {
        fake.set_page_size(page_size);
        fake.forget_calls();
        let members = listed(&users).await.unwrap();
        let read: Vec<&str> = members
            .iter()
            .map(|member| member.subject.as_str())
            .collect();
        assert_eq!(read, expected, "pages of {page_size}");
        assert!(members
            .iter()
            .enumerate()
            .all(|(number, member)| { (member.role == ExternalRole::Admin) == (number % 2 == 0) }));
        let pages = 130_usize.div_ceil(page_size);
        let calls = fake.calls();
        assert_eq!(
            calls.iter().filter(|call| *call == "ListUsers").count(),
            pages
        );
        assert_eq!(
            calls
                .iter()
                .filter(|call| *call == "ListUsersInGroup")
                .count(),
            pages
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_idp_004_only_enabled_confirmed_users_are_members_with_their_group_and_profile() {
    let fake = pool();
    fake.put_user("member", Some("member@example.com"), Some("Mary Member"));
    fake.put_user("admin", Some("admin@example.com"), None);
    admin(&fake, "admin");
    fake.put_user("federated", None, None);
    fake.put_user("disabled", None, None);
    fake.put_user("invited", Some("invited@example.com"), None);
    fake.put_user("unconfirmed", None, None);
    fake.put_user("reset", None, None);
    fake.put_user("unverified", Some("unverified@example.com"), None);
    fake.put_user("owner", None, None);
    let set = |subject: &str, change: fn(&mut nessa_cognito_aws::fake::FakeUser)| {
        assert!(fake.change_user(subject, change));
    };
    set("federated", |user| user.status = "EXTERNAL_PROVIDER".into());
    set("disabled", |user| {
        user.enabled = false;
        user.groups.insert(ADMINS.into());
    });
    set("invited", |user| {
        user.status = "FORCE_CHANGE_PASSWORD".into();
        user.groups.insert(ADMINS.into());
    });
    set("unconfirmed", |user| user.status = "UNCONFIRMED".into());
    set("reset", |user| user.status = "RESET_REQUIRED".into());
    set("unverified", |user| {
        user.attributes
            .insert("email_verified".into(), "false".into());
    });
    set("owner", |user| {
        user.groups.insert("owners".into());
    });
    let members = listed(&users(&fake)).await.unwrap();
    let shown: Vec<(&str, ExternalRole, Option<&str>, Option<&str>)> = members
        .iter()
        .map(|member| {
            (
                member.subject.as_str(),
                member.role,
                member.profile.display_name.as_deref(),
                member.profile.email.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            (
                "admin",
                ExternalRole::Admin,
                None,
                Some("admin@example.com")
            ),
            ("federated", ExternalRole::Member, None, None),
            (
                "member",
                ExternalRole::Member,
                Some("Mary Member"),
                Some("member@example.com")
            ),
            ("owner", ExternalRole::Member, None, None),
            ("unverified", ExternalRole::Member, None, None),
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_idp_004_the_subject_is_the_sub_attribute_never_the_username() {
    let fake = pool();
    fake.put_user("sub-1", None, None);
    assert!(fake.change_user("sub-1", |user| user.username = "mary".into()));
    let users = users(&fake);
    assert_eq!(subjects(&users).await, ["sub-1"]);
    users.remove("sub-1").await.unwrap();
    assert!(!fake.user("sub-1").unwrap().enabled);
    assert_eq!(users.remove("mary").await, Err(HostedPeopleError::NotFound));
}

async fn raw(fake: &FakeCognito, target: &str, content_type: &str, body: Value) -> (u16, String) {
    let body = body.to_string();
    let amz_date = sigv4::amz_date(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64,
    )
    .unwrap();
    let host = fake.endpoint().trim_start_matches("http://").to_owned();
    let headers = [
        ("content-type", content_type),
        ("host", host.as_str()),
        ("x-amz-date", amz_date.as_str()),
        ("x-amz-target", target),
    ];
    let authorization = sigv4::authorization(
        &Signing {
            access_key: ACCESS_KEY,
            secret_key: SECRET_KEY,
            region: &fake.region(),
            service: SERVICE,
            amz_date: &amz_date,
        },
        &Request {
            method: "POST",
            path: "/",
            query: "",
            headers: &headers,
            payload: body.as_bytes(),
        },
    );
    nessa_aws::install_tls_backend();
    let answer = reqwest::Client::new()
        .post(format!("{}/", fake.endpoint()))
        .header("authorization", authorization)
        .header("content-type", content_type)
        .header("x-amz-date", amz_date)
        .header("x-amz-target", target)
        .body(body)
        .send()
        .await
        .unwrap();
    let status = answer.status().as_u16();
    let body: Value = serde_json::from_slice(&answer.bytes().await.unwrap()).unwrap();
    (
        status,
        body["__type"].as_str().unwrap_or_default().to_owned(),
    )
}

const JSON: &str = "application/x-amz-json-1.1";
const LIST_USERS: &str = "AWSCognitoIdentityProviderService.ListUsers";
const CREATE_USER: &str = "AWSCognitoIdentityProviderService.AdminCreateUser";

#[tokio::test(flavor = "multi_thread")]
async fn spec_idp_005_the_pool_refuses_what_cognito_refuses() {
    let fake = pool();
    for number in 0..5 {
        fake.put_user(&format!("user-{number}"), None, None);
    }
    fake.set_page_size(2);
    let list = |body: Value| raw(&fake, LIST_USERS, JSON, body);
    let invalid = (400, "InvalidParameterException".to_owned());
    assert_eq!(list(json!({"UserPoolId": POOL})).await.0, 200);
    assert_eq!(
        list(json!({"UserPoolId": "us-test-1_Another0"})).await,
        (400, "ResourceNotFoundException".to_owned())
    );
    assert_eq!(list(json!({"UserPoolId": "no pool"})).await, invalid);
    assert_eq!(
        list(json!({"UserPoolId": POOL, "Limit": 61})).await,
        invalid
    );
    assert_eq!(
        list(json!({"UserPoolId": POOL, "PaginationToken": "page+1/2=="}))
            .await
            .0,
        200,
        "the token the first page gave"
    );
    for (altered, why) in [
        (
            json!({"UserPoolId": POOL, "PaginationToken": "page+9/2=="}),
            "never issued",
        ),
        (
            json!({"UserPoolId": POOL, "PaginationToken": "page 1/2=="}),
            "not echoed exactly",
        ),
        (
            json!({"UserPoolId": POOL, "PaginationToken": "page+1/2==", "Filter": "sub = \"a\""}),
            "issued for another filter",
        ),
    ] {
        assert_eq!(list(altered).await, invalid, "a token {why}");
    }
    assert_eq!(
        raw(
            &fake,
            "AWSCognitoIdentityProviderService.ListUsersInGroup",
            JSON,
            json!({"UserPoolId": POOL, "GroupName": ADMINS, "NextToken": "page+1/2=="})
        )
        .await,
        invalid,
        "a token issued by another operation"
    );
    assert_eq!(
        list(json!({"UserPoolId": POOL, "Filter": "sub = unquoted"})).await,
        invalid
    );
    assert_eq!(
        list(json!({"UserPoolId": POOL, "Filter": "custom:team = \"a\""})).await,
        invalid
    );
    assert_eq!(
        list(json!({"UserPoolId": POOL, "Page": 2})).await,
        (400, "SerializationException".to_owned())
    );
    let unknown = (400, "UnknownOperationException".to_owned());
    assert_eq!(
        raw(
            &fake,
            "AWSCognitoIdentityProviderService.ListEveryone",
            JSON,
            json!({"UserPoolId": POOL})
        )
        .await,
        unknown
    );
    assert_eq!(
        raw(
            &fake,
            "TrentService.ListUsers",
            JSON,
            json!({"UserPoolId": POOL})
        )
        .await,
        unknown
    );
    assert_eq!(
        raw(
            &fake,
            LIST_USERS,
            "application/json",
            json!({"UserPoolId": POOL})
        )
        .await,
        unknown
    );
    assert_eq!(
        raw(
            &fake,
            "AWSCognitoIdentityProviderService.ListUsersInGroup",
            JSON,
            json!({"UserPoolId": POOL, "GroupName": "nobody"})
        )
        .await,
        (400, "ResourceNotFoundException".to_owned())
    );
    let unsigned = reqwest::Client::new()
        .post(format!("{}/", fake.endpoint()))
        .header("content-type", JSON)
        .header("x-amz-target", LIST_USERS)
        .body(json!({"UserPoolId": POOL}).to_string())
        .send()
        .await
        .unwrap();
    assert_eq!(unsigned.status().as_u16(), 400);

    let create = |body: Value| raw(&fake, CREATE_USER, JSON, body);
    let new = |email: &str| {
        json!({"UserPoolId": POOL, "Username": email, "DesiredDeliveryMediums": ["EMAIL"],
               "UserAttributes": [{"Name": "email", "Value": email},
                                  {"Name": "email_verified", "Value": "true"}]})
    };
    assert_eq!(create(new("ada@example.com")).await.0, 200);
    assert_eq!(
        create(new("ada@example.com")).await,
        (400, "UsernameExistsException".to_owned())
    );
    assert_eq!(
        create(json!({"UserPoolId": POOL, "Username": "ned@example.com",
            "UserAttributes": [{"Name": "email", "Value": "ned@example.com"}]}))
        .await,
        invalid,
        "a message sent by SMS needs a phone number"
    );
    assert_eq!(
        create(json!({"UserPoolId": POOL, "Username": "ned@example.com",
            "DesiredDeliveryMediums": ["EMAIL"],
            "UserAttributes": [{"Name": "email_verified", "Value": "true"}]}))
        .await,
        invalid
    );
    assert_eq!(
        create(json!({"UserPoolId": POOL, "Username": "nobody@example.com",
            "MessageAction": "RESEND", "DesiredDeliveryMediums": ["EMAIL"]}))
        .await,
        (400, "UserNotFoundException".to_owned())
    );
    assert_eq!(
        create(json!({"UserPoolId": POOL, "Username": "user-1",
            "MessageAction": "RESEND", "DesiredDeliveryMediums": ["EMAIL"]}))
        .await,
        (400, "UnsupportedUserStateException".to_owned())
    );
    assert_eq!(
        raw(
            &fake,
            "AWSCognitoIdentityProviderService.AdminDisableUser",
            JSON,
            json!({"UserPoolId": POOL, "Username": "nobody"})
        )
        .await,
        (400, "UserNotFoundException".to_owned())
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_idp_005_a_wrong_key_scope_pool_or_group_reads_as_unavailable() {
    let fake = pool();
    fake.put_user("sub-1", Some("ada@example.com"), None);
    let with = |change: fn(&mut CognitoConfig), access_key: &str, secret: &str| {
        let mut config = config(&fake);
        change(&mut config);
        CognitoUsers::new(config, keys(access_key, secret)).unwrap()
    };
    let wrong = [
        with(|_| {}, ACCESS_KEY, "another-secret"),
        with(|_| {}, "AKIAANOTHERKEY000000", SECRET_KEY),
        with(
            |config| config.region = "us-east-1".into(),
            ACCESS_KEY,
            SECRET_KEY,
        ),
        with(
            |config| config.user_pool_id = "us-test-1_Another0".into(),
            ACCESS_KEY,
            SECRET_KEY,
        ),
        with(
            |config| config.admin_group = "no-such-group".into(),
            ACCESS_KEY,
            SECRET_KEY,
        ),
    ];
    for (number, users) in wrong.iter().enumerate() {
        assert_eq!(
            listed(users).await,
            Err(AccessError::Unavailable),
            "case {number}"
        );
        assert_eq!(
            users
                .invite(&asks("ned@example.com", ExternalRole::Admin, None))
                .await,
            Err(HostedPeopleError::Unavailable),
            "case {number}"
        );
        assert_eq!(
            users.remove("sub-1").await,
            Err(HostedPeopleError::Unavailable),
            "case {number}"
        );
        fake.change_user("sub-1", |user| user.enabled = true);
    }
    assert_eq!(fake.users().len(), 2);
    assert_eq!(subjects(&users(&fake)).await, ["sub-1"]);
    for refused in [
        CognitoConfig {
            region: "us test".into(),
            ..config(&fake)
        },
        CognitoConfig {
            user_pool_id: "pool id".into(),
            ..config(&fake)
        },
        CognitoConfig {
            admin_group: "a group".into(),
            ..config(&fake)
        },
        CognitoConfig {
            endpoint: Some("http://cognito.example".into()),
            ..config(&fake)
        },
    ] {
        assert!(CognitoUsers::new(refused, keys(ACCESS_KEY, SECRET_KEY)).is_err());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_idp_005_a_throttled_or_failed_read_changes_nothing() {
    let cognito = harness();
    let store = cognito.store();
    let poll = || async {
        FollowDirectory {
            feed: cognito.feed.as_ref(),
            members: store.members.as_ref(),
            organization: POOL,
            epoch: 1,
        }
        .poll(CONTRACT_NOW)
        .await
    };
    cognito.fake.put_user("sub-1", None, None);
    while {
        let report = poll().await.unwrap();
        report.applied > 0 || report.resynced
    } {}
    let before = store.members.feed_state().await.unwrap();

    cognito.fake.delete_user("sub-1");
    cognito.fake.set_throttled(true);
    assert_eq!(poll().await, Err(AccessError::Unavailable));
    assert_eq!(
        cognito
            .users
            .invite(&asks("ned@example.com", ExternalRole::Member, None))
            .await,
        Err(HostedPeopleError::Unavailable)
    );
    cognito.fake.set_throttled(false);
    for (operation, status, kind) in [
        ("ListUsers", 500, "InternalErrorException"),
        ("ListUsersInGroup", 400, "TooManyRequestsException"),
        ("ListUsers", 503, "ServiceUnavailable"),
    ] {
        cognito.fake.fail_next(operation, status, kind);
        assert_eq!(poll().await, Err(AccessError::Unavailable), "{kind}");
    }
    assert_eq!(store.members.feed_state().await.unwrap(), before);

    cognito.fake.put_user("first_admin", None, None);
    cognito.fake.change_user("first_admin", |user| {
        user.attributes
            .insert("custom:notes".into(), "x".repeat(1024 * 1024));
    });
    assert_eq!(
        poll().await,
        Err(AccessError::Unavailable),
        "an answer past 1 MiB"
    );
    assert_eq!(store.members.feed_state().await.unwrap(), before);

    cognito.fake.change_user("first_admin", |user| {
        user.attributes.remove("custom:notes");
    });
    assert!(poll().await.unwrap().resynced);
    assert_ne!(store.members.feed_state().await.unwrap(), before);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_idp_005_a_pool_past_the_cap_is_unavailable_and_pages_are_spaced() {
    let fake = pool();
    for number in 0..MAX_POOL_USERS {
        fake.put_user(&format!("user-{number:04}"), None, None);
    }
    let users = users(&fake);
    let started = std::time::Instant::now();
    assert_eq!(listed(&users).await.unwrap().len(), MAX_POOL_USERS);
    let pages = u32::try_from(MAX_POOL_USERS / 60).unwrap();
    assert!(
        started.elapsed() >= CALL_SPACING * (pages - 1),
        "{pages} pages took {:?}",
        started.elapsed()
    );
    assert!(started.elapsed() < Duration::from_secs(30));
    fake.put_user("one-too-many", None, None);
    fake.forget_calls();
    assert_eq!(listed(&users).await, Err(AccessError::Unavailable));
    assert_eq!(
        fake.calls().len(),
        MAX_POOL_USERS / 60,
        "the read stops at the page cap"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_idp_008_an_invite_creates_the_person_at_the_pool() {
    let fake = pool();
    fake.put_user("first", None, None);
    let users = users(&fake);
    let subject = users
        .invite(&asks(
            "Ned@Example.com",
            ExternalRole::Admin,
            Some("Ned New"),
        ))
        .await
        .unwrap();
    let made = fake.user(&subject).unwrap();
    assert_eq!(made.status, "FORCE_CHANGE_PASSWORD");
    assert!(made.enabled);
    assert_eq!(made.attributes["email"], "ned@example.com");
    assert_eq!(made.attributes["email_verified"], "true");
    assert_eq!(made.attributes["name"], "Ned New");
    assert!(made.groups.contains(ADMINS));
    assert_eq!(fake.invitations(), ["ned@example.com"]);
    assert_eq!(
        subjects(&users).await,
        ["first"],
        "an invite is not a member"
    );

    let waiting = users.invited().await.unwrap();
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0].subject, subject);
    assert_eq!(waiting[0].email.as_str(), "ned@example.com");
    assert_eq!(waiting[0].role, ExternalRole::Admin);
    assert_eq!(
        waiting[0].display_name.as_ref().map(PersonName::as_str),
        Some("Ned New")
    );
    assert!(waiting[0].at > 1_700_000_000);

    let plain = users
        .invite(&asks("plain@example.com", ExternalRole::Member, None))
        .await
        .unwrap();
    let made = fake.user(&plain).unwrap();
    assert!(made.groups.is_empty());
    assert!(!made.attributes.contains_key("name"));
    assert!(!fake
        .calls()
        .iter()
        .any(|call| call == "AdminRemoveUserFromGroup"));

    assert_eq!(fake.accept_invite("ned@example.com"), Some(subject.clone()));
    assert_eq!(subjects(&users).await, [subject, "first".to_owned()]);
    assert_eq!(users.invited().await.unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_idp_008_a_half_done_invite_is_repaired_by_asking_again() {
    let fake = pool();
    let users = users(&fake);
    let ask = asks("ned@example.com", ExternalRole::Admin, None);
    fake.fail_next("AdminAddUserToGroup", 500, "InternalErrorException");
    assert_eq!(
        users.invite(&ask).await,
        Err(HostedPeopleError::Unavailable)
    );
    let left = fake.users();
    assert_eq!(left.len(), 1, "the person was created");
    assert!(left[0].groups.is_empty(), "and is not an admin yet");

    let subject = users.invite(&ask).await.unwrap();
    assert_eq!(subject, left[0].subject);
    assert_eq!(fake.users().len(), 1);
    assert!(fake.user(&subject).unwrap().groups.contains(ADMINS));
    assert_eq!(fake.invitations(), ["ned@example.com", "ned@example.com"]);

    let member = asks("ned@example.com", ExternalRole::Member, None);
    assert_eq!(users.invite(&member).await.as_ref(), Ok(&subject));
    assert!(fake.user(&subject).unwrap().groups.is_empty());

    assert!(fake.change_user(&subject, |user| user.enabled = false));
    assert_eq!(users.invite(&ask).await.as_ref(), Ok(&subject));
    assert!(fake.user(&subject).unwrap().enabled);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_idp_008_a_refusal_after_the_first_change_is_unavailable() {
    let fake = pool();
    let users = users(&fake);
    let ask = asks("ned@example.com", ExternalRole::Admin, None);
    let unavailable = HostedPeopleError::Unavailable;

    fake.fail_next("AdminAddUserToGroup", 400, "UserNotFoundException");
    assert_eq!(users.invite(&ask).await, Err(unavailable));
    let invited = fake.users()[0].subject.clone();
    assert!(fake.change_user(&invited, |user| user.enabled = false));
    fake.fail_next("AdminCreateUser", 400, "UnsupportedUserStateException");
    assert_eq!(users.invite(&ask).await, Err(unavailable));
    assert!(fake.user(&invited).unwrap().enabled);
    fake.fail_next("AdminCreateUser", 400, "UnsupportedUserStateException");
    assert_eq!(users.invite(&ask).await, Err(HostedPeopleError::Conflict));

    fake.fail_next("AdminDeleteUser", 400, "UnsupportedUserStateException");
    assert_eq!(users.withdraw(&invited).await, Err(unavailable));
    fake.fail_after(1, "ListUsers", 400, "InvalidParameterException");
    assert_eq!(users.withdraw(&invited).await, Err(unavailable));
    let early = asks("early@example.com", ExternalRole::Member, None);
    let early = users.invite(&early).await.unwrap();
    fake.accept_invite_before("AdminDisableUser", "early@example.com");
    fake.fail_next("AdminEnableUser", 400, "InvalidParameterException");
    assert_eq!(users.withdraw(&early).await, Err(unavailable));

    fake.put_user("sub-1", None, None);
    fake.fail_next("AdminUserGlobalSignOut", 400, "UserNotFoundException");
    assert_eq!(users.remove("sub-1").await, Err(unavailable));
    fake.fail_next("AdminEnableUser", 400, "UserNotFoundException");
    assert_eq!(
        users.restore("sub-1", ExternalRole::Admin).await,
        Err(unavailable)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_idp_008_an_address_that_already_has_an_account_is_a_conflict() {
    let fake = pool();
    fake.put_user("sub-1", Some("ada@example.com"), None);
    let users = users(&fake);
    let ask = asks("ada@example.com", ExternalRole::Admin, None);
    assert_eq!(users.invite(&ask).await, Err(HostedPeopleError::Conflict));
    assert!(fake.change_user("sub-1", |user| user.enabled = false));
    assert_eq!(users.invite(&ask).await, Err(HostedPeopleError::Conflict));
    assert_eq!(fake.users().len(), 1);
    assert!(fake.user("sub-1").unwrap().groups.is_empty());
    assert!(fake.invitations().is_empty());
    assert_eq!(
        users
            .invite(&asks("\"odd\"@example.com", ExternalRole::Member, None))
            .await,
        Err(HostedPeopleError::Invalid)
    );
    assert!(!fake.calls().iter().any(|call| call == "AdminCreateUser"));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_idp_008_a_removal_disables_and_signs_out_and_a_restore_enables() {
    let fake = pool();
    fake.put_user("sub-1", None, None);
    fake.put_user("sub-2", None, None);
    let users = users(&fake);
    users.remove("sub-1").await.unwrap();
    let removed = fake.user("sub-1").unwrap();
    assert!(!removed.enabled);
    assert_eq!(removed.signed_out, 1);
    assert_eq!(subjects(&users).await, ["sub-2"]);
    users.remove("sub-1").await.unwrap();
    assert_eq!(
        users.set_role("sub-1", ExternalRole::Admin).await,
        Err(HostedPeopleError::Conflict)
    );
    assert!(fake.user("sub-1").unwrap().groups.is_empty());

    fake.forget_calls();
    fake.fail_next("AdminEnableUser", 500, "InternalErrorException");
    assert_eq!(
        users.restore("sub-1", ExternalRole::Admin).await,
        Err(HostedPeopleError::Unavailable)
    );
    let half = fake.user("sub-1").unwrap();
    assert!(!half.enabled, "a half-done restore lets nobody in");
    assert!(half.groups.contains(ADMINS));
    users.restore("sub-1", ExternalRole::Admin).await.unwrap();
    assert!(fake.user("sub-1").unwrap().enabled);
    let changes: Vec<String> = fake
        .calls()
        .into_iter()
        .filter(|call| call.starts_with("Admin"))
        .collect();
    assert_eq!(
        changes,
        ["AdminAddUserToGroup", "AdminEnableUser", "AdminEnableUser"]
    );
    assert_eq!(
        users.restore("sub-1", ExternalRole::Admin).await,
        Err(HostedPeopleError::Conflict)
    );

    for missing in ["sub-9", "a b", "a\"b", ""] {
        fake.forget_calls();
        assert_eq!(
            users.remove(missing).await,
            Err(HostedPeopleError::NotFound),
            "{missing:?}"
        );
        assert_eq!(
            users.restore(missing, ExternalRole::Member).await,
            Err(HostedPeopleError::NotFound)
        );
        assert_eq!(
            users.set_role(missing, ExternalRole::Member).await,
            Err(HostedPeopleError::NotFound)
        );
        assert!(!fake.calls().iter().any(|call| call.starts_with("Admin")));
    }

    fake.fail_next("AdminUserGlobalSignOut", 400, "TooManyRequestsException");
    assert_eq!(
        users.remove("sub-2").await,
        Err(HostedPeopleError::Unavailable)
    );
    assert!(!fake.user("sub-2").unwrap().enabled);
    users.remove("sub-2").await.unwrap();
    assert_eq!(fake.user("sub-2").unwrap().signed_out, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_idp_008_a_role_is_the_admin_group_and_changes_only_when_it_differs() {
    let fake = pool();
    fake.put_user("sub-1", None, None);
    fake.put_user("sub-0", None, None);
    admin(&fake, "sub-0");
    let users = users(&fake);
    users.set_role("sub-1", ExternalRole::Member).await.unwrap();
    users.set_role("sub-1", ExternalRole::Admin).await.unwrap();
    users.set_role("sub-1", ExternalRole::Admin).await.unwrap();
    assert!(fake.user("sub-1").unwrap().groups.contains(ADMINS));
    users.set_role("sub-1", ExternalRole::Member).await.unwrap();
    users.set_role("sub-1", ExternalRole::Member).await.unwrap();
    assert!(fake.user("sub-1").unwrap().groups.is_empty());
    let changes: Vec<String> = fake
        .calls()
        .into_iter()
        .filter(|call| call.starts_with("Admin"))
        .collect();
    assert_eq!(changes, ["AdminAddUserToGroup", "AdminRemoveUserFromGroup"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_idp_010_the_only_admin_of_the_pool_is_neither_removed_nor_made_a_member() {
    let fake = pool();
    for subject in ["sub-1", "sub-2", "sub-3"] {
        fake.put_user(subject, None, None);
    }
    admin(&fake, "sub-1");
    admin(&fake, "sub-2");
    assert!(fake.change_user("sub-2", |user| user.enabled = false));
    let users = users(&fake);
    assert_eq!(
        users.remove("sub-1").await,
        Err(HostedPeopleError::LastAdmin),
        "a disabled admin does not count"
    );
    assert_eq!(
        users.set_role("sub-1", ExternalRole::Member).await,
        Err(HostedPeopleError::LastAdmin)
    );
    assert!(!fake.calls().iter().any(|call| call.starts_with("Admin")));
    users.remove("sub-3").await.unwrap();
    users.set_role("sub-1", ExternalRole::Admin).await.unwrap();

    admin(&fake, "sub-3");
    assert!(fake.change_user("sub-3", |user| user.enabled = true));
    users.set_role("sub-1", ExternalRole::Member).await.unwrap();
    assert_eq!(
        users.remove("sub-3").await,
        Err(HostedPeopleError::LastAdmin)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_idp_010_two_admins_removed_at_once_leave_one() {
    let fake = pool();
    for subject in ["sub-1", "sub-2"] {
        fake.put_user(subject, None, None);
        admin(&fake, subject);
    }
    let users = Arc::new(users(&fake));
    let (first, second) = tokio::join!(users.remove("sub-1"), users.remove("sub-2"));
    assert!(
        matches!(
            (first, second),
            (Ok(()), Err(HostedPeopleError::LastAdmin))
                | (Err(HostedPeopleError::LastAdmin), Ok(()))
        ),
        "one goes and the other is refused"
    );
    assert_eq!(
        listed(&users)
            .await
            .unwrap()
            .iter()
            .filter(|member| member.role == ExternalRole::Admin)
            .count(),
        1
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_idp_008_only_a_waiting_invite_is_withdrawn() {
    let fake = pool();
    fake.put_user("member", Some("member@example.com"), None);
    let users = users(&fake);
    let invite = users
        .invite(&asks("ned@example.com", ExternalRole::Member, None))
        .await
        .unwrap();
    assert_eq!(
        users.withdraw("member").await,
        Err(HostedPeopleError::NotFound)
    );
    assert!(fake.user("member").is_some());
    users.withdraw(&invite).await.unwrap();
    assert_eq!(fake.user(&invite), None);
    assert_eq!(
        users.withdraw(&invite).await,
        Err(HostedPeopleError::NotFound)
    );
    assert!(users.invited().await.unwrap().is_empty());

    let taken = users
        .invite(&asks("ivy@example.com", ExternalRole::Member, None))
        .await
        .unwrap();
    fake.accept_invite("ivy@example.com").unwrap();
    assert_eq!(
        users.withdraw(&taken).await,
        Err(HostedPeopleError::NotFound)
    );
    assert!(fake.user(&taken).is_some());

    let disabled = users
        .invite(&asks("off@example.com", ExternalRole::Member, None))
        .await
        .unwrap();
    assert!(fake.change_user(&disabled, |user| user.enabled = false));
    assert!(users.invited().await.unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_idp_008_an_invite_accepted_while_it_is_withdrawn_keeps_its_account() {
    let fake = pool();
    let users = users(&fake);
    let early = users
        .invite(&asks("early@example.com", ExternalRole::Member, None))
        .await
        .unwrap();
    fake.accept_invite_before("AdminDisableUser", "early@example.com");
    assert_eq!(
        users.withdraw(&early).await,
        Err(HostedPeopleError::Conflict)
    );
    let kept = fake.user(&early).expect("the accepted account is kept");
    assert!(kept.enabled);
    assert_eq!(kept.status, "CONFIRMED");
    assert_eq!(subjects(&users).await, vec![early.clone()]);

    let late = users
        .invite(&asks("late@example.com", ExternalRole::Member, None))
        .await
        .unwrap();
    fake.accept_invite_before("AdminDeleteUser", "late@example.com");
    users.withdraw(&late).await.unwrap();
    assert_eq!(
        fake.user(&late),
        None,
        "a disabled invite cannot be accepted, so the delete removes only an invite"
    );
    assert_eq!(fake.accept_invite("late@example.com"), None);

    let half = users
        .invite(&asks("half@example.com", ExternalRole::Member, None))
        .await
        .unwrap();
    fake.fail_next("AdminDeleteUser", 500, "InternalErrorException");
    assert_eq!(
        users.withdraw(&half).await,
        Err(HostedPeopleError::Unavailable)
    );
    assert_eq!(fake.accept_invite("half@example.com"), None);
    assert!(users.invited().await.unwrap().is_empty());
    assert_eq!(
        users
            .invite(&asks("half@example.com", ExternalRole::Member, None))
            .await
            .as_ref(),
        Ok(&half),
        "asking again repairs a half withdrawn invite"
    );
    assert!(fake.user(&half).unwrap().enabled);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_idp_005_every_call_from_every_caller_waits_its_turn() {
    let fake = pool();
    for number in 0..3 {
        fake.put_user(&format!("user-{number}"), None, None);
    }
    let users = Arc::new(users(&fake));
    let subject = users
        .invite(&asks("ned@example.com", ExternalRole::Member, None))
        .await
        .unwrap();
    fake.forget_calls();
    let started = std::time::Instant::now();
    let mut callers = Vec::new();
    for _ in 0..4 {
        let users = Arc::clone(&users);
        callers.push(tokio::spawn(async move { listed(&users).await.map(drop) }));
    }
    for role in [ExternalRole::Admin, ExternalRole::Member] {
        let users = Arc::clone(&users);
        let subject = subject.clone();
        callers.push(tokio::spawn(async move {
            users
                .set_role(&subject, role)
                .await
                .map_err(|_| AccessError::Unavailable)
        }));
    }
    for caller in callers {
        caller.await.unwrap().unwrap();
    }
    let calls = u32::try_from(fake.calls().len()).unwrap();
    assert!(calls >= 12, "{calls} calls");
    assert!(
        started.elapsed() >= CALL_SPACING * (calls - 1),
        "{calls} calls took {:?}",
        started.elapsed()
    );
    let shortest = fake.shortest_gap_between_calls().unwrap();
    assert!(
        shortest >= CALL_SPACING - Duration::from_millis(15),
        "two calls arrived {shortest:?} apart"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_idp_008_a_pool_that_signs_in_by_username_is_managed_the_same_way() {
    let fake = pool();
    fake.sign_in_with_usernames();
    let users = users(&fake);
    let subject = users
        .invite(&asks("ned@example.com", ExternalRole::Admin, None))
        .await
        .unwrap();
    let made = fake.user(&subject).unwrap();
    assert_eq!(made.username, "ned@example.com");
    assert_ne!(made.subject, made.username);
    assert_eq!(
        users
            .invite(&asks("ned@example.com", ExternalRole::Admin, None))
            .await
            .as_ref(),
        Ok(&subject)
    );
    fake.accept_invite("ned@example.com").unwrap();
    fake.put_user("sub-0", None, None);
    admin(&fake, "sub-0");
    users.remove(&subject).await.unwrap();
    assert!(!fake.user(&subject).unwrap().enabled);
    users.restore(&subject, ExternalRole::Member).await.unwrap();
    let restored = fake.user(&subject).unwrap();
    assert!(restored.enabled);
    assert!(restored.groups.is_empty());
}
