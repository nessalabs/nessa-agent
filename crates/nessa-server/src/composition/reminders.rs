use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::ports::Clock;
use nessa_conversation::application::{
    ConversationDeletionAudit, ConversationDeletionAuditRecord, ConversationFuture,
};
use nessa_conversation_stores::infrastructure::DurableConversationDeletionAudit;
use nessa_gateway_desk::{whose_reminders, ReminderFollows};
use nessa_gateway_frame::Caller;
use nessa_gateway_sessions::{CameAt, NothingSetAside, SetAside};
use nessa_reminders::{Ask, By, Cause, ChangeProblem, PeoplesReminders};
use nessa_reminders_store::{CedarReminderPolicy, SqlReminders};
use nessa_session_view::domain::ConversationId;

use crate::core::RunError;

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

pub(super) fn set_aside(reminders: Option<Arc<PeoplesReminders>>) -> Arc<dyn SetAside> {
    match reminders {
        Some(reminders) => Arc::new(KeptReminders(reminders)),
        None => Arc::new(NothingSetAside),
    }
}

struct KeptReminders(Arc<PeoplesReminders>);

fn told(done: Result<(), ChangeProblem>) {
    if let Err(why) = done {
        tracing::warn!(?why, "a reminder could not be cleared");
    }
}

#[async_trait]
impl SetAside for KeptReminders {
    async fn came(&self, caller: &Caller) -> Option<CameAt> {
        let owner = whose_reminders(&self.0, caller).ok()?;
        match self.0.read(&owner).await {
            Ok(kept) if kept.reminders.is_empty() => None,
            Ok(kept) => Some(CameAt(kept.revision)),
            Err(why) => {
                tracing::warn!(?why, "reminders could not be read for a message");
                None
            }
        }
    }

    async fn answered(&self, caller: &Caller, chat: &ConversationId, request: &str, came: CameAt) {
        let Ok(owner) = whose_reminders(&self.0, caller) else {
            return;
        };
        let by = By {
            who: owner.person.clone(),
            request: request.into(),
            cause: Cause::Answered,
        };
        let ask = Ask::Answered { came_at: came.0 };
        let done = self.0.change(&owner, &chat.to_string(), &by, ask).await;
        told(done.map(|_| ()));
    }
}

pub(super) async fn deletions(
    root: &Path,
    clock: Arc<dyn Clock>,
    reminders: Option<Arc<PeoplesReminders>>,
) -> Result<Arc<dyn ConversationDeletionAudit>, RunError> {
    let audit = DurableConversationDeletionAudit::new(root.join("audit").join("deletion"), clock)
        .map_err(|error| RunError::Agent(error.to_string()))?;
    Ok(match reminders {
        Some(reminders) => {
            told(forget_deleted(&reminders, &audit).await);
            Arc::new(ForgetsReminders { audit, reminders })
        }
        None => Arc::new(audit),
    })
}

async fn forget_deleted(
    reminders: &PeoplesReminders,
    audit: &DurableConversationDeletionAudit,
) -> Result<(), ChangeProblem> {
    for chat in reminders.chats().await? {
        let Ok(id) = ConversationId::new(&chat) else {
            continue;
        };
        match audit.asked_by(&id) {
            Ok(Some(ask)) => {
                let who = &ask.initiator.principal_id;
                told(reminders.forget(&chat, who, &ask.correlation_id).await);
            }
            Ok(None) => {}
            Err(why) => tracing::warn!(?why, "a chat's deletion record could not be read"),
        }
    }
    Ok(())
}

struct ForgetsReminders<Audit> {
    audit: Audit,
    reminders: Arc<PeoplesReminders>,
}

impl<Audit: ConversationDeletionAudit> ConversationDeletionAudit for ForgetsReminders<Audit> {
    fn record(&self, record: ConversationDeletionAuditRecord) -> ConversationFuture<'_, ()> {
        Box::pin(async move {
            let chat = record.conversation_id.to_string();
            let who = record.initiator_principal_id.as_str();
            let request = &record.correlation_id;
            self.audit.record(record.clone()).await?;
            told(self.reminders.forget(&chat, who, request).await);
            Ok(())
        })
    }
}

#[cfg(test)]
#[path = "../../tests/composition/reminders.rs"]
mod tests;
