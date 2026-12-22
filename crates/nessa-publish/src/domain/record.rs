use nessa_cloud_contract::{Mode, Page, PageAccess, PageKind, PageRole};
use nessa_publish_core::{Request, Switch};

use super::is_named;

pub type SwitchCall = Switch<String, String>;
pub type Asked = Request<String, String>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Making {
    pub request: String,
    pub kind: PageKind,
    pub access: PageAccess,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moving {
    pub access: PageAccess,
    pub revision: u64,
}

impl Moving {
    pub fn made(&self, page: &Page, username: Option<&str>) -> bool {
        page.revision == self.revision + 1 && has_access(page, &self.access, username)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageRecord {
    pub page: String,
    pub artifact: String,
    pub owner: String,
    pub kind: PageKind,
    pub mode: Mode,
    pub name: Option<String>,
    pub was_public: bool,
    pub moving: Option<Moving>,
    pub chosen_by: String,
    pub role: PageRole,
}

impl PageRecord {
    pub fn as_found(self, page: &Page, username: Option<&str>) -> Option<Self> {
        match self.moving.clone() {
            Some(moving) if moving.made(page, username) => Some(self.moved_to(&moving.access)),
            _ if self.mode == page.mode => Some(self),
            _ => None,
        }
    }

    pub fn chosen_by(self, request: &str) -> Self {
        Self {
            chosen_by: request.to_owned(),
            ..self
        }
    }

    pub fn moved_to(self, access: &PageAccess) -> Self {
        let mode = mode_of(access);
        Self {
            mode,
            name: name_of(access),
            was_public: self.was_public || mode == Mode::Public,
            moving: None,
            ..self
        }
    }
}

pub fn has_access(page: &Page, access: &PageAccess, username: Option<&str>) -> bool {
    page.mode == mode_of(access)
        && name_of(access).is_none_or(|name| is_named(&page.url, &name, username))
}

pub fn mode_of(access: &PageAccess) -> Mode {
    match access {
        PageAccess::Public { .. } => Mode::Public,
        PageAccess::Private => Mode::Private,
    }
}

pub fn name_of(access: &PageAccess) -> Option<String> {
    match access {
        PageAccess::Public { name } => Some(name.clone()),
        PageAccess::Private => None,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PageSlot {
    Empty,
    Making(Making),
    Page(PageRecord),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Published {
    pub version: u32,
    pub digest: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseNote {
    pub release: String,
    pub artifact: String,
    pub made_from: Published,
    pub note: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequestRecord {
    pub account: String,
    pub input: String,
    pub state: Asked,
    pub version: Option<u32>,
    pub live_before: Option<u64>,
    pub moved: Option<u64>,
    pub again: bool,
}
