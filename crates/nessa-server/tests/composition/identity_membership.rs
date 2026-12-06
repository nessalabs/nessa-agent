use super::*;
use nessa_auth::adapters::cedar::CedarPolicyEvaluator;
use nessa_auth::adapters::listing::ListedMember;
use nessa_auth::adapters::local::BootstrapRequest;
use nessa_auth::application::dto::{
    CredentialGrantDto, MembershipInputDto, MembershipRoleDto, MembershipStateDto,
    OrganizationInputDto, PrincipalInputDto, PrincipalKindDto, ResourceDto,
};
use nessa_auth::application::hosted_people::{HostedAct, InvitedBy};
use nessa_auth::application::identity_verifier::{ExternalProfile, ExternalRole};
use nessa_auth::domain::PrincipalId;
use nessa_deployment::application::Job;
use nessa_gateway::env::{Environment, MockEnv};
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
        "https://id.example"
    }
}

fn store(directory: &tempfile::TempDir) -> Arc<LocalCredentialStore> {
    let auth = directory.path().join("auth");
    nessa_local_storage::create_directory(&auth).unwrap();
    let store = LocalCredentialStore::open(
        &auth,
        "credentials.json",
        Arc::new(CedarPolicyEvaluator::new().unwrap()),
    )
    .unwrap();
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
                action: "credential.manage".into(),
                resource: ResourceDto {
                    organization_id: "organization".into(),
                    id: "gateway".into(),
                },
            }],
        })
        .unwrap();
    Arc::new(store)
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

fn composed(settings: &HostedIdentity, members: Arc<LocalCredentialStore>) -> HostedSignIn {
    HostedSignIn::compose(
        settings,
        "organization",
        members.clone(),
        members,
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

#[tokio::test]
async fn cognito_does_not_start_until_its_member_list_is_built() {
    let directory = tempfile::tempdir().unwrap();
    let members = store(&directory);
    let refused = HostedSignIn::compose(
        &settings("cognito", &[("NESSA_IDENTITY_USER_POOL_ID", "pool")]),
        "organization",
        members.clone(),
        members,
        Arc::new(At),
        EPOCH,
    )
    .err();
    assert_eq!(
        refused.as_deref(),
        Some("the cognito member list is not built into this gateway yet")
    );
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
        &settings("cognito", &[("NESSA_IDENTITY_USER_POOL_ID", "pool")]),
        "organization",
        members.clone(),
        members,
        Arc::new(At),
        EPOCH,
        &move |pool, _| {
            assert_eq!(pool.user_pool_id, "pool");
            Ok(listed.clone() as Arc<dyn MemberList>)
        },
    )
    .unwrap();
    assert_eq!(hosted.people().source, MembershipSource::Listing);
    assert_eq!(scope_names(&hosted), ["openid", "profile", "email"]);
    assert!(!hosted.caught_up.load(Ordering::Acquire));
    let follow = hosted.follow.as_ref().unwrap();
    assert_eq!(follow.interval, Duration::from_secs(5));
    let nudge = follow.nudge.clone().unwrap();

    hosted.follow(&Spawned, Arc::new(At));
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
