use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use nessa_cloud_contract::{
    AnyoneMay, ChangePageModeRequest, ChangePageOptionsRequest, CreatePageRequest,
    DeletePageRequest, KeyRef, LivePage, LiveSettingsRequest, MemberPage, Mode, Page, PageKind,
    PageOptions, PagePage, PageStanding, PageVisits, Release, ReleaseSummaryPage,
    StartReleaseRequest, SwitchPageRequest, TakeDownPageRequest,
};
use nessa_cloud_sealing::ArtifactSecret;

use crate::domain::{
    Making, PageProblem, PageRecord, PageSlot, ReleaseNote, RequestRecord, ServiceProblem,
};

#[async_trait]
pub trait PagesService: Send + Sync {
    async fn create_page(&self, request: &CreatePageRequest) -> Result<Page, ServiceProblem>;

    async fn list_pages(&self, after: Option<&str>) -> Result<PagePage, ServiceProblem>;

    async fn read_page(&self, page: &str) -> Result<Page, ServiceProblem>;

    async fn switch_page(
        &self,
        page: &str,
        request: &SwitchPageRequest,
    ) -> Result<Page, ServiceProblem>;

    async fn take_down_page(
        &self,
        page: &str,
        request: &TakeDownPageRequest,
    ) -> Result<Page, ServiceProblem>;

    async fn change_page_mode(
        &self,
        page: &str,
        request: &ChangePageModeRequest,
    ) -> Result<Page, ServiceProblem>;

    async fn change_page_options(
        &self,
        page: &str,
        request: &ChangePageOptionsRequest,
    ) -> Result<Page, ServiceProblem>;

    async fn delete_page(
        &self,
        page: &str,
        request: &DeletePageRequest,
    ) -> Result<(), ServiceProblem>;

    async fn start_release(
        &self,
        page: &str,
        request: &StartReleaseRequest,
    ) -> Result<Release, ServiceProblem>;

    async fn upload_file(
        &self,
        page: &str,
        release: &str,
        digest: &str,
        bytes: &[u8],
    ) -> Result<(), ServiceProblem>;

    async fn list_releases(
        &self,
        page: &str,
        after: Option<&str>,
    ) -> Result<ReleaseSummaryPage, ServiceProblem>;

    async fn visits(&self, page: &str) -> Result<PageVisits, ServiceProblem>;

    async fn live_page(&self, page: &str) -> Result<LivePage, ServiceProblem>;

    async fn change_live_settings(
        &self,
        page: &str,
        request: &LiveSettingsRequest,
    ) -> Result<LivePage, ServiceProblem>;

    async fn list_members(
        &self,
        page: &str,
        after: Option<&str>,
    ) -> Result<MemberPage, ServiceProblem>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub id: String,
    pub username: Option<String>,
    pub badge: bool,
}

#[derive(Clone)]
pub struct Session {
    pub account: Account,
    pub pages: Arc<dyn PagesService>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountProblem {
    Locked,
    NotConnected,
    Unavailable,
}

impl From<AccountProblem> for PageProblem {
    fn from(problem: AccountProblem) -> Self {
        match problem {
            AccountProblem::Locked => Self::Locked,
            AccountProblem::NotConnected => Self::NotConnected,
            AccountProblem::Unavailable => Self::StorageUnavailable,
        }
    }
}

#[async_trait]
pub trait Accounts: Send + Sync {
    async fn session(&self) -> Result<Session, AccountProblem>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactVersion {
    pub title: String,
    pub media_type: String,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArtifactProblem {
    NotFound,
    Unavailable,
}

impl From<ArtifactProblem> for PageProblem {
    fn from(problem: ArtifactProblem) -> Self {
        match problem {
            ArtifactProblem::NotFound => Self::ArtifactNotFound,
            ArtifactProblem::Unavailable => Self::StorageUnavailable,
        }
    }
}

#[async_trait]
pub trait ArtifactVersions: Send + Sync {
    async fn version(
        &self,
        caller: &Caller,
        artifact: &str,
        version: u32,
    ) -> Result<ArtifactVersion, ArtifactProblem>;

    async fn title(
        &self,
        caller: &Caller,
        artifact: &str,
    ) -> Result<Option<String>, ArtifactProblem>;
}

#[derive(Clone, Debug)]
pub struct KeySecret {
    pub key: KeyRef,
    pub secret: ArtifactSecret,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyProblem {
    Missing,
    Locked,
    NotConnected,
    StorageUnavailable,
    AuditUnavailable,
    Unavailable,
}

impl From<KeyProblem> for PageProblem {
    fn from(problem: KeyProblem) -> Self {
        match problem {
            KeyProblem::Missing => Self::AccountKeyMissing,
            KeyProblem::Locked => Self::Locked,
            KeyProblem::NotConnected => Self::NotConnected,
            KeyProblem::StorageUnavailable => Self::StorageUnavailable,
            KeyProblem::AuditUnavailable => Self::AuditUnavailable,
            KeyProblem::Unavailable => Self::Unavailable,
        }
    }
}

#[async_trait]
pub trait PageKeys: Send + Sync {
    async fn ready(&self, caller: &Caller, account: &str) -> Result<(), KeyProblem>;

    async fn key_for_room(
        &self,
        caller: &Caller,
        account: &str,
        room: &str,
    ) -> Result<KeySecret, KeyProblem>;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Behind {
    pub release: Option<String>,
    pub by: Option<String>,
    pub at_ms: Option<u64>,
}

#[async_trait]
pub trait Builders: Send + Sync {
    async fn has_what_is_live(
        &self,
        session: &Session,
        page: &Page,
        artifact: &str,
        version: u32,
    ) -> Result<Option<Behind>, PageProblem>;

    async fn made(&self, page: &str, release: &str, digest: &str) -> Result<(), LedgerUnavailable>;
}

pub struct NobodyElse;

#[async_trait]
impl Builders for NobodyElse {
    async fn has_what_is_live(
        &self,
        _session: &Session,
        _page: &Page,
        _artifact: &str,
        _version: u32,
    ) -> Result<Option<Behind>, PageProblem> {
        Ok(None)
    }

    async fn made(
        &self,
        _page: &str,
        _release: &str,
        _digest: &str,
    ) -> Result<(), LedgerUnavailable> {
        Ok(())
    }
}

#[async_trait]
pub trait SharedContent: Send + Sync {
    fn stays(&self, page: &Page, live: &LivePage) -> bool;

    async fn ready(&self, page: &PageRecord) -> Result<(), PageProblem>;

    async fn settle(&self, session: &Session, page: &PageRecord) -> Result<(), PageProblem>;

    fn live_changed(&self, page: &str);
}

pub struct AppsStay;

#[async_trait]
impl SharedContent for AppsStay {
    fn stays(&self, page: &Page, live: &LivePage) -> bool {
        page.kind == PageKind::App && live.has_content.unwrap_or(true)
    }

    async fn ready(&self, _page: &PageRecord) -> Result<(), PageProblem> {
        Ok(())
    }

    async fn settle(&self, _session: &Session, _page: &PageRecord) -> Result<(), PageProblem> {
        Ok(())
    }

    fn live_changed(&self, _page: &str) {}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LedgerUnavailable;

impl From<LedgerUnavailable> for PageProblem {
    fn from(_: LedgerUnavailable) -> Self {
        Self::StorageUnavailable
    }
}

#[async_trait]
pub trait Ledger: Send + Sync {
    fn changes(&self) -> tokio::sync::watch::Receiver<()>;

    async fn slot(&self, account: &str, artifact: &str) -> Result<PageSlot, LedgerUnavailable>;

    async fn page(
        &self,
        account: &str,
        page: &str,
    ) -> Result<Option<PageRecord>, LedgerUnavailable>;

    async fn pages(&self, account: &str) -> Result<Vec<PageRecord>, LedgerUnavailable>;

    async fn save_making(
        &self,
        account: &str,
        artifact: &str,
        making: &Making,
    ) -> Result<(), LedgerUnavailable>;

    async fn forget_making(
        &self,
        account: &str,
        artifact: &str,
        request: &str,
    ) -> Result<(), LedgerUnavailable>;

    async fn save_page(&self, account: &str, page: &PageRecord) -> Result<(), LedgerUnavailable>;

    async fn forget_page(&self, account: &str, page: &str) -> Result<(), LedgerUnavailable>;

    async fn request(&self, request: &str) -> Result<Option<RequestRecord>, LedgerUnavailable>;

    async fn claim(&self, request: &str, record: &RequestRecord)
        -> Result<bool, LedgerUnavailable>;

    async fn save_request(
        &self,
        request: &str,
        record: &RequestRecord,
    ) -> Result<(), LedgerUnavailable>;

    async fn releases(
        &self,
        account: &str,
        page: &str,
    ) -> Result<Vec<ReleaseNote>, LedgerUnavailable>;

    async fn save_release(
        &self,
        account: &str,
        page: &str,
        note: &ReleaseNote,
    ) -> Result<(), LedgerUnavailable>;

    async fn next_seen(&self, account: &str) -> Result<u64, LedgerUnavailable>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caller {
    pub organization: String,
    pub principal: String,
    pub credential: String,
    pub agent: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PageAct {
    Publish {
        artifact: String,
        version: u32,
        access: Option<Mode>,
        opened: Option<Opened>,
    },
    Restore {
        release: String,
    },
    SetAccess {
        access: Mode,
        name: Option<String>,
    },
    SetOptions {
        copies: bool,
        searchable: bool,
    },
    SetLive {
        together: bool,
        anyone: Option<AnyoneMay>,
    },
    TakeDown,
    Delete,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opened {
    pub name: Option<String>,
    pub copies: bool,
    pub searchable: bool,
    pub together: bool,
    pub anyone: Option<AnyoneMay>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Requested,
    Done(After),
    Failed {
        cause: &'static str,
    },
    Asked,
    Answered {
        how: CardAnswer,
        answer: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub change: u64,
    pub mode: Mode,
    pub url: String,
    pub options: PageOptions,
    pub standing: PageStanding,
    pub live: Option<FoundLive>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FoundLive {
    pub change: u64,
    pub together: bool,
    pub anyone: Option<AnyoneMay>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct After {
    pub change: Option<u64>,
    pub release: Option<String>,
}

impl After {
    pub fn of(page: &Page) -> Self {
        Self {
            change: Some(page.revision),
            release: match &page.standing {
                PageStanding::Live { release, .. } => Some(release.clone()),
                _ => None,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardAnswer {
    Allowed,
    Declined,
    Nobody,
    TurnEnded,
    MayNot,
    Unchecked,
    NotShown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditRecord {
    pub operation: String,
    pub account: String,
    pub caller: Caller,
    pub page: Option<String>,
    pub decided_on: Option<u64>,
    pub found: Option<Found>,
    pub act: PageAct,
    pub outcome: Outcome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuditUnavailable;

impl From<AuditUnavailable> for PageProblem {
    fn from(_: AuditUnavailable) -> Self {
        Self::AuditUnavailable
    }
}

#[async_trait]
pub trait PagesAudit: Send + Sync {
    async fn record(&self, record: &AuditRecord) -> Result<(), AuditUnavailable>;
}

#[async_trait]
pub trait Pauses: Send + Sync {
    async fn pause(&self, time: Duration);
}
