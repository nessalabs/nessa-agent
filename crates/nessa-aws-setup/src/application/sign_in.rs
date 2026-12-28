use crate::domain::{
    known_region, start_url, AwsAccount, Lifetime, Profile, SignInCause, SignInStage, SignIns,
    SignedIn, FIRST_REGION,
};
use async_trait::async_trait;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::sync::oneshot;
use tokio::task::AbortHandle;

pub const SIGN_IN_DEADLINE: Duration = Duration::from_secs(10 * 60);

#[derive(Clone)]
pub struct Hidden(zeroize::Zeroizing<String>);

impl Hidden {
    pub fn new(value: impl Into<String>) -> Self {
        Self(zeroize::Zeroizing::new(value.into()))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Hidden {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Hidden")
    }
}

pub struct Proof {
    pub state: String,
    pub verifier: Hidden,
}

pub struct ConsoleGrant {
    pub session: String,
    pub cache: Hidden,
}

pub struct CenterClient {
    pub start_url: String,
    pub region: String,
    pub id: String,
    pub secret: Hidden,
    pub expires_at_ms: u64,
}

pub struct CenterGrant {
    pub start_url: String,
    pub region: String,
    pub access: Hidden,
    pub cache: Hidden,
}

pub struct Listed<T> {
    pub items: Vec<T>,
    pub truncated: bool,
}

pub struct Picked {
    pub account: AwsAccount,
    pub role: String,
    pub region: String,
}

#[async_trait]
pub trait AwsDoor: Send + Sync {
    fn proof(&self) -> Result<Proof, SignInCause>;
    fn console_url(&self, region: &str, redirect: &str, proof: &Proof) -> String;
    async fn console_grant(
        &self,
        region: &str,
        redirect: &str,
        proof: &Proof,
        code: &str,
    ) -> Result<ConsoleGrant, SignInCause>;
    async fn center_client(
        &self,
        start_url: &str,
        guess: &str,
    ) -> Result<CenterClient, SignInCause>;
    fn center_url(&self, client: &CenterClient, redirect: &str, proof: &Proof) -> String;
    async fn center_grant(
        &self,
        client: &CenterClient,
        redirect: &str,
        proof: &Proof,
        code: &str,
    ) -> Result<CenterGrant, SignInCause>;
    async fn accounts(&self, grant: &CenterGrant) -> Result<Listed<AwsAccount>, SignInCause>;
    async fn roles(
        &self,
        grant: &CenterGrant,
        account: &str,
    ) -> Result<Listed<String>, SignInCause>;
    async fn reaches(
        &self,
        grant: &CenterGrant,
        account: &str,
        role: &str,
    ) -> Result<(), SignInCause>;
}

pub struct Visit {
    pub state: Option<String>,
    pub code: Option<String>,
    pub error: Option<String>,
    pub signed_in: oneshot::Sender<bool>,
}

#[async_trait]
pub trait BrowserReturns: Send + Sync {
    async fn open(&self) -> std::io::Result<Box<dyn BrowserReturn>>;
}

#[async_trait]
pub trait BrowserReturn: Send {
    fn redirect_uri(&self) -> String;
    async fn arrived(&mut self) -> Option<Visit>;
}

#[async_trait]
pub trait ProfileStore: Send + Sync {
    async fn profiles(&self) -> Vec<Profile>;
    async fn keep_console(
        &self,
        grant: &ConsoleGrant,
        region: Option<&str>,
    ) -> Result<String, String>;
    async fn keep_center(&self, grant: &CenterGrant, picked: &Picked) -> Result<String, String>;
    async fn renew_center(
        &self,
        grant: &CenterGrant,
        profile: &str,
        access: (&str, &str),
    ) -> Result<String, String>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Asker {
    pub person: String,
    pub request: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SignInWay {
    Console,
    IdentityCenter,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Access {
    pub account: Option<String>,
    pub role: Option<String>,
    pub identity: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SignInEnd {
    Asked,
    Chose {
        account: String,
        role: Option<String>,
    },
    Saving(Access),
    Saved {
        profile: String,
    },
    Failed(SignInCause),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SignInEvidence {
    pub attempt: u64,
    pub way: SignInWay,
    pub renews: Option<String>,
    pub asker: Asker,
    pub end: SignInEnd,
}

pub trait SignInAudit: Send + Sync {
    fn record_sign_in(&self, evidence: &SignInEvidence) -> Result<(), String>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SignInView {
    pub attempt: u64,
    pub stage: SignInStage,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SignInError {
    NoSignIn,
    MovedOn,
    UnknownProfile,
    NoBrowserSignIn,
    UnknownRegion,
    Unrecorded(String),
}

#[derive(Clone)]
enum Ask {
    Console {
        door: String,
        region: Option<String>,
    },
    Center {
        start_url: String,
        region: String,
        reaches: Option<(String, String)>,
    },
}

#[derive(Clone)]
struct Asked {
    ask: Ask,
    renews: Option<String>,
    asker: Asker,
}

impl Asked {
    fn evidence(&self, attempt: u64, asker: &Asker, end: SignInEnd) -> SignInEvidence {
        SignInEvidence {
            attempt,
            way: match self.ask {
                Ask::Console { .. } => SignInWay::Console,
                Ask::Center { .. } => SignInWay::IdentityCenter,
            },
            renews: self.renews.clone(),
            asker: asker.clone(),
            end,
        }
    }
}

struct Held {
    signs: SignIns,
    asked: Option<Asked>,
    task: Option<AbortHandle>,
    pick: Option<oneshot::Sender<String>>,
    unrecorded: Vec<SignInEvidence>,
}

impl Held {
    fn record(&mut self, audit: &dyn SignInAudit, evidence: &SignInEvidence) -> Result<(), String> {
        while let Some(owed) = self.unrecorded.first() {
            audit.record_sign_in(owed)?;
            self.unrecorded.remove(0);
        }
        audit.record_sign_in(evidence)
    }

    fn view(&self) -> Option<SignInView> {
        self.signs.current().map(|(attempt, stage)| SignInView {
            attempt,
            stage: stage.clone(),
        })
    }

    fn go(&mut self, attempt: u64, stage: SignInStage) -> bool {
        match self.signs.clone().moved(attempt, stage) {
            Ok(signs) => {
                self.signs = signs;
                true
            }
            Err(_) => false,
        }
    }

    fn stop(&mut self) {
        self.pick = None;
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

struct Inner {
    aws: Arc<dyn AwsDoor>,
    returns: Arc<dyn BrowserReturns>,
    store: Arc<dyn ProfileStore>,
    audit: Arc<dyn SignInAudit>,
    deadline: Duration,
    held: Mutex<Held>,
}

enum Halt {
    Failed(SignInCause),
    MovedOn,
}

impl From<SignInCause> for Halt {
    fn from(cause: SignInCause) -> Self {
        Self::Failed(cause)
    }
}

pub struct SignIn(Arc<Inner>);

impl SignIn {
    pub fn new(
        aws: Arc<dyn AwsDoor>,
        returns: Arc<dyn BrowserReturns>,
        store: Arc<dyn ProfileStore>,
        audit: Arc<dyn SignInAudit>,
        deadline: Duration,
        life: Lifetime,
    ) -> Self {
        Self(Arc::new(Inner {
            aws,
            returns,
            store,
            audit,
            deadline,
            held: Mutex::new(Held {
                signs: SignIns::of(life),
                asked: None,
                task: None,
                pick: None,
                unrecorded: Vec::new(),
            }),
        }))
    }

    pub fn read(&self) -> Option<SignInView> {
        self.0.held().view()
    }

    pub fn begin(
        &self,
        region: &str,
        company: Option<&str>,
        asker: &Asker,
    ) -> Result<SignInView, SignInError> {
        let region = known_region(region)
            .ok_or(SignInError::UnknownRegion)?
            .to_owned();
        let ask = match company {
            None => Ask::Console {
                door: region.clone(),
                region: Some(region),
            },
            Some(address) => Ask::Center {
                start_url: start_url(address).unwrap_or_default(),
                region,
                reaches: None,
            },
        };
        self.start(Asked {
            ask,
            renews: None,
            asker: asker.clone(),
        })
    }

    pub async fn renew(&self, profile: &str, asker: &Asker) -> Result<SignInView, SignInError> {
        let known = self
            .0
            .store
            .profiles()
            .await
            .into_iter()
            .find(|known| known.name == profile)
            .ok_or(SignInError::UnknownProfile)?;
        let ask = match known.signed_in {
            None => return Err(SignInError::NoBrowserSignIn),
            Some(SignedIn::Console { .. }) => {
                let region = known.region.as_deref().and_then(known_region);
                Ask::Console {
                    door: region.unwrap_or(FIRST_REGION).to_owned(),
                    region: region.map(str::to_owned),
                }
            }
            Some(SignedIn::IdentityCenter {
                start_url,
                region,
                account,
                role,
                ..
            }) => Ask::Center {
                start_url,
                region,
                reaches: Some((account, role)),
            },
        };
        self.start(Asked {
            ask,
            renews: Some(known.name),
            asker: asker.clone(),
        })
    }

    fn start(&self, asked: Asked) -> Result<SignInView, SignInError> {
        let mut held = self.0.held();
        if let Some(view) = held.view() {
            self.0
                .leave(&mut held, view.attempt, &asked.asker)
                .map_err(SignInError::Unrecorded)?;
        }
        let (signs, attempt) = held.signs.clone().begin();
        let begun = asked.evidence(attempt, &asked.asker, SignInEnd::Asked);
        held.record(&*self.0.audit, &begun)
            .map_err(SignInError::Unrecorded)?;
        held.signs = signs;
        held.asked = Some(asked.clone());
        held.pick = None;
        let inner = Arc::clone(&self.0);
        let task = nessa_telemetry::spawn(async move { inner.run(attempt, asked).await });
        held.task = Some(task.abort_handle());
        held.view().ok_or(SignInError::NoSignIn)
    }

    pub fn choose(
        &self,
        attempt: u64,
        account: &str,
        role: Option<&str>,
        asker: &Asker,
    ) -> Result<SignInView, SignInError> {
        let mut held = self.0.held();
        let stage = held.named(attempt)?;
        if !stage.takes(account, role) {
            return Err(SignInError::MovedOn);
        }
        let picked = role.unwrap_or(account).to_owned();
        if let Some(asked) = held.asked.clone() {
            let chose = SignInEnd::Chose {
                account: account.to_owned(),
                role: role.map(str::to_owned),
            };
            held.record(&*self.0.audit, &asked.evidence(attempt, asker, chose))
                .map_err(SignInError::Unrecorded)?;
        }
        let pick = held.pick.take().ok_or(SignInError::MovedOn)?;
        if pick.send(picked).is_err() || !held.go(attempt, SignInStage::Finishing) {
            return Err(SignInError::MovedOn);
        }
        held.view().ok_or(SignInError::NoSignIn)
    }

    pub fn cancel(&self, attempt: u64, asker: &Asker) -> Result<SignInView, SignInError> {
        let mut held = self.0.held();
        held.named(attempt)?;
        self.0
            .leave(&mut held, attempt, asker)
            .map_err(SignInError::Unrecorded)?;
        held.view().ok_or(SignInError::NoSignIn)
    }
}

enum Save {
    Console {
        grant: ConsoleGrant,
        region: Option<String>,
    },
    Center {
        grant: CenterGrant,
        picked: Picked,
    },
    Renewed {
        grant: CenterGrant,
        profile: String,
        account: String,
        role: String,
    },
}

impl Save {
    fn access(&self) -> Access {
        let through = |account: &str, role: &str| Access {
            account: Some(account.to_owned()),
            role: Some(role.to_owned()),
            identity: None,
        };
        match self {
            Self::Console { grant, .. } => {
                let who = SignedIn::Console {
                    session: grant.session.clone(),
                };
                Access {
                    account: who.account().map(str::to_owned),
                    role: None,
                    identity: who.identity().map(str::to_owned),
                }
            }
            Self::Center { picked, .. } => through(&picked.account.id, &picked.role),
            Self::Renewed { account, role, .. } => through(account, role),
        }
    }
}

impl Held {
    fn named(&self, attempt: u64) -> Result<&SignInStage, SignInError> {
        match self.signs.current() {
            None => Err(SignInError::NoSignIn),
            Some((newest, stage)) if newest == attempt => Ok(stage),
            Some(_) => Err(SignInError::MovedOn),
        }
    }
}

impl Inner {
    fn held(&self) -> MutexGuard<'_, Held> {
        self.held
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn leave(&self, held: &mut Held, attempt: u64, asker: &Asker) -> Result<(), String> {
        let cancelled = SignInStage::Failed(SignInCause::Cancelled);
        if held.signs.is_saving() || !held.go(attempt, cancelled) {
            return Ok(());
        }
        held.stop();
        match held.asked.clone() {
            Some(asked) => {
                let left = SignInEnd::Failed(SignInCause::Cancelled);
                let evidence = asked.evidence(attempt, asker, left);
                held.record(&*self.audit, &evidence)
                    .inspect_err(|_| held.unrecorded.push(evidence))
            }
            None => Ok(()),
        }
    }

    fn go(&self, attempt: u64, stage: SignInStage) -> Result<(), Halt> {
        self.held()
            .go(attempt, stage)
            .then_some(())
            .ok_or(Halt::MovedOn)
    }

    async fn run(&self, attempt: u64, asked: Asked) {
        let (stage, end) = match self.signed_in(attempt, &asked).await {
            Ok(profile) => (
                SignInStage::Done {
                    profile: profile.clone(),
                },
                SignInEnd::Saved { profile },
            ),
            Err(Halt::Failed(cause)) => (SignInStage::Failed(cause), SignInEnd::Failed(cause)),
            Err(Halt::MovedOn) => return,
        };
        let was_saving = matches!(
            end,
            SignInEnd::Saved { .. } | SignInEnd::Failed(SignInCause::NotSaved)
        );
        let mut held = self.held();
        let ours = matches!(held.named(attempt), Ok(now) if !now.is_over());
        if !(ours || was_saving) {
            return;
        }
        let evidence = asked.evidence(attempt, &asked.asker, end);
        let recorded = held.record(&*self.audit, &evidence);
        let stage = match (&recorded, stage) {
            (Err(_), SignInStage::Done { .. }) => SignInStage::Failed(SignInCause::NotRecorded),
            (_, stage) => stage,
        };
        if let Err(problem) = recorded {
            tracing::error!(
                attempt,
                problem,
                "how an AWS sign-in ended is not recorded yet"
            );
            held.unrecorded.push(evidence);
        }
        if held.go(attempt, stage) {
            held.task = None;
            held.pick = None;
        }
    }

    async fn signed_in(&self, attempt: u64, asked: &Asked) -> Result<String, Halt> {
        let until = nessa_timer::clock::now() + self.deadline;
        let (save, _browser) = nessa_timer::clock::timeout_at(until, self.allowed(attempt, asked))
            .await
            .map_err(|_| Halt::Failed(SignInCause::Expired))??;
        self.commit(attempt, asked, save.access())?;
        self.kept(match save {
            Save::Console { grant, region } => {
                self.store.keep_console(&grant, region.as_deref()).await
            }
            Save::Center { grant, picked } => self.store.keep_center(&grant, &picked).await,
            Save::Renewed {
                grant,
                profile,
                account,
                role,
            } => {
                self.store
                    .renew_center(&grant, &profile, (&account, &role))
                    .await
            }
        })
    }

    async fn allowed(
        &self,
        attempt: u64,
        asked: &Asked,
    ) -> Result<(Save, Box<dyn BrowserReturn>), Halt> {
        let proof = self.aws.proof()?;
        let mut browser = self
            .returns
            .open()
            .await
            .map_err(|_| SignInCause::Unreachable)?;
        let redirect = browser.redirect_uri();
        let save = match &asked.ask {
            Ask::Console { door, region } => {
                let url = self.aws.console_url(door, &redirect, &proof);
                self.go(attempt, SignInStage::Waiting { url })?;
                let (code, page) = self.code(&mut *browser, &proof).await?;
                self.go(attempt, SignInStage::Finishing)?;
                let grant = self
                    .aws
                    .console_grant(door, &redirect, &proof, &code)
                    .await?;
                let _ = page.send(true);
                Save::Console {
                    grant,
                    region: region.clone(),
                }
            }
            Ask::Center {
                start_url,
                region,
                reaches,
            } => {
                if start_url.is_empty() {
                    return Err(SignInCause::UnknownAddress.into());
                }
                let client = self.aws.center_client(start_url, region).await?;
                let url = self.aws.center_url(&client, &redirect, &proof);
                self.go(attempt, SignInStage::Waiting { url })?;
                let (code, page) = self.code(&mut *browser, &proof).await?;
                self.go(attempt, SignInStage::Finishing)?;
                let grant = self
                    .aws
                    .center_grant(&client, &redirect, &proof, &code)
                    .await?;
                let _ = page.send(true);
                if let (Some(profile), Some((account, role))) = (&asked.renews, reaches) {
                    self.aws.reaches(&grant, account, role).await?;
                    Save::Renewed {
                        grant,
                        profile: profile.clone(),
                        account: account.clone(),
                        role: role.clone(),
                    }
                } else {
                    let account = self.account(attempt, &grant).await?;
                    let role = self.role(attempt, &grant, &account).await?;
                    Save::Center {
                        grant,
                        picked: Picked {
                            account,
                            role,
                            region: region.clone(),
                        },
                    }
                }
            }
        };
        Ok((save, browser))
    }

    async fn code(
        &self,
        browser: &mut dyn BrowserReturn,
        proof: &Proof,
    ) -> Result<(String, oneshot::Sender<bool>), SignInCause> {
        loop {
            let visit = browser.arrived().await.ok_or(SignInCause::Unreachable)?;
            if visit.state.as_deref() != Some(proof.state.as_str()) {
                let _ = visit.signed_in.send(false);
                continue;
            }
            return match (visit.error, visit.code) {
                (None, Some(code)) if !code.is_empty() => Ok((code, visit.signed_in)),
                _ => {
                    let _ = visit.signed_in.send(false);
                    Err(SignInCause::Refused)
                }
            };
        }
    }

    async fn picked(&self, attempt: u64, stage: SignInStage) -> Result<String, Halt> {
        let (sender, picked) = oneshot::channel();
        {
            let mut held = self.held();
            if !held.go(attempt, stage) {
                return Err(Halt::MovedOn);
            }
            held.pick = Some(sender);
        }
        picked.await.map_err(|_| Halt::MovedOn)
    }

    async fn account(&self, attempt: u64, grant: &CenterGrant) -> Result<AwsAccount, Halt> {
        let Listed {
            items: accounts,
            truncated,
        } = self.aws.accounts(grant).await?;
        match accounts.as_slice() {
            [] => Err(SignInCause::NoAccess.into()),
            [only] if !truncated => Ok(only.clone()),
            _ => {
                let shown = SignInStage::Account {
                    accounts: accounts.clone(),
                    truncated,
                };
                let id = self.picked(attempt, shown).await?;
                accounts
                    .into_iter()
                    .find(|account| account.id == id)
                    .ok_or(Halt::MovedOn)
            }
        }
    }

    async fn role(
        &self,
        attempt: u64,
        grant: &CenterGrant,
        account: &AwsAccount,
    ) -> Result<String, Halt> {
        let Listed {
            items: roles,
            truncated,
        } = self.aws.roles(grant, &account.id).await?;
        match roles.as_slice() {
            [] => Err(SignInCause::NoAccess.into()),
            [only] if !truncated => Ok(only.clone()),
            _ => {
                let shown = SignInStage::Role {
                    account: account.clone(),
                    roles,
                    truncated,
                };
                self.picked(attempt, shown).await
            }
        }
    }

    fn commit(&self, attempt: u64, asked: &Asked, access: Access) -> Result<(), Halt> {
        let mut held = self.held();
        if !held.go(attempt, SignInStage::Saving) {
            return Err(Halt::MovedOn);
        }
        held.task = None;
        let saving = asked.evidence(attempt, &asked.asker, SignInEnd::Saving(access));
        held.record(&*self.audit, &saving)
            .map_err(|_| Halt::Failed(SignInCause::NotSaved))
    }

    fn kept(&self, kept: Result<String, String>) -> Result<String, Halt> {
        kept.map_err(|problem| {
            tracing::error!(problem, "an AWS profile was not saved");
            Halt::Failed(SignInCause::NotSaved)
        })
    }
}
