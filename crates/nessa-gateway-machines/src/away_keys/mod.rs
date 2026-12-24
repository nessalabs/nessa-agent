pub mod application;
pub mod infrastructure;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_machines::methods::{
    AwayKeysDelete, AwayKeysDeleteError, AwayKeysLend, AwayKeysLendError, AwayKeysList,
    AwayKeysListError, AwayKeysSet, AwayKeysSetError,
};
use nessa_contract_machines::shapes::{
    AwayKey, AwayKeyDeleteParams, AwayKeyErrorCode, AwayKeyLendParams, AwayKeySetParams,
    AwayKeys as Listed,
};
use nessa_gateway_frame::{reason, Caller, Handle, Refused, Routes};
use nessa_product_values::{shapes::EmptyResult, NoParams, SharedRefusal};
use zeroize::Zeroizing;

use crate::refusing::already_changed;
use application::{Asked, AwayKeys, Borrowing, KeyError, KeyText};

pub struct AwayKeysArea {
    pub keys: Arc<AwayKeys>,
    pub borrowing: Option<Arc<Borrowing>>,
}

impl AwayKeysArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        let routes = Routes::new()
            .on::<AwayKeysList, _>(&area)
            .on::<AwayKeysSet, _>(&area)
            .on::<AwayKeysDelete, _>(&area);
        match &area.borrowing {
            Some(borrowing) => routes.on::<AwayKeysLend, _>(borrowing),
            None => routes.not_set_up::<AwayKeysLend>(),
        }
    }

    async fn listed(&self) -> Result<Listed, KeyError> {
        let keys = self.keys.list().await?;
        let keys = keys.into_iter().map(|(agent, saved)| AwayKey {
            agent: agent.name().to_owned(),
            saved,
        });
        Ok(Listed {
            items: keys.collect(),
            complete: true,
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

fn text(key: String) -> Result<KeyText, Odd> {
    KeyText::new(Zeroizing::new(key)).ok_or(Odd)
}

fn code(error: &KeyError) -> AwayKeyErrorCode {
    match error {
        KeyError::NotTaken => AwayKeyErrorCode::AwayKeyNotTaken,
        KeyError::VaultLocked => AwayKeyErrorCode::VaultLocked,
        KeyError::Unrecorded { .. } => AwayKeyErrorCode::AuditUnavailable,
        KeyError::StorageUnavailable
        | KeyError::NotSaved
        | KeyError::NotAllowed
        | KeyError::PolicyUnavailable
        | KeyError::Unreadable => AwayKeyErrorCode::Unavailable,
    }
}

macro_rules! from_keys {
    ($($error:ident { $($code:ident)* } never { $($never:ident)* })*) => {$(
        impl From<KeyError> for Refused<$error> {
            fn from(error: KeyError) -> Self {
                let because = match code(&error) {
                    $(AwayKeyErrorCode::$code => reason!($error, $code),)*
                    $(AwayKeyErrorCode::$never => {
                        return Self::UnknownShared(SharedRefusal::Unavailable)
                    })*
                };
                match error {
                    KeyError::Unrecorded { done: true } | KeyError::StorageUnavailable => {
                        Self::maybe_done(because)
                    }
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

from_keys! {
    AwayKeysListError { Unavailable VaultLocked }
        never { AwayKeyNotTaken AuditUnavailable }
    AwayKeysSetError {
        AwayKeyNotTaken Unavailable AuditUnavailable VaultLocked
    } never {}
    AwayKeysDeleteError {
        AwayKeyNotTaken Unavailable AuditUnavailable VaultLocked
    } never {}
    AwayKeysLendError { AwayKeyNotTaken AuditUnavailable }
        never { Unavailable VaultLocked }
}

#[async_trait]
impl Handle<AwayKeysList> for AwayKeysArea {
    async fn handle(&self, _: &Caller, _: NoParams) -> Result<Listed, Refused<AwayKeysListError>> {
        Ok(self.listed().await?)
    }
}

#[async_trait]
impl Handle<AwayKeysSet> for AwayKeysArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AwayKeySetParams,
    ) -> Result<Listed, Refused<AwayKeysSetError>> {
        let key = text(params.key)?;
        let asked = asked(&params.request_id, caller)?;
        self.keys.save(&params.agent, key, asked).await?;
        let now = self.listed().await;
        now.map_err(|error| already_changed(error.into()))
    }
}

#[async_trait]
impl Handle<AwayKeysDelete> for AwayKeysArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AwayKeyDeleteParams,
    ) -> Result<Listed, Refused<AwayKeysDeleteError>> {
        let asked = asked(&params.request_id, caller)?;
        self.keys.forget(&params.agent, asked).await?;
        let now = self.listed().await;
        now.map_err(|error| already_changed(error.into()))
    }
}

#[async_trait]
impl Handle<AwayKeysLend> for Borrowing {
    async fn handle(
        &self,
        caller: &Caller,
        params: AwayKeyLendParams,
    ) -> Result<EmptyResult, Refused<AwayKeysLendError>> {
        let key = text(params.key)?;
        let asked = asked(&params.request_id, caller)?;
        self.borrow(&params.agent, key, asked).await?;
        Ok(EmptyResult {})
    }
}

#[cfg(test)]
#[path = "../../tests/away_keys/mod.rs"]
mod tests;
