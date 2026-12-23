mod actions;
mod commands;
mod refusals;
mod shapes;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::domain::PrincipalId;
use nessa_contract_desk::methods::{
    WorkspaceAnswer, WorkspaceArrange, WorkspaceClosePane, WorkspacePublish, WorkspaceRead,
};
use nessa_contract_desk::methods::{
    WorkspaceAnswerError, WorkspaceArrangeError, WorkspaceClosePaneError, WorkspacePublishError,
    WorkspaceReadError,
};
use nessa_contract_desk::shapes::{
    WorkspaceAnswerParams, WorkspaceAnswerResult, WorkspaceArrangeParams, WorkspaceClosePaneParams,
    WorkspaceControlResult, WorkspaceOpenWindow, WorkspacePublishParams, WorkspacePublishResult,
    WorkspaceReadResult,
};
use nessa_gateway_frame::{
    fit, AdmittedAs, Caller, Handle, OnConnection, Opened, PerConnection, Refused, Routes,
    UntilItEnds,
};
use nessa_product_values::{NoParams, SharedRefusal};
use nessa_protocol::protocol::LISTED_ROOM_BYTES;
use nessa_session_view::domain::ConversationId;
use nessa_workspace_windows::{
    PublishedWindow, WindowAction, WindowAnswer, WindowCannot, WindowCommand, WindowPublished,
    WorkspaceWindow,
};
use tokio::sync::mpsc;

use actions::{answered, arranged};
use refusals::{not_arranged, not_closed, not_read};
use shapes::{window_from_wire, window_to_wire};

const LARGEST_WHOLE_NUMBER: u64 = (1 << 53) - 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotRead {
    NoChatsHere,
    NotAllowed,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhyNot {
    NoChatsHere,
    NotAllowed,
    Unavailable,
    NotWrittenDown,
    ChatNotFound,
    NoWindow,
    Busy,
    NotAnswering,
    Window(WindowCannot),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotChanged {
    No(WhyNot),
    Unsure(WhyNot),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowChanged {
    pub window_id: String,
    pub revision: u64,
    pub changed: bool,
}

pub trait WindowPlace: Send + Sync {
    fn publish(&self, id: &str, revision: u64, window: Option<WorkspaceWindow>) -> WindowPublished;
    fn answer(&self, window_id: &str, command: u64, answer: WindowAnswer) -> bool;
}

pub struct OpenedPlace {
    pub place: Box<dyn WindowPlace>,
    pub commands: mpsc::Receiver<WindowCommand>,
}

#[async_trait]
pub trait PeoplesWindows: Send + Sync {
    fn open(&self, connection: &Opened) -> Option<OpenedPlace>;

    async fn read(
        &self,
        caller: &Caller,
        owner: &PrincipalId,
    ) -> Result<Vec<PublishedWindow>, NotRead>;

    async fn change(
        &self,
        caller: &Caller,
        window: Option<&str>,
        action: WindowAction,
    ) -> Result<WindowChanged, NotChanged>;
}

pub struct WindowsArea {
    windows: Arc<dyn PeoplesWindows>,
    places: PerConnection<Box<dyn WindowPlace>>,
}

impl WindowsArea {
    pub fn new(windows: Arc<dyn PeoplesWindows>) -> Arc<Self> {
        Arc::new(Self {
            windows,
            places: PerConnection::default(),
        })
    }

    pub fn routes(self: &Arc<Self>) -> Routes {
        Routes::new()
            .on::<WorkspacePublish, _>(self)
            .on::<WorkspaceAnswer, _>(self)
            .on::<WorkspaceArrange, _>(self)
            .on::<WorkspaceClosePane, _>(self)
            .on::<WorkspaceRead, _>(self)
    }

    fn place_of<E>(&self, caller: &Caller) -> Result<Arc<Box<dyn WindowPlace>>, Refused<E>> {
        self.places
            .find(caller.connection())
            .ok_or(Refused::Shared(SharedRefusal::NotSupported))
    }

    async fn change(
        &self,
        caller: &Caller,
        window: Option<&str>,
        action: WindowAction,
    ) -> Result<WorkspaceControlResult, NotChanged> {
        let done = self.windows.change(caller, window, action).await?;
        Ok(WorkspaceControlResult {
            window_id: done.window_id,
            revision: done.revision,
            changed: done.changed,
        })
    }
}

impl OnConnection for WindowsArea {
    fn opened(&self, connection: Opened) -> UntilItEnds {
        let Some(OpenedPlace { place, commands }) = self.windows.open(&connection) else {
            return Box::new(());
        };
        tokio::spawn(commands::tell_each(commands, connection.tell));
        self.places.keep(connection.id, place)
    }
}

fn unreadable<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

fn names_a_window(id: &str) -> bool {
    uuid::Uuid::try_parse(id).is_ok_and(|parsed| parsed.to_string() == id)
}

fn person_of(caller: &Caller) -> &PrincipalId {
    match caller.admitted_as() {
        AdmittedAs::App { person, .. } => person,
        _ => caller.principal(),
    }
}

#[async_trait]
impl Handle<WorkspacePublish> for WindowsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: WorkspacePublishParams,
    ) -> Result<WorkspacePublishResult, Refused<WorkspacePublishError>> {
        let place = self.place_of(caller)?;
        if !names_a_window(&params.window_id) || params.revision > LARGEST_WHOLE_NUMBER {
            return Err(unreadable());
        }
        let window = params.window.map(window_from_wire).transpose();
        let window = window.map_err(|_| unreadable())?;
        let held = place.publish(&params.window_id, params.revision, window);
        Ok(WorkspacePublishResult {
            revision: held.revision,
            applied: held.applied,
        })
    }
}

#[async_trait]
impl Handle<WorkspaceAnswer> for WindowsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: WorkspaceAnswerParams,
    ) -> Result<WorkspaceAnswerResult, Refused<WorkspaceAnswerError>> {
        let place = self.place_of(caller)?;
        if !names_a_window(&params.window_id) || params.command_id > LARGEST_WHOLE_NUMBER {
            return Err(unreadable());
        }
        let answer = answered(params.outcome, params.revision, params.code);
        let answer = answer.ok_or_else(unreadable)?;
        Ok(WorkspaceAnswerResult {
            settled: place.answer(&params.window_id, params.command_id, answer),
        })
    }
}

#[async_trait]
impl Handle<WorkspaceArrange> for WindowsArea {
    async fn handle(
        &self,
        caller: &Caller,
        WorkspaceArrangeParams { window_id, action }: WorkspaceArrangeParams,
    ) -> Result<WorkspaceControlResult, Refused<WorkspaceArrangeError>> {
        if !window_id.as_deref().is_none_or(names_a_window) {
            return Err(unreadable());
        }
        let action = arranged(action).ok_or_else(unreadable)?;
        self.change(caller, window_id.as_deref(), action)
            .await
            .map_err(not_arranged)
    }
}

#[async_trait]
impl Handle<WorkspaceClosePane> for WindowsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: WorkspaceClosePaneParams,
    ) -> Result<WorkspaceControlResult, Refused<WorkspaceClosePaneError>> {
        if !params.window_id.as_deref().is_none_or(names_a_window) {
            return Err(unreadable());
        }
        let chat = ConversationId::new(&params.conversation_id).map_err(|_| unreadable())?;
        self.change(
            caller,
            params.window_id.as_deref(),
            WindowAction::Close(chat),
        )
        .await
        .map_err(not_closed)
    }
}

#[async_trait]
impl Handle<WorkspaceRead> for WindowsArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<WorkspaceReadResult, Refused<WorkspaceReadError>> {
        let open = self.windows.read(caller, person_of(caller)).await;
        let open = open.map_err(not_read)?;
        let open: Vec<_> = open
            .into_iter()
            .map(|open| WorkspaceOpenWindow {
                window_id: open.id,
                revision: open.revision,
                window: window_to_wire(&open.window),
            })
            .collect();
        let (windows, complete) = fit(open, usize::MAX, LISTED_ROOM_BYTES);
        Ok(WorkspaceReadResult { windows, complete })
    }
}
