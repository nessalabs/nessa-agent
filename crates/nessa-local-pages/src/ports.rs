use std::collections::BTreeSet;
use std::io;

use async_trait::async_trait;

use super::{PageAnswer, PageRequest};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoAnswer {
    OwnPort,
    CannotTellOwnPorts,
    NothingThere,
    NoConnectionInTime,
    BrokeOff,
    TookTooLong,
    CallerLeft,
}

#[async_trait]
pub trait LocalPages: Send + Sync {
    async fn ask(&self, request: PageRequest) -> Result<PageAnswer, NoAnswer>;
}

pub trait OwnPorts: Send + Sync {
    fn listening(&self) -> io::Result<BTreeSet<u16>>;
}
