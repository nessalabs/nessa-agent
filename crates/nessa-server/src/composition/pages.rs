use std::{path::Path, sync::Arc};

use nessa_attachments::application::HeldReads;
use nessa_conversation::application::ConversationService;
use nessa_gateway::nessa_cloud::{
    application::NessaCloudConnections,
    publish::{
        AccountPageKeys, Approvers, ConversationArtifacts, DurablePagesAudit, PagesForAgents,
        SignedInAccounts, SystemRandomness, TimerPauses,
    },
};
use nessa_gateway::product::AccountKeyRoutes;
use nessa_publish::{
    application::{AppsStay, NobodyElse, Pages, World},
    infrastructure::SqliteLedger,
};
use url::Url;

use super::local_auth::SystemClock;

pub(super) fn compose(
    directory: &Path,
    connections: Arc<NessaCloudConnections>,
    account_key: Option<&AccountKeyRoutes>,
    pages_url: Url,
    conversations: Arc<ConversationService>,
    files: HeldReads,
    approvers: Approvers,
) -> Option<Arc<Pages>> {
    let folder = directory.join("pages");
    if let Err(error) = nessa_local_storage::create_directory(&folder) {
        tracing::error!(%error, "publishing is off this run: its folder could not be made");
        return None;
    }
    let ledger = match SqliteLedger::open(&folder.join("pages.sqlite3")) {
        Ok(ledger) => ledger,
        Err(error) => {
            tracing::error!(
                ?error,
                "publishing is off this run: its records could not be opened"
            );
            return None;
        }
    };
    let accounts = match SignedInAccounts::new(connections, pages_url.clone()) {
        Ok(accounts) => accounts,
        Err(_) => {
            tracing::error!("publishing is off this run: its HTTP client could not be built");
            return None;
        }
    };
    let pages = Arc::new(Pages::new(World {
        accounts: Arc::new(accounts),
        artifacts: Arc::new(ConversationArtifacts::new(conversations.clone(), files)),
        keys: Arc::new(AccountPageKeys::new(
            account_key.map(|routes| routes.keeper.clone()),
        )),
        builders: Arc::new(NobodyElse),
        shared: Arc::new(AppsStay),
        ledger: Arc::new(ledger),
        audit: Arc::new(DurablePagesAudit::new(
            directory.join("audit").join("pages"),
            Arc::new(SystemClock),
        )),
        pauses: Arc::new(TimerPauses),
        entropy: Arc::new(SystemRandomness),
    }));
    conversations.bind_agent_pages(Arc::new(PagesForAgents::new(
        pages.clone(),
        approvers,
        pages_url,
    )));
    Some(pages)
}
