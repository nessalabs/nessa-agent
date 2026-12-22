use std::{path::Path, sync::Arc};

use nessa_auth::application::ports::Clock;
use nessa_builders::{
    application::{BuildersParts, PageBuilders, PageKeys},
    domain::PageHosts,
    infrastructure::{DurableBuildersAudit, SqlReleaseRecords, UnixMilliseconds, WirePages},
};
use nessa_conversation::application::ConversationService;
use nessa_gateway::nessa_cloud::{
    application::NessaCloudConnections,
    builders::{ArtifactShelf, BuildersGate, PublishedReleases, SignedInWire},
    publish::{
        AccountPageKeys, Approvers, ConversationArtifacts, DurablePagesAudit, PagesForAgents,
        SignedInAccounts, SystemRandomness, TimerPauses,
    },
};
use nessa_gateway::product::{AccountKeyRoutes, PageBuilderRoutes, PublishedViews};
use nessa_publish::{
    application::{Ledger, Pages, SharedContent, World},
    infrastructure::SqliteLedger,
};
use nessa_sdk::application::agent_execution::sessions::PublishedFile;
use nessa_sql::SqlStore;
use url::Url;

use super::local_auth::SystemClock;

pub(super) struct Shared {
    pub(super) content: Arc<dyn SharedContent>,
    pub(super) keys: Arc<dyn PageKeys>,
}

pub(super) struct Composed {
    pub(super) pages: Arc<Pages>,
    pub(super) builders: Option<Arc<PageBuilderRoutes>>,
}

pub(super) struct Inputs<'a> {
    pub(super) directory: &'a Path,
    pub(super) connections: Arc<NessaCloudConnections>,
    pub(super) account_key: Option<&'a AccountKeyRoutes>,
    pub(super) pages_url: Url,
    pub(super) conversations: Arc<ConversationService>,
    pub(super) approvers: Approvers,
    pub(super) builders_store: Option<SqlStore>,
}

pub(super) fn compose(
    inputs: Inputs<'_>,
    shared: impl FnOnce(Arc<dyn Ledger>) -> Shared,
) -> Option<Composed> {
    let Inputs {
        directory,
        connections,
        account_key,
        pages_url,
        conversations,
        approvers,
        builders_store,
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
        Ok(accounts) => Arc::new(accounts),
        Err(_) => {
            tracing::error!("publishing is off this run: its HTTP client could not be built");
            return None;
        }
    };
    let gate = Arc::new(BuildersGate::default());
    let shared = shared(ledger.clone());
    let pages = Arc::new(Pages::new(World {
        accounts: accounts.clone(),
        artifacts: Arc::new(ConversationArtifacts::new(conversations.clone())),
        keys: Arc::new(AccountPageKeys::new(
            account_key.map(|routes| routes.keeper.clone()),
        )),
        builders: gate.clone(),
        shared: shared.content,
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
        pages_url.clone(),
    )));
    let builders = builders_store.map(|store| {
        let records = Arc::new(SqlReleaseRecords::new(store));
        let now: UnixMilliseconds = Arc::new(|| SystemClock.unix_milliseconds());
        let builders = Arc::new(PageBuilders::new(BuildersParts {
            pages: Arc::new(WirePages::new(Arc::new(SignedInWire::new(accounts)))),
            shelf: Arc::new(ArtifactShelf::new(
                conversations,
                pages.clone(),
                now.clone(),
            )),
            records: records.clone(),
            keys: shared.keys,
            maker: Arc::new(PublishedReleases::new(pages.clone())),
            requests: records,
            audit: Arc::new(DurableBuildersAudit::new(
                directory.join("audit").join("page-builders"),
                now,
            )),
            hosts: PageHosts::new(pages_url.host_str().unwrap_or_default()),
            most_file_bytes: PublishedFile::MAX_BYTES,
        }));
        gate.bind(&builders);
        Arc::new(PageBuilderRoutes {
            builders,
            views: Arc::new(PublishedViews::new(pages.clone())),
        })
    });
    Some(Composed { pages, builders })
}
