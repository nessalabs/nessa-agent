#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod agent_tools;
mod beside_chats;
mod conversation_service;
mod found;
pub mod infrastructure;

pub use beside_chats::{keep_told, BesideChats};
pub use conversation_service::ServiceTools;
pub use found::FoundServers;

use std::{sync::Arc, time::UNIX_EPOCH};

use async_trait::async_trait;
use nessa_contract_services::methods::{
    ServicesGetLog, ServicesGetLogError, ServicesList, ServicesListError, ServicesListFound,
    ServicesListFoundError, ServicesRemove, ServicesRemoveError, ServicesStart, ServicesStartError,
    ServicesStop, ServicesStopError,
};
use nessa_contract_services::shapes::{
    Service as Shown, ServiceState, ServicesGetLogParams, ServicesGetLogResult,
    ServicesListFoundParams, ServicesListFoundResult, ServicesListParams, ServicesListResult,
    ServicesRemoveParams, ServicesStartParams, ServicesStartResult, ServicesStopParams,
    ServicesStopResult,
};
use nessa_conversation_core::ConversationId;
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_gateway_readers::{FoldersOfChats, NoFolder};
use nessa_product_values::{shapes::EmptyResult, SharedRefusal, MAX_REQUEST_ID_BYTES};
use nessa_services::application::{NotDone, Services, Started};
use nessa_services::domain::{Actor, Service, ServiceId, State};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MayNot {
    NoSuchChat,
    Unavailable,
}

#[async_trait]
pub trait MayOpenTerminals: Send + Sync {
    async fn in_chat(
        &self,
        caller: &Caller,
        request_id: &str,
        chat: &ConversationId,
    ) -> Result<(), MayNot>;
}

pub struct ServicesArea {
    services: Option<Services>,
    chats: Arc<dyn MayOpenTerminals>,
    found: Option<Arc<FoundServers>>,
    folders: Arc<dyn FoldersOfChats>,
}

enum NotReached {
    NoSuchChat,
    NoSuchService,
    Shared(SharedRefusal),
}

impl ServicesArea {
    pub fn new(
        services: Option<Services>,
        chats: Arc<dyn MayOpenTerminals>,
        found: Option<Arc<FoundServers>>,
        folders: Arc<dyn FoldersOfChats>,
    ) -> Arc<Self> {
        Arc::new(Self {
            services,
            chats,
            found,
            folders,
        })
    }

    pub fn routes(self: &Arc<Self>) -> Routes {
        Routes::new()
            .on::<ServicesList, _>(self)
            .on::<ServicesStart, _>(self)
            .on::<ServicesStop, _>(self)
            .on::<ServicesRemove, _>(self)
            .on::<ServicesGetLog, _>(self)
            .on::<ServicesListFound, _>(self)
    }

    async fn of_chat(
        &self,
        caller: &Caller,
        request_id: &str,
        session: &str,
    ) -> Result<(&Services, ConversationId), NotReached> {
        let invalid = NotReached::Shared(SharedRefusal::InvalidRequest);
        if !(1..=MAX_REQUEST_ID_BYTES).contains(&request_id.len()) {
            return Err(invalid);
        }
        let Ok(chat) = ConversationId::new(session) else {
            return Err(invalid);
        };
        let admitted = self.chats.in_chat(caller, request_id, &chat).await;
        admitted.map_err(|why| match why {
            MayNot::NoSuchChat => NotReached::NoSuchChat,
            MayNot::Unavailable => NotReached::Shared(SharedRefusal::Unavailable),
        })?;
        let services = self.services.as_ref();
        let services = services.ok_or(NotReached::Shared(SharedRefusal::NotSupported))?;
        Ok((services, chat))
    }

    async fn one(
        &self,
        caller: &Caller,
        request_id: &str,
        session: &str,
        service: &str,
    ) -> Result<(&Services, ServiceId), NotReached> {
        let (services, chat) = self.of_chat(caller, request_id, session).await?;
        let id = ServiceId::read(service)
            .map_err(|_| NotReached::Shared(SharedRefusal::InvalidRequest))?;
        match services.find(&id) {
            Some(found) if found.chat == chat => Ok((services, id)),
            _ => Err(NotReached::NoSuchService),
        }
    }
}

fn person(caller: &Caller) -> Actor {
    Actor::Person {
        principal: caller.principal().as_str().into(),
        credential: caller.credential().as_str().into(),
    }
}

fn shown(service: Service) -> Shown {
    let (state, left_over) = match service.run.state() {
        State::Starting => (ServiceState::Starting, false),
        State::Running => (ServiceState::Running, false),
        State::Answering => (ServiceState::Answering, false),
        State::Stopping => (ServiceState::Stopping, false),
        State::StillRunning => (ServiceState::StillRunning, false),
        State::Stopped { left_over } => (ServiceState::Stopped, left_over),
        State::Ended { left_over } => (ServiceState::Ended, left_over),
        State::Failed => (ServiceState::Failed, false),
    };
    let since_epoch = service.started_at.duration_since(UNIX_EPOCH);
    Shown {
        service_id: service.id.as_str().into(),
        name: service.name.as_str().into(),
        command: service.command.text().into(),
        port: service.port.map(|port| port.number().into()),
        run: service.run.number().into(),
        state,
        left_over,
        started_at_ms: since_epoch.map_or(0, |since| since.as_millis() as u64),
    }
}

macro_rules! not_reached {
    ($error:ident) => {
        |why: NotReached| match why {
            NotReached::NoSuchChat => Refused::Because($error::SessionNotFound),
            NotReached::NoSuchService => Refused::Because($error::ServiceNotFound),
            NotReached::Shared(why) => Refused::Shared(why),
        }
    };
}

fn not_started(why: NotDone) -> Refused<ServicesStartError> {
    use ServicesStartError as Code;
    Refused::Because(match why {
        NotDone::CannotKeepHere | NotDone::ChatIsElsewhere => Code::ServiceCannotRunHere,
        NotDone::PortTaken => Code::ServicePortTaken,
        NotDone::AnotherCommandRuns => Code::ServiceRunsAlready,
        NotDone::IsStopping => Code::ServiceIsStopping,
        NotDone::TooMany => Code::ServicesTooMany,
        NotDone::ChatIsGoing => Code::SessionNotFound,
        NotDone::NoSuchService => Code::ServiceNotFound,
        NotDone::StillRuns
        | NotDone::NotRecorded
        | NotDone::EndNotRecorded
        | NotDone::Unavailable => return Refused::Shared(SharedRefusal::Unavailable),
    })
}

#[async_trait]
impl Handle<ServicesList> for ServicesArea {
    async fn handle(
        &self,
        caller: &Caller,
        asked: ServicesListParams,
    ) -> Result<ServicesListResult, Refused<ServicesListError>> {
        let reached = self
            .of_chat(caller, caller.frame(), &asked.session_id)
            .await;
        let (services, chat) = reached.map_err(|why| match why {
            NotReached::NoSuchChat | NotReached::NoSuchService => {
                Refused::Because(ServicesListError::SessionNotFound)
            }
            NotReached::Shared(why) => Refused::Shared(why),
        })?;
        let items = services.of_chat(&chat).into_iter().map(shown).collect();
        Ok(ServicesListResult { items })
    }
}

#[async_trait]
impl Handle<ServicesStart> for ServicesArea {
    async fn handle(
        &self,
        caller: &Caller,
        asked: ServicesStartParams,
    ) -> Result<ServicesStartResult, Refused<ServicesStartError>> {
        let (services, id) = self
            .one(
                caller,
                &asked.request_id,
                &asked.session_id,
                &asked.service_id,
            )
            .await
            .map_err(not_reached!(ServicesStartError))?;
        let started = services.start_again(&id, person(caller)).await;
        let (Started::Now(service) | Started::Already(service)) = started.map_err(not_started)?;
        Ok(ServicesStartResult {
            service: shown(service),
        })
    }
}

#[async_trait]
impl Handle<ServicesStop> for ServicesArea {
    async fn handle(
        &self,
        caller: &Caller,
        asked: ServicesStopParams,
    ) -> Result<ServicesStopResult, Refused<ServicesStopError>> {
        let (services, id) = self
            .one(
                caller,
                &asked.request_id,
                &asked.session_id,
                &asked.service_id,
            )
            .await
            .map_err(not_reached!(ServicesStopError))?;
        match services.stop(&id, person(caller)).await {
            Ok(service) => Ok(ServicesStopResult {
                service: shown(service),
            }),
            Err(NotDone::NoSuchService) => {
                Err(Refused::Because(ServicesStopError::ServiceNotFound))
            }
            Err(NotDone::StillRuns) => Err(Refused::Because(ServicesStopError::ServiceStillRuns)),
            Err(_) => Err(Refused::Shared(SharedRefusal::Unavailable)),
        }
    }
}

#[async_trait]
impl Handle<ServicesRemove> for ServicesArea {
    async fn handle(
        &self,
        caller: &Caller,
        asked: ServicesRemoveParams,
    ) -> Result<EmptyResult, Refused<ServicesRemoveError>> {
        let (services, id) = self
            .one(
                caller,
                &asked.request_id,
                &asked.session_id,
                &asked.service_id,
            )
            .await
            .map_err(not_reached!(ServicesRemoveError))?;
        match services.remove(&id, person(caller)).await {
            Ok(()) => Ok(EmptyResult {}),
            Err(NotDone::NoSuchService) => {
                Err(Refused::Because(ServicesRemoveError::ServiceNotFound))
            }
            Err(NotDone::StillRuns) => Err(Refused::Because(ServicesRemoveError::ServiceStillRuns)),
            Err(_) => Err(Refused::Shared(SharedRefusal::Unavailable)),
        }
    }
}

#[async_trait]
impl Handle<ServicesGetLog> for ServicesArea {
    async fn handle(
        &self,
        caller: &Caller,
        asked: ServicesGetLogParams,
    ) -> Result<ServicesGetLogResult, Refused<ServicesGetLogError>> {
        let (services, id) = self
            .one(caller, caller.frame(), &asked.session_id, &asked.service_id)
            .await
            .map_err(not_reached!(ServicesGetLogError))?;
        match services.log(&id).await {
            Ok(log) => Ok(ServicesGetLogResult {
                run: log.run.into(),
                text: log.text,
                cut: log.cut,
            }),
            Err(NotDone::NoSuchService) => {
                Err(Refused::Because(ServicesGetLogError::ServiceNotFound))
            }
            Err(_) => Err(Refused::Shared(SharedRefusal::Unavailable)),
        }
    }
}

#[async_trait]
impl Handle<ServicesListFound> for ServicesArea {
    async fn handle(
        &self,
        caller: &Caller,
        asked: ServicesListFoundParams,
    ) -> Result<ServicesListFoundResult, Refused<ServicesListFoundError>> {
        let servers = self.found.as_ref();
        let servers = servers.ok_or(Refused::Shared(SharedRefusal::NotSupported))?;
        let chat = ConversationId::new(asked.session_id.as_str());
        let chat = chat.map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))?;
        let not_looked = || Refused::Because(ServicesListFoundError::ServicesNotLookedFor);
        let place = servers.place().await.ok_or_else(not_looked)?;
        let folder = self
            .folders
            .folder_for_terminals(caller, caller.frame(), &chat)
            .await
            .map_err(|why| match why {
                NoFolder::NoSuchChat => Refused::Because(ServicesListFoundError::SessionNotFound),
                NoFolder::ChatIsElsewhere => {
                    Refused::Because(ServicesListFoundError::SessionWorksElsewhere)
                }
                NoFolder::Unavailable => Refused::Shared(SharedRefusal::Unavailable),
            })?;
        let kept = || {
            let services = self.services.as_ref();
            services.map(Services::sessions).unwrap_or_default()
        };
        let found = servers.in_folder(place, &folder, kept).await;
        found.ok_or_else(not_looked)
    }
}
