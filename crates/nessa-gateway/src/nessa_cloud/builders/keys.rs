use async_trait::async_trait;
use nessa_builders::{
    application::{Caller, Handed, KeyTurn, Locked, PageKeys},
    domain::BuildersProblem,
};
use nessa_cloud_contract::{KeyRef, Page};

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
