use std::sync::Arc;

use async_trait::async_trait;
use nessa_gateway::product::{ProductRouteState, WhoseLibrary};
use nessa_gateway_frame::{Caller, Routes};
use nessa_gateway_work::folders::{FoldersArea, Library, LibraryDoor, ServiceLibrary};
use nessa_gateway_work::github::{Github, GithubArea, GithubVaultAccess};
use nessa_gateway_work::mcp_servers::{McpServersArea, SignIns, StoredServers};
use nessa_gateway_work::records::RecordsArea;
use nessa_github_access::GithubAccess;
use nessa_product_values::SharedRefusal;

pub(super) fn work(product: &ProductRouteState, github: Option<Github>) -> Routes {
    let folders = FoldersArea {
        door: Arc::new(OwnLibrary(WhoseLibrary::new(product.clone()))),
        library: product
            .conversation
            .service
            .clone()
            .map(|service| Arc::new(ServiceLibrary(service)) as Arc<dyn Library>),
    };
    let servers = McpServersArea {
        servers: product
            .mcp
            .settings
            .clone()
            .map(|settings| settings as Arc<dyn StoredServers>),
        sign_ins: product
            .mcp
            .authorization
            .clone()
            .map(|owner| Arc::new(owner) as Arc<dyn SignIns>),
    };
    let github = GithubArea {
        github,
        vault: product.accounts.vault.as_ref().map(|routes| {
            Arc::new(GithubVaultAccess(routes.vault.clone())) as Arc<dyn GithubAccess>
        }),
        clock: product.clock.clone(),
    };
    let records = RecordsArea {
        apps: product.accounts.apps.clone(),
    };
    folders
        .routes()
        .join(servers.routes())
        .join(github.routes())
        .join(records.routes())
}

struct OwnLibrary(WhoseLibrary);

#[async_trait]
impl LibraryDoor for OwnLibrary {
    async fn open(&self, caller: &Caller) -> Result<(), SharedRefusal> {
        self.0.open(caller.session()).await
    }
}
