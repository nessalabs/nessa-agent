use std::sync::Arc;

use nessa_reminders_core::{decide, Ask, Before, Outcome};
use tokio::sync::watch;

use crate::ports::{
    Admission, Decided, Kept, Owner, PolicyUnavailable, Recorded, ReminderDecision,
    ReminderPolicyEvaluator, ReminderStore, StoreProblem,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Asked,
    Answered,
    Deleted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct By {
    pub who: String,
    pub request: String,
    pub cause: Cause,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChangeProblem {
    Full,
    RequestReused,
    Unavailable(String),
}

impl From<StoreProblem> for ChangeProblem {
    fn from(StoreProblem(why): StoreProblem) -> Self {
        Self::Unavailable(why)
    }
}

pub struct PeoplesReminders {
    store: Arc<dyn ReminderStore>,
    policy: Arc<dyn ReminderPolicyEvaluator>,
}

impl PeoplesReminders {
    pub fn new(
        store: Arc<dyn ReminderStore>,
        policy: Arc<dyn ReminderPolicyEvaluator>,
    ) -> Arc<Self> {
        Arc::new(Self { store, policy })
    }

    pub fn may_use(
        &self,
        owner: &Owner,
        who: &str,
        admission: Admission,
    ) -> Result<ReminderDecision, PolicyUnavailable> {
        self.policy.may_use(owner, who, admission)
    }

    pub fn changes(&self) -> watch::Receiver<u64> {
        self.store.changes()
    }

    pub async fn read(&self, owner: &Owner) -> Result<Kept, StoreProblem> {
        self.store.read(owner).await
    }

    pub async fn change(
        &self,
        owner: &Owner,
        chat: &str,
        by: &By,
        ask: Ask,
    ) -> Result<u64, ChangeProblem> {
        let asked = said(chat, ask);
        let decides = move |before: Before, already: Option<Recorded>| match already {
            Some(already) if already.asked == asked => Ok(Decided::Already(already)),
            Some(_) => Err(ChangeProblem::RequestReused),
            None => {
                let outcome = decide(before, ask).map_err(|_| ChangeProblem::Full)?;
                Ok(outcome_of(outcome, asked, before, ask))
            }
        };
        self.store.change(owner, chat, by, Box::new(decides)).await
    }

    pub async fn chats(&self) -> Result<Vec<String>, ChangeProblem> {
        Ok(self.store.chats().await?)
    }

    pub async fn forget(&self, chat: &str, who: &str, request: &str) -> Result<(), ChangeProblem> {
        for owner in self.store.whose(chat).await? {
            let there = self.store.read(&owner).await?.revision;
            let by = By {
                who: who.into(),
                request: format!("{request}:{chat}:{there}"),
                cause: Cause::Deleted,
            };
            self.change(&owner, chat, &by, Ask::Clear).await?;
        }
        Ok(())
    }
}

fn outcome_of(outcome: Outcome, asked: String, before: Before, ask: Ask) -> Decided {
    let revision = before.revision;
    let (revision, now) = match outcome {
        Outcome::Kept(now) => (now.set_at, Some(now)),
        Outcome::Gone => (revision.saturating_add(1), None),
        Outcome::Same if matches!(ask, Ask::Answered { .. }) => {
            return Decided::Nothing { revision }
        }
        Outcome::Same => (revision, before.reminder),
    };
    let record = Recorded { asked, revision };
    Decided::Record { record, now }
}

fn said(chat: &str, ask: Ask) -> String {
    match ask {
        Ask::Set {
            until_ms: Some(until),
        } => format!("set {chat} {until}"),
        Ask::Set { until_ms: None } => format!("set {chat}"),
        Ask::Clear => format!("clear {chat}"),
        Ask::Answered { .. } => format!("answered {chat}"),
    }
}
