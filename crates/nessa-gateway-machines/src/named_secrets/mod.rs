pub mod application;
pub mod domain;
pub mod infrastructure;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_machines::methods::{
    SecretsDelete, SecretsDeleteError, SecretsLend, SecretsLendError, SecretsList,
    SecretsListError, SecretsReplace, SecretsReplaceError, SecretsRevoke, SecretsRevokeError,
    SecretsSet, SecretsSetError,
};
use nessa_contract_machines::shapes::{
    Secret, SecretDeleteParams, SecretErrorCode, SecretLendParams, SecretListParams,
    SecretReplaceParams, SecretRevokeParams, SecretSetParams, Secrets,
};
use nessa_conversation_core::ConversationId;
use nessa_gateway_frame::{reason, Caller, Handle, Refused, Routes};
use nessa_product_values::SharedRefusal;
use zeroize::Zeroizing;

use crate::refusing::already_changed;
use application::{Asked, KeptIn, NamedSecrets, NewSecret, SecretError};
use domain::{SecretName, SecretValue, ServiceName};

pub struct NamedSecretsArea {
    pub secrets: Arc<NamedSecrets>,
}

impl NamedSecretsArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<SecretsList, _>(&area)
            .on::<SecretsSet, _>(&area)
            .on::<SecretsLend, _>(&area)
            .on::<SecretsReplace, _>(&area)
            .on::<SecretsRevoke, _>(&area)
            .on::<SecretsDelete, _>(&area)
    }

    async fn listed(&self, caller: &Caller, chat: Option<&str>) -> Result<Secrets, SecretError> {
        let listing = self.secrets.list(caller.principal().as_str(), chat).await?;
        let items = listing.items.into_iter().map(|one| Secret {
            name: one.name.into(),
            service: one.service.map(String::from),
            last_four: one.last_four,
            kept_in: one.kept_in.word().to_owned(),
            ends_at_ms: one.ends_at_ms,
            in_session: one.in_chat,
        });
        Ok(Secrets {
            items: items.collect(),
            vault_locked: listing.vault_locked,
        })
    }
}

struct Odd;

const LONGEST_REQUEST: usize = 256;

fn asked<'a>(request: &'a str, caller: &'a Caller) -> Result<Asked<'a>, Odd> {
    let by = caller.principal().as_str();
    let well_formed = (1..=LONGEST_REQUEST).contains(&request.len());
    well_formed.then_some(Asked { request, by }).ok_or(Odd)
}

fn chat(id: &str) -> Result<String, Odd> {
    ConversationId::new(id)
        .map(|id| id.to_string())
        .map_err(|_| Odd)
}

fn code(error: SecretError) -> SecretErrorCode {
    match error {
        SecretError::NameTaken => SecretErrorCode::SecretNameTaken,
        SecretError::NotFound => SecretErrorCode::SecretNotFound,
        SecretError::LimitReached => SecretErrorCode::SecretLimitReached,
        SecretError::VaultLocked => SecretErrorCode::VaultLocked,
        SecretError::Unrecorded { .. } => SecretErrorCode::AuditUnavailable,
        SecretError::NotAllowed
        | SecretError::PolicyUnavailable
        | SecretError::Unreadable
        | SecretError::StorageUnavailable => SecretErrorCode::Unavailable,
    }
}

macro_rules! from_secrets {
    ($($error:ident { $($code:ident)* } never { $($never:ident)* })*) => {$(
        impl From<SecretError> for Refused<$error> {
            fn from(error: SecretError) -> Self {
                let because = match code(error) {
                    SecretErrorCode::Unavailable => {
                        return match error {
                            SecretError::StorageUnavailable => {
                                Self::UnknownShared(SharedRefusal::Unavailable)
                            }
                            _ => Self::Shared(SharedRefusal::Unavailable),
                        }
                    }
                    $(SecretErrorCode::$code => reason!($error, $code),)*
                    $(SecretErrorCode::$never => {
                        return Self::UnknownShared(SharedRefusal::Unavailable)
                    })*
                };
                match error {
                    SecretError::Unrecorded { done: true } => Self::maybe_done(because),
                    _ => Self::nothing_done(because),
                }
            }
        }

        impl From<Odd> for Refused<$error> {
            fn from(Odd: Odd) -> Self {
                Self::Shared(SharedRefusal::InvalidRequest)
            }
        }
    )*};
}

from_secrets! {
    SecretsSetError { AuditUnavailable SecretLimitReached SecretNameTaken VaultLocked }
        never { SecretNotFound }
    SecretsLendError { AuditUnavailable SecretNotFound VaultLocked }
        never { SecretLimitReached SecretNameTaken }
    SecretsReplaceError { AuditUnavailable SecretLimitReached SecretNotFound VaultLocked }
        never { SecretNameTaken }
    SecretsRevokeError { AuditUnavailable SecretNotFound VaultLocked }
        never { SecretLimitReached SecretNameTaken }
    SecretsDeleteError { AuditUnavailable SecretNotFound VaultLocked }
        never { SecretLimitReached SecretNameTaken }
}

impl From<Odd> for Refused<SecretsListError> {
    fn from(Odd: Odd) -> Self {
        Self::Shared(SharedRefusal::InvalidRequest)
    }
}

impl From<SecretError> for Refused<SecretsListError> {
    fn from(_: SecretError) -> Self {
        Self::Shared(SharedRefusal::Unavailable)
    }
}

#[async_trait]
impl Handle<SecretsList> for NamedSecretsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SecretListParams,
    ) -> Result<Secrets, Refused<SecretsListError>> {
        let chat = params.session_id.as_deref().map(chat).transpose()?;
        Ok(self.listed(caller, chat.as_deref()).await?)
    }
}

#[async_trait]
impl Handle<SecretsSet> for NamedSecretsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SecretSetParams,
    ) -> Result<Secrets, Refused<SecretsSetError>> {
        let value = SecretValue::new(Zeroizing::new(params.value)).ok_or(Odd)?;
        let service = params.service.map(|name| ServiceName::new(name).ok_or(Odd));
        let chat = chat(&params.session_id)?;
        let new = NewSecret {
            name: SecretName::new(params.name).ok_or(Odd)?,
            value,
            service: service.transpose()?,
            chat: chat.clone(),
            keep_in: KeptIn::parse(&params.kept_in).ok_or(Odd)?,
        };
        let asked = asked(&params.request_id, caller)?;
        self.secrets.keep(new, asked).await?;
        let now = self.listed(caller, Some(&chat)).await;
        now.map_err(|error| already_changed(error.into()))
    }
}

#[async_trait]
impl Handle<SecretsLend> for NamedSecretsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SecretLendParams,
    ) -> Result<Secrets, Refused<SecretsLendError>> {
        let name = SecretName::new(params.name).ok_or(Odd)?;
        let chat = chat(&params.session_id)?;
        let asked = asked(&params.request_id, caller)?;
        self.secrets.give(&name, &chat, asked).await?;
        let now = self.listed(caller, Some(&chat)).await;
        now.map_err(|error| already_changed(error.into()))
    }
}

#[async_trait]
impl Handle<SecretsReplace> for NamedSecretsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SecretReplaceParams,
    ) -> Result<Secrets, Refused<SecretsReplaceError>> {
        let value = SecretValue::new(Zeroizing::new(params.value)).ok_or(Odd)?;
        let name = SecretName::new(params.name).ok_or(Odd)?;
        let chat = params.session_id.as_deref().map(chat).transpose()?;
        let asked = asked(&params.request_id, caller)?;
        self.secrets
            .replace(&name, value, chat.as_deref(), asked)
            .await?;
        let now = self.listed(caller, chat.as_deref()).await;
        now.map_err(|error| already_changed(error.into()))
    }
}

#[async_trait]
impl Handle<SecretsRevoke> for NamedSecretsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SecretRevokeParams,
    ) -> Result<Secrets, Refused<SecretsRevokeError>> {
        let name = SecretName::new(params.name).ok_or(Odd)?;
        let chat = chat(&params.session_id)?;
        let asked = asked(&params.request_id, caller)?;
        self.secrets.revoke(&name, &chat, asked).await?;
        let now = self.listed(caller, Some(&chat)).await;
        now.map_err(|error| already_changed(error.into()))
    }
}

#[async_trait]
impl Handle<SecretsDelete> for NamedSecretsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SecretDeleteParams,
    ) -> Result<Secrets, Refused<SecretsDeleteError>> {
        let name = SecretName::new(params.name).ok_or(Odd)?;
        let asked = asked(&params.request_id, caller)?;
        self.secrets.delete(&name, asked).await?;
        let now = self.listed(caller, None).await;
        now.map_err(|error| already_changed(error.into()))
    }
}

#[cfg(test)]
#[path = "../../tests/named_secrets/mod.rs"]
mod tests;
