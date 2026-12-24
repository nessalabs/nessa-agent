pub mod application;
pub mod infrastructure;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_machines::methods::{
    AwayKeyForget, AwayKeyForgetError, AwayKeyLend, AwayKeyLendError, AwayKeyList,
    AwayKeyListError, AwayKeySave, AwayKeySaveError,
};
use nessa_contract_machines::shapes::{
    AwayKey, AwayKeyErrorCode, AwayKeyForgetParams, AwayKeyLendParams, AwayKeySaveParams,
    AwayKeys as Listed,
};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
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
            .on::<AwayKeyList, _>(&area)
            .on::<AwayKeySave, _>(&area)
            .on::<AwayKeyForget, _>(&area);
        match &area.borrowing {
            Some(borrowing) => routes.on::<AwayKeyLend, _>(borrowing),
            None => routes.not_set_up::<AwayKeyLend>(),
        }
    }

    async fn listed(&self) -> Result<Listed, KeyError> {
        let keys = self.keys.list().await?;
        let keys = keys.into_iter().map(|(agent, saved)| AwayKey {
            agent: agent.name().to_owned(),
            saved,
        });
        Ok(Listed {
            keys: keys.collect(),
            complete: true,
        })
    }
}

pub const THREAD_MACHINE: &str = "NESSA_THREAD_MACHINE";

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
        KeyError::Unrecorded { .. } => AwayKeyErrorCode::AwayKeyAuditUnavailable,
        KeyError::StorageUnavailable
        | KeyError::NotSaved
        | KeyError::NotAllowed
        | KeyError::PolicyUnavailable
        | KeyError::Unreadable => AwayKeyErrorCode::AwayKeyStorageUnavailable,
    }
}

macro_rules! from_keys {
    ($($error:ident { $($code:ident)* } never { $($never:ident)* })*) => {$(
        impl From<KeyError> for Refused<$error> {
            fn from(error: KeyError) -> Self {
                let because = match code(&error) {
                    $(AwayKeyErrorCode::$code => $error::$code,)*
                    $(AwayKeyErrorCode::$never => {
                        return Self::UnknownShared(SharedRefusal::Unavailable)
                    })*
                };
                match error {
                    KeyError::Unrecorded { done: true } | KeyError::StorageUnavailable => {
                        Self::Unknown(because)
                    }
                    _ => Self::Because(because),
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
    AwayKeyListError { AwayKeyStorageUnavailable VaultLocked }
        never { AwayKeyNotTaken AwayKeyAuditUnavailable }
    AwayKeySaveError {
        AwayKeyNotTaken AwayKeyStorageUnavailable AwayKeyAuditUnavailable VaultLocked
    } never {}
    AwayKeyForgetError {
        AwayKeyNotTaken AwayKeyStorageUnavailable AwayKeyAuditUnavailable VaultLocked
    } never {}
    AwayKeyLendError { AwayKeyNotTaken AwayKeyAuditUnavailable }
        never { AwayKeyStorageUnavailable VaultLocked }
}

#[async_trait]
impl Handle<AwayKeyList> for AwayKeysArea {
    async fn handle(&self, _: &Caller, _: NoParams) -> Result<Listed, Refused<AwayKeyListError>> {
        Ok(self.listed().await?)
    }
}

#[async_trait]
impl Handle<AwayKeySave> for AwayKeysArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AwayKeySaveParams,
    ) -> Result<Listed, Refused<AwayKeySaveError>> {
        let key = text(params.key)?;
        let asked = asked(&params.request_id, caller)?;
        self.keys.save(&params.agent, key, asked).await?;
        let now = self.listed().await;
        now.map_err(|error| already_changed(error.into()))
    }
}

#[async_trait]
impl Handle<AwayKeyForget> for AwayKeysArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AwayKeyForgetParams,
    ) -> Result<Listed, Refused<AwayKeyForgetError>> {
        let asked = asked(&params.request_id, caller)?;
        self.keys.forget(&params.agent, asked).await?;
        let now = self.listed().await;
        now.map_err(|error| already_changed(error.into()))
    }
}

#[async_trait]
impl Handle<AwayKeyLend> for Borrowing {
    async fn handle(
        &self,
        caller: &Caller,
        params: AwayKeyLendParams,
    ) -> Result<EmptyResult, Refused<AwayKeyLendError>> {
        let key = text(params.key)?;
        let asked = asked(&params.request_id, caller)?;
        self.borrow(&params.agent, key, asked).await?;
        Ok(EmptyResult {})
    }
}

#[cfg(test)]
#[path = "../../tests/away_keys/mod.rs"]
mod tests;
