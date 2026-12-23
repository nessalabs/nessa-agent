use std::sync::Arc;

use async_trait::async_trait;
use nessa_compute::{
    domain::{ComputeError, Refusal},
    infrastructure::BoatKeys,
};
use nessa_gateway_machines::workspaces::{
    application::Settings,
    domain::{CloudConnection, Failure},
};
use nessa_vault::application::SecretUnavailable;
use zeroize::Zeroizing;

use crate::compute::application::SignIn;

pub struct SavedBoat(pub Arc<dyn Settings>);

#[async_trait]
impl SignIn for SavedBoat {
    async fn held(&self) -> Result<bool, SecretUnavailable> {
        match self.0.read().await {
            Ok(connection) => Ok(matches!(connection, CloudConnection::Boat(_))),
            Err(Failure::NotConfigured) => Ok(false),
            Err(Failure::Provider) => Ok(true),
            Err(Failure::Locked) => Err(SecretUnavailable::Locked),
            Err(_) => Err(SecretUnavailable::Unavailable),
        }
    }
}

#[async_trait]
impl BoatKeys for SavedBoat {
    async fn key(&self) -> Result<Zeroizing<String>, ComputeError> {
        let off = |why: &str| ComputeError::Unavailable(why.to_owned());
        match self.0.read().await {
            Ok(CloudConnection::Boat(boat)) => std::str::from_utf8(boat.account.token.as_slice())
                .map(|token| Zeroizing::new(token.to_owned()))
                .map_err(|_| Refusal::KeyRefused.into()),
            Ok(_) | Err(Failure::NotConfigured) => {
                Err(off("you are not signed in to Boat any more"))
            }
            Err(Failure::Locked) => Err(off("the vault is locked")),
            Err(Failure::Provider) => Err(off("Boat did not renew your sign-in")),
            Err(_) => Err(off("the vault could not be read")),
        }
    }
}
