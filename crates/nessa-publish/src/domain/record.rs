use nessa_cloud_contract::{Mode, PageKind, PageReach, PageRole};
use nessa_publish_core::{Request, Switch};

use super::{content_of, Access, Page};

pub type SwitchCall = Switch<String, String>;
pub type Asked = Request<String, String>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Making {
    pub request: String,
    pub kind: PageKind,
    pub access: Access,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moving {
    pub access: Access,
    pub revision: u64,
}

impl Moving {
    pub fn made(&self, page: &Page, username: Option<&str>) -> bool {
        page.revision == self.revision + 1 && self.access.is_of(page, username)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageRecord {
    pub page: String,
    pub artifact: String,
    pub owner: String,
    pub kind: PageKind,
    pub reach: PageReach,
    pub name: Option<String>,
    pub was_public: bool,
    pub moving: Option<Moving>,
    pub chosen_by: String,
    pub role: PageRole,
}

impl PageRecord {
    #[must_use]
    pub const fn content(&self) -> Mode {
        content_of(self.reach)
    }

    pub fn as_found(self, page: &Page, username: Option<&str>) -> Option<Self> {
        match self.moving.clone() {
            Some(moving) if moving.made(page, username) => Some(self.moved_to(&moving.access)),
            _ if self.reach == page.reach => Some(self),
            _ => None,
        }
    }

    pub fn chosen_by(self, request: &str) -> Self {
        Self {
            chosen_by: request.to_owned(),
            ..self
        }
    }

    pub fn moved_to(self, access: &Access) -> Self {
        let reach = access.reach();
        Self {
            reach,
            name: access.name(),
            was_public: self.was_public || reach == PageReach::Public,
            moving: None,
            ..self
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PageSlot {
    Empty,
    Making(Making),
    Page(PageRecord),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseNote {
    pub release: String,
    pub artifact: String,
    pub version: u32,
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
