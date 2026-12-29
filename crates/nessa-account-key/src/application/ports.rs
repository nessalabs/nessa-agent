use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_key_core::CopyLock;
use nessa_cloud_contract::{
    AccountKey, AccountKeyOpenings, AccountPublicKey, AnswerApprovalRequest, Approval, ArtifactKey,
    AskForApprovalRequest, ChangeArtifactKeyRequest, CloseApprovalRequest, KeyRef,
    LockForServersRequest, MakeArtifactKeyRequest, NessaKey, OpenAccountKeyRequest,
    OpenedAccountKey, OwnedKeyPage, RemoveArtifactKeyRequest, SaveAccountKeyRequest, ServerLock,
    ShowApprovalRequest,
};
use nessa_cloud_sealing::{ArtifactSecret, Halves, SealingSecret};

use super::Holding;
use crate::domain::{CodeHalves, Kept, KeyServiceProblem, KnownKey};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreProblem {
    Locked,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuditUnavailable;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub account: String,
    pub device: String,
}

pub trait Sessions: Send + Sync {
    fn current(&self) -> Option<Session>;
}

pub trait Clock: Send + Sync {
    fn now_ms(&self) -> u64;
}

#[async_trait]
pub trait KeptStore: Send + Sync {
    fn generation(&self) -> Option<u64>;

    async fn load(&self, generation: u64, account: &str) -> Result<Option<Kept>, StoreProblem>;

    async fn save(&self, generation: u64, account: &str, kept: &Kept) -> Result<(), StoreProblem>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub version: u32,
    pub halves: Halves,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownPerson {
    pub newest: KnownKey,
    pub approved: Option<KnownKey>,
}

#[async_trait]
pub trait PeopleStore: Send + Sync {
    async fn person(
        &self,
        generation: u64,
        account: &str,
        person: &str,
    ) -> Result<Option<KnownPerson>, StoreProblem>;

    async fn trust(
        &self,
        generation: u64,
        account: &str,
        person: &str,
        had: Option<&KnownPerson>,
        now: &KnownPerson,
    ) -> Result<Trust, StoreProblem>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trust {
    Kept,
    Changed,
    Full,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeySeen {
    pub account_key_version: u32,
    pub version: u32,
    pub revision: u64,
    pub signature: String,
}

impl KeySeen {
    #[must_use]
    pub fn may_be_after(&self, seen: &Self) -> bool {
        let is_later = (self.version, self.revision) > (seen.version, seen.revision);
        self == seen || (is_later && self.account_key_version >= seen.account_key_version)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeenKey<'a> {
    pub account: &'a str,
    pub owner: &'a str,
    pub key: &'a str,
}

#[async_trait]
pub trait KeysSeen: Send + Sync {
    async fn newest(
        &self,
        generation: u64,
        key: SeenKey<'_>,
    ) -> Result<Option<KeySeen>, StoreProblem>;

    async fn keep_the_newer(
        &self,
        generation: u64,
        key: SeenKey<'_>,
        seen: KeySeen,
    ) -> Result<KeySeen, StoreProblem>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VaultCode {
    pub halves: CodeHalves,
    pub needs_locking: bool,
}

pub trait TypedCode: Send + Sync {
    fn halves(&self) -> CodeHalves;

    fn sealing(&self) -> &SealingSecret;

    fn approve(&self, statement: &[u8]) -> Option<[u8; 64]>;
}

#[async_trait]
pub trait RecoveryCodes: Send + Sync {
    async fn current(&self, generation: u64) -> Result<Option<VaultCode>, StoreProblem>;

    async fn locked(&self, generation: u64, halves: &CodeHalves) -> Result<bool, StoreProblem>;

    async fn take(&self, generation: u64, halves: &CodeHalves) -> Result<bool, StoreProblem>;

    fn read(&self, typed: &str) -> Option<Box<dyn TypedCode>>;
}

pub trait KeyServices: Send + Sync {
    fn of(&self, holding: &Arc<Holding>) -> Arc<dyn KeyDirectory>;
}

#[async_trait]
pub trait KeyDirectory: Send + Sync {
    async fn account_key(&self) -> Result<Option<AccountKey>, KeyServiceProblem>;

    async fn approved_account_key(&self) -> Result<Option<AccountKey>, KeyServiceProblem>;

    async fn save_account_key(
        &self,
        request: &SaveAccountKeyRequest,
    ) -> Result<AccountKey, KeyServiceProblem>;

    async fn nessa_key(&self) -> Result<Option<NessaKey>, KeyServiceProblem>;

    async fn open_account_key(
        &self,
        request: &OpenAccountKeyRequest,
    ) -> Result<OpenedAccountKey, KeyServiceProblem>;

    async fn account_key_openings(&self) -> Result<AccountKeyOpenings, KeyServiceProblem>;

    async fn account_public_key(
        &self,
        account: &str,
        version: Option<u32>,
    ) -> Result<Option<AccountPublicKey>, KeyServiceProblem>;

    async fn approvals(&self) -> Result<Vec<Approval>, KeyServiceProblem>;

    async fn approval(&self, approval: &str) -> Result<Option<Approval>, KeyServiceProblem>;

    async fn ask_for_approval(
        &self,
        request: &AskForApprovalRequest,
    ) -> Result<Approval, KeyServiceProblem>;

    async fn answer_approval(
        &self,
        approval: &str,
        request: &AnswerApprovalRequest,
    ) -> Result<Approval, KeyServiceProblem>;

    async fn show_approval(
        &self,
        approval: &str,
        request: &ShowApprovalRequest,
    ) -> Result<Approval, KeyServiceProblem>;

    async fn close_approval(
        &self,
        approval: &str,
        request: &CloseApprovalRequest,
    ) -> Result<(), KeyServiceProblem>;

    async fn artifact_keys(&self, after: Option<&str>) -> Result<OwnedKeyPage, KeyServiceProblem>;

    async fn artifact_key(
        &self,
        key: &str,
        version: Option<u32>,
    ) -> Result<Option<ArtifactKey>, KeyServiceProblem>;

    async fn make_artifact_key(
        &self,
        request: &MakeArtifactKeyRequest,
    ) -> Result<ArtifactKey, KeyServiceProblem>;

    async fn change_artifact_key(
        &self,
        key: &KeyRef,
        request: &ChangeArtifactKeyRequest,
    ) -> Result<ArtifactKey, KeyServiceProblem>;

    async fn remove_artifact_key(
        &self,
        key: &KeyRef,
        request: &RemoveArtifactKeyRequest,
    ) -> Result<(), KeyServiceProblem>;

    async fn lock_for_servers(
        &self,
        request: &LockForServersRequest,
    ) -> Result<ServerLock, KeyServiceProblem>;
}

#[derive(Clone, Debug)]
pub struct KeySecret {
    pub key: KeyRef,
    pub secret: ArtifactSecret,
}

#[async_trait]
pub trait LockedCopies: Send + Sync {
    async fn of_key(&self, key: &str) -> Result<Vec<CopyLock<String>>, KeyServiceProblem>;

    async fn seal_again(
        &self,
        artifact: &str,
        from: &KeySecret,
        to: &KeySecret,
    ) -> Result<(), KeyServiceProblem>;

    async fn sign_again(&self, artifact: &str, key: &KeySecret) -> Result<(), KeyServiceProblem>;

    async fn upload_again(
        &self,
        artifact: &str,
        key: &KeySecret,
    ) -> Result<Uploaded, KeyServiceProblem>;
}

#[async_trait]
pub trait LockedThings: Send + Sync {
    async fn left(&self, holding: &Arc<Holding>) -> Result<Vec<LockedThing>, KeyServiceProblem>;

    async fn remove(
        &self,
        holding: &Arc<Holding>,
        by: &Initiator,
        thing: &LockedThing,
    ) -> Result<(), KeyServiceProblem>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LockedThing {
    Copies { gateway: String, run: u64 },
    Page { page: String, revision: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Uploaded {
    Yes,
    NotKeptHere,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StillReads {
    Yes,
    No,
    NotKnownHere,
}

#[async_trait]
pub trait KeyReaders: Send + Sync {
    async fn still_reads(&self, key: &str, person: &str) -> Result<StillReads, KeyServiceProblem>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caller {
    pub organization_id: String,
    pub principal_id: String,
    pub credential_id: String,
    pub agent: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Initiator {
    Person(Caller),
    Upkeep,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    MakeAccountKey {
        nessa_helps: bool,
    },
    SetNessaHelp {
        on: bool,
    },
    GetInWithNessa,
    AskToBeLetIn,
    ConfirmNumber {
        approval: String,
    },
    StopAsking,
    LetIn {
        approval: String,
        device: Option<String>,
    },
    TurnAway {
        approval: String,
    },
    Recover,
    StartOver {
        version: u32,
    },
    DeleteLocked {
        thing: LockedThing,
    },
    RemoveDevice {
        device: String,
    },
    LeaveOutDevices {
        devices: Vec<String>,
    },
    SetServerAccess {
        on: bool,
    },
    ReplaceRecoveryCode {
        approved: bool,
    },
    NoticeReplaced {
        version: u32,
    },
    AcceptReplaced {
        version: u32,
    },
    TakeRecoveryCode,
    ClearRecoveryMark,
    AskForApproval,
    ShowApproval {
        approval: String,
    },
    AnswerApproval {
        approval: String,
        device: String,
    },
    GetIn,
    DropAccountKey,
    LockKeyAgain {
        key: String,
    },
    LeaveOutPerson {
        key: String,
        person: String,
    },
    TrustPerson {
        person: String,
        version: u32,
    },
    MakeArtifactKey {
        key: String,
    },
    RemoveArtifactKey {
        key: String,
    },
    ShareArtifactKey {
        key: String,
        person: String,
    },
    StopSharingArtifactKey {
        key: String,
        person: String,
    },
    TrustPersonAgain {
        person: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Requested,
    Done,
    Failed { cause: &'static str },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditRecord {
    pub operation_id: String,
    pub account: String,
    pub device: String,
    pub initiator: Initiator,
    pub action: Action,
    pub outcome: Outcome,
}

#[async_trait]
pub trait AccountKeyAudit: Send + Sync {
    async fn record(&self, record: &AuditRecord) -> Result<(), AuditUnavailable>;

    async fn can_record(&self) -> Result<(), AuditUnavailable>;
}
