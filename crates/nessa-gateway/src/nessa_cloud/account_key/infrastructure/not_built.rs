use async_trait::async_trait;
use nessa_account_key::application::{KeyReaders, StillReads};
use nessa_account_key::domain::KeyServiceProblem;

pub struct ReadersNotKnown;

#[async_trait]
impl KeyReaders for ReadersNotKnown {
    async fn still_reads(&self, _: &str, _: &str) -> Result<StillReads, KeyServiceProblem> {
        Ok(StillReads::NotKnownHere)
    }
}
