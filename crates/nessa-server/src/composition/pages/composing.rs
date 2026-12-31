use std::{path::Path, sync::Arc};

use nessa_account_sign_in::application::SignedIn;
use nessa_auth::application::ports::Clock;
use nessa_builders::{
    application::{BuildersParts, PageBuilders},
    domain::{PageHosts, PagesProblem},
    infrastructure::{DurableBuildersAudit, SqlReleaseRecords, UnixMilliseconds, WirePages},
};
use nessa_conversation::application::AgentPages;
use nessa_gateway_cloud::nessa_cloud::{
    builders::{ArtifactShelf, BuildersGate, PublishedReleases},
    publish::{
        Approvers, ConversationArtifacts, DurablePagesAudit, PagesFollow, PagesForAgents,
        PublishingAccounts, SignedInAccounts,
    },
};
use nessa_gateway_cloud::{PageBuilding, SignedInBuilding};
use nessa_publish::{
    application::{AccountProblem, Ledger, Pages, SharedContent, World},
    infrastructure::{migrate_legacy_sqlite, SqlLedger, SqliteLedger},
};
use nessa_sdk::sessions::PublishedFile;
use url::Url;

use super::super::local_auth::SystemClock;
use super::{Composed, Stores};

pub(in super::super) struct Inputs<'a> {
    pub(in super::super) directory: &'a Path,
    pub(in super::super) accounts: Arc<SignedInAccounts>,
    pub(in super::super) pages_url: Url,
    pub(in super::super) artifacts: Arc<nessa_chat_artifacts::ChatArtifacts>,
    pub(in super::super) approvers: Approvers,
    pub(in super::super) stores: Stores,
    pub(in super::super) signed_in: Option<Arc<SignedIn>>,
}

pub(in super::super) fn compose(
    inputs: Inputs<'_>,
    shared: impl FnOnce(Arc<dyn Ledger>) -> Arc<dyn SharedContent>,
) -> Option<Composed> {
    let Inputs {
        directory,
        accounts,
        pages_url,
        artifacts,
        approvers,
        stores,
        signed_in,
    } = inputs;
    let legacy_path = directory.join("pages").join("pages.sqlite3");
    let ledger: Arc<dyn Ledger> = match stores.pages {
        Some((store, place)) => {
            if let Err(error) = migrate_legacy_sqlite(&store, &legacy_path, &place) {
                tracing::error!(
                    ?error,
                    path = %legacy_path.display(),
                    "publishing is off this run: existing records could not be migrated"
                );
                return None;
            }
            Arc::new(SqlLedger::new(store))
        }
        None => {
            let folder = directory.join("pages");
            if let Err(error) = nessa_local_storage::create_directory(&folder) {
                tracing::error!(%error, "publishing is off this run: its folder could not be made");
                return None;
            }
            match SqliteLedger::open(&legacy_path) {
                Ok(ledger) => Arc::new(ledger),
                Err(error) => {
                    tracing::error!(
                        ?error,
                        "publishing is off this run: its records could not be opened"
                    );
                    return None;
                }
            }
        }
    };
    let gate = Arc::new(BuildersGate::default());
    let publishes = accounts.clone();
    let accounts = Arc::new(PublishingAccounts::new(accounts, gate.clone()));
    let pages = Arc::new(Pages::new(World {
        accounts: accounts.clone(),
        artifacts: Arc::new(ConversationArtifacts::new(artifacts.clone())),
        shared: shared(ledger.clone()),
        ledger: ledger.clone(),
        audit: Arc::new(DurablePagesAudit::new(
            directory.join("audit").join("pages"),
            Arc::new(SystemClock),
        )),
    }));
    let follow = signed_in
        .zip(artifacts.artifact_store().cloned())
        .map(|(signed_in, docs)| PagesFollow {
            pages: pages.clone(),
            ledger,
            docs: Arc::new(docs),
            signed_in,
            publishes,
        });
    let agent_pages: Arc<dyn AgentPages> = Arc::new(PagesForAgents::new(
        pages.clone(),
        approvers,
        pages_url.clone(),
    ));
    let builders = stores.builders.map(|store| {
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
        follow,
    })
}
