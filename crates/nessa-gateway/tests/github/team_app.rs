use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::Notify;

use crate::github::application::{
    AppApiFailure, AppPrivateKey, AppRegistrations, ConvertedApp, GithubAppApi,
    GithubAppRegistration, GithubAppRegistry, GithubInstallationTokens, Initiated,
    InstallationFacts, InstallationFailure, IssuedInstallationToken, MintedToken, Registered,
    RegistrationRefusal, RegistrationSite, RegistryFailure, Settled,
};
use crate::github::domain::AccessToken;
use crate::github::infrastructure::{AppInstallationTokens, AppJwtSigner};
use nessa_mcp_authorization::application::team_credentials::{
    TeamAuditRecord, TeamCredentialAudit,
};
use nessa_mcp_authorization::application::AuditFailure;

struct FakeJwt;

impl AppJwtSigner for FakeJwt {
    fn sign(&self, _key: &AppPrivateKey, app_id: u64, _now: Duration) -> Option<String> {
        Some(format!("jwt-{app_id}"))
    }
}

#[derive(Default)]
struct Registry(Mutex<Option<GithubAppRegistration>>);

#[async_trait]
impl GithubAppRegistry for Registry {
    async fn read(&self) -> Result<Option<GithubAppRegistration>, RegistryFailure> {
        Ok(self.0.lock().unwrap().clone())
    }

    async fn create(
        &self,
        registration: &GithubAppRegistration,
    ) -> Result<Registered, RegistryFailure> {
        let mut held = self.0.lock().unwrap();
        if held.is_some() {
            return Ok(Registered::AlreadyRegistered);
        }
        *held = Some(registration.clone());
        Ok(Registered::Created)
    }
}

fn registered(app_id: u64) -> Arc<Registry> {
    Arc::new(Registry(Mutex::new(Some(GithubAppRegistration {
        app_id,
        slug: "nessa-team".into(),
        owner: "acme".into(),
        key: AppPrivateKey::new("pem".into()).unwrap(),
    }))))
}

struct Api {
    mints: AtomicUsize,
    lifetime: Duration,
    hold: Option<Arc<Notify>>,
    converting: Option<Arc<Notify>>,
    app_of_installation: u64,
    converted: Mutex<Option<ConvertedApp>>,
    jwts: Mutex<Vec<String>>,
    failing: bool,
    transit: Duration,
}

impl Api {
    fn new(lifetime: Duration) -> Self {
        Self {
            mints: AtomicUsize::new(0),
            lifetime,
            hold: None,
            converting: None,
            app_of_installation: 7,
            converted: Mutex::new(None),
            jwts: Mutex::new(Vec::new()),
            failing: false,
            transit: Duration::ZERO,
        }
    }
}

#[async_trait]
impl GithubAppApi for Api {
    async fn installation(
        &self,
        jwt: &str,
        installation: u64,
    ) -> Result<InstallationFacts, AppApiFailure> {
        self.jwts.lock().unwrap().push(jwt.to_owned());
        if installation == 404 {
            return Err(AppApiFailure::NotFound);
        }
        Ok(InstallationFacts {
            app_id: self.app_of_installation,
            account: "acme".into(),
        })
    }

    async fn installation_token(
        &self,
        jwt: &str,
        installation: u64,
    ) -> Result<MintedToken, AppApiFailure> {
        self.jwts.lock().unwrap().push(jwt.to_owned());
        let minted = self.mints.fetch_add(1, Ordering::SeqCst) + 1;
        if let Some(hold) = &self.hold {
            hold.notified().await;
        }
        tokio::time::sleep(self.transit).await;
        if self.failing {
            return Err(AppApiFailure::Unreachable);
        }
        Ok(MintedToken {
            token: AccessToken::new(format!("ghs_{installation}_{minted}")).unwrap(),
            lifetime: self.lifetime,
        })
    }

    async fn convert_manifest(&self, code: &str) -> Result<ConvertedApp, AppApiFailure> {
        if code != "good" {
            return Err(AppApiFailure::NotFound);
        }
        if let Some(converting) = &self.converting {
            converting.notified().await;
        }
        self.converted
            .lock()
            .unwrap()
            .take()
            .ok_or(AppApiFailure::NotFound)
    }
}

const HOUR: Duration = Duration::from_secs(3600);

#[tokio::test(start_paused = true)]
async fn spec_conn_009_callers_share_one_mint() {
    let hold = Arc::new(Notify::new());
    let api = Arc::new(Api {
        hold: Some(hold.clone()),
        ..Api::new(HOUR)
    });
    let tokens = Arc::new(AppInstallationTokens::new(
        api.clone(),
        registered(7),
        Arc::new(FakeJwt),
    ));
    let callers: Vec<_> = (0..4)
        .map(|_| {
            let tokens = tokens.clone();
            tokio::spawn(async move { tokens.token(42).await.map(|t| t.token.expose().to_owned()) })
        })
        .collect();
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert_eq!(api.mints.load(Ordering::SeqCst), 1);
    hold.notify_one();
    for caller in callers {
        assert_eq!(caller.await.unwrap().unwrap(), "ghs_42_1");
    }
    assert_eq!(api.mints.load(Ordering::SeqCst), 1);
    assert_eq!(api.jwts.lock().unwrap().as_slice(), ["jwt-7"]);
}

#[tokio::test(start_paused = true)]
async fn spec_conn_009_a_token_near_expiry_is_minted_again() {
    let api = Arc::new(Api::new(HOUR));
    let tokens = AppInstallationTokens::new(api.clone(), registered(7), Arc::new(FakeJwt));
    tokens.token(42).await.unwrap();
    tokio::time::advance(Duration::from_secs(50 * 60)).await;
    assert_eq!(tokens.token(42).await.unwrap().token.expose(), "ghs_42_1");
    tokio::time::advance(Duration::from_secs(5 * 60 + 1)).await;
    let renewed = tokens.token(42).await.unwrap();
    assert_eq!(renewed.token.expose(), "ghs_42_2");
    assert_eq!(tokens.token(43).await.unwrap().token.expose(), "ghs_43_3");
}

#[tokio::test(start_paused = true)]
async fn spec_conn_009_callers_waiting_on_a_failed_mint_share_its_failure() {
    let hold = Arc::new(Notify::new());
    let api = Arc::new(Api {
        hold: Some(hold.clone()),
        failing: true,
        ..Api::new(HOUR)
    });
    let tokens = Arc::new(AppInstallationTokens::new(
        api.clone(),
        registered(7),
        Arc::new(FakeJwt),
    ));
    let callers: Vec<_> = (0..4)
        .map(|_| {
            let tokens = tokens.clone();
            tokio::spawn(async move { tokens.token(42).await.err() })
        })
        .collect();
    tokio::time::sleep(Duration::from_millis(10)).await;
    hold.notify_one();
    for caller in callers {
        assert_eq!(
            caller.await.unwrap(),
            Some(InstallationFailure::Unavailable)
        );
    }
    assert_eq!(api.mints.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn spec_conn_009_the_lifetime_counts_from_the_request() {
    let api = Arc::new(Api {
        transit: Duration::from_secs(20),
        ..Api::new(Duration::from_secs(5 * 60 + 10))
    });
    let tokens = AppInstallationTokens::new(api.clone(), registered(7), Arc::new(FakeJwt));
    assert_eq!(
        tokens.token(42).await.err(),
        Some(InstallationFailure::Unavailable)
    );
}

#[tokio::test(start_paused = true)]
async fn spec_conn_009_a_token_without_its_margin_is_never_handed_out() {
    let api = Arc::new(Api::new(Duration::from_secs(4 * 60)));
    let tokens = AppInstallationTokens::new(api.clone(), registered(7), Arc::new(FakeJwt));
    assert_eq!(
        tokens.token(42).await.err(),
        Some(InstallationFailure::Unavailable)
    );
}

struct ClockedJwt;

impl AppJwtSigner for ClockedJwt {
    fn sign(&self, _key: &AppPrivateKey, _app_id: u64, now: Duration) -> Option<String> {
        Some(now.as_secs().to_string())
    }
}

struct BehindApi {
    behind: u64,
    calls: AtomicUsize,
}

impl BehindApi {
    fn github_now(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
            - self.behind
    }

    fn check(&self, jwt: &str) -> Result<(), AppApiFailure> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let signed_at: u64 = jwt.parse().unwrap();
        if signed_at.abs_diff(self.github_now()) > 5 {
            return Err(AppApiFailure::Unauthorized {
                github_now: Some(self.github_now()),
            });
        }
        Ok(())
    }
}

#[async_trait]
impl GithubAppApi for BehindApi {
    async fn installation(
        &self,
        jwt: &str,
        _installation: u64,
    ) -> Result<InstallationFacts, AppApiFailure> {
        self.check(jwt)?;
        Ok(InstallationFacts {
            app_id: 7,
            account: "acme".into(),
        })
    }

    async fn installation_token(
        &self,
        jwt: &str,
        installation: u64,
    ) -> Result<MintedToken, AppApiFailure> {
        self.check(jwt)?;
        Ok(MintedToken {
            token: AccessToken::new(format!("ghs_{installation}")).unwrap(),
            lifetime: HOUR,
        })
    }

    async fn convert_manifest(&self, _code: &str) -> Result<ConvertedApp, AppApiFailure> {
        Err(AppApiFailure::NotFound)
    }
}

#[tokio::test]
async fn spec_conn_009_the_jwt_is_signed_on_githubs_clock() {
    let api = Arc::new(BehindApi {
        behind: 600,
        calls: AtomicUsize::new(0),
    });
    let tokens = AppInstallationTokens::new(api.clone(), registered(7), Arc::new(ClockedJwt));
    assert_eq!(tokens.installation(42).await.unwrap().app_id, 7);
    assert_eq!(api.calls.load(Ordering::SeqCst), 2);
    assert_eq!(tokens.token(42).await.unwrap().token.expose(), "ghs_42");
    assert_eq!(api.calls.load(Ordering::SeqCst), 3);
    let refused = Arc::new(BehindApi {
        behind: 0,
        calls: AtomicUsize::new(0),
    });
    struct Wrong;
    impl AppJwtSigner for Wrong {
        fn sign(&self, _key: &AppPrivateKey, _app_id: u64, _now: Duration) -> Option<String> {
            Some("1".into())
        }
    }
    let tokens = AppInstallationTokens::new(refused.clone(), registered(7), Arc::new(Wrong));
    assert_eq!(
        tokens.installation(42).await.err(),
        Some(InstallationFailure::Unavailable)
    );
    assert_eq!(refused.calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn spec_conn_009_unregistered_and_foreign_installations_are_refused() {
    let api = Arc::new(Api::new(HOUR));
    let none = AppInstallationTokens::new(
        api.clone(),
        Arc::new(Registry::default()),
        Arc::new(FakeJwt),
    );
    assert_eq!(
        none.token(42).await.err(),
        Some(InstallationFailure::NotRegistered)
    );
    let tokens = AppInstallationTokens::new(api.clone(), registered(8), Arc::new(FakeJwt));
    assert_eq!(
        tokens.installation(42).await.err(),
        Some(InstallationFailure::UnknownInstallation)
    );
    assert_eq!(
        tokens.installation(404).await.err(),
        Some(InstallationFailure::UnknownInstallation)
    );
    let ours = AppInstallationTokens::new(api, registered(7), Arc::new(FakeJwt));
    assert_eq!(ours.installation(42).await.unwrap().app_id, 7);
}

#[derive(Default)]
struct Audit {
    records: Mutex<Vec<TeamAuditRecord>>,
    broken: std::sync::atomic::AtomicBool,
}

#[async_trait]
impl TeamCredentialAudit for Audit {
    async fn record_team(&self, record: &TeamAuditRecord) -> Result<(), AuditFailure> {
        if self.broken.load(Ordering::SeqCst) {
            return Err(AuditFailure);
        }
        self.records.lock().unwrap().push(record.clone());
        Ok(())
    }
}

static REQUESTS: AtomicUsize = AtomicUsize::new(0);

fn initiated() -> Initiated {
    Initiated {
        organization_id: "org_1".into(),
        initiator: "principal:admin".into(),
        request: format!("req-{}", REQUESTS.fetch_add(1, Ordering::SeqCst)),
    }
}

fn site() -> RegistrationSite {
    RegistrationSite {
        origin: "http://127.0.0.1:7000/".parse().unwrap(),
        github: "https://github.com/".parse().unwrap(),
    }
}

fn converted(slug: &str) -> ConvertedApp {
    ConvertedApp {
        app_id: 9,
        slug: slug.into(),
        owner: "acme".into(),
        key: AppPrivateKey::new("pem".into()).unwrap(),
    }
}

fn nonce_of(action: &str) -> String {
    url::Url::parse(action)
        .unwrap()
        .query_pairs()
        .find(|(key, _)| key == "state")
        .unwrap()
        .1
        .into_owned()
}

#[tokio::test]
async fn spec_conn_010_the_starting_browser_confirms_the_app() {
    let api = Arc::new(Api::new(HOUR));
    *api.converted.lock().unwrap() = Some(converted("nessa-team"));
    let registry = Arc::new(Registry::default());
    let registrations =
        AppRegistrations::new(site(), api, registry.clone(), Arc::new(Audit::default()));
    let begun = registrations
        .begin(initiated(), Some("acme".into()), 1_000)
        .unwrap();
    assert_eq!(begun.deadline_ms, 1_000 + 3_600_000);
    let start = begun.start_url.rsplit('/').next().unwrap().to_owned();
    let form = registrations.open_start(&start).unwrap();
    assert!(registrations.open_start(&start).is_none());
    assert!(form
        .action
        .starts_with("https://github.com/organizations/acme/settings/apps/new?state="));
    let manifest: serde_json::Value = serde_json::from_str(&form.manifest).unwrap();
    assert_eq!(
        manifest["redirect_url"],
        "http://127.0.0.1:7000/github-app/callback"
    );
    assert_eq!(manifest["public"], false);
    let nonce = nonce_of(&form.action);
    let confirm_url = registrations
        .deliver(&nonce, Some(&form.binder), "good")
        .await
        .unwrap();
    assert!(confirm_url.starts_with("http://127.0.0.1:7000/github-app/confirm?attempt="));
    assert_eq!(
        registrations
            .deliver(&nonce, Some(&form.binder), "good")
            .await
            .err(),
        Some(RegistrationRefusal::NoSuchAttempt)
    );
    let pending = registrations.pending(&nonce, Some(&form.binder)).unwrap();
    assert_eq!(
        (pending.slug.as_str(), pending.owner.as_str()),
        ("nessa-team", "acme")
    );
    assert!(registry.0.lock().unwrap().is_none());
    match registrations
        .settle(&nonce, Some(&form.binder), &pending.confirm, true)
        .await
        .unwrap()
    {
        Settled::Registered { slug, install_url } => {
            assert_eq!(slug, "nessa-team");
            assert_eq!(
                install_url,
                "https://github.com/apps/nessa-team/installations/new"
            );
        }
        _ => panic!("not registered"),
    }
    assert_eq!(registry.0.lock().unwrap().as_ref().unwrap().app_id, 9);
}

#[tokio::test]
async fn spec_conn_010_another_browser_ends_the_attempt() {
    let api = Arc::new(Api::new(HOUR));
    *api.converted.lock().unwrap() = Some(converted("nessa-team"));
    let registry = Arc::new(Registry::default());
    let registrations = AppRegistrations::new(
        site(),
        api.clone(),
        registry.clone(),
        Arc::new(Audit::default()),
    );
    let begun = registrations.begin(initiated(), None, 0).unwrap();
    let start = begun.start_url.rsplit('/').next().unwrap().to_owned();
    let form = registrations.open_start(&start).unwrap();
    assert!(form
        .action
        .starts_with("https://github.com/settings/apps/new?state="));
    let nonce = nonce_of(&form.action);
    assert_eq!(
        registrations.deliver(&nonce, None, "good").await.err(),
        Some(RegistrationRefusal::OtherBrowser)
    );
    assert_eq!(
        registrations
            .deliver(&nonce, Some(&form.binder), "good")
            .await
            .err(),
        Some(RegistrationRefusal::NoSuchAttempt)
    );
    assert!(api.converted.lock().unwrap().is_some());
    assert!(registry.0.lock().unwrap().is_none());
}

#[tokio::test]
async fn spec_conn_010_cancel_and_second_registration_keep_the_first() {
    let api = Arc::new(Api::new(HOUR));
    let registry = registered(7);
    let registrations = AppRegistrations::new(
        site(),
        api.clone(),
        registry.clone(),
        Arc::new(Audit::default()),
    );
    for (accept, expected) in [(false, "cancelled"), (true, "already")] {
        *api.converted.lock().unwrap() = Some(converted("second"));
        let begun = registrations.begin(initiated(), None, 0).unwrap();
        let start = begun.start_url.rsplit('/').next().unwrap().to_owned();
        let form = registrations.open_start(&start).unwrap();
        let nonce = nonce_of(&form.action);
        registrations
            .deliver(&nonce, Some(&form.binder), "good")
            .await
            .unwrap();
        let pending = registrations.pending(&nonce, Some(&form.binder)).unwrap();
        let settled = registrations
            .settle(&nonce, Some(&form.binder), &pending.confirm, accept)
            .await
            .unwrap();
        let seen = match settled {
            Settled::Cancelled => "cancelled",
            Settled::AlreadyRegistered => "already",
            Settled::Registered { .. } => "registered",
        };
        assert_eq!(seen, expected);
    }
    assert_eq!(
        registry.0.lock().unwrap().as_ref().unwrap().slug,
        "nessa-team"
    );
}

#[tokio::test]
async fn spec_conn_010_a_new_start_supersedes_the_open_attempt() {
    let api = Arc::new(Api::new(HOUR));
    *api.converted.lock().unwrap() = Some(converted("nessa-team"));
    let registrations = AppRegistrations::new(
        site(),
        api,
        Arc::new(Registry::default()),
        Arc::new(Audit::default()),
    );
    let first = registrations.begin(initiated(), None, 0).unwrap();
    let start = first.start_url.rsplit('/').next().unwrap().to_owned();
    let form = registrations.open_start(&start).unwrap();
    registrations.begin(initiated(), None, 0).unwrap();
    assert_eq!(
        registrations
            .deliver(&nonce_of(&form.action), Some(&form.binder), "good")
            .await
            .err(),
        Some(RegistrationRefusal::NoSuchAttempt)
    );
}

async fn pending_attempt(
    registrations: &Arc<AppRegistrations>,
    api: &Api,
) -> (String, String, String) {
    *api.converted.lock().unwrap() = Some(converted("nessa-team"));
    let begun = registrations.begin(initiated(), None, 0).unwrap();
    let start = begun.start_url.rsplit('/').next().unwrap().to_owned();
    let form = registrations.open_start(&start).unwrap();
    let nonce = nonce_of(&form.action);
    registrations
        .deliver(&nonce, Some(&form.binder), "good")
        .await
        .unwrap();
    let confirm = registrations
        .pending(&nonce, Some(&form.binder))
        .unwrap()
        .confirm;
    (nonce, form.binder, confirm)
}

#[tokio::test(start_paused = true)]
async fn spec_conn_010_every_step_holds_the_deadline_and_the_browser() {
    let api = Arc::new(Api::new(HOUR));
    let registry = Arc::new(Registry::default());
    let registrations = AppRegistrations::new(
        site(),
        api.clone(),
        registry.clone(),
        Arc::new(Audit::default()),
    );

    let (nonce, binder, confirm) = pending_attempt(&registrations, &api).await;
    tokio::time::advance(Duration::from_secs(61 * 60)).await;
    assert!(registrations.pending(&nonce, Some(&binder)).is_none());
    assert_eq!(
        registrations
            .settle(&nonce, Some(&binder), &confirm, true)
            .await
            .err(),
        Some(RegistrationRefusal::NoSuchAttempt)
    );

    let (nonce, binder, confirm) = pending_attempt(&registrations, &api).await;
    assert_eq!(
        registrations
            .settle(&nonce, Some("someone-else"), &confirm, true)
            .await
            .err(),
        Some(RegistrationRefusal::OtherBrowser)
    );
    assert!(registrations.pending(&nonce, Some(&binder)).is_none());

    let (nonce, binder, _) = pending_attempt(&registrations, &api).await;
    assert_eq!(
        registrations
            .settle(&nonce, Some(&binder), "guessed", true)
            .await
            .err(),
        Some(RegistrationRefusal::OtherBrowser)
    );
    assert!(registrations.pending(&nonce, Some(&binder)).is_none());
    assert!(registry.0.lock().unwrap().is_none());

    for name in [
        "",
        "-acme",
        "acme-",
        "ac--me",
        "acme/../x",
        "acme?x",
        &"a".repeat(40),
    ] {
        assert!(
            registrations
                .begin(initiated(), Some(name.into()), 0)
                .is_none(),
            "{name}"
        );
    }
    assert!(registrations
        .begin(initiated(), Some("acme-2".into()), 0)
        .is_some());
}

#[tokio::test]
async fn spec_conn_010_a_registration_is_audited_before_it_counts() {
    let api = Arc::new(Api::new(HOUR));
    let registry = Arc::new(Registry::default());
    let audit = Arc::new(Audit::default());
    let registrations = AppRegistrations::new(site(), api.clone(), registry.clone(), audit.clone());
    audit.broken.store(true, Ordering::SeqCst);
    let (nonce, binder, confirm) = pending_attempt(&registrations, &api).await;
    assert_eq!(
        registrations
            .settle(&nonce, Some(&binder), &confirm, true)
            .await
            .err(),
        Some(RegistrationRefusal::Unavailable)
    );
    assert!(registry.0.lock().unwrap().is_none());
    audit.broken.store(false, Ordering::SeqCst);
    let (nonce, binder, confirm) = pending_attempt(&registrations, &api).await;
    registrations
        .settle(&nonce, Some(&binder), &confirm, true)
        .await
        .unwrap();
    let records = audit.records.lock().unwrap().clone();
    let seen: Vec<_> = records
        .iter()
        .map(|record| {
            (
                record.organization.as_str(),
                record.initiator.as_str(),
                record.action,
                record.intent,
                record.generation,
                record.outcome,
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            (
                "org_1",
                "principal:admin",
                "github_app.register",
                true,
                9,
                "register"
            ),
            (
                "org_1",
                "principal:admin",
                "github_app.register",
                false,
                9,
                "registered"
            ),
        ]
    );
}

#[tokio::test]
async fn spec_conn_010_a_retried_request_keeps_its_attempt() {
    let api = Arc::new(Api::new(HOUR));
    *api.converted.lock().unwrap() = Some(converted("nessa-team"));
    let registrations = AppRegistrations::new(
        site(),
        api,
        Arc::new(Registry::default()),
        Arc::new(Audit::default()),
    );
    let request = || Initiated {
        organization_id: "org_1".into(),
        initiator: "principal:admin".into(),
        request: "same".into(),
    };
    let first = registrations.begin(request(), None, 0).unwrap();
    let start = first.start_url.rsplit('/').next().unwrap().to_owned();
    let form = registrations.open_start(&start).unwrap();
    assert_eq!(registrations.begin(request(), None, 5).unwrap(), first);
    registrations
        .deliver(&nonce_of(&form.action), Some(&form.binder), "good")
        .await
        .unwrap();
    let other = Initiated {
        initiator: "principal:other".into(),
        ..request()
    };
    assert_ne!(registrations.begin(other, None, 0).unwrap(), first);
}

#[tokio::test]
async fn spec_conn_010_a_converted_app_that_is_not_kept_is_audited() {
    let api = Arc::new(Api::new(HOUR));
    let audit = Arc::new(Audit::default());
    let registrations = AppRegistrations::new(
        site(),
        api.clone(),
        Arc::new(Registry::default()),
        audit.clone(),
    );
    let (nonce, _, confirm) = pending_attempt(&registrations, &api).await;
    assert_eq!(
        registrations
            .settle(&nonce, Some("someone-else"), &confirm, true)
            .await
            .err(),
        Some(RegistrationRefusal::OtherBrowser)
    );
    pending_attempt(&registrations, &api).await;
    registrations.begin(initiated(), None, 0).unwrap();
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
    let outcomes: Vec<_> = audit
        .records
        .lock()
        .unwrap()
        .iter()
        .map(|record| (record.outcome, record.initiator.clone(), record.intent))
        .collect();
    assert_eq!(
        outcomes,
        [
            ("other_browser", "principal:admin".to_owned(), false),
            ("superseded", "principal:admin".to_owned(), false),
        ]
    );
}

mod git_credentials {
    use super::*;
    use crate::sandbox_runner::{
        GitConnectorRefusal, GitConnectors, GitCredentialSource, TeamGitCredentials, GIT_USERNAME,
    };
    use nessa_protocol::sandbox_runner::{
        GitCredentialAnswer, GitCredentialMint, GitCredentialRefusal,
    };
    use nessa_sandbox::application::{Admitted, AllowSet};
    use std::collections::VecDeque;

    struct Connectors(Mutex<VecDeque<Result<u64, GitConnectorRefusal>>>);

    #[async_trait]
    impl GitConnectors for Connectors {
        async fn installation(
            &self,
            conversation: &str,
            host: &str,
        ) -> Result<u64, GitConnectorRefusal> {
            assert_eq!((conversation, host), ("conv_1", "github.com"));
            self.0.lock().unwrap().pop_front().expect("an answer")
        }
    }

    fn admitted() -> Admitted {
        Admitted {
            key: nessa_sandbox::InstanceKey {
                sandbox: nessa_sandbox::SandboxId::for_conversation(
                    "0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f5",
                )
                .unwrap(),
                store: nessa_deployment::StoreIncarnation::from_bytes([0x5a; 16]),
                generation: nessa_sandbox::Generation::new(3).unwrap(),
            },
            instance: nessa_sandbox::InstanceNonce([9; 16]),
            conversation: "conv_1".into(),
        }
    }

    async fn mint(
        answers: Vec<Result<u64, GitConnectorRefusal>>,
        registry: Arc<Registry>,
        admitted: &Admitted,
    ) -> GitCredentialAnswer {
        let api = Arc::new(Api::new(HOUR));
        let credentials = TeamGitCredentials::new(
            Arc::new(Connectors(Mutex::new(answers.into()))),
            Arc::new(AppInstallationTokens::new(api, registry, Arc::new(FakeJwt))),
        );
        credentials
            .mint(
                admitted,
                &GitCredentialMint {
                    request: "r1".into(),
                    run: None,
                    cmd_epoch: 1,
                    conversation: "conv_1".into(),
                    host: "github.com".into(),
                },
                &AllowSet::default(),
            )
            .await
    }

    fn refused(answer: &GitCredentialAnswer) -> Option<GitCredentialRefusal> {
        match answer {
            GitCredentialAnswer::Refused { reason, .. } => Some(*reason),
            GitCredentialAnswer::Issued { .. } => None,
        }
    }

    #[tokio::test]
    async fn spec_conn_011_a_credential_is_asked_for_before_and_after_the_mint() {
        let admitted = admitted();
        let issued = mint(vec![Ok(42), Ok(42)], registered(7), &admitted).await;
        match issued {
            GitCredentialAnswer::Issued {
                username, password, ..
            } => {
                assert_eq!(username, GIT_USERNAME);
                assert_eq!(password.0, "ghs_42_1");
            }
            refused => panic!("{refused:?}"),
        }
        let before = mint(
            vec![Err(GitConnectorRefusal::NoProfileConnector)],
            registered(7),
            &admitted,
        )
        .await;
        assert_eq!(
            refused(&before),
            Some(GitCredentialRefusal::NoProfileConnector)
        );
        let detached = mint(
            vec![Ok(42), Err(GitConnectorRefusal::NoProfileConnector)],
            registered(7),
            &admitted,
        )
        .await;
        assert_eq!(
            refused(&detached),
            Some(GitCredentialRefusal::NoProfileConnector)
        );
        let moved = mint(vec![Ok(42), Ok(43)], registered(7), &admitted).await;
        assert_eq!(
            refused(&moved),
            Some(GitCredentialRefusal::NoProfileConnector)
        );
        let unregistered = mint(vec![Ok(42)], Arc::new(Registry::default()), &admitted).await;
        assert_eq!(
            refused(&unregistered),
            Some(GitCredentialRefusal::GithubUnavailable)
        );
    }

    struct Handed(Mutex<VecDeque<IssuedInstallationToken>>);

    #[async_trait]
    impl GithubInstallationTokens for Handed {
        async fn token(
            &self,
            _installation: u64,
        ) -> Result<IssuedInstallationToken, InstallationFailure> {
            self.0
                .lock()
                .unwrap()
                .pop_front()
                .ok_or(InstallationFailure::Unavailable)
        }

        async fn installation(
            &self,
            _installation: u64,
        ) -> Result<InstallationFacts, InstallationFailure> {
            Err(InstallationFailure::Unavailable)
        }

        fn forget(&self, _installation: u64) {}
    }

    fn handed(token: &str, minutes_left: u64) -> IssuedInstallationToken {
        IssuedInstallationToken {
            token: AccessToken::new(token.to_owned()).unwrap(),
            expires_at_ms: crate::github::application::wall_ms().unwrap() + minutes_left * 60_000,
        }
    }

    #[tokio::test]
    async fn spec_conn_009_a_token_short_of_its_margin_at_handout_is_taken_again() {
        let admitted = admitted();
        let ask = |tokens: Vec<IssuedInstallationToken>,
                   answers: Vec<Result<u64, GitConnectorRefusal>>| {
            let admitted = admitted.clone();
            async move {
                TeamGitCredentials::new(
                    Arc::new(Connectors(Mutex::new(answers.into()))),
                    Arc::new(Handed(Mutex::new(tokens.into()))),
                )
                .mint(
                    &admitted,
                    &GitCredentialMint {
                        request: "r1".into(),
                        run: None,
                        cmd_epoch: 1,
                        conversation: "conv_1".into(),
                        host: "github.com".into(),
                    },
                    &AllowSet::default(),
                )
                .await
            }
        };
        let renewed = ask(
            vec![handed("ghs_short", 4), handed("ghs_fresh", 60)],
            vec![Ok(42), Ok(42), Ok(42)],
        )
        .await;
        match renewed {
            GitCredentialAnswer::Issued { password, .. } => assert_eq!(password.0, "ghs_fresh"),
            refused => panic!("{refused:?}"),
        }
        let stale = ask(
            vec![handed("ghs_short", 4), handed("ghs_short", 4)],
            vec![Ok(42), Ok(42), Ok(42)],
        )
        .await;
        assert_eq!(
            refused(&stale),
            Some(GitCredentialRefusal::GithubUnavailable)
        );
    }
}

#[tokio::test]
async fn spec_conn_010_a_dropped_callback_still_keeps_the_conversion() {
    let converting = Arc::new(Notify::new());
    let api = Arc::new(Api {
        converting: Some(converting.clone()),
        ..Api::new(HOUR)
    });
    *api.converted.lock().unwrap() = Some(converted("nessa-team"));
    let registrations = AppRegistrations::new(
        site(),
        api,
        Arc::new(Registry::default()),
        Arc::new(Audit::default()),
    );
    let begun = registrations.begin(initiated(), None, 0).unwrap();
    let start = begun.start_url.rsplit('/').next().unwrap().to_owned();
    let form = registrations.open_start(&start).unwrap();
    let nonce = nonce_of(&form.action);
    let callback = {
        let registrations = registrations.clone();
        let nonce = nonce.clone();
        let binder = form.binder.clone();
        tokio::spawn(async move { registrations.deliver(&nonce, Some(&binder), "good").await })
    };
    while registrations.pending(&nonce, Some(&form.binder)).is_none()
        && Arc::strong_count(&registrations) < 3
    {
        tokio::task::yield_now().await;
    }
    callback.abort();
    assert!(callback.await.unwrap_err().is_cancelled());
    converting.notify_one();
    for _ in 0..100 {
        if registrations.pending(&nonce, Some(&form.binder)).is_some() {
            break;
        }
        tokio::task::yield_now().await;
    }
    assert_eq!(
        registrations
            .pending(&nonce, Some(&form.binder))
            .map(|pending| pending.slug),
        Some("nessa-team".to_owned())
    );
}
