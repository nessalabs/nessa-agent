use crate::application::SignIns;
use crate::domain::{KeyProblem};
use crate::application::{SignedIn};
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

impl From<KeyProblem> for Why {
    fn from(problem: KeyProblem) -> Self {
        match problem {
            KeyProblem::NotSignedIn => Self::SignIn,
            KeyProblem::VaultLocked => Self::Host("vault_locked"),
            KeyProblem::Missing => Self::Host("account_key_missing"),
            KeyProblem::StorageUnavailable => Self::Storage,
            KeyProblem::Changing
            | KeyProblem::Unavailable
            | KeyProblem::SlowDown { .. }
            | KeyProblem::NotFound
            | KeyProblem::NotTrusted => Self::Shelf,
        }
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
            Err(problem) => problem.into(),
        };
        WhoIsIn::CantTell(why)
    }
}
