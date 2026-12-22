use crate::application::SignIns;
use crate::domain::{KeyProblem, SignedIn};
use nessa_sync::publishing::application::{self as engine, Accounts, WhoIsIn, Why};
use nessa_sync::publishing::domain::Id;
use std::sync::Arc;

#[derive(Clone)]
pub struct Session {
    pub signed_in: SignedIn,
    account: Id,
    gateway: Id,
}

impl Session {
    pub fn new(signed_in: SignedIn) -> Option<Self> {
        Some(Self {
            account: Id::new(&signed_in.account).ok()?,
            gateway: Id::new(&signed_in.gateway).ok()?,
            signed_in,
        })
    }
}

impl engine::Session for Session {
    fn account(&self) -> &Id {
        &self.account
    }

    fn device(&self) -> &Id {
        &self.gateway
    }
}

pub struct SignedInNow(pub Arc<dyn SignIns>);

impl Accounts<super::CopyHost> for SignedInNow {
    async fn current(&self) -> WhoIsIn<Session> {
        let why = match self.0.current().await {
            Ok(Some(signed_in)) => match Session::new(signed_in) {
                Some(session) => return WhoIsIn::SignedIn(session),
                None => Why::Storage,
            },
            Ok(None) | Err(KeyProblem::NotSignedIn) => return WhoIsIn::Nobody,
            Err(KeyProblem::VaultLocked) => Why::Host("vault_locked"),
            Err(KeyProblem::Missing) => Why::Host("account_key_missing"),
            Err(KeyProblem::StorageUnavailable) => Why::Storage,
            Err(
                KeyProblem::Changing
                | KeyProblem::Unavailable
                | KeyProblem::SlowDown { .. }
                | KeyProblem::NotFound
                | KeyProblem::NotTrusted,
            ) => Why::Shelf,
        };
        WhoIsIn::CantTell(why)
    }
}
