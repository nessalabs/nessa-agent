use nessa_cloud_contract::{NewPageReach, PageReach};

pub use nessa_cloud_contract::PageRecord as Page;

use super::is_named;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Access {
    Public { name: String },
    Link,
    Private,
}

impl Access {
    #[must_use]
    pub const fn reach(&self) -> PageReach {
        match self {
            Self::Public { .. } => PageReach::Public,
            Self::Link => PageReach::Link,
            Self::Private => PageReach::Private,
        }
    }

    #[must_use]
    pub fn name(&self) -> Option<String> {
        match self {
            Self::Public { name } => Some(name.clone()),
            Self::Link | Self::Private => None,
        }
    }

    #[must_use]
    pub const fn opens(&self) -> bool {
        !matches!(self, Self::Private)
    }

    #[must_use]
    pub fn before_it_opens(&self) -> Self {
        match self {
            Self::Public { .. } => self.clone(),
            Self::Link | Self::Private => Self::Private,
        }
    }

    #[must_use]
    pub fn is_of(&self, page: &Page, username: Option<&str>) -> bool {
        page.reach == self.reach()
            && self
                .name()
                .is_none_or(|name| is_named(&page.url, &name, username))
    }
}

impl From<&Access> for NewPageReach {
    fn from(access: &Access) -> Self {
        match access {
            Access::Public { name } => Self::Public { name: name.clone() },
            Access::Link => Self::Link,
            Access::Private => Self::Private,
        }
    }
}
