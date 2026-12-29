use std::{path::Path, sync::Arc};

use nessa_auth::application::ports::Clock;
use nessa_builders::{
    application::{BuildersParts, PageBuilders},
    domain::{PageHosts, PagesProblem},
    infrastructure::{DurableBuildersAudit, SqlReleaseRecords, UnixMilliseconds, WirePages},
};
use nessa_conversation::application::AgentPages;
use nessa_data::SqlStore;
use nessa_gateway_cloud::nessa_cloud::{
    builders::{ArtifactShelf, BuildersGate, PublishedReleases},
    publish::{
        Approvers, ConversationArtifacts, DurablePagesAudit, PagesForAgents, PublishingAccounts,
        SignedInAccounts,
    },
};
use nessa_gateway_cloud::{PageBuilding, SignedInBuilding};
use nessa_publish::{
    application::{AccountProblem, Ledger, Pages, SharedContent, World},
    infrastructure::SqliteLedger,
};
use nessa_sdk::sessions::PublishedFile;
use url::Url;

use super::local_auth::SystemClock;

pub(super) struct Composed {
    pub(super) pages: Arc<Pages>,
    pub(super) builders: Option<Arc<dyn PageBuilding>>,
    pub(super) agent_pages: Arc<dyn AgentPages>,
}

pub(super) struct Inputs<'a> {
    pub(super) directory: &'a Path,
    pub(super) accounts: Arc<SignedInAccounts>,
    pub(super) pages_url: Url,
    pub(super) artifacts: Arc<nessa_chat_artifacts::ChatArtifacts>,
    pub(super) approvers: Approvers,
    pub(super) builders_store: Option<SqlStore>,
}

pub(super) fn compose(
    inputs: Inputs<'_>,
    shared: impl FnOnce(Arc<dyn Ledger>) -> Arc<dyn SharedContent>,
) -> Option<Composed> {
    let Inputs {
        directory,
        accounts,
        pages_url,
        artifacts,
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
    let gate = Arc::new(BuildersGate::default());
    let accounts = Arc::new(PublishingAccounts::new(accounts, gate.clone()));
    let pages = Arc::new(Pages::new(World {
        accounts: accounts.clone(),
        artifacts: Arc::new(ConversationArtifacts::new(artifacts.clone())),
        shared: shared(ledger.clone()),
        ledger,
        audit: Arc::new(DurablePagesAudit::new(
            directory.join("audit").join("pages"),
            Arc::new(SystemClock),
        )),
    }));
    let agent_pages: Arc<dyn AgentPages> = Arc::new(PagesForAgents::new(
        pages.clone(),
        approvers,
        pages_url.clone(),
    ));
    let builders = builders_store.map(|store| {
        let records = Arc::new(SqlReleaseRecords::new(store));
        let now: UnixMilliseconds = Arc::new(|| SystemClock.unix_milliseconds());
        let nobodys = Arc::new(pages.signed_in_as(Err(AccountProblem::NotConnected)));
        let builders = Arc::new(PageBuilders::new(BuildersParts {
            pages: Arc::new(WirePages::of(Err(PagesProblem::NotConnected))),
            shelf: Arc::new(ArtifactShelf::new(
                artifacts.clone(),
                nobodys.clone(),
                now.clone(),
            )),
            records: records.clone(),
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
            conversations: artifacts,
            now,
        });
        building
    });
    Some(Composed {
        pages,
        builders,
        agent_pages,
    })
}
