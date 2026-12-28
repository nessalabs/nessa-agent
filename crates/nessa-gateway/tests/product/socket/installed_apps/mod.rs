use super::*;
use nessa_gateway_work::installed_apps::{
    catalogue_fits, listing_fits, CedarAppVersionPolicy, SqliteAppStore,
};
use nessa_installed_apps::application::{AppStore, InstalledApps};

#[path = "support.rs"]
mod support;
pub(super) use support::with_apps_area;
use support::{connected, dispatch, owner, payload, read_back, sent, with, Kept, Window};

#[path = "admission/mod.rs"]
mod admission;
#[path = "catalogue.rs"]
mod catalogue;
#[path = "credentials.rs"]
mod credentials;
#[path = "install.rs"]
mod install;
