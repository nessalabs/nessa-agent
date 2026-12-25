use std::sync::Arc;

use async_trait::async_trait;
use nessa_cloud_contract::{
    AnyoneMay, ChangePageOptionsRequest, ChangePageReachRequest, CreatePageRequest,
    DeletePageRequest, KeyRef, LivePage, LiveSettingsRequest, PageKind, PageLink, PageOptions,
    PageReach, PageRole, PageStanding, PageVisits, Release, ReleaseSummaryPage, ReplaceLinkRequest,
    StartReleaseRequest, SwitchPageRequest, TakeDownPageRequest,
};
use nessa_cloud_sealing::ArtifactSecret;
use serde::{Deserialize, Serialize};

use crate::domain::{
    Making, Page, PageProblem, PageRecord, PageSlot, ReleaseNote, RequestRecord, ServiceProblem,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listed {
    pub items: Vec<Page>,
    pub next: Option<String>,
}

#[async_trait]
pub trait PagesService: Send + Sync {
    async fn create_page(&self, request: &CreatePageRequest) -> Result<Page, ServiceProblem>;

    async fn list_pages(&self, after: Option<&str>) -> Result<Listed, ServiceProblem>;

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

    async fn change_page_reach(
        &self,
        page: &str,
        request: &ChangePageReachRequest,
    ) -> Result<Page, ServiceProblem>;

    async fn page_link(&self, page: &str) -> Result<PageLink, ServiceProblem>;

    async fn replace_link(
        &self,
        page: &str,
        request: &ReplaceLinkRequest,
    ) -> Result<PageLink, ServiceProblem>;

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
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub id: String,
    pub username: Option<String>,
    pub needs_username: bool,
    pub badge: bool,
}

#[derive(Clone)]
pub struct Session {
    pub account: Account,
    pub pages: Arc<dyn PagesService>,
    pub builders: Arc<dyn Builders>,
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

    async fn shared_key_for_room(
        &self,
        caller: &Caller,
        account: &str,
        owner: &str,
        room: &str,
    ) -> Result<KeySecret, KeyProblem>;

    async fn key_for_link(
        &self,
        caller: &Caller,
        account: &str,
        page: &str,
        revision: u64,
    ) -> Result<KeySecret, KeyProblem>;

    async fn key_in_link(
        &self,
        caller: &Caller,
        account: &str,
        owner: &str,
        page: &str,
        key: &KeyRef,
    ) -> Result<KeySecret, KeyProblem>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Builder {
    pub person: String,
    pub role: PageRole,
    pub account: String,
    pub name: Option<String>,
}

#[async_trait]
pub trait Builders: Send + Sync {
    async fn everyone(&self, page: &str) -> Vec<Builder>;

    async fn has_what_is_live(
        &self,
        caller: &Caller,
        page: &Page,
        artifact: &str,
        version: u32,
    ) -> Result<bool, PageProblem>;

    async fn release_has_what_is_live(
        &self,
        page: &Page,
        release: &str,
    ) -> Result<bool, PageProblem>;

    async fn version_with(
        &self,
        caller: &Caller,
        page: &str,
        artifact: &str,
        release: &str,
    ) -> Result<Option<u32>, PageProblem>;

    async fn made(&self, page: &str, release: &str, digest: &str) -> Result<(), LedgerUnavailable>;

    async fn page_is_gone(&self, page: &str) -> Result<(), LedgerUnavailable>;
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

    async fn give_page_to(
        &self,
        account: &str,
        page: &str,
        artifact: &str,
    ) -> Result<(), LedgerUnavailable>;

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
        access: Option<PageReach>,
        opened: Option<Opened>,
    },
    Restore {
        release: String,
    },
    SetAccess {
        access: PageReach,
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
    ReplaceLink,
    TakeDown,
    Delete,
    TakeIn {
        artifact: String,
        access: PageReach,
    },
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
    pub reach: PageReach,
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
