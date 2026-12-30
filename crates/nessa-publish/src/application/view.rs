use nessa_cloud_contract::{LivePage, PageRole};

use super::Follows;
use crate::domain::{Page, PageRecord};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageView {
    pub page: Page,
    pub live: Option<LivePage>,
    pub record: Option<PageRecord>,
    pub title: Option<String>,
    pub url: String,
    pub link: Option<String>,
    pub artifact_version: Option<u32>,
    pub draft: Option<DraftView>,
    pub badge: bool,
    pub access_fixed: bool,
    pub follows: Option<Follows>,
    pub role: PageRole,
    pub seen: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftView {
    pub release: String,
    pub url: String,
    pub made_here: Option<(String, u32)>,
    pub by: Option<String>,
    pub at_ms: u64,
    pub has_live: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageList {
    pub pages: Vec<PageView>,
    pub next: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseView {
    pub release: String,
    pub artifact_version: Option<u32>,
    pub note: Option<String>,
    pub by: Option<String>,
    pub at_ms: u64,
    pub last_live_at_ms: Option<u64>,
    pub live: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseList {
    pub releases: Vec<ReleaseView>,
    pub next: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisitDay {
    pub start_ms: u64,
    pub opens: u64,
}
