use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_sessions::methods::{
    SessionsRemoveCompanion, SessionsRemoveCompanionError, SessionsSetCompanion,
    SessionsSetCompanionError,
};
use nessa_contract_sessions::shapes::{
    CompanionLends as Asked, SessionsRemoveCompanionParams, SessionsSetCompanionParams,
};
use nessa_conversation::application::{
    AccessAction, Companion, CompanionKey, CompanionOwner, CompanionWords, PlacedCompanion,
};
use nessa_gateway_frame::{AdmittedAs, Caller, Handle, Refused, Routes};
use nessa_product_values::shapes::SessionMutationResult;
use nessa_product_values::{Method, ReadBack, SharedRefusal};
use nessa_session_view::view::CompanionLends;
use nessa_types::app_identity::{AppViewId, ExtensionAppId};
use nessa_types::hidden_text::hidden_character;

use crate::door::{open, ChatDoor, NotOpened, Opened};
use crate::failed::{told, Failed};

pub const MAX_TITLE_CHARS: usize = 80;
pub const MAX_STATUS_CHARS: usize = 120;
pub const MAX_AT_BYTES: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompanionFailed {
    NotAllowed,
    Chat(Failed),
}

#[async_trait]
pub trait ChatCompanions: Send + Sync {
    async fn set(&self, chat: Opened, placed: PlacedCompanion) -> Result<bool, CompanionFailed>;

    async fn remove(
        &self,
        chat: Opened,
        key: CompanionKey,
        at: Option<String>,
    ) -> Result<bool, CompanionFailed>;
}

pub struct CompanionsArea {
    pub door: Arc<dyn ChatDoor>,
    pub companions: Arc<dyn ChatCompanions>,
}

type Changed<E> = Result<SessionMutationResult, Refused<E>>;

const INVALID: SharedRefusal = SharedRefusal::InvalidRequest;

fn place(at: Option<String>) -> Result<Option<String>, SharedRefusal> {
    let fits = |at: &str| (1..=MAX_AT_BYTES).contains(&at.len()) && !at.contains(char::is_control);
    at.as_deref().is_none_or(fits).then_some(at).ok_or(INVALID)
}

fn not_changed<E: ReadBack>(failed: CompanionFailed) -> Refused<E> {
    match failed {
        CompanionFailed::NotAllowed => Refused::Shared(SharedRefusal::NotAllowed),
        CompanionFailed::Chat(Failed { code, applied }) => told(code.as_str(), None, applied),
    }
}

fn shown(words: String, most: usize) -> Result<String, SharedRefusal> {
    let fits = !words.is_empty()
        && words.trim() == words
        && words.chars().count() <= most
        && !words.chars().any(hidden_character);
    fits.then_some(words).ok_or(INVALID)
}

fn lends(asked: Option<Asked>) -> CompanionLends {
    match asked {
        None | Some(Asked::Everything) => CompanionLends::Everything,
        Some(Asked::Reading) => CompanionLends::Reading,
        Some(Asked::Nothing) => CompanionLends::Nothing,
    }
}

fn view_id(view: String) -> Result<String, SharedRefusal> {
    AppViewId::new(view)
        .map(|id| id.as_str().to_owned())
        .map_err(|_| INVALID)
}

fn owner_named(caller: &Caller, named: Option<String>) -> Result<CompanionOwner, SharedRefusal> {
    if let Some(named) = named {
        let app = ExtensionAppId::new(named).map_err(|_| INVALID)?;
        return Ok(CompanionOwner::App(app));
    }
    Ok(match caller.admitted_as() {
        AdmittedAs::App { app, .. } => CompanionOwner::App(app.clone()),
        _ => CompanionOwner::Nessa,
    })
}

fn placed(caller: &Caller, params: SessionsSetCompanionParams) -> Result<Companion, SharedRefusal> {
    let status = params.status.map(|status| shown(status, MAX_STATUS_CHARS));
    Ok(Companion {
        key: CompanionKey {
            owner: owner_named(caller, None)?,
            view: view_id(params.view)?,
        },
        words: CompanionWords {
            at: place(params.at)?,
            title: shown(params.title, MAX_TITLE_CHARS)?,
            status: status.transpose()?,
            lends: lends(params.lends),
        },
    })
}

impl CompanionsArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<SessionsSetCompanion, _>(&area)
            .on::<SessionsRemoveCompanion, _>(&area)
    }

    async fn opened<M: Method>(
        &self,
        caller: &Caller,
        chat: &str,
        request: &str,
    ) -> Result<Opened, NotOpened> {
        open::<M>(self.door.as_ref(), caller, chat, request, AccessAction::Act).await
    }
}

#[async_trait]
impl Handle<SessionsSetCompanion> for CompanionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsSetCompanionParams,
    ) -> Changed<SessionsSetCompanionError> {
        let request_id = params.request_id.clone();
        let chat = self
            .opened::<SessionsSetCompanion>(caller, &params.session_id, &request_id)
            .await
            .map_err(NotOpened::told)?;
        let companion = placed(caller, params).map_err(Refused::Shared)?;
        let placed = PlacedCompanion::by(caller.standing(), companion);
        let set = self.companions.set(chat, placed).await;
        Ok(SessionMutationResult {
            request_id,
            applied: set.map_err(not_changed)?,
        })
    }
}

#[async_trait]
impl Handle<SessionsRemoveCompanion> for CompanionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsRemoveCompanionParams,
    ) -> Changed<SessionsRemoveCompanionError> {
        let chat = self
            .opened::<SessionsRemoveCompanion>(caller, &params.session_id, &params.request_id)
            .await
            .map_err(NotOpened::told)?;
        let at = place(params.at).map_err(Refused::Shared)?;
        let key = CompanionKey {
            owner: owner_named(caller, params.plugin_id).map_err(Refused::Shared)?,
            view: view_id(params.view).map_err(Refused::Shared)?,
        };
        let removed = self.companions.remove(chat, key, at).await;
        Ok(SessionMutationResult {
            request_id: params.request_id,
            applied: removed.map_err(not_changed)?,
        })
    }
}
