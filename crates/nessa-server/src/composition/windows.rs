use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::domain::PrincipalId;
use nessa_conversation::application::{
    ConversationCaller, ConversationError, ConversationService, WindowControlError,
    WindowControlVia, WindowSlot, WindowTarget,
};
use nessa_gateway_desk::{
    NotChanged, NotRead, OpenedPlace, PeoplesWindows, WhyNot, WindowChanged, WindowPlace,
};
use nessa_gateway_frame::{AdmittedAs, Caller, Opened};
use nessa_windows_core::{
    PublishedWindow, WindowAction, WindowAnswer, WindowPublished, WorkspaceWindow,
};

pub(super) struct ChatWindows(pub(super) Option<Arc<ConversationService>>);

struct Slot(WindowSlot);

impl WindowPlace for Slot {
    fn publish(&self, id: &str, revision: u64, window: Option<WorkspaceWindow>) -> WindowPublished {
        self.0.publish(id, revision, window)
    }

    fn answer(&self, window_id: &str, command: u64, answer: WindowAnswer) -> bool {
        self.0.answer(window_id, command, answer)
    }
}

fn asks(caller: &Caller) -> ConversationCaller {
    ConversationCaller::signed_in(caller.session(), caller.frame().to_owned())
}

fn via(caller: &Caller) -> WindowControlVia {
    match caller.admitted_as() {
        AdmittedAs::App { person, .. } => WindowControlVia::App {
            acts_for: person.clone(),
        },
        _ => WindowControlVia::Session,
    }
}

#[async_trait]
impl PeoplesWindows for ChatWindows {
    fn open(&self, connection: &Opened) -> Option<OpenedPlace> {
        let (slot, commands) = self.0.as_ref()?.workspace_windows().open(
            connection.organization.clone(),
            connection.principal.clone(),
            connection.id.number(),
        );
        let place = Box::new(Slot(slot));
        Some(OpenedPlace { place, commands })
    }

    async fn read(
        &self,
        caller: &Caller,
        owner: &PrincipalId,
    ) -> Result<Vec<PublishedWindow>, NotRead> {
        let chats = self.0.as_ref().ok_or(NotRead::NoChatsHere)?;
        let open = chats.open_windows(&asks(caller), owner).await;
        open.map_err(|error| match error {
            ConversationError::NotFound => NotRead::NotAllowed,
            _ => NotRead::Unavailable,
        })
    }

    async fn change(
        &self,
        caller: &Caller,
        window: Option<&str>,
        action: WindowAction,
    ) -> Result<WindowChanged, NotChanged> {
        let chats = self.0.as_ref();
        let chats = chats.ok_or(NotChanged::No(WhyNot::NoChatsHere))?;
        let target = window.map_or(WindowTarget::Newest, WindowTarget::Named);
        let done = chats
            .control_window(&asks(caller), via(caller), target, action)
            .await
            .map_err(not_changed)?;
        Ok(WindowChanged {
            window_id: done.window_id,
            revision: done.revision,
            changed: done.changed,
        })
    }
}

fn not_changed(error: WindowControlError) -> NotChanged {
    match error {
        WindowControlError::Unsure(why) => NotChanged::Unsure(why_not(*why)),
        why => NotChanged::No(why_not(why)),
    }
}

fn why_not(error: WindowControlError) -> WhyNot {
    match error {
        WindowControlError::Unsure(why) => why_not(*why),
        WindowControlError::Conversation(ConversationError::NotFound) => WhyNot::NotAllowed,
        WindowControlError::Conversation(_) => WhyNot::Unavailable,
        WindowControlError::ConversationNotFound => WhyNot::ChatNotFound,
        WindowControlError::NoWindow => WhyNot::NoWindow,
        WindowControlError::Busy => WhyNot::Busy,
        WindowControlError::NotAnswering => WhyNot::NotAnswering,
        WindowControlError::Refused(why) => WhyNot::Window(why),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_windows_core::WindowCannot;

    #[test]
    fn a_change_handed_to_the_window_may_have_happened_and_one_refused_before_it_has_not() {
        let refused_by_policy = || WindowControlError::Conversation(ConversationError::NotFound);
        let not_written_down = || WindowControlError::Conversation(ConversationError::Audit);
        for (error, why) in [
            (refused_by_policy(), WhyNot::NotAllowed),
            (not_written_down(), WhyNot::Unavailable),
            (
                WindowControlError::ConversationNotFound,
                WhyNot::ChatNotFound,
            ),
            (WindowControlError::NoWindow, WhyNot::NoWindow),
            (WindowControlError::Busy, WhyNot::Busy),
            (
                WindowControlError::Refused(WindowCannot::NoRoom),
                WhyNot::Window(WindowCannot::NoRoom),
            ),
        ] {
            assert_eq!(not_changed(error), NotChanged::No(why));
        }
        for (error, why) in [
            (not_written_down(), WhyNot::Unavailable),
            (WindowControlError::NoWindow, WhyNot::NoWindow),
            (WindowControlError::NotAnswering, WhyNot::NotAnswering),
        ] {
            let error = WindowControlError::Unsure(Box::new(error));
            assert_eq!(not_changed(error), NotChanged::Unsure(why));
        }
    }
}
