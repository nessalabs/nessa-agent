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
    application::{Ledger, NobodyElse, Pages, SharedContent, World},
    infrastructure::SqliteLedger,
};
use url::Url;

use super::local_auth::SystemClock;

pub(super) struct Inputs<'a> {
    pub(super) directory: &'a Path,
    pub(super) connections: Arc<NessaCloudConnections>,
    pub(super) account_key: Option<&'a AccountKeyRoutes>,
    pub(super) pages_url: Url,
    pub(super) conversations: Arc<ConversationService>,
    pub(super) files: HeldReads,
    pub(super) approvers: Approvers,
}

pub(super) fn compose(
    inputs: Inputs<'_>,
    shared: impl FnOnce(Arc<dyn Ledger>) -> Arc<dyn SharedContent>,
) -> Option<Arc<Pages>> {
    let Inputs {
        directory,
        connections,
        account_key,
        pages_url,
        conversations,
        files,
        approvers,
    } = inputs;
    let folder = directory.join("pages");
    if let Err(error) = nessa_local_storage::create_directory(&folder) {
        tracing::error!(%error, "publishing is off this run: its folder could not be made");
        return None;
    }
    let ledger = match SqliteLedger::open(&folder.join("pages.sqlite3")) {
        Ok(ledger) => Arc::new(ledger),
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
        shared: shared(ledger.clone()),
        ledger,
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
