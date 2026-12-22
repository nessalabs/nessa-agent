use async_trait::async_trait;
use nessa_account_key::application::{
    CopyLock, KeyReaders, KeySecret, LockedCopies, StillReads, Uploaded,
};
use nessa_account_key::domain::KeyServiceProblem;

pub struct NoCopies;

#[async_trait]
impl LockedCopies for NoCopies {
    async fn of_key(&self, _: &str) -> Result<Vec<CopyLock<String>>, KeyServiceProblem> {
        Ok(Vec::new())
    }

    async fn seal_again(
        &self,
        _: &str,
        _: &KeySecret,
        _: &KeySecret,
    ) -> Result<(), KeyServiceProblem> {
        Err(KeyServiceProblem::Refused)
    }

    async fn sign_again(&self, _: &str, _: &KeySecret) -> Result<(), KeyServiceProblem> {
        Err(KeyServiceProblem::Refused)
    }

    async fn upload_again(&self, _: &str, _: &KeySecret) -> Result<Uploaded, KeyServiceProblem> {
        Ok(Uploaded::NotKeptHere)
    }
}

pub struct ReadersNotKnown;

#[async_trait]
impl KeyReaders for ReadersNotKnown {
    async fn still_reads(&self, _: &str, _: &str) -> Result<StillReads, KeyServiceProblem> {
        Ok(StillReads::NotKnownHere)
    }
}
