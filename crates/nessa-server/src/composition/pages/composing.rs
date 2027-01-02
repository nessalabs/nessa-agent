use std::{path::Path, sync::Arc};

use nessa_account_sign_in::application::SignedIn;
use nessa_auth::application::ports::Clock;
use nessa_builders::{
    application::{BuildersParts, PageBuilders},
    domain::{PageHosts, PagesProblem},
    infrastructure::{SqlBuildersAudit, SqlReleaseRecords, UnixMilliseconds, WirePages},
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
    infrastructure::open_ledger_and_audit,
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
    let now: UnixMilliseconds = Arc::new(|| SystemClock.unix_milliseconds());
    let (ledger, pages_audit) = open_ledger_and_audit(
        stores.pages,
        directory,
        now.clone(),
        nessa_local_storage::create_directory,
        || {
            Arc::new(DurablePagesAudit::new(
                directory.join("audit").join("pages"),
                Arc::new(SystemClock),
            ))
        },
    )?;
    let gate = Arc::new(BuildersGate::default());
    let publishes = accounts.clone();
    let accounts = Arc::new(PublishingAccounts::new(accounts, gate.clone()));
    let pages = Arc::new(Pages::new(World {
        accounts: accounts.clone(),
        artifacts: Arc::new(ConversationArtifacts::new(artifacts.clone())),
        shared: shared(ledger.clone()),
        ledger: ledger.clone(),
        audit: pages_audit,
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
        let records = Arc::new(SqlReleaseRecords::new(store.clone()));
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
            audit: Arc::new(
                SqlBuildersAudit::new(store, now.clone())
                    .with_retained_dir(directory.join("audit").join("page-builders")),
            ),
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
