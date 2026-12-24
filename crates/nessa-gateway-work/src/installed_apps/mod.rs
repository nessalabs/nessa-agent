mod audit;
mod changes;
mod conversations;
mod held;
mod installs;
mod packages;
mod refusals;
mod store;
mod trusted;
mod wire;

use std::sync::Arc;

use nessa_contract_work::limits::{
    MAX_APP_CREDENTIAL_REQUEST_ID_BYTES as LONGEST_CREDENTIAL_REQUEST,
    MAX_APP_REQUEST_ID_BYTES as LONGEST_REQUEST,
};
use nessa_contract_work::methods::{
    PluginsBeginTransfer, PluginsCreateStarter, PluginsGetCatalogPackage, PluginsGetPackage,
    PluginsGetPermissions, PluginsInstall, PluginsIssueCredential, PluginsList, PluginsListCatalog,
    PluginsReadTransfer, PluginsReview, PluginsRevokeCredentials, PluginsSetPermission,
    PluginsSetPinned, PluginsSetSourceBlocked, PluginsSetVersionApproved, PluginsStopSessions,
    PluginsUninstall, PluginsUpdate, PluginsWriteTransfer,
};
use nessa_gateway_frame::{Refused, Routes};
use nessa_installed_apps::application::{AppConversations, InstalledApps};
use nessa_product_values::SharedRefusal;
use nessa_types::app_identity::ExtensionAppId;

pub use audit::DurableAppsAudit;
pub use conversations::{
    ProjectDefaults, ServiceAppConversations, ServiceProjects, StartProjects, StartsWith,
};
pub use held::HeldTransfers;
pub use nessa_app_package::CedarAppVersionPolicy;
pub use store::SqliteAppStore;
pub use trusted::{MayBeTrusted, ServiceTrustedApps, TrustedApps, TrustedAppsArea};
pub use wire::{catalogue_fits, listing_fits};

use refusals::Told;

#[derive(Clone)]
pub struct AppChats {
    pub conversations: Arc<dyn AppConversations>,
    pub projects: Arc<dyn StartProjects>,
}

pub struct InstalledAppsArea {
    pub apps: Option<Arc<InstalledApps>>,
    pub chats: Option<AppChats>,
    pub transfers: HeldTransfers,
}

impl InstalledAppsArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<PluginsCreateStarter, _>(&area)
            .on::<PluginsReview, _>(&area)
            .on::<PluginsGetPackage, _>(&area)
            .on::<PluginsListCatalog, _>(&area)
            .on::<PluginsGetCatalogPackage, _>(&area)
            .on::<PluginsBeginTransfer, _>(&area)
            .on::<PluginsWriteTransfer, _>(&area)
            .on::<PluginsReadTransfer, _>(&area)
            .on::<PluginsList, _>(&area)
            .on::<PluginsInstall, _>(&area)
            .on::<PluginsUpdate, _>(&area)
            .on::<PluginsUninstall, _>(&area)
            .on::<PluginsSetVersionApproved, _>(&area)
            .on::<PluginsSetSourceBlocked, _>(&area)
            .on::<PluginsSetPinned, _>(&area)
            .on::<PluginsGetPermissions, _>(&area)
            .on::<PluginsSetPermission, _>(&area)
            .on::<PluginsIssueCredential, _>(&area)
            .on::<PluginsRevokeCredentials, _>(&area)
            .on::<PluginsStopSessions, _>(&area)
    }

    fn apps<E: Told>(&self) -> Result<&InstalledApps, Refused<E>> {
        self.apps
            .as_deref()
            .ok_or(Refused::Because(E::NOT_CONFIGURED))
    }

    fn conversations(&self) -> Option<&dyn AppConversations> {
        self.chats
            .as_ref()
            .map(|chats| chats.conversations.as_ref())
    }

    fn sets_up(&self) -> bool {
        self.chats.is_some()
    }
}

fn malformed<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

fn named<E>(app: &str) -> Result<ExtensionAppId, Refused<E>> {
    ExtensionAppId::new(app).map_err(|_| malformed())
}

fn is_digest(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn asked<E>(request: &str, most: usize) -> Result<(), Refused<E>> {
    if (1..=most).contains(&request.len()) {
        Ok(())
    } else {
        Err(malformed())
    }
}
