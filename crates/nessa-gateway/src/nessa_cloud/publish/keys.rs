use async_trait::async_trait;
use nessa_publish::application::{Caller, KeyProblem, KeySecret, PageKeys};

pub struct KeysNotReady;

#[async_trait]
impl PageKeys for KeysNotReady {
    async fn ready(&self, _caller: &Caller) -> Result<(), KeyProblem> {
        Err(KeyProblem::Missing)
    }

    async fn key_for_room(&self, _caller: &Caller, _room: &str) -> Result<KeySecret, KeyProblem> {
        Err(KeyProblem::Missing)
    }
}
