use super::ledger::Audited;
use super::ports::{
    GatewayOrigin, Release, Releases, Served, SetupAudit, StackError, Stacks, Subject,
};
use super::session::{Press, SetupSession, View};
use crate::domain::{is_region, Admission, Lifetime, OpenSetup, Profile};
use async_trait::async_trait;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub struct Opened {
    pub stacks: Arc<dyn Stacks>,
    pub releases: Arc<dyn Releases>,
    pub origin: Arc<dyn GatewayOrigin>,
}

#[async_trait]
pub trait Accounts: Send + Sync {
    async fn profiles(&self) -> Vec<Profile>;
    async fn open(&self, profile: &Profile, region: &str) -> Result<Opened, StackError>;
}

#[async_trait]
pub trait ReleaseSource: Send + Sync {
    async fn current(&self) -> Result<Release, StackError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeskView {
    pub setup: u64,
    pub profile: String,
    pub region: String,
    pub release: String,
    pub view: View,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DeskError {
    NoSetup,
    Stale,
    UnknownProfile,
    NoRegion,
    Trouble(StackError),
    Unrecorded(String),
}

impl DeskError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoSetup => "aws_setup_not_open",
            Self::Stale => "aws_setup_moved_on",
            Self::UnknownProfile => "aws_profile_unknown",
            Self::NoRegion => "aws_region_needed",
            Self::Trouble(error) => error.code(),
            Self::Unrecorded(_) => "aws_audit_unavailable",
        }
    }
}

type Session = SetupSession<Arc<dyn Stacks>, Arc<dyn Releases>>;

struct Open {
    setup: u64,
    profile: String,
    region: String,
    release: String,
    session: Arc<Session>,
    origin: Arc<dyn GatewayOrigin>,
}

impl Open {
    fn view(&self) -> DeskView {
        DeskView {
            setup: self.setup,
            profile: self.profile.clone(),
            region: self.region.clone(),
            release: self.release.clone(),
            view: self.session.view(),
        }
    }
}

struct Held {
    desk: OpenSetup,
    open: Option<Open>,
}

pub struct Desk {
    accounts: Arc<dyn Accounts>,
    source: Arc<dyn ReleaseSource>,
    audit: Arc<dyn SetupAudit>,
    poll: Duration,
    held: Mutex<Held>,
}

impl Desk {
    pub fn new(
        accounts: Arc<dyn Accounts>,
        source: Arc<dyn ReleaseSource>,
        audit: Arc<dyn SetupAudit>,
        poll: Duration,
        life: Lifetime,
    ) -> Self {
        Self {
            accounts,
            source,
            audit,
            poll,
            held: Mutex::new(Held {
                desk: OpenSetup::of(life),
                open: None,
            }),
        }
    }

    fn held(&self) -> std::sync::MutexGuard<'_, Held> {
        self.held
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub async fn profiles(&self) -> Vec<Profile> {
        self.accounts.profiles().await
    }

    pub async fn begin(
        &self,
        profile: &str,
        region: Option<&str>,
        by: &str,
    ) -> Result<DeskView, DeskError> {
        let profile = self
            .accounts
            .profiles()
            .await
            .into_iter()
            .find(|known| known.name == profile)
            .ok_or(DeskError::UnknownProfile)?;
        let region = region
            .map(str::to_owned)
            .or_else(|| profile.region.clone())
            .filter(|region| is_region(region))
            .ok_or(DeskError::NoRegion)?;
        let release = self.source.current().await.map_err(DeskError::Trouble)?;
        let opened = self
            .accounts
            .open(&profile, &region)
            .await
            .map_err(DeskError::Trouble)?;
        let version = release.version.clone();
        let (view, session, work) = {
            let mut held = self.held();
            if let Some(earlier) = held.open.take() {
                let (desk, _) = held.desk.close(earlier.setup);
                held.desk = desk;
                earlier.session.leave(by).map_err(DeskError::Unrecorded)?;
            }
            let (desk, begun) = held.desk.begin();
            held.desk = desk;
            let session = Arc::new(SetupSession::new(
                opened.stacks,
                opened.releases,
                release,
                self.poll,
                Audited {
                    audit: Arc::clone(&self.audit),
                    subject: Subject {
                        setup: begun.setup,
                        profile: profile.name.clone(),
                        region: region.clone(),
                    },
                    by: by.to_owned(),
                },
            ));
            let open = Open {
                setup: begun.setup,
                profile: profile.name,
                region,
                release: version,
                session: Arc::clone(&session),
                origin: opened.origin,
            };
            let work = session.look();
            let view = open.view();
            held.open = Some(open);
            (view, session, work)
        };
        tokio::spawn(async move { session.finish(work).await });
        Ok(view)
    }

    pub async fn served(&self, setup: u64) -> Result<Option<Served>, DeskError> {
        let origin = self.named(setup)?;
        let answer = origin.served().await;
        self.named(setup)?;
        answer.map_err(DeskError::Trouble)
    }

    fn named(&self, setup: u64) -> Result<Arc<dyn GatewayOrigin>, DeskError> {
        let held = self.held();
        match (held.desk.admits(setup), &held.open) {
            (Admission::Taken, Some(open)) => Ok(Arc::clone(&open.origin)),
            (Admission::MovedOn, _) => Err(DeskError::Stale),
            (Admission::NotOpen, _) | (Admission::Taken, None) => Err(DeskError::NoSetup),
        }
    }

    pub fn read(&self) -> Option<DeskView> {
        self.held().open.as_ref().map(Open::view)
    }

    pub fn press(
        &self,
        setup: u64,
        run: u64,
        press: Press,
        by: &str,
    ) -> Result<DeskView, DeskError> {
        let (view, session, work) = {
            let held = self.held();
            let open = match (held.desk.admits(setup), &held.open) {
                (Admission::Taken, Some(open)) => open,
                (Admission::MovedOn, _) => return Err(DeskError::Stale),
                (Admission::NotOpen, _) | (Admission::Taken, None) => {
                    return Err(DeskError::NoSetup)
                }
            };
            let work = open.session.take(run, press, by).ok_or(DeskError::Stale)?;
            (open.view(), Arc::clone(&open.session), work)
        };
        tokio::spawn(async move { session.finish(work).await });
        Ok(view)
    }

    pub fn close(&self, setup: u64, by: &str) -> Result<(), DeskError> {
        let closed = {
            let mut held = self.held();
            let (desk, left) = held.desk.close(setup);
            held.desk = desk;
            left.and_then(|_| held.open.take())
        };
        closed
            .map_or(Ok(()), |open| open.session.leave(by))
            .map_err(DeskError::Unrecorded)
    }
}
