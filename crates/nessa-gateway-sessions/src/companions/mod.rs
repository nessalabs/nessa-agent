use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_sessions::methods::{
    SessionsRemoveCompanion, SessionsRemoveCompanionError, SessionsSetCompanion,
    SessionsSetCompanionError,
};
use nessa_contract_sessions::shapes::{SessionsRemoveCompanionParams, SessionsSetCompanionParams};
use nessa_conversation::application::{
    AccessAction, Companion, CompanionKey, CompanionOwner, CompanionWords,
};
use nessa_gateway_frame::{AdmittedAs, Caller, Handle, Refused, Routes};
use nessa_product_values::shapes::SessionMutationResult;
use nessa_product_values::{ReadBack, SharedRefusal};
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
    async fn set(&self, chat: Opened, companion: Companion) -> Result<bool, CompanionFailed>;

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
    let is_odd =
        |at: &String| at.is_empty() || at.len() > MAX_AT_BYTES || at.contains(char::is_control);
    if at.as_ref().is_some_and(is_odd) {
        return Err(INVALID);
    }
    Ok(at)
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
    if fits {
        Ok(words)
    } else {
        Err(INVALID)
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

impl CompanionsArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<SessionsSetCompanion, _>(&area)
            .on::<SessionsRemoveCompanion, _>(&area)
    }
}

#[async_trait]
impl Handle<SessionsSetCompanion> for CompanionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsSetCompanionParams,
    ) -> Changed<SessionsSetCompanionError> {
        let chat = open::<SessionsSetCompanion>(
            self.door.as_ref(),
            caller,
            &params.session_id,
            &params.request_id,
            AccessAction::Act,
        )
        .await
        .map_err(NotOpened::told)?;
        let at = place(params.at).map_err(Refused::Shared)?;
        let companion = Companion {
            key: CompanionKey {
                owner: owner_named(caller, None).map_err(Refused::Shared)?,
                view: view_id(params.view).map_err(Refused::Shared)?,
            },
            words: CompanionWords {
                at,
                title: shown(params.title, MAX_TITLE_CHARS).map_err(Refused::Shared)?,
                status: params
                    .status
                    .map(|status| shown(status, MAX_STATUS_CHARS))
                    .transpose()
                    .map_err(Refused::Shared)?,
            },
        };
        Ok(SessionMutationResult {
            request_id: params.request_id,
            applied: self
                .companions
                .set(chat, companion)
                .await
                .map_err(not_changed)?,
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
        let chat = open::<SessionsRemoveCompanion>(
            self.door.as_ref(),
            caller,
            &params.session_id,
            &params.request_id,
            AccessAction::Act,
        )
        .await
        .map_err(NotOpened::told)?;
        let at = place(params.at).map_err(Refused::Shared)?;
        let key = CompanionKey {
            owner: owner_named(caller, params.plugin_id).map_err(Refused::Shared)?,
            view: view_id(params.view).map_err(Refused::Shared)?,
        };
        Ok(SessionMutationResult {
            request_id: params.request_id,
            applied: self
                .companions
                .remove(chat, key, at)
                .await
                .map_err(not_changed)?,
        })
    }
}
