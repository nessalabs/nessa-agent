use crate::domain::{
    AccountStanding, CloudProblem, CopyEvent, CopyNote, CopyRequest, Item, KeyProblem, Place,
    SignedIn, SourceProblem, StandingChange, StoreProblem,
};
use async_trait::async_trait;
use nessa_cloud_contract::{
    Copy, CopyPage, CopyShelf, CopyShelfPage, KeyRef, SaveCopyRequest, StartedCopy,
};
use nessa_cloud_sealing::{ArtifactSecret, Entropy};
use std::collections::HashMap;
use std::sync::Arc;

#[async_trait]
pub trait SignIns: Send + Sync {
    async fn current(&self) -> Result<Option<SignedIn>, KeyProblem>;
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
    pub key_version: u32,
    pub digest: &'a str,
    pub sealed: &'a [u8],
}

#[derive(Clone, Debug)]
pub struct CopyKey {
    pub key: KeyRef,
    pub secret: ArtifactSecret,
}

impl CopyKey {
    pub fn pair(&self) -> (&KeyRef, &ArtifactSecret) {
        (&self.key, &self.secret)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Unsigned<'a> {
    pub place: &'a Place,
    pub revision: u64,
    pub key: &'a KeyRef,
    pub details: &'a str,
    pub contents: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signature {
    pub account_key_version: u32,
    pub signature: String,
}

#[async_trait]
pub trait CopyKeys: Send + Sync {
    async fn ready(&self) -> Result<(), KeyProblem>;

    async fn key_for(&self, key: &str) -> Result<CopyKey, KeyProblem>;

    async fn open_key(&self, owner: &str, key: &KeyRef) -> Result<CopyKey, KeyProblem>;

    async fn remove_key(&self, key: &str) -> Result<(), KeyProblem>;

    async fn sign(&self, copy: Unsigned<'_>) -> Result<Signature, KeyProblem>;

    async fn is_signed(
        &self,
        copy: Unsigned<'_>,
        signature: &Signature,
    ) -> Result<bool, KeyProblem>;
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

    async fn sees(&self, person: &str, artifact: &str) -> Result<bool, SourceProblem>;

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

#[derive(Clone, Copy, Debug)]
pub struct ItemsAfter<'a> {
    pub after: Option<&'a str>,
    pub through: Option<&'a str>,
}

#[async_trait]
pub trait CopiesStore: Send + Sync {
    async fn standings(&self) -> Result<Vec<AccountStanding>, StoreProblem>;

    async fn change_standing(
        &self,
        change: StandingChange,
    ) -> Result<AccountStanding, StoreProblem>;

    async fn was_asked(&self, request: &CopyRequest) -> Result<bool, StoreProblem>;

    async fn item(&self, account: &str, artifact: &str) -> Result<Item, StoreProblem>;

    async fn items(&self, account: &str, range: ItemsAfter<'_>) -> Result<Vec<Item>, StoreProblem>;

    async fn write_item(
        &self,
        account: &str,
        run: u64,
        item: &Item,
        copied_at_ms: Option<u64>,
        note: Option<CopyNote>,
    ) -> Result<(), StoreProblem>;

    async fn leave_out(
        &self,
        account: &str,
        artifact: &str,
        left_out: bool,
        note: CopyNote,
        request: CopyRequest,
    ) -> Result<(), StoreProblem>;

    async fn record(&self, account: &str, note: CopyNote) -> Result<(), StoreProblem>;

    async fn saw(&self, place: &Place, revision: u64) -> Result<bool, StoreProblem>;

    async fn seen(&self, place: &Place) -> Result<Option<u64>, StoreProblem>;

    async fn made(
        &self,
        place: &Place,
        revision: u64,
        instead_of: Option<u64>,
    ) -> Result<(), StoreProblem>;

    async fn newest_seen(
        &self,
        owner: &str,
        gateway: &str,
    ) -> Result<HashMap<String, u64>, StoreProblem>;

    async fn events(&self, account: &str) -> Result<Vec<CopyEvent>, StoreProblem>;
}

pub trait CopyClock: Send + Sync {
    fn now_ms(&self) -> u64;
}

#[derive(Clone)]
pub struct CopyPorts {
    pub sign_ins: Arc<dyn SignIns>,
    pub service: Arc<dyn CopyService>,
    pub keys: Arc<dyn CopyKeys>,
    pub source: Arc<dyn CopySource>,
    pub store: Arc<dyn CopiesStore>,
    pub clock: Arc<dyn CopyClock>,
    pub entropy: Arc<dyn Entropy>,
}
