use std::future::pending;

use async_trait::async_trait;
use tokio::sync::watch;

use crate::domain::{Ask, Look, Mac, Missing, Part, Power, SimulatorId, Told};

use super::requests::Request;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SimulatorError {
    NotReady(Missing),
    NotFound,
    Off,
    Busy,
    RequestReused,
    Stopped { perhaps_done: bool },
    ElementGone,
    TouchOff { perhaps_done: bool },
    Failed { words: String, perhaps_done: bool },
}

impl SimulatorError {
    pub(super) const fn is_final(&self) -> bool {
        match self {
            Self::Stopped { perhaps_done }
            | Self::TouchOff { perhaps_done }
            | Self::Failed { perhaps_done, .. } => *perhaps_done,
            _ => false,
        }
    }

    pub fn failed(words: impl Into<String>) -> Self {
        Self::Failed {
            words: words.into(),
            perhaps_done: false,
        }
    }

    pub fn perhaps(words: impl Into<String>) -> Self {
        Self::Failed {
            words: words.into(),
            perhaps_done: true,
        }
    }

    pub(super) fn after_a_change(self) -> Self {
        match self {
            Self::TouchOff { .. } => Self::TouchOff { perhaps_done: true },
            Self::Failed { words, .. } => Self::perhaps(words),
            other => other,
        }
    }
}

#[async_trait]
pub trait Apple: Send + Sync + 'static {
    async fn read(&self) -> Result<Mac, SimulatorError>;
    async fn turn_on(&self, id: &SimulatorId) -> Result<(), SimulatorError>;
    async fn turn_off(&self, id: &SimulatorId) -> Result<(), SimulatorError>;
    async fn touch_is_off(&self, id: &SimulatorId) -> Result<bool, SimulatorError>;
    async fn repair_touch(&self, id: &SimulatorId) -> Result<(), SimulatorError>;
    async fn read_look(&self, id: &SimulatorId) -> Result<Look, SimulatorError>;
    async fn set_look(&self, id: &SimulatorId, look: Look) -> Result<(), SimulatorError>;
    async fn picture(&self, id: &SimulatorId, most_bytes: usize)
        -> Result<Vec<u8>, SimulatorError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HelperFailure {
    Gone,
    TouchOff { perhaps_done: bool },
    Refused(String),
    NotDone(String),
    PerhapsDone(String),
    Lost { words: String, perhaps_done: bool },
}

#[async_trait]
pub trait Helpers: Send + Sync + 'static {
    async fn missing(&self) -> Option<Missing>;
    async fn open(&self, id: &SimulatorId, folds: bool) -> Result<Box<dyn Helper>, String>;
}

#[async_trait]
pub trait Helper: Send {
    async fn ask(&mut self, ask: &Ask) -> Result<Told, HelperFailure>;
    async fn picture(&mut self) -> Result<Box<dyn Picture>, HelperFailure>;
}

#[async_trait]
pub trait Picture: Send {
    async fn next(&mut self) -> Option<Vec<u8>>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PowerEnd {
    Done,
    Failed(SimulatorError),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PowerChange {
    pub simulator: SimulatorId,
    pub before: Power,
    pub asked: Power,
    pub end: Option<PowerEnd>,
    pub request: Request,
}

impl PowerChange {
    pub(super) fn asked(
        simulator: &SimulatorId,
        before: Power,
        asked: Power,
        request: Request,
    ) -> Self {
        Self {
            simulator: simulator.clone(),
            before,
            asked,
            end: None,
            request,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Cancel(pub(super) watch::Receiver<Option<Request>>);

impl Cancel {
    pub async fn asked(&mut self) {
        if self.0.wait_for(Option::is_some).await.is_err() {
            pending().await
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NotInstalled {
    Cancelled,
    Failed(String),
}

#[async_trait]
pub trait Installer: Send + Sync + 'static {
    async fn install(
        &self,
        part: Part,
        percent: &(dyn Fn(u8) + Send + Sync),
        cancel: Cancel,
    ) -> Result<(), NotInstalled>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InstallEnd {
    Done,
    Failed(String),
    Cancelled(Request),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InstallChange {
    pub part: Part,
    pub end: Option<InstallEnd>,
    pub request: Request,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Repair {
    pub simulator: SimulatorId,
    pub end: Option<PowerEnd>,
    pub request: Request,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Change {
    Power(PowerChange),
    Repair(Repair),
    Install(InstallChange),
}

#[async_trait]
pub trait Audit: Send + Sync + 'static {
    async fn record(&self, change: Change) -> Result<(), String>;
}
