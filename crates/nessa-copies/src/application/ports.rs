use crate::application::SignedIn;
use crate::domain::{
    AccountStanding, ByPerson, CloudProblem, CopyEvent, Id, Item, KeptItem, LeaveOut, Place,
    Refused, SignInProblem, SourceProblem, Standing, StoreProblem,
};
use async_trait::async_trait;
use nessa_cloud_contract::{
    Copy, CopyPage, CopyShelf, CopyShelfPage, SaveCopyRequest, StartedCopy,
};
use nessa_cloud_sealing::Entropy;
use nessa_sync::publishing::application::{Changed, Facts};
use std::sync::Arc;

#[async_trait]
pub trait SignIns: Send + Sync {
    async fn current(&self) -> Result<Option<SignedIn>, SignInProblem>;
}

#[async_trait]
pub trait CopyService: Send + Sync {
    async fn shelves(
        &self,
        signed_in: &SignedIn,
        after: Option<&str>,
    ) -> Result<CopyShelfPage, CloudProblem>;

    async fn start_copies(
        &self,
        signed_in: &SignedIn,
        request: &str,
    ) -> Result<CopyShelf, CloudProblem>;

    async fn stop_copies(
        &self,
        signed_in: &SignedIn,
        gateway: &str,
        run: u64,
        request: &str,
    ) -> Result<(), CloudProblem>;

    async fn copies(
        &self,
        signed_in: &SignedIn,
        gateway: Option<&str>,
        after: Option<&str>,
    ) -> Result<CopyPage, CloudProblem>;

    async fn copy(&self, signed_in: &SignedIn, place: &Place)
        -> Result<Option<Copy>, CloudProblem>;

    async fn start_copy(
        &self,
        signed_in: &SignedIn,
        place: &Place,
        run: u64,
        request: &str,
    ) -> Result<StartedCopy, CloudProblem>;

    async fn save_copy(
        &self,
        signed_in: &SignedIn,
        place: &Place,
        save: &SaveCopyRequest,
    ) -> Result<Copy, CloudProblem>;

    async fn remove_copy(
        &self,
        signed_in: &SignedIn,
        place: &Place,
        revision: u64,
        request: &str,
    ) -> Result<(), CloudProblem>;

    async fn put_part(
        &self,
        signed_in: &SignedIn,
        place: &Place,
        part: NewPart<'_>,
    ) -> Result<(), CloudProblem>;

    async fn part(
        &self,
        signed_in: &SignedIn,
        place: &Place,
        digest: &str,
    ) -> Result<Vec<u8>, CloudProblem>;
}

#[derive(Clone, Copy, Debug)]
pub struct NewPart<'a> {
    pub run: u64,
    pub attempt: u64,
    pub digest: &'a str,
    pub bytes: &'a [u8],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnedArtifact {
    pub artifact: String,
    pub change: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceVersion {
    pub number: u32,
    pub name: String,
    pub mime_type: String,
    pub bytes: u64,
    pub recorded_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceArtifact {
    pub change: u64,
    pub conversation: Option<String>,
    pub chat_title: Option<String>,
    pub oldest_first: Vec<SourceVersion>,
    pub comments: Option<Vec<u8>>,
}

#[async_trait]
pub trait CopySource: Send + Sync {
    async fn owned(
        &self,
        person: &str,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Vec<OwnedArtifact>, SourceProblem>;

    async fn change_of(&self, person: &str, artifact: &str) -> Result<Option<u64>, SourceProblem>;

    async fn artifact(&self, person: &str, artifact: &str)
        -> Result<SourceArtifact, SourceProblem>;

    async fn read(
        &self,
        artifact: &str,
        version: u32,
        offset: u64,
        most: usize,
    ) -> Result<Vec<u8>, SourceProblem>;
}

#[async_trait]
pub trait CopiesStore: Send + Sync {
    async fn standings(&self) -> Result<Vec<AccountStanding>, StoreProblem>;

    async fn change_standing(
        &self,
        change: Changed<Standing, ByPerson>,
        facts: Facts,
    ) -> Result<u64, StoreProblem>;

    async fn was_asked(
        &self,
        by: &ByPerson,
        request: &str,
        what: &str,
    ) -> Result<bool, StoreProblem>;

    async fn item(&self, account: &Id, artifact: &Id) -> Result<KeptItem, StoreProblem>;

    async fn items(
        &self,
        account: &Id,
        after: Option<&Id>,
        most: usize,
    ) -> Result<Vec<KeptItem>, StoreProblem>;

    async fn write_item(
        &self,
        account: &Id,
        run: u64,
        change: Changed<Item, ByPerson>,
    ) -> Result<u64, StoreProblem>;

    async fn leave_out(&self, wish: LeaveOut) -> Result<(), StoreProblem>;

    async fn refused(&self, refused: Refused) -> Result<(), StoreProblem>;

    async fn saw(&self, place: &Place, revision: u64) -> Result<bool, StoreProblem>;

    async fn seen(
        &self,
        account: &Id,
        gateway: &Id,
        artifacts: &[Id],
    ) -> Result<Vec<(Id, u64)>, StoreProblem>;

    async fn events(&self, account: &str) -> Result<Vec<CopyEvent>, StoreProblem>;
}

pub trait CopyClock: Send + Sync {
    fn now_ms(&self) -> u64;
}

#[derive(Clone)]
pub struct CopyPorts {
    pub sign_ins: Arc<dyn SignIns>,
    pub service: Arc<dyn CopyService>,
    pub source: Arc<dyn CopySource>,
    pub store: Arc<dyn CopiesStore>,
    pub clock: Arc<dyn CopyClock>,
    pub entropy: Arc<dyn Entropy>,
}
