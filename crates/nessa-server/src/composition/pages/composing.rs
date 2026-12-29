use std::{path::Path, sync::Arc};

use nessa_account_key::application::AccountKeeper;
use nessa_auth::application::ports::Clock;
use nessa_builders::{
    application::{BuildersParts, PageBuilders, PageKeys},
    domain::{PageHosts, PagesProblem},
    infrastructure::{DurableBuildersAudit, SqlReleaseRecords, UnixMilliseconds, WirePages},
};
use nessa_conversation::application::AgentPages;
use nessa_data::SqlStore;
use nessa_gateway_cloud::nessa_cloud::{
    account_key::infrastructure::CopiesAndPages,
    builders::{ArtifactShelf, BuildersGate, PageKeysNotReady, PublishedReleases},
    publish::{
        AccountPageKeys, Approvers, ConversationArtifacts, DurablePagesAudit, PagesForAgents,
        PublishingAccounts, SignedInAccounts, SystemRandomness,
    },
};
use nessa_gateway_cloud::{PageBuilding, SignedInBuilding};
use nessa_publish::{
    application::{AccountProblem, Ledger, Pages, SharedContent, World},
    infrastructure::SqliteLedger,
};
use nessa_sdk::sessions::PublishedFile;
use url::Url;

use super::super::local_auth::SystemClock;
use super::Composed;

pub(in super::super) struct Shared {
    pub(in super::super) content: Arc<dyn SharedContent>,
    pub(in super::super) keys: Arc<dyn PageKeys>,
}

pub(in super::super) struct Inputs<'a> {
    pub(in super::super) directory: &'a Path,
    pub(in super::super) accounts: Arc<SignedInAccounts>,
    pub(in super::super) account_key: Option<Arc<AccountKeeper>>,
    pub(in super::super) locked_things: Option<Arc<CopiesAndPages>>,
    pub(in super::super) pages_url: Url,
    pub(in super::super) artifacts: Arc<nessa_chat_artifacts::ChatArtifacts>,
    pub(in super::super) approvers: Approvers,
    pub(in super::super) builders_store: Option<SqlStore>,
}

pub(in super::super) fn compose(
    inputs: Inputs<'_>,
    shared: impl FnOnce(Arc<dyn Ledger>) -> Shared,
) -> Option<Composed> {
    let Inputs {
        directory,
        accounts,
        account_key,
        locked_things,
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
    let shared = shared(ledger.clone());
    let pages = Arc::new(Pages::new(World {
        accounts: accounts.clone(),
        artifacts: Arc::new(ConversationArtifacts::new(artifacts.clone())),
        keys: Arc::new(AccountPageKeys::new(account_key)),
        shared: shared.content,
        ledger,
        audit: Arc::new(DurablePagesAudit::new(
            directory.join("audit").join("pages"),
            Arc::new(SystemClock),
        )),
        entropy: Arc::new(SystemRandomness),
    }));
    if let Some(things) = locked_things {
        things.bind(&pages);
    }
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
