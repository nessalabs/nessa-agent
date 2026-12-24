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
    AppsApproveVersion, AppsBlockSource, AppsCatalogue, AppsCatalogueRead, AppsInstall,
    AppsInstalled, AppsIssueCredential, AppsPermissions, AppsRead, AppsReview,
    AppsRevokeCredentials, AppsSetMounted, AppsSetPermission, AppsStarter, AppsStop,
    AppsTransferBegin, AppsTransferRead, AppsTransferWrite, AppsUninstall, AppsUpdate,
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
            .on::<AppsStarter, _>(&area)
            .on::<AppsReview, _>(&area)
            .on::<AppsRead, _>(&area)
            .on::<AppsCatalogue, _>(&area)
            .on::<AppsCatalogueRead, _>(&area)
            .on::<AppsTransferBegin, _>(&area)
            .on::<AppsTransferWrite, _>(&area)
            .on::<AppsTransferRead, _>(&area)
            .on::<AppsInstalled, _>(&area)
            .on::<AppsInstall, _>(&area)
            .on::<AppsUpdate, _>(&area)
            .on::<AppsUninstall, _>(&area)
            .on::<AppsApproveVersion, _>(&area)
            .on::<AppsBlockSource, _>(&area)
            .on::<AppsSetMounted, _>(&area)
            .on::<AppsPermissions, _>(&area)
            .on::<AppsSetPermission, _>(&area)
            .on::<AppsIssueCredential, _>(&area)
            .on::<AppsRevokeCredentials, _>(&area)
            .on::<AppsStop, _>(&area)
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
