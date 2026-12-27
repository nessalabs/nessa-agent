use async_trait::async_trait;

use crate::domain::{Ask, Element, Mac, Missing, Power, SimulatorId};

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
    Failed { words: String, perhaps_done: bool },
}

impl SimulatorError {
    pub(super) const fn is_final(&self) -> bool {
        match self {
            Self::Stopped { perhaps_done } | Self::Failed { perhaps_done, .. } => *perhaps_done,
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
}

#[async_trait]
pub trait Apple: Send + Sync + 'static {
    async fn read(&self) -> Result<Mac, SimulatorError>;
    async fn turn_on(&self, id: &SimulatorId) -> Result<(), SimulatorError>;
    async fn turn_off(&self, id: &SimulatorId) -> Result<(), SimulatorError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HelperFailure {
    Gone,
    Refused(String),
    NotDone(String),
    PerhapsDone(String),
}

#[async_trait]
pub trait Helpers: Send + Sync + 'static {
    fn are_here(&self) -> bool;
    async fn open(&self, id: &SimulatorId) -> Result<Box<dyn Helper>, String>;
}

#[async_trait]
pub trait Helper: Send {
    async fn ask(&mut self, ask: &Ask) -> Result<Vec<Element>, HelperFailure>;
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

#[async_trait]
pub trait PowerAudit: Send + Sync + 'static {
    async fn record(&self, change: PowerChange) -> Result<(), String>;
}
