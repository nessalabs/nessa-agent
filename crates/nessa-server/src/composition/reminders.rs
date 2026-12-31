use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_gateway_desk::ReminderFollows;
use nessa_gateway_frame::{AdmittedAs, Caller};
use nessa_gateway_sessions::{CameAt, SetAside};
use nessa_reminders::{Ask, By, Cause, ChangeProblem, Owner, PeoplesReminders};
use nessa_reminders_store::{CedarReminderPolicy, SqlReminders};
use nessa_session_view::domain::ConversationId;

pub(super) fn compose(namespace: &Path) -> Option<Arc<PeoplesReminders>> {
    let Ok(policy) = CedarReminderPolicy::new() else {
        tracing::error!("reminders are off this run: their policy could not be read");
        return None;
    };
    match SqlReminders::open(&namespace.join("reminders.sqlite3")) {
        Ok(store) => Some(PeoplesReminders::new(Arc::new(store), Arc::new(policy))),
        Err(error) => {
            tracing::error!(
                ?error,
                "reminders are off this run: the store could not be opened"
            );
            None
        }
    }
}

pub(super) fn follows(reminders: Option<Arc<PeoplesReminders>>) -> Arc<ReminderFollows> {
    Arc::new(ReminderFollows::new(reminders))
}

pub(super) struct KeptReminders(pub(super) Arc<PeoplesReminders>);

fn owner(caller: &Caller) -> Owner {
    Owner {
        organization: caller.organization().as_str().into(),
        person: caller.principal().as_str().into(),
    }
}

fn told(done: Result<(), ChangeProblem>) {
    if let Err(why) = done {
        tracing::warn!(?why, "a reminder could not be cleared");
    }
}

#[async_trait]
impl SetAside for KeptReminders {
    async fn came(&self, caller: &Caller) -> Option<CameAt> {
        if !matches!(caller.admitted_as(), AdmittedAs::Owner) {
            return None;
        }
        match self.0.read(&owner(caller)).await {
            Ok(kept) if kept.reminders.is_empty() => None,
            Ok(kept) => Some(CameAt(kept.revision)),
            Err(why) => {
                tracing::warn!(?why, "reminders could not be read for a message");
                None
            }
        }
    }

    async fn answered(&self, caller: &Caller, chat: &ConversationId, request: &str, came: CameAt) {
        let owner = owner(caller);
        let by = By {
            who: owner.person.clone(),
            request: request.into(),
            cause: Cause::Answered,
        };
        let ask = Ask::Answered { came_at: came.0 };
        let done = self.0.change(&owner, &chat.to_string(), &by, ask).await;
        told(done.map(|_| ()));
    }

    async fn deleted(&self, caller: &Caller, chat: &ConversationId, request: &str) {
        let owner = owner(caller);
        let (organization, who) = (&owner.organization, &owner.person);
        told(
            self.0
                .forget(organization, &chat.to_string(), who, request)
                .await,
        );
    }
}

#[cfg(test)]
#[path = "../../tests/composition/reminders.rs"]
mod tests;
