use std::sync::{Arc, Mutex};
use std::time::Duration;

use nessa_timer::clock::Instant;
use url::Url;

use crate::tasks::{outcome, Tasks};
use nessa_mcp_authorization::application::team_credentials::{
    TeamAuditRecord, TeamCredentialAudit,
};

use super::team_app::{GithubAppRegistration, GithubAppRegistry, Registered};
use nessa_github::application::{ConvertedApp, GithubAppApi};

const AUDIT_SUBJECT: &str = "github-app";
const AUDIT_ACTION: &str = "github_app.register";

pub const REGISTRATION_TTL: Duration = Duration::from_secs(60 * 60);

#[derive(Clone, Debug)]
pub struct RegistrationSite {
    pub origin: Url,
    pub github: Url,
}

impl RegistrationSite {
    fn at(&self, path: &str) -> Url {
        let mut url = self.origin.clone();
        url.set_query(None);
        url.set_fragment(None);
        url.set_path(&format!("/{path}"));
        url
    }

    pub fn secure(&self) -> bool {
        self.origin.scheme() == "https"
    }

    pub fn git_host(&self) -> Option<String> {
        let host = self.github.host_str()?;
        Some(match self.github.port() {
            Some(port) => format!("{host}:{port}"),
            None => host.to_owned(),
        })
    }

    pub fn install_url(&self, slug: &str) -> String {
        format!("{}apps/{slug}/installations/new", self.github.as_str())
    }
}

enum Step {
    Open,
    Converting,
    Pending(ConvertedApp),
}

struct Attempt {
    request: String,
    begun: Begun,
    organization_id: String,
    initiator: String,
    nonce: String,
    start: Option<String>,
    binder: Option<String>,
    confirm: String,
    organization: Option<String>,
    deadline: Instant,
    step: Step,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Begun {
    pub start_url: String,
    pub deadline_ms: u64,
}

pub struct Initiated {
    pub organization_id: String,
    pub initiator: String,
    pub request: String,
}

pub struct ManifestForm {
    pub nonce: String,
    pub binder: String,
    pub action: String,
    pub manifest: String,
}

pub struct PendingApp {
    pub slug: String,
    pub owner: String,
    pub confirm: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegistrationRefusal {
    NoSuchAttempt,
    OtherBrowser,
    Expired,
    ConversionFailed,
    Unavailable,
}

pub enum Settled {
    Registered { slug: String, install_url: String },
    AlreadyRegistered,
    Cancelled,
}

pub struct AppRegistrations {
    site: RegistrationSite,
    api: Arc<dyn GithubAppApi>,
    registry: Arc<dyn GithubAppRegistry>,
    audit: Arc<dyn TeamCredentialAudit>,
    tasks: Arc<dyn Tasks>,
    attempt: Mutex<Option<Attempt>>,
}

fn secret() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

fn github_login(name: &str) -> bool {
    (1..=39).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        && !name.starts_with('-')
        && !name.ends_with('-')
        && !name.contains("--")
}

fn ended_by(refusal: RegistrationRefusal) -> &'static str {
    match refusal {
        RegistrationRefusal::Expired => "expired",
        RegistrationRefusal::OtherBrowser => "other_browser",
        RegistrationRefusal::NoSuchAttempt
        | RegistrationRefusal::ConversionFailed
        | RegistrationRefusal::Unavailable => "ended",
    }
}

fn equal(left: &str, right: &str) -> bool {
    left.len() == right.len()
        && left
            .bytes()
            .zip(right.bytes())
            .fold(0u8, |seen, (a, b)| seen | (a ^ b))
            == 0
}

impl AppRegistrations {
    pub fn new(
        site: RegistrationSite,
        api: Arc<dyn GithubAppApi>,
        registry: Arc<dyn GithubAppRegistry>,
        audit: Arc<dyn TeamCredentialAudit>,
        tasks: Arc<dyn Tasks>,
    ) -> Arc<Self> {
        Arc::new(Self {
            site,
            api,
            registry,
            audit,
            tasks,
            attempt: Mutex::new(None),
        })
    }

    fn live<'a>(
        &self,
        held: &'a mut Option<Attempt>,
        nonce: &str,
        binder: Option<&str>,
    ) -> Result<&'a mut Attempt, RegistrationRefusal> {
        if !held
            .as_ref()
            .is_some_and(|attempt| equal(&attempt.nonce, nonce))
        {
            return Err(RegistrationRefusal::NoSuchAttempt);
        }
        let refusal = held.as_ref().and_then(|attempt| {
            if nessa_timer::clock::now() > attempt.deadline {
                return Some(RegistrationRefusal::Expired);
            }
            let bound = matches!(
                (attempt.binder.as_deref(), binder),
                (Some(kept), Some(sent)) if equal(kept, sent)
            );
            (!bound).then_some(RegistrationRefusal::OtherBrowser)
        });
        if let Some(refusal) = refusal {
            self.end(held.take(), ended_by(refusal));
            return Err(refusal);
        }
        held.as_mut().ok_or(RegistrationRefusal::NoSuchAttempt)
    }

    fn end(&self, ended: Option<Attempt>, outcome: &'static str) {
        if let Some(Attempt {
            organization_id,
            initiator,
            step: Step::Pending(app),
            ..
        }) = ended
        {
            self.discarded(organization_id, initiator, app.app_id, outcome);
        }
    }

    fn discarded(
        &self,
        organization_id: String,
        initiator: String,
        app_id: u64,
        outcome: &'static str,
    ) {
        let audit = self.audit.clone();
        let record = TeamAuditRecord {
            organization: organization_id,
            connector: AUDIT_SUBJECT.to_owned(),
            initiator,
            action: AUDIT_ACTION,
            intent: false,
            generation: app_id,
            outcome,
        };
        self.tasks.spawn(Box::pin(async move {
            if audit.record_team(&record).await.is_err() {
                tracing::warn!(
                    app_id = record.generation,
                    outcome = record.outcome,
                    "a discarded GitHub App registration could not be audited"
                );
            }
        }));
    }

    pub fn site(&self) -> &RegistrationSite {
        &self.site
    }

    pub fn registry(&self) -> &Arc<dyn GithubAppRegistry> {
        &self.registry
    }

    pub fn begin(
        &self,
        initiated: Initiated,
        organization: Option<String>,
        wall_ms: u64,
    ) -> Option<Begun> {
        if !organization.as_deref().is_none_or(github_login) {
            return None;
        }
        let mut held = self.attempt.lock().expect("registration attempt");
        if let Some(kept) = held.as_ref().filter(|kept| {
            kept.request == initiated.request
                && kept.initiator == initiated.initiator
                && kept.organization_id == initiated.organization_id
        }) {
            return Some(kept.begun.clone());
        }
        let start = secret();
        let begun = Begun {
            start_url: self
                .site
                .at(&format!("github-app/start/{start}"))
                .to_string(),
            deadline_ms: wall_ms
                .saturating_add(u64::try_from(REGISTRATION_TTL.as_millis()).unwrap_or(u64::MAX)),
        };
        let replaced = held.replace(Attempt {
            request: initiated.request,
            begun: begun.clone(),
            organization_id: initiated.organization_id,
            initiator: initiated.initiator,
            nonce: secret(),
            start: Some(start),
            binder: None,
            confirm: secret(),
            organization,
            deadline: nessa_timer::clock::now() + REGISTRATION_TTL,
            step: Step::Open,
        });
        self.end(replaced, "superseded");
        Some(begun)
    }

    pub fn open_start(&self, start: &str) -> Option<ManifestForm> {
        let mut held = self.attempt.lock().expect("registration attempt");
        let attempt = held.as_mut()?;
        let now = nessa_timer::clock::now();
        if now > attempt.deadline {
            self.end(held.take(), "expired");
            return None;
        }
        if !attempt
            .start
            .as_deref()
            .is_some_and(|kept| equal(kept, start))
        {
            return None;
        }
        attempt.start = None;
        let binder = secret();
        attempt.binder = Some(binder.clone());
        let mut action = match &attempt.organization {
            Some(organization) => Url::parse(&format!(
                "{}organizations/{organization}/settings/apps/new",
                self.site.github.as_str()
            )),
            None => Url::parse(&format!("{}settings/apps/new", self.site.github.as_str())),
        }
        .ok()?;
        action
            .query_pairs_mut()
            .append_pair("state", &attempt.nonce);
        let manifest = serde_json::json!({
            "name": "Nessa team",
            "url": self.site.at("").as_str(),
            "redirect_url": self.site.at("github-app/callback").as_str(),
            "public": false,
            "default_permissions": {
                "contents": "write",
                "metadata": "read",
                "pull_requests": "write",
                "issues": "write",
            },
        });
        Some(ManifestForm {
            nonce: attempt.nonce.clone(),
            binder,
            action: action.to_string(),
            manifest: manifest.to_string(),
        })
    }

    fn take_open(
        &self,
        nonce: &str,
        binder: Option<&str>,
    ) -> Result<(String, String), RegistrationRefusal> {
        let mut held = self.attempt.lock().expect("registration attempt");
        let attempt = self.live(&mut held, nonce, binder)?;
        if !matches!(attempt.step, Step::Open) {
            return Err(RegistrationRefusal::NoSuchAttempt);
        }
        attempt.step = Step::Converting;
        Ok((attempt.organization_id.clone(), attempt.initiator.clone()))
    }

    pub async fn deliver(
        self: &Arc<Self>,
        nonce: &str,
        binder: Option<&str>,
        code: &str,
    ) -> Result<String, RegistrationRefusal> {
        let (organization_id, initiator) = self.take_open(nonce, binder)?;
        let converting = self.clone();
        let nonce = nonce.to_owned();
        let binder = binder.map(str::to_owned);
        let code = code.to_owned();
        outcome(self.tasks.as_ref(), async move {
            converting
                .converted(organization_id, initiator, &nonce, binder.as_deref(), &code)
                .await
        })
        .await
        .unwrap_or(Err(RegistrationRefusal::Unavailable))
    }

    async fn converted(
        &self,
        organization_id: String,
        initiator: String,
        nonce: &str,
        binder: Option<&str>,
        code: &str,
    ) -> Result<String, RegistrationRefusal> {
        let converted = self.api.convert_manifest(code).await;
        let mut held = self.attempt.lock().expect("registration attempt");
        let still = match self.live(&mut held, nonce, binder) {
            Ok(attempt) if matches!(attempt.step, Step::Converting) => Ok(attempt),
            Ok(_) => Err(RegistrationRefusal::NoSuchAttempt),
            Err(refusal) => Err(refusal),
        };
        let attempt = match still {
            Ok(attempt) => attempt,
            Err(refusal) => {
                if let Ok(app) = &converted {
                    self.discarded(
                        organization_id,
                        initiator,
                        app.app_id,
                        "ended_while_converting",
                    );
                }
                return Err(refusal);
            }
        };
        match converted {
            Ok(app) => {
                attempt.step = Step::Pending(app);
                let mut confirm = self.site.at("github-app/confirm");
                confirm.query_pairs_mut().append_pair("attempt", nonce);
                Ok(confirm.to_string())
            }
            Err(_) => {
                *held = None;
                Err(RegistrationRefusal::ConversionFailed)
            }
        }
    }

    pub fn pending(&self, nonce: &str, binder: Option<&str>) -> Option<PendingApp> {
        let mut held = self.attempt.lock().expect("registration attempt");
        let attempt = self.live(&mut held, nonce, binder).ok()?;
        match &attempt.step {
            Step::Pending(app) => Some(PendingApp {
                slug: app.slug.clone(),
                owner: app.owner.clone(),
                confirm: attempt.confirm.clone(),
            }),
            _ => None,
        }
    }

    pub async fn settle(
        &self,
        nonce: &str,
        binder: Option<&str>,
        confirm: &str,
        accept: bool,
    ) -> Result<Settled, RegistrationRefusal> {
        let attempt = {
            let mut held = self.attempt.lock().expect("registration attempt");
            let attempt = self.live(&mut held, nonce, binder)?;
            if !equal(&attempt.confirm, confirm) {
                self.end(held.take(), "other_browser");
                return Err(RegistrationRefusal::OtherBrowser);
            }
            if !matches!(attempt.step, Step::Pending(_)) {
                return Err(RegistrationRefusal::NoSuchAttempt);
            }
            held.take().ok_or(RegistrationRefusal::NoSuchAttempt)?
        };
        let Step::Pending(app) = attempt.step else {
            return Err(RegistrationRefusal::NoSuchAttempt);
        };
        let settling = Settling {
            registry: self.registry.clone(),
            audit: self.audit.clone(),
            install_url: self.site.install_url(&app.slug),
            organization_id: attempt.organization_id,
            initiator: attempt.initiator,
            app,
        };
        outcome(self.tasks.as_ref(), settling.run(accept))
            .await
            .unwrap_or(Err(RegistrationRefusal::Unavailable))
    }
}

struct Settling {
    registry: Arc<dyn GithubAppRegistry>,
    audit: Arc<dyn TeamCredentialAudit>,
    install_url: String,
    organization_id: String,
    initiator: String,
    app: ConvertedApp,
}

impl Settling {
    fn record(&self, intent: bool, outcome: &'static str) -> TeamAuditRecord {
        TeamAuditRecord {
            organization: self.organization_id.clone(),
            connector: AUDIT_SUBJECT.to_owned(),
            initiator: self.initiator.clone(),
            action: AUDIT_ACTION,
            intent,
            generation: self.app.app_id,
            outcome,
        }
    }

    async fn run(self, accept: bool) -> Result<Settled, RegistrationRefusal> {
        if !accept {
            self.audit
                .record_team(&self.record(false, "cancelled"))
                .await
                .map_err(|_| RegistrationRefusal::Unavailable)?;
            return Ok(Settled::Cancelled);
        }
        self.audit
            .record_team(&self.record(true, "register"))
            .await
            .map_err(|_| RegistrationRefusal::Unavailable)?;
        let registration = GithubAppRegistration {
            app_id: self.app.app_id,
            slug: self.app.slug.clone(),
            owner: self.app.owner.clone(),
            key: self.app.key.clone(),
        };
        let (outcome, settled) = match self.registry.create(&registration).await {
            Ok(Registered::Created) => (
                "registered",
                Ok(Settled::Registered {
                    install_url: self.install_url.clone(),
                    slug: self.app.slug.clone(),
                }),
            ),
            Ok(Registered::AlreadyRegistered) => {
                ("already_registered", Ok(Settled::AlreadyRegistered))
            }
            Err(_) => ("unavailable", Err(RegistrationRefusal::Unavailable)),
        };
        self.audit
            .record_team(&self.record(false, outcome))
            .await
            .map_err(|_| RegistrationRefusal::Unavailable)?;
        settled
    }
}
