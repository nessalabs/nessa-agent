use std::{path::Path, sync::Arc};

use async_trait::async_trait;
use nessa_auth::application::ports::Clock;
use nessa_auth::domain::PrincipalId;
use nessa_conversation::application::{
    ConversationCaller, ConversationError, ConversationService, ScreenSlot, WindowControlError,
    WindowControlVia, WindowSlot, WindowTarget,
};
use nessa_conversation_stores::infrastructure::{DurableScreenUseAudit, DurableWindowControlAudit};
use nessa_gateway_desk::{
    NotChanged, NotRead, OpenedPlace, PeoplesWindows, WhyNot, WindowChanged, WindowPlace,
};
use nessa_gateway_frame::{AdmittedAs, Caller, Opened};
use nessa_workspace_windows::{
    PublishedWindow, ScreenAnswer, WindowAction, WindowAnswer, WindowPublished, WorkspaceWindow,
};

type Audits = (Arc<DurableWindowControlAudit>, Arc<DurableScreenUseAudit>);

pub(super) fn audits(root: &Path, clock: &Arc<dyn Clock>) -> Result<Audits, ConversationError> {
    let audit = root.join("audit");
    let control = DurableWindowControlAudit::new(audit.join("window-control"), clock.clone())?;
    let screen = DurableScreenUseAudit::new(audit.join("screen-use"), clock.clone())?;
    Ok((Arc::new(control), Arc::new(screen)))
}

pub(super) struct ChatWindows(pub(super) Option<Arc<ConversationService>>);

struct Slot {
    chats: Arc<ConversationService>,
    window: WindowSlot,
    screen: ScreenSlot,
}

#[async_trait]
impl WindowPlace for Slot {
    fn publish(&self, id: &str, revision: u64, window: Option<WorkspaceWindow>) -> WindowPublished {
        self.window.publish(id, revision, window)
    }

    fn answer(&self, window_id: &str, command: u64, answer: WindowAnswer) -> bool {
        self.window.answer(window_id, command, answer)
    }

    async fn answer_screen(&self, caller: &Caller, command: u64, answer: ScreenAnswer) -> bool {
        let caller = asks(caller);
        let answered = self
            .chats
            .answer_screen(caller, &self.screen, command, answer);
        answered.await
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
        let chats = self.0.as_ref()?;
        let (window, commands) = chats.workspace_windows().open(
            connection.organization.clone(),
            connection.principal.clone(),
            connection.id.number(),
        );
        let (screen, told) = chats.screen_asks().open(connection.id.number());
        Some(OpenedPlace {
            place: Box::new(Slot {
                chats: chats.clone(),
                window,
                screen,
            }),
            commands,
            screen: told,
        })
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
        WindowControlError::Conversation(ConversationError::Audit) => WhyNot::NotWrittenDown,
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
    use crate::conversation_test_support::fixture;
    use nessa_conversation::application::ConversationLimits;
    use nessa_gateway_frame::testing::StandInConnection;
    use nessa_gateway_frame::ConnectionIds;
    use nessa_session_view::domain::ConversationId;
    use nessa_workspace_windows::{
        PaneContent, WindowArrangement, WindowCannot, WindowColumn, WindowPane, WindowPanel,
        WindowShowing,
    };

    fn showing(chat: &ConversationId) -> WorkspaceWindow {
        let pane = WindowPane::new(100, true, PaneContent::Conversation(chat.clone())).unwrap();
        WorkspaceWindow::new(
            WindowArrangement::Columns,
            true,
            true,
            WindowShowing::Panes,
            WindowPanel::new(false, vec![], None).unwrap(),
            vec![WindowColumn::new(100, vec![pane]).unwrap()],
        )
        .unwrap()
    }

    #[tokio::test]
    async fn what_a_connection_shows_is_read_by_that_connections_number_alone() {
        let (service, _, _, _) = fixture(ConversationLimits::default());
        let service = Arc::new(service);
        let ids = ConnectionIds::default();
        let one = StandInConnection::with_room_for(1, &ids).opened("ada", "acme");
        let other = StandInConnection::with_room_for(1, &ids).opened("ada", "acme");
        let focus = |of: &Opened| {
            service.workspace_windows().focus(
                of.organization.clone(),
                of.principal.clone(),
                of.id.number(),
            )
        };
        let (watched, unmoved) = (focus(&one), focus(&other));
        assert_eq!(watched.current(), None);
        let windows = ChatWindows(Some(service.clone()));
        let (first, second) = (windows.open(&one).unwrap(), windows.open(&other).unwrap());
        let chat = ConversationId::new("10000000-0000-4000-8000-000000000001").unwrap();
        first.place.publish("window", 1, Some(showing(&chat)));
        assert_eq!(watched.current().unwrap().conversation(), &chat);
        assert_eq!(unmoved.current(), None);
        drop(first);
        assert_eq!(watched.current(), None);
        drop(second);
        assert!(ChatWindows(None).open(&one).is_none());
    }

    #[test]
    fn a_change_handed_to_the_window_may_have_happened_and_one_refused_before_it_has_not() {
        let refused_by_policy = || WindowControlError::Conversation(ConversationError::NotFound);
        let not_written_down = || WindowControlError::Conversation(ConversationError::Audit);
        for (error, why) in [
            (refused_by_policy(), WhyNot::NotAllowed),
            (not_written_down(), WhyNot::NotWrittenDown),
            (
                WindowControlError::Conversation(ConversationError::Unavailable),
                WhyNot::Unavailable,
            ),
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
            (not_written_down(), WhyNot::NotWrittenDown),
            (WindowControlError::NoWindow, WhyNot::NoWindow),
            (WindowControlError::NotAnswering, WhyNot::NotAnswering),
        ] {
            let error = WindowControlError::Unsure(Box::new(error));
            assert_eq!(not_changed(error), NotChanged::Unsure(why));
        }
    }
}
