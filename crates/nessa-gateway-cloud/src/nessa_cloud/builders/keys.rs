use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_key::application::{Holding, Pass};
use nessa_builders::{
    application::{Caller, Handed, KeyTurn, Locked, PageKeys},
    domain::{BuildersProblem, PagesProblem},
};
use nessa_cloud_contract::{KeyRef, PageRecord as Page};

pub struct PageKeysNotReady;

#[async_trait]
impl KeyTurn for PageKeysNotReady {
    async fn take_back(&self, _caller: &Caller, _account: &str) -> Result<(), &'static str> {
        Err("keys_not_ready")
    }
}

#[async_trait]
impl PageKeys for PageKeysNotReady {
    async fn handed(&self, _page: &str) -> Handed {
        Handed::NotKnown
    }

    async fn turn(&self, _page: &str) -> Box<dyn KeyTurn> {
        Box::new(Self)
    }

    async fn people_changed(&self, _page: &str) {}

    async fn open(
        &self,
        _page: &Page,
        _key: &KeyRef,
        _part: Locked<'_>,
        _locked: Vec<u8>,
    ) -> Result<Vec<u8>, BuildersProblem> {
        Err(BuildersProblem::KeyMissing)
    }
}

pub struct KeysOfOneSignIn {
    keys: Arc<dyn PageKeys>,
    pass: Option<Pass>,
}

struct TurnOfOneSignIn {
    turn: Box<dyn KeyTurn>,
    pass: Option<Pass>,
}

fn held(pass: Option<&Pass>) -> Option<Arc<Holding>> {
    pass?.holds().ok()
}

impl KeysOfOneSignIn {
    pub fn new(keys: Arc<dyn PageKeys>, pass: Option<Pass>) -> Self {
        Self { keys, pass }
    }
}

#[async_trait]
impl KeyTurn for TurnOfOneSignIn {
    async fn take_back(&self, caller: &Caller, account: &str) -> Result<(), &'static str> {
        let Some(_held) = held(self.pass.as_ref()) else {
            return Err("signed_out");
        };
        self.turn.take_back(caller, account).await
    }
}

#[async_trait]
impl PageKeys for KeysOfOneSignIn {
    async fn handed(&self, page: &str) -> Handed {
        let Some(held) = held(self.pass.as_ref()) else {
            return Handed::NotKnown;
        };
        let handed = held.while_it_lasts(self.keys.handed(page)).await;
        handed.unwrap_or(Handed::NotKnown)
    }

    async fn turn(&self, page: &str) -> Box<dyn KeyTurn> {
        Box::new(TurnOfOneSignIn {
            turn: self.keys.turn(page).await,
            pass: self.pass.clone(),
        })
    }

    async fn people_changed(&self, page: &str) {
        self.keys.people_changed(page).await;
    }

    async fn open(
        &self,
        page: &Page,
        key: &KeyRef,
        part: Locked<'_>,
        locked: Vec<u8>,
    ) -> Result<Vec<u8>, BuildersProblem> {
        let not_connected = || PagesProblem::NotConnected.into();
        let held = held(self.pass.as_ref()).ok_or_else(not_connected)?;
        let opened = held.while_it_lasts(self.keys.open(page, key, part, locked));
        opened.await.unwrap_or_else(|_| Err(not_connected()))
    }
}
