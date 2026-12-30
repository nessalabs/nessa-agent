use async_trait::async_trait;

use crate::domain::{Control, Length, Timer};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Owner {
    pub organization: String,
    pub person: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TimerId {
    pub chat: String,
    pub view: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub id: TimerId,
    pub owner: Owner,
    pub label: String,
    pub timer: Timer,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewTimer {
    pub id: TimerId,
    pub owner: Owner,
    pub label: String,
    pub length: Length,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct By {
    pub who: String,
    pub request: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Started,
    Pressed(Control),
    CameDue,
    ChatWentOn,
    ViewRefused,
    ChatDeleted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreProblem(pub String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChangeProblem {
    NotFound,
    Changed { revision: u32 },
    RequestReused,
    Unavailable(String),
}

impl From<StoreProblem> for ChangeProblem {
    fn from(StoreProblem(why): StoreProblem) -> Self {
        Self::Unavailable(why)
    }
}

pub type Decides = Box<dyn FnOnce(&Timer) -> Result<Timer, ChangeProblem> + Send>;

#[async_trait]
pub trait TimerStore: Send + Sync {
    async fn start(&self, new: NewTimer, by: By, now: u64) -> Result<Kept, StoreProblem>;

    async fn press(
        &self,
        id: &TimerId,
        control: Control,
        by: By,
        now: u64,
        decides: Decides,
    ) -> Result<Kept, ChangeProblem>;

    async fn take_due(&self, id: &TimerId, now: u64) -> Result<Option<Kept>, StoreProblem>;

    async fn chat_went_on(&self, chat: &str, now: u64) -> Result<bool, StoreProblem>;

    async fn take_away(&self, id: &TimerId, now: u64) -> Result<(), StoreProblem>;

    async fn erase_chat(&self, chat: &str, now: u64) -> Result<Vec<TimerId>, StoreProblem>;

    async fn one(&self, id: &TimerId) -> Result<Option<Kept>, StoreProblem>;

    async fn of_chat(&self, chat: &str) -> Result<Vec<Kept>, StoreProblem>;

    async fn running(&self) -> Result<Vec<Kept>, StoreProblem>;

    async fn rung(&self, owner: &Owner, since: u64) -> Result<Vec<Kept>, StoreProblem>;
}

#[async_trait]
pub trait Alarms: Send + Sync {
    fn now(&self) -> u64;
    fn set(&self, id: &TimerId, at: Option<u64>);
    async fn due(&self) -> TimerId;
}
