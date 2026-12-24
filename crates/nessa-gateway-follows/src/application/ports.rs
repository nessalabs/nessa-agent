use super::ending::{Ended, Refusal};
use crate::domain::{
    place::Place,
    read::{Read, Told},
};
use async_trait::async_trait;
use nessa_product_values::SharedRefusal;
use nessa_timer::clock::Instant;
use serde::Serialize;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotRead {
    Later(Duration),
    Again(Option<Refusal>),
    Refused(Refusal),
}

impl From<NotRead> for Ended {
    fn from(not_read: NotRead) -> Self {
        match not_read {
            NotRead::Later(_) => Self::Again(Some(SharedRefusal::Busy.into())),
            NotRead::Again(why) => Self::Again(why),
            NotRead::Refused(why) => Self::Refused(why),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Woken {
    Changed,
    Closed,
}

#[async_trait]
pub trait Followed: Send + 'static {
    type Caller: Send + Sync;
    type Change: Serialize + Send;

    async fn changed(&mut self) -> Woken;

    async fn read(
        &mut self,
        caller: &Self::Caller,
        after: Option<&Place>,
    ) -> Result<Read<Self::Change>, NotRead>;

    fn gathers(&self) -> Duration {
        Duration::ZERO
    }
}

#[async_trait]
pub trait Access: Send + Sync + 'static {
    type Caller: Send + Sync;

    async fn admit(&self) -> Result<Self::Caller, NotRead>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Written {
    Yes,
    No,
    TooLarge,
}

pub trait Writer: Send + Sync + 'static {
    type Outlet: Outlet;

    fn outlet(&self, follow_id: &str) -> Option<Self::Outlet>;
}

#[async_trait]
pub trait Outlet: Send + 'static {
    async fn write(&mut self, told: Told, by: Instant) -> Written;

    fn end(self, ended: Ended);
}
