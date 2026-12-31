mod following;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_desk::limits;
use nessa_contract_desk::methods::{
    RemindersDelete, RemindersDeleteError, RemindersList, RemindersListError, RemindersSet,
    RemindersSetError,
};
use nessa_contract_desk::shapes::{
    Reminder, RemindersDeleteParams, RemindersDeleteResult, RemindersListParams,
    RemindersListResult, RemindersSetParams, RemindersSetResult,
};
use nessa_gateway_frame::{AdmittedAs, Caller, Handle, Refused, Routes};
use nessa_product_values::{SharedRefusal, MAX_REQUEST_ID_BYTES};
use nessa_reminders::{
    Admission, Ask, By, Cause, ChangeProblem, Kept, Owner, PeoplesReminders, StoreProblem,
    MAX_REMINDERS,
};
use nessa_session_view::domain::ConversationId;

use crate::references::{MayNotSee, SeesChats};

pub use following::ReminderFollows;

const _: () = assert!(limits::MAX_REMINDERS == MAX_REMINDERS);

pub struct RemindersArea {
    reminders: Option<Arc<PeoplesReminders>>,
    chats: Arc<dyn SeesChats>,
}

impl RemindersArea {
    pub fn new(reminders: Option<Arc<PeoplesReminders>>, chats: Arc<dyn SeesChats>) -> Arc<Self> {
        Arc::new(Self { reminders, chats })
    }

    pub fn routes(self: &Arc<Self>) -> Routes {
        Routes::new()
            .on::<RemindersList, _>(self)
            .on::<RemindersSet, _>(self)
            .on::<RemindersDelete, _>(self)
    }

    fn open(&self, caller: &Caller) -> Result<(&PeoplesReminders, Owner), SharedRefusal> {
        let reminders = self.reminders.as_ref().ok_or(SharedRefusal::NotSupported)?;
        Ok((reminders, whose_reminders(reminders, caller)?))
    }
}

pub fn whose_reminders(
    reminders: &PeoplesReminders,
    caller: &Caller,
) -> Result<Owner, SharedRefusal> {
    let owner = Owner {
        organization: caller.organization().as_str().into(),
        person: caller.principal().as_str().into(),
    };
    admit(reminders, &owner, admission(caller.admitted_as()))?;
    Ok(owner)
}

fn admission(admitted_as: &AdmittedAs) -> Admission {
    match admitted_as {
        AdmittedAs::Owner => Admission::Owner,
        AdmittedAs::Grant { .. } => Admission::Grant,
        AdmittedAs::Share { .. } => Admission::Share,
        AdmittedAs::Visitor { .. } => Admission::Visitor,
        AdmittedAs::App { .. } => Admission::App,
    }
}

fn admit(
    reminders: &PeoplesReminders,
    owner: &Owner,
    admission: Admission,
) -> Result<(), SharedRefusal> {
    let decided = reminders.may_use(owner, &owner.person, admission);
    let decided = decided.map_err(|_| SharedRefusal::Unavailable)?;
    if decided.allowed {
        return Ok(());
    }
    tracing::info!(?admission, policies = ?decided.policies, "reminders were refused");
    Err(SharedRefusal::NotAllowed)
}

fn unavailable(StoreProblem(why): &StoreProblem) -> SharedRefusal {
    tracing::warn!(%why, "reminders could not be read");
    SharedRefusal::Unavailable
}

fn items(kept: Kept) -> Vec<Reminder> {
    let reminders = kept.reminders.into_iter();
    reminders
        .map(|(session_id, reminder)| Reminder {
            session_id,
            until_ms: reminder.until_ms,
        })
        .collect()
}

fn asked(
    caller: &Caller,
    chat: &str,
    request: String,
) -> Result<(ConversationId, By), SharedRefusal> {
    if !(1..=MAX_REQUEST_ID_BYTES).contains(&request.len()) {
        return Err(SharedRefusal::InvalidRequest);
    }
    let chat = ConversationId::new(chat).map_err(|_| SharedRefusal::InvalidRequest)?;
    let by = By {
        who: caller.principal().as_str().into(),
        request,
        cause: Cause::Asked,
    };
    Ok((chat, by))
}

fn refusal<E>(why: ChangeProblem, full: impl FnOnce() -> Refused<E>) -> Refused<E> {
    match why {
        ChangeProblem::Full => full(),
        ChangeProblem::RequestReused => Refused::Shared(SharedRefusal::RequestReused),
        ChangeProblem::Unavailable(why) => {
            tracing::warn!(%why, "a reminder could not be changed");
            Refused::Shared(SharedRefusal::Unavailable)
        }
    }
}

#[async_trait]
impl Handle<RemindersList> for RemindersArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: RemindersListParams,
    ) -> Result<RemindersListResult, Refused<RemindersListError>> {
        let (reminders, owner) = self.open(caller).map_err(Refused::Shared)?;
        let kept = reminders.read(&owner).await;
        let kept = kept.map_err(|why| Refused::Shared(unavailable(&why)))?;
        Ok(RemindersListResult {
            revision: kept.revision,
            items: items(kept),
        })
    }
}

#[async_trait]
impl Handle<RemindersSet> for RemindersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: RemindersSetParams,
    ) -> Result<RemindersSetResult, Refused<RemindersSetError>> {
        let (reminders, owner) = self.open(caller).map_err(Refused::Shared)?;
        let (chat, by) =
            asked(caller, &params.session_id, params.request_id).map_err(Refused::Shared)?;
        let not_seen = |why| match why {
            MayNotSee::NoSuchChat => Refused::Because(RemindersSetError::ReminderSessionNotFound),
            MayNotSee::Unavailable => Refused::Shared(SharedRefusal::Unavailable),
        };
        let seen = self.chats.may_see(caller, &chat).await;
        seen.map_err(not_seen)?;
        let ask = Ask::Set {
            until_ms: params.until_ms,
        };
        let done = reminders.change(&owner, &chat.to_string(), &by, ask).await;
        let revision = done
            .map_err(|why| refusal(why, || Refused::Because(RemindersSetError::RemindersFull)))?;
        if let Err(why @ MayNotSee::NoSuchChat) = self.chats.may_see(caller, &chat).await {
            let undo = By {
                request: format!("{}:gone", by.request),
                cause: Cause::Deleted,
                ..by
            };
            let undone = reminders
                .change(&owner, &chat.to_string(), &undo, Ask::Clear)
                .await;
            undone.map_err(|why| refusal(why, || Refused::Shared(SharedRefusal::Unavailable)))?;
            return Err(not_seen(why));
        }
        Ok(RemindersSetResult { revision })
    }
}

#[async_trait]
impl Handle<RemindersDelete> for RemindersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: RemindersDeleteParams,
    ) -> Result<RemindersDeleteResult, Refused<RemindersDeleteError>> {
        let (reminders, owner) = self.open(caller).map_err(Refused::Shared)?;
        let (chat, by) =
            asked(caller, &params.session_id, params.request_id).map_err(Refused::Shared)?;
        let done = reminders
            .change(&owner, &chat.to_string(), &by, Ask::Clear)
            .await;
        let revision =
            done.map_err(|why| refusal(why, || Refused::Shared(SharedRefusal::Unavailable)))?;
        Ok(RemindersDeleteResult { revision })
    }
}
