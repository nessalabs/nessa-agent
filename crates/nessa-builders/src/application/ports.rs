use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_cloud_contract::{
    CloseDraftRequest, InviteRequest, KeyRef, LivePage, Member, MemberPage, MemberRoleRequest,
    Mode, Page, PageToCopy, Release, ReleaseSummaryPage, RemoveMemberRequest, ReplacedContent,
    RestoreSaveRequest, SavePage, SetDraftRequest,
};

use serde::{Deserialize, Serialize};

use crate::domain::{BuildersProblem, NewFile, PagesProblem};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caller {
    pub organization_id: String,
    pub principal_id: String,
    pub credential_id: String,
}

#[async_trait]
pub trait Pages: Send + Sync {
    async fn for_one_sign_in(&self) -> Option<Arc<dyn Pages>> {
        None
    }

    async fn account(&self) -> Option<String>;

    async fn page(&self, page: &str) -> Result<Page, PagesProblem>;

    async fn releases(
        &self,
        page: &str,
        after: Option<&str>,
    ) -> Result<ReleaseSummaryPage, PagesProblem>;

    async fn release(&self, page: &str, release: &str) -> Result<Release, PagesProblem>;

    async fn file(
        &self,
        page: &str,
        release: &str,
        digest: &str,
        most_bytes: u64,
    ) -> Result<Vec<u8>, PagesProblem>;

    async fn page_to_copy(&self, address: &str) -> Result<PageToCopy, PagesProblem>;

    async fn file_to_copy(
        &self,
        address: &str,
        release: &str,
        digest: &str,
        most_bytes: u64,
    ) -> Result<Vec<u8>, PagesProblem>;

    async fn set_draft(&self, page: &str, request: &SetDraftRequest) -> Result<Page, PagesProblem>;

    async fn close_draft(
        &self,
        page: &str,
        request: &CloseDraftRequest,
    ) -> Result<Page, PagesProblem>;

    async fn members(&self, page: &str, after: Option<&str>) -> Result<MemberPage, PagesProblem>;

    async fn invite(&self, page: &str, request: &InviteRequest) -> Result<Member, PagesProblem>;

    async fn set_role(
        &self,
        page: &str,
        member: &str,
        request: &MemberRoleRequest,
    ) -> Result<Member, PagesProblem>;

    async fn remove(
        &self,
        page: &str,
        member: &str,
        request: &RemoveMemberRequest,
    ) -> Result<(), PagesProblem>;

    async fn live_page(&self, page: &str) -> Result<LivePage, PagesProblem>;

    async fn saves(&self, room: &str, after: Option<&str>) -> Result<SavePage, PagesProblem>;

    async fn restore_save(
        &self,
        room: &str,
        save: &str,
        request: &RestoreSaveRequest,
    ) -> Result<ReplacedContent, PagesProblem>;
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Place {
    pub folder: Option<String>,
    pub project: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionHere {
    pub number: u32,
    pub digest: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Filed {
    pub artifact: String,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Made {
    Filed(Filed),
    AlreadyThere { artifact: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Added {
    Filed(Filed),
    Stale { newest: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filing<'a> {
    New,
    Page(&'a str),
}

#[async_trait]
pub trait Shelf: Send + Sync {
    async fn artifact_of(
        &self,
        caller: &Caller,
        page: &str,
    ) -> Result<Option<String>, BuildersProblem>;

    async fn may_open_up(&self, caller: &Caller, page: &str) -> Result<(), BuildersProblem>;

    async fn versions(
        &self,
        caller: &Caller,
        artifact: &str,
    ) -> Result<Vec<VersionHere>, BuildersProblem>;

    async fn filed(
        &self,
        caller: &Caller,
        request: &str,
        filing: Filing<'_>,
    ) -> Result<Option<Filed>, BuildersProblem>;

    async fn make(
        &self,
        caller: &Caller,
        request: &str,
        place: &Place,
        file: NewFile,
    ) -> Result<Filed, BuildersProblem>;

    async fn make_for(
        &self,
        caller: &Caller,
        request: &str,
        page: &str,
        access: Mode,
        file: NewFile,
    ) -> Result<Made, BuildersProblem>;

    async fn seen(
        &self,
        caller: &Caller,
        request: &str,
        page: &str,
        artifact: &str,
        access: Mode,
    ) -> Result<(), BuildersProblem>;

    async fn add(
        &self,
        caller: &Caller,
        request: &str,
        artifact: &str,
        over: u32,
        file: NewFile,
    ) -> Result<Added, BuildersProblem>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseRecord {
    pub release: String,
    pub digest: String,
    pub was_live: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TakenRecord {
    pub artifact: String,
    pub over: u32,
    pub release: String,
    pub digest: String,
    pub merges: Option<u32>,
}

#[async_trait]
pub trait ReleaseRecords: Send + Sync {
    async fn of(&self, page: &str) -> Result<Vec<ReleaseRecord>, BuildersProblem>;

    async fn keep(&self, page: &str, record: &ReleaseRecord) -> Result<(), BuildersProblem>;

    async fn taken(&self, page: &str, artifact: &str) -> Result<Vec<TakenRecord>, BuildersProblem>;

    async fn keep_taken(&self, page: &str, record: &TakenRecord) -> Result<(), BuildersProblem>;

    async fn forget(&self, page: &str) -> Result<(), BuildersProblem>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptRequest {
    pub ask: String,
    pub plan: String,
    pub answer: Option<String>,
}

#[async_trait]
pub trait KeptRequests: Send + Sync {
    async fn find(&self, key: &str) -> Result<Option<KeptRequest>, BuildersProblem>;

    async fn begin(&self, key: &str, ask: &str, plan: &str)
        -> Result<KeptRequest, BuildersProblem>;

    async fn finish(&self, key: &str, answer: &str) -> Result<String, BuildersProblem>;

    async fn forget(&self, key: &str) -> Result<(), BuildersProblem>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Handed {
    NoKeyNeeded,
    To(BTreeMap<String, String>),
    NotKnown,
}

#[async_trait]
pub trait KeyTurn: Send + Sync {
    async fn take_back(&self, caller: &Caller, account: &str) -> Result<(), &'static str>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Locked<'a> {
    Index,
    File { path: &'a str },
}

#[async_trait]
pub trait PageKeys: Send + Sync {
    async fn handed(&self, page: &str) -> Handed;

    async fn turn(&self, page: &str) -> Box<dyn KeyTurn>;

    async fn people_changed(&self, page: &str);

    async fn open(
        &self,
        page: &Page,
        key: &KeyRef,
        what: Locked<'_>,
        locked: Vec<u8>,
    ) -> Result<Vec<u8>, BuildersProblem>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MadeRelease {
    pub release: String,
}

#[async_trait]
pub trait ReleaseMaker: Send + Sync {
    async fn make_release(
        &self,
        caller: &Caller,
        request: &str,
        page: &str,
        artifact: &str,
        version: u32,
    ) -> Result<MadeRelease, BuildersProblem>;
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum Action {
    TakeIn {
        page: String,
        access: Mode,
        over: Option<u32>,
    },
    Copy {
        address: String,
        place: Place,
    },
    SetDraft {
        page: String,
        artifact: String,
        version: u32,
        replaces: Option<String>,
    },
    CloseDraft {
        page: String,
        release: String,
    },
    Invite {
        page: String,
        role: &'static str,
    },
    SetRole {
        page: String,
        person: String,
        change: u64,
        was: Option<&'static str>,
        role: &'static str,
    },
    RemovePerson {
        page: String,
        person: String,
        change: u64,
        was: Option<&'static str>,
    },
    RestoreSave {
        page: String,
        save: String,
        change: u64,
    },
}

impl Action {
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::TakeIn { .. } => "take-in",
            Self::Copy { .. } => "copy",
            Self::SetDraft { .. } => "set-draft",
            Self::CloseDraft { .. } => "close-draft",
            Self::Invite { .. } => "invite",
            Self::SetRole { .. } => "set-role",
            Self::RemovePerson { .. } => "remove-person",
            Self::RestoreSave { .. } => "restore-save",
        }
    }

    #[must_use]
    pub fn page(&self) -> Option<&str> {
        match self {
            Self::Copy { .. } => None,
            Self::TakeIn { page, .. }
            | Self::SetDraft { page, .. }
            | Self::CloseDraft { page, .. }
            | Self::Invite { page, .. }
            | Self::SetRole { page, .. }
            | Self::RemovePerson { page, .. }
            | Self::RestoreSave { page, .. } => Some(page),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum How {
    Made,
    Added,
    AlreadyIn,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TakenHow {
    pub release: String,
    pub how: How,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Requested,
    Done {
        result: Option<String>,
        taken: Option<TakenHow>,
        left: Option<&'static str>,
    },
    Failed {
        cause: &'static str,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditRecord {
    pub operation_id: String,
    pub request: String,
    pub caller: Caller,
    pub action: Action,
    pub outcome: Outcome,
}

#[async_trait]
pub trait BuildersAudit: Send + Sync {
    async fn record(&self, record: &AuditRecord) -> Result<(), BuildersProblem>;
}
