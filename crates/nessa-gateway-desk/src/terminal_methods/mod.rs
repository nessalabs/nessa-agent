mod connection;
mod kept;
mod open;
mod refusals;
mod shapes;
mod views;

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth_ports::domain::PrincipalId;
use nessa_contract_desk::methods::{
    TerminalsAttach, TerminalsClose, TerminalsDeleteSaved, TerminalsDetach, TerminalsFit,
    TerminalsFocus, TerminalsGetHistory, TerminalsGetResumeSettings, TerminalsGetText,
    TerminalsList, TerminalsOpen, TerminalsRename, TerminalsSetResumeSettings, TerminalsWrite,
};
use nessa_gateway_frame::{
    AdmittedAs, Caller, OnConnection, Opened, PerConnection, Routes, UntilItEnds,
};
use nessa_session_view::domain::ConversationId;

use crate::terminal::{TerminalHost, TerminalHub, TerminalLink, TerminalOwner};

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
            .on::<TerminalsOpen, _>(self)
            .on::<TerminalsList, _>(self)
            .on::<TerminalsAttach, _>(self)
            .on::<TerminalsFocus, _>(self)
            .on::<TerminalsFit, _>(self)
            .on::<TerminalsDetach, _>(self)
            .on::<TerminalsWrite, _>(self)
            .on::<TerminalsGetHistory, _>(self)
            .on::<TerminalsGetText, _>(self)
            .on::<TerminalsClose, _>(self)
            .on::<TerminalsRename, _>(self)
            .on::<TerminalsGetResumeSettings, _>(self)
            .on::<TerminalsSetResumeSettings, _>(self)
            .on::<TerminalsDeleteSaved, _>(self)
    }

    fn link_of(&self, caller: &Caller) -> Option<Arc<TerminalLink>> {
        if !self.hub.available() {
            return None;
        }
        let AdmittedAs::App { person, .. } = caller.admitted_as() else {
            return self.links.find(caller.connection());
        };
        let named = |principal: &PrincipalId| TerminalOwner {
            organization: caller.organization().as_str().to_owned(),
            principal: principal.as_str().to_owned(),
        };
        let (link, _) = self
            .hub
            .connect_as(named(person), named(caller.principal()));
        Some(Arc::new(link))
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
