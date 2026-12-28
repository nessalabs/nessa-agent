use super::*;
use nessa_auth::adapters::listing::ListedMember;
use nessa_auth::domain::PrincipalId;
use nessa_auth::{
    application::dto::CredentialGrantDto, application::dto::MembershipInputDto,
    application::dto::MembershipRoleDto, application::dto::MembershipStateDto,
    application::dto::OrganizationInputDto, application::dto::PrincipalInputDto,
    application::dto::PrincipalKindDto, application::dto::ResourceDto,
};
use nessa_auth::{
    application::hosted_people::HostedAct, application::hosted_people::InviteRequest,
    application::hosted_people::InvitedBy,
};
use nessa_auth::{
    application::identity_verifier::ExternalProfile, application::identity_verifier::ExternalRole,
};
use nessa_auth_adapters::cedar::CedarPolicyEvaluator;
use nessa_auth_adapters::local::BootstrapRequest;
use nessa_aws::{AwsKeys, SecretValue, StaticKeys};
use nessa_cognito_aws::fake::{FakeCognito, ACCESS_KEY, SECRET_KEY};
use nessa_deployment::application::Job;
use nessa_gateway_host::env::{Environment, MockEnv};
use std::sync::atomic::AtomicUsize;

const NOW: u64 = 1_000;
const EPOCH: u64 = 1;

struct At;

impl Clock for At {
    fn unix_milliseconds(&self) -> u64 {
        NOW * 1000
    }
}

struct Spawned;

impl Scheduler for Spawned {
    fn spawn(&self, _name: &'static str, job: Job) {
        tokio::spawn(job);
    }
}

struct NoopSync;

#[async_trait::async_trait]
impl nessa_enterprise::application::EnterpriseDirectorySync for NoopSync {
    async fn sync_person(
        &self,
        _enterprise: &nessa_enterprise::domain::EnterpriseId,
        _fact: nessa_enterprise::application::DirectoryPersonFact,
        _cursor: Option<nessa_enterprise::domain::FeedCursor>,
    ) -> nessa_enterprise::application::StoreAnswer {
        nessa_enterprise::application::StoreAnswer::Unchanged
    }

    async fn resync(
        &self,
        _enterprise: &nessa_enterprise::domain::EnterpriseId,
        _listed: Vec<nessa_enterprise::application::DirectoryResyncPerson>,
        _cursor: Option<nessa_enterprise::domain::FeedCursor>,
        _taken_at_ms: nessa_enterprise::domain::Milliseconds,
    ) -> nessa_enterprise::application::StoreAnswer {
        nessa_enterprise::application::StoreAnswer::Unchanged
    }

    async fn set_caught_up(
        &self,
        _enterprise: &nessa_enterprise::domain::EnterpriseId,
        _caught_up: bool,
    ) -> nessa_enterprise::application::StoreAnswer {
        nessa_enterprise::application::StoreAnswer::Unchanged
    }
}

struct NoopFeed;

#[async_trait::async_trait]
impl nessa_enterprise::application::AuthorityFeed for NoopFeed {
    async fn view(
        &self,
        _organization: &nessa_auth::domain::OrganizationId,
        _after: Option<nessa_enterprise::domain::HeldMark>,
    ) -> nessa_enterprise::application::FeedAnswer {
        nessa_enterprise::application::FeedAnswer::NotModified
    }
}

struct NoopApply;

#[async_trait::async_trait]
impl nessa_enterprise::application::AuthorityApply for NoopApply {
    async fn apply(
        &self,
        _organization: &nessa_auth::domain::OrganizationId,
        _change: nessa_enterprise::domain::Change,
    ) -> nessa_enterprise::application::ApplyAnswer {
        nessa_enterprise::application::ApplyAnswer::Unreachable
    }

    async fn bind(
        &self,
        _organization: &nessa_auth::domain::OrganizationId,
        _binding: nessa_enterprise::domain::Binding,
        _email: Option<nessa_enterprise::domain::VerifiedEmail>,
        _display_name: nessa_auth::domain::PersonName,
    ) -> nessa_enterprise::application::OrgBindAnswer {
        nessa_enterprise::application::OrgBindAnswer::Unreachable
    }
}

fn start_follow(hosted: &HostedSignIn) {
    let ent = nessa_enterprise::domain::EnterpriseId::new("ent_test").unwrap();
    let org = nessa_auth::domain::OrganizationId::new("org-test").unwrap();
    let key = nessa_auth_pairing::domain::pairing::DeviceKey::new(
        [1u8; nessa_auth_pairing::domain::pairing::DeviceKey::LENGTH],
    );
    let pinned = nessa_enterprise::domain::PinnedKeys::new(ent.clone(), org.clone(), [key]);
    let cache = Arc::new(nessa_enterprise::link::application::ViewCache::new(
        pinned,
        Arc::new(nessa_enterprise::infrastructure::signer::Ed25519ViewCheck),
    ));
    let own = nessa_enterprise::link::publication::OwnFacts {
        keys: nessa_enterprise::domain::OrgKeys::new(vec![key]).unwrap(),
        origin: None,
        local_issuer: None,
    };
    let link = Arc::new(nessa_enterprise::link::application::EnterpriseLink::new(
        org,
        nessa_enterprise::link::application::LinkPorts {
            feed: Arc::new(NoopFeed),
            apply: Arc::new(NoopApply),
        },
        cache,
        own,
    ));
    hosted.follow_enterprise(&Spawned, Arc::new(At), ent, Arc::new(NoopSync), link, None);
}

struct Counted {
    reads: AtomicUsize,
}

impl MemberList for Counted {
    fn list<'a>(&'a self, _organization: &'a str, _now: u64) -> PortFuture<'a, Vec<ListedMember>> {
        Box::pin(async move {
            self.reads.fetch_add(1, Ordering::SeqCst);
            Ok(vec![ListedMember {
                subject: "ada".into(),
                role: ExternalRole::Admin,
                profile: ExternalProfile::default(),
            }])
        })
    }

    fn issuer(&self) -> &str {
        POOL_ISSUER
    }
}

fn store(directory: &tempfile::TempDir) -> Arc<nessa_auth_adapters::local::RegistryFile> {
    let auth = directory.path().join("auth");
    nessa_local_storage::create_directory(&auth).unwrap();
    let file = Arc::new(
        nessa_auth_adapters::local::RegistryFile::open(
            &auth,
            "credentials.json",
            Arc::new(CedarPolicyEvaluator::new().unwrap()),
        )
        .unwrap(),
    );
    let store = nessa_auth_adapters::local::SignInStore::new(Arc::clone(&file));
    store
        .bootstrap(BootstrapRequest {
            gateway_id: "gateway".into(),
            organization: OrganizationInputDto {
                id: "organization".into(),
            },
            principal: PrincipalInputDto {
                id: "operator".into(),
                kind: PrincipalKindDto::Human,
                display_name: Some("Operator".to_owned()),
            },
            membership: MembershipInputDto {
                id: "membership".into(),
                principal_id: "operator".into(),
                organization_id: "organization".into(),
                role: MembershipRoleDto::Admin,
                state: MembershipStateDto::Active,
            },
            credential_id: "credential".into(),
            issued_at: 50,
            expires_at: None,
            grants: vec![CredentialGrantDto {
                action: "organization.manage".into(),
                resource: ResourceDto {
                    organization_id: "organization".into(),
                    id: "gateway".into(),
                },
            }],
        })
        .unwrap();
    file
}

fn settings(provider: &str, more: &[(&str, &str)]) -> HostedIdentity {
    let env = more.iter().fold(
        MockEnv::new()
            .set("NESSA_IDENTITY_ISSUER", "https://id.example")
            .set("NESSA_IDENTITY_CLIENT_ID", "client")
            .set("NESSA_IDENTITY_PROVIDER", provider),
        |env, (name, value)| env.set(*name, *value),
    );
    Environment::load(&env)
        .unwrap()
        .hosted_identity()
        .cloned()
        .unwrap()
}

fn composed(
    settings: &HostedIdentity,
    file: Arc<nessa_auth_adapters::local::RegistryFile>,
) -> HostedSignIn {
    let sign_in = Arc::new(nessa_auth_adapters::local::SignInStore::new(Arc::clone(
        &file,
    )));
    let people = Arc::new(nessa_auth_adapters::local::PeopleStore::new(file));
    HostedSignIn::compose(
        settings,
        "organization",
        sign_in,
        people,
        Arc::new(At),
        EPOCH,
    )
    .unwrap()
}

fn roster_act() -> HostedAct {
    HostedAct {
        by: PrincipalId::new("operator").unwrap(),
        epoch: EPOCH,
        at: NOW,
        source: MembershipSource::Roster,
    }
}

fn scope_names(hosted: &HostedSignIn) -> Vec<&str> {
    hosted
        .descriptor
        .scopes
        .iter()
        .map(String::as_str)
        .collect()
}

#[tokio::test]
async fn a_roster_serves_at_once_and_stores_the_first_admins_invite_once() {
    let directory = tempfile::tempdir().unwrap();
    let members = store(&directory);
    let hosted = composed(
        &settings(
            "oidc",
            &[
                ("NESSA_IDENTITY_MEMBERS", "roster"),
                ("NESSA_IDENTITY_FIRST_ADMIN", "Ada@Example.com"),
                ("NESSA_IDENTITY_SCOPES", "openid email"),
            ],
        ),
        members.clone(),
    );
    assert_eq!(hosted.people().source, MembershipSource::Roster);
    assert_eq!(hosted.people().epoch, EPOCH);
    assert!(hosted.caught_up.load(Ordering::Acquire));
    assert!(hosted.follow.is_none());
    assert_eq!(scope_names(&hosted), ["openid", "email"]);
    hosted.seed_first_admin(NOW).await.unwrap();
    hosted.seed_first_admin(NOW + 1).await.unwrap();
    let waiting = hosted
        .people()
        .people
        .list_invites(&roster_act())
        .await
        .unwrap();
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0].email.as_str(), "ada@example.com");
    assert_eq!(waiting[0].role, ExternalRole::Admin);
    assert_eq!(waiting[0].invited_by, InvitedBy::Deployment);
    assert_eq!(waiting[0].at, NOW);
}

#[tokio::test]
async fn a_token_source_serves_at_once_and_seeds_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let hosted = composed(
        &settings("oidc", &[("NESSA_IDENTITY_ORGANIZATION", "acme")]),
        store(&directory),
    );
    assert_eq!(hosted.people().source, MembershipSource::Token);
    assert!(hosted.caught_up.load(Ordering::Acquire));
    assert!(hosted.follow.is_none());
    assert_eq!(
        scope_names(&hosted),
        ["openid", "profile", "email", "offline_access"]
    );
    hosted.seed_first_admin(NOW).await.unwrap();
    assert_eq!(
        hosted.people().people.list_invites(&roster_act()).await,
        Ok(vec![])
    );
}

#[tokio::test]
async fn a_feed_waits_for_its_first_poll_and_is_read_every_second() {
    let directory = tempfile::tempdir().unwrap();
    let hosted = composed(
        &settings(
            "workos",
            &[
                ("NESSA_IDENTITY_ORGANIZATION", "org_1"),
                ("NESSA_IDENTITY_API_KEY", "sk_test"),
                ("NESSA_IDENTITY_TOKEN_AUDIENCE", "environment"),
                ("NESSA_IDENTITY_SCOPES", "openid email offline_access"),
            ],
        ),
        store(&directory),
    );
    assert_eq!(hosted.people().source, MembershipSource::Feed);
    assert!(!hosted.caught_up.load(Ordering::Acquire));
    let follow = hosted.follow.as_ref().unwrap();
    assert_eq!(follow.interval, Duration::from_secs(1));
    assert!(follow.nudge.is_none());
    assert_eq!(scope_names(&hosted), ["openid", "email", "offline_access"]);
}

const POOL: &str = "us-test-1_Composed0";
const POOL_ISSUER: &str = "https://cognito-idp.us-test-1.amazonaws.com/us-test-1_Composed0";

fn pool_settings(more: &[(&str, &str)]) -> HostedIdentity {
    let mut all = vec![
        ("NESSA_IDENTITY_ISSUER", POOL_ISSUER),
        ("NESSA_IDENTITY_USER_POOL_ID", POOL),
    ];
    all.extend_from_slice(more);
    settings("cognito", &all)
}

fn listing_act() -> HostedAct {
    HostedAct {
        source: MembershipSource::Listing,
        ..roster_act()
    }
}

#[test]
fn spec_idp_004_the_pool_settings_reach_the_adapter_as_they_were_parsed() {
    let settings = pool_settings(&[
        ("NESSA_IDENTITY_ADMIN_ROLE", "owners"),
        ("NESSA_IDENTITY_API_URL", "http://127.0.0.1:9"),
    ]);
    let HostedMembership::Listing(pool) = settings.membership() else {
        panic!("cognito is a listing");
    };
    let config = cognito_config(pool, &settings);
    assert_eq!(config.region, "us-test-1");
    assert_eq!(config.user_pool_id, POOL);
    assert_eq!(config.issuer, POOL_ISSUER);
    assert_eq!(config.admin_group, "owners");
    assert_eq!(config.endpoint.as_deref(), Some("http://127.0.0.1:9"));
    assert_eq!(config.call_timeout, CALL_TIMEOUT);
    let real = pool_settings(&[]);
    let HostedMembership::Listing(pool) = real.membership() else {
        panic!("cognito is a listing");
    };
    assert_eq!(cognito_config(pool, &real).endpoint, None);
}

#[tokio::test]
async fn spec_idp_006_a_composed_cognito_gateway_sends_an_admins_invite_to_the_pool() {
    let fake = FakeCognito::start(POOL, &["admins"]).unwrap();
    fake.put_user("sub-ada", Some("ada@example.com"), Some("Ada"));
    let directory = tempfile::tempdir().unwrap();
    let members = store(&directory);
    let hosted = HostedSignIn::compose_with(
        &pool_settings(&[
            ("NESSA_IDENTITY_ADMIN_ROLE", "admins"),
            ("NESSA_IDENTITY_API_URL", &fake.endpoint()),
        ]),
        "organization",
        Arc::new(nessa_auth_adapters::local::SignInStore::new(Arc::clone(
            &members,
        ))),
        Arc::new(nessa_auth_adapters::local::PeopleStore::new(members)),
        Arc::new(At),
        EPOCH,
        &|config| {
            let keys = Arc::new(StaticKeys(AwsKeys {
                access_key: ACCESS_KEY.to_owned(),
                secret_key: SecretValue::new(SECRET_KEY),
                session_token: None,
                expires_at_ms: None,
            }));
            let users = Arc::new(CognitoUsers::new(config, keys)?);
            Ok(PoolPeople {
                list: users.clone(),
                management: Some(users),
            })
        },
    )
    .unwrap();
    let routes = hosted.people();
    assert_eq!(routes.source, MembershipSource::Listing);
    assert!(routes.people.manages(MembershipSource::Listing));
    assert!(!routes.people.manages(MembershipSource::Roster));

    start_follow(&hosted);
    for _ in 0..200 {
        if hosted.caught_up.load(Ordering::Acquire) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(hosted.caught_up.load(Ordering::Acquire));
    fake.forget_calls();

    let invite = routes
        .people
        .invite(
            InviteRequest {
                email: NormalizedEmail::parse("grace@example.com").unwrap(),
                role: ExternalRole::Admin,
                display_name: None,
            },
            &listing_act(),
        )
        .await
        .unwrap();
    let invited = fake
        .users()
        .into_iter()
        .find(|user| user.attributes.get("email").map(String::as_str) == Some("grace@example.com"))
        .unwrap();
    assert_eq!(invite.subject(), Some(invited.subject.as_str()));
    assert_eq!(invited.status, "FORCE_CHANGE_PASSWORD");
    assert!(invited.groups.contains("admins"));
    assert_eq!(fake.invitations(), ["grace@example.com"]);
    let waiting = routes.people.list_invites(&listing_act()).await.unwrap();
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0].invited_by, InvitedBy::Provider);

    fake.forget_calls();
    for _ in 0..60 {
        if fake.calls().iter().any(|call| call == "ListUsers") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(fake.calls().iter().any(|call| call == "ListUsers"));
}

#[tokio::test]
async fn a_listing_with_no_manager_leaves_people_to_the_registry() {
    let directory = tempfile::tempdir().unwrap();
    let members = store(&directory);
    let hosted = HostedSignIn::compose_with(
        &pool_settings(&[]),
        "organization",
        Arc::new(nessa_auth_adapters::local::SignInStore::new(Arc::clone(
            &members,
        ))),
        Arc::new(nessa_auth_adapters::local::PeopleStore::new(members)),
        Arc::new(At),
        EPOCH,
        &|_| {
            Ok(PoolPeople {
                list: Arc::new(Counted {
                    reads: AtomicUsize::new(0),
                }),
                management: None,
            })
        },
    )
    .unwrap();
    assert!(!hosted.people().people.manages(MembershipSource::Listing));
}

async fn settle() {
    for _ in 0..32 {
        tokio::task::yield_now().await;
    }
}

async fn pass(milliseconds: u64) {
    for _ in 0..milliseconds / 100 {
        tokio::time::advance(Duration::from_millis(100)).await;
        settle().await;
    }
}

#[tokio::test(start_paused = true)]
async fn a_listing_is_read_every_five_seconds_and_a_nudge_wakes_it_no_sooner_than_a_second() {
    let directory = tempfile::tempdir().unwrap();
    let members = store(&directory);
    let list = Arc::new(Counted {
        reads: AtomicUsize::new(0),
    });
    let listed = list.clone();
    let hosted = HostedSignIn::compose_with(
        &pool_settings(&[]),
        "organization",
        Arc::new(nessa_auth_adapters::local::SignInStore::new(Arc::clone(
            &members,
        ))),
        Arc::new(nessa_auth_adapters::local::PeopleStore::new(members)),
        Arc::new(At),
        EPOCH,
        &move |config| {
            assert_eq!(config.user_pool_id, POOL);
            Ok(PoolPeople {
                list: listed.clone(),
                management: None,
            })
        },
    )
    .unwrap();
    assert_eq!(hosted.people().source, MembershipSource::Listing);
    assert_eq!(scope_names(&hosted), ["openid", "profile", "email"]);
    assert!(!hosted.caught_up.load(Ordering::Acquire));
    let follow = hosted.follow.as_ref().unwrap();
    assert_eq!(follow.interval, Duration::from_secs(5));
    let nudge = follow.nudge.clone().unwrap();

    start_follow(&hosted);
    settle().await;
    assert!(hosted.caught_up.load(Ordering::Acquire));
    let after_catching_up = list.reads.load(Ordering::SeqCst);
    assert_eq!(after_catching_up, 4);

    pass(4_900).await;
    assert_eq!(list.reads.load(Ordering::SeqCst), after_catching_up);
    pass(200).await;
    assert_eq!(list.reads.load(Ordering::SeqCst), after_catching_up + 1);

    nudge.nudge();
    pass(500).await;
    assert_eq!(list.reads.load(Ordering::SeqCst), after_catching_up + 1);
    pass(600).await;
    assert_eq!(list.reads.load(Ordering::SeqCst), after_catching_up + 2);

    pass(2_000).await;
    nudge.nudge();
    settle().await;
    assert_eq!(list.reads.load(Ordering::SeqCst), after_catching_up + 3);
}
