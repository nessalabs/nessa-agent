mod connection;
mod kept;
mod open;
mod refusals;
mod shapes;
mod views;

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_gateway_frame::{Caller, OnConnection, Opened, PerConnection, Routes, UntilItEnds};
use nessa_protocol::product::methods::{
    TerminalAttach, TerminalClose, TerminalDetach, TerminalFit, TerminalFocus, TerminalForgetSaved,
    TerminalHistory, TerminalInput, TerminalList, TerminalOpen, TerminalRename,
    TerminalResumeSettings, TerminalSetResumeSettings,
};
use nessa_session_view::domain::ConversationId;

use crate::terminal::{TerminalHost, TerminalHub, TerminalLink};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartsIn {
    Channel(Option<String>),
    Conversation(ConversationId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoPlace {
    Unreadable,
    ChannelNotFound,
    ConversationNotFound,
    Unavailable,
}

#[async_trait]
pub trait TerminalPlaces: Send + Sync {
    async fn folder(
        &self,
        caller: &Caller,
        request_id: &str,
        starts_in: StartsIn,
    ) -> Result<PathBuf, NoPlace>;
}

pub struct TerminalsArea {
    hub: Arc<TerminalHub>,
    host: Arc<dyn TerminalHost>,
    places: Arc<dyn TerminalPlaces>,
    links: PerConnection<TerminalLink>,
}

impl TerminalsArea {
    pub fn new(
        hub: Arc<TerminalHub>,
        host: Arc<dyn TerminalHost>,
        places: Arc<dyn TerminalPlaces>,
    ) -> Arc<Self> {
        Arc::new(Self {
            hub,
            host,
            places,
            links: PerConnection::default(),
        })
    }

    pub fn routes(self: &Arc<Self>) -> Routes {
        Routes::new()
            .on::<TerminalOpen, _>(self)
            .on::<TerminalList, _>(self)
            .on::<TerminalAttach, _>(self)
            .on::<TerminalFocus, _>(self)
            .on::<TerminalFit, _>(self)
            .on::<TerminalDetach, _>(self)
            .on::<TerminalInput, _>(self)
            .on::<TerminalHistory, _>(self)
            .on::<TerminalClose, _>(self)
            .on::<TerminalRename, _>(self)
            .on::<TerminalResumeSettings, _>(self)
            .on::<TerminalSetResumeSettings, _>(self)
            .on::<TerminalForgetSaved, _>(self)
    }

    fn link_of(&self, caller: &Caller) -> Option<Arc<TerminalLink>> {
        self.links
            .find(caller.connection())
            .filter(|_| self.hub.available())
    }

    async fn on_its_link<Out: Send + 'static>(
        &self,
        caller: &Caller,
        work: impl FnOnce(&TerminalLink) -> Out + Send + 'static,
    ) -> Option<Out> {
        let link = self.link_of(caller)?;
        Some(blocking(move || work(&link)).await)
    }
}

impl OnConnection for TerminalsArea {
    fn opened(&self, connection: Opened) -> UntilItEnds {
        connection::opened(&self.hub, &self.links, connection)
    }
}

async fn blocking<Out: Send + 'static>(work: impl FnOnce() -> Out + Send + 'static) -> Out {
    nessa_telemetry::blocking(work)
        .await
        .expect("terminal work ends with an answer")
}
