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

#[async_trait]
pub trait ChatCompanions: Send + Sync {
    async fn set(&self, chat: Opened, companion: Companion) -> Result<bool, Failed>;

    async fn remove(&self, chat: Opened, key: CompanionKey) -> Result<bool, Failed>;
}

pub struct CompanionsArea {
    pub door: Arc<dyn ChatDoor>,
    pub companions: Arc<dyn ChatCompanions>,
}

type Changed<E> = Result<SessionMutationResult, Refused<E>>;

const INVALID: SharedRefusal = SharedRefusal::InvalidRequest;
const NOT_ALLOWED: SharedRefusal = SharedRefusal::NotAllowed;

fn not_changed<E: ReadBack>(Failed { code, applied }: Failed) -> Refused<E> {
    told(code.as_str(), None, applied)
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
    let named = named
        .map(ExtensionAppId::new)
        .transpose()
        .map_err(|_| INVALID)?;
    match (caller.admitted_as(), named) {
        (AdmittedAs::App { app, .. }, None) => Ok(CompanionOwner::App(app.clone())),
        (AdmittedAs::App { app, .. }, Some(named)) if &named == app => {
            Ok(CompanionOwner::App(named))
        }
        (AdmittedAs::App { .. }, Some(_)) => Err(NOT_ALLOWED),
        (_, Some(named)) => Ok(CompanionOwner::App(named)),
        (_, None) => Ok(CompanionOwner::Nessa),
    }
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
        let AdmittedAs::App { app, .. } = caller.admitted_as() else {
            return Err(Refused::Shared(NOT_ALLOWED));
        };
        if params.at.as_ref().is_some_and(|at| {
            at.is_empty() || at.len() > MAX_AT_BYTES || at.contains(char::is_control)
        }) {
            return Err(Refused::Shared(INVALID));
        }
        let companion = Companion {
            key: CompanionKey {
                owner: CompanionOwner::App(app.clone()),
                view: view_id(params.view).map_err(Refused::Shared)?,
            },
            words: CompanionWords {
                at: params.at,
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
        let key = CompanionKey {
            owner: owner_named(caller, params.plugin_id).map_err(Refused::Shared)?,
            view: view_id(params.view).map_err(Refused::Shared)?,
        };
        Ok(SessionMutationResult {
            request_id: params.request_id,
            applied: self
                .companions
                .remove(chat, key)
                .await
                .map_err(not_changed)?,
        })
    }
}
