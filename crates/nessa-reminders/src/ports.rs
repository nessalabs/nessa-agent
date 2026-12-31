use async_trait::async_trait;
use nessa_reminders_core::{Before, Reminder};
use tokio::sync::watch;

use crate::service::{By, ChangeProblem};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Owner {
    pub organization: String,
    pub person: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreProblem(pub String);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    pub revision: u64,
    pub reminders: Vec<(String, Reminder)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recorded {
    pub asked: String,
    pub revision: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decided {
    Already(Recorded),
    Nothing {
        revision: u64,
    },
    Record {
        record: Recorded,
        now: Option<Reminder>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Admission {
    Owner,
    Grant,
    Share,
    Visitor,
    App,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReminderDecision {
    pub allowed: bool,
    pub policies: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyUnavailable;

pub trait ReminderPolicyEvaluator: Send + Sync {
    fn may_use(
        &self,
        owner: &Owner,
        who: &str,
        admission: Admission,
    ) -> Result<ReminderDecision, PolicyUnavailable>;
}

pub type Decides =
    Box<dyn FnOnce(Before, Option<Recorded>) -> Result<Decided, ChangeProblem> + Send>;

#[async_trait]
pub trait ReminderStore: Send + Sync {
    fn changes(&self) -> watch::Receiver<u64>;

    async fn read(&self, owner: &Owner) -> Result<Kept, StoreProblem>;

    async fn whose(&self, chat: &str) -> Result<Vec<Owner>, StoreProblem>;

    async fn chats(&self) -> Result<Vec<String>, StoreProblem>;

    async fn change(
        &self,
        owner: &Owner,
        chat: &str,
        by: &By,
        decides: Decides,
    ) -> Result<u64, ChangeProblem>;
}
