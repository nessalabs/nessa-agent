use std::{path::Path, sync::Arc};

use nessa_auth::application::ports::Clock;
use nessa_builders::{
    application::{BuildersParts, PageBuilders, PageKeys},
    domain::PageHosts,
    infrastructure::{DurableBuildersAudit, SqlReleaseRecords, UnixMilliseconds, WirePages},
};
use nessa_conversation::application::ConversationService;
use nessa_gateway::nessa_cloud::{
    application::HeldConnections,
    builders::{ArtifactShelf, BuildersGate, OneSignIn, PageKeysNotReady, PublishedReleases},
    publish::{
        AccountPageKeys, Approvers, ConversationArtifacts, DurablePagesAudit, PagesForAgents,
        PublishingAccounts, SignedInAccounts, SystemRandomness, TimerPauses,
    },
};
use nessa_gateway::product::{AccountKeyRoutes, PageBuilding, SignedInBuilding};
use nessa_publish::{
    application::{AccountProblem, Ledger, Pages, SharedContent, World},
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
    pub(super) builders: Option<Arc<dyn PageBuilding>>,
}

pub(super) struct Inputs<'a> {
    pub(super) directory: &'a Path,
    pub(super) connections: HeldConnections,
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
        Ok(accounts) => accounts,
        Err(_) => {
            tracing::error!("publishing is off this run: its HTTP client could not be built");
            return None;
        }
    };
    let gate = Arc::new(BuildersGate::default());
    let accounts = Arc::new(PublishingAccounts::new(Arc::new(accounts), gate.clone()));
    let shared = shared(ledger.clone());
    let pages = Arc::new(Pages::new(World {
        accounts: accounts.clone(),
        artifacts: Arc::new(ConversationArtifacts::new(conversations.clone())),
        keys: Arc::new(AccountPageKeys::new(
            account_key.map(|routes| routes.keeper.clone()),
        )),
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
        let nobodys = Arc::new(pages.signed_in_as(Err(AccountProblem::NotConnected)));
        let builders = Arc::new(PageBuilders::new(BuildersParts {
            pages: Arc::new(WirePages::new(Arc::new(OneSignIn::nobody()))),
            shelf: Arc::new(ArtifactShelf::new(
                conversations.clone(),
                nobodys.clone(),
                now.clone(),
            )),
            records: records.clone(),
            keys: Arc::new(PageKeysNotReady),
            maker: Arc::new(PublishedReleases::new(nobodys)),
            requests: records,
            audit: Arc::new(DurableBuildersAudit::new(
                directory.join("audit").join("page-builders"),
                now.clone(),
            )),
            hosts: PageHosts::new(pages_url.clone()),
            most_file_bytes: PublishedFile::MAX_BYTES,
        }));
        gate.bind(&builders);
        let building: Arc<dyn PageBuilding> = Arc::new(SignedInBuilding {
            accounts,
            pages: pages.clone(),
            builders,
            keys: shared.keys,
            conversations,
            now,
        });
        building
    });
    Some(Composed { pages, builders })
}
