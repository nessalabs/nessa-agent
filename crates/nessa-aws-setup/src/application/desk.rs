use super::ports::{Release, Releases, StackError, Stacks};
use super::session::{Press, SetupSession, View};
use crate::domain::{is_region, Admission, OpenSetup, Profile};
use async_trait::async_trait;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub struct Opened {
    pub stacks: Arc<dyn Stacks>,
    pub releases: Arc<dyn Releases>,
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
}

impl DeskError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoSetup => "aws_setup_not_open",
            Self::Stale => "aws_setup_moved_on",
            Self::UnknownProfile => "aws_profile_unknown",
            Self::NoRegion => "aws_region_needed",
            Self::Trouble(error) => error.code(),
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

#[derive(Default)]
struct Held {
    desk: OpenSetup,
    open: Option<Open>,
}

pub struct Desk {
    accounts: Arc<dyn Accounts>,
    source: Arc<dyn ReleaseSource>,
    poll: Duration,
    held: Mutex<Held>,
}

impl Desk {
    pub fn new(
        accounts: Arc<dyn Accounts>,
        source: Arc<dyn ReleaseSource>,
        poll: Duration,
    ) -> Self {
        Self {
            accounts,
            source,
            poll,
            held: Mutex::new(Held::default()),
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

    pub async fn begin(&self, profile: &str, region: Option<&str>) -> Result<DeskView, DeskError> {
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
        let session = Arc::new(SetupSession::new(
            opened.stacks,
            opened.releases,
            release,
            self.poll,
        ));
        let (view, work) = {
            let mut held = self.held();
            let (desk, begun) = held.desk.begin();
            held.desk = desk;
            let open = Open {
                setup: begun.setup,
                profile: profile.name,
                region,
                release: version,
                session: Arc::clone(&session),
            };
            let work = session.look();
            let view = open.view();
            if let Some(earlier) = held.open.replace(open) {
                earlier.session.leave();
            }
            (view, work)
        };
        tokio::spawn(async move { session.finish(work).await });
        Ok(view)
    }

    pub fn read(&self) -> Option<DeskView> {
        self.held().open.as_ref().map(Open::view)
    }

    pub fn press(&self, setup: u64, run: u64, press: Press) -> Result<DeskView, DeskError> {
        let (view, session, work) = {
            let held = self.held();
            let current = held
                .open
                .as_ref()
                .map_or(0, |open| open.session.view().run.get());
            let open = match (held.desk.admits(setup, run, current), &held.open) {
                (Admission::Taken, Some(open)) => open,
                (Admission::MovedOn, _) => return Err(DeskError::Stale),
                (Admission::NotOpen, _) | (Admission::Taken, None) => {
                    return Err(DeskError::NoSetup)
                }
            };
            let work = open.session.take(press);
            (open.view(), Arc::clone(&open.session), work)
        };
        tokio::spawn(async move { session.finish(work).await });
        Ok(view)
    }

    pub fn close(&self, setup: u64) {
        let mut held = self.held();
        let (desk, left) = held.desk.close(setup);
        held.desk = desk;
        if left.is_some() {
            if let Some(open) = held.open.take() {
                open.session.leave();
            }
        }
    }
}
