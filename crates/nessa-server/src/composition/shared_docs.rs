use std::sync::Arc;

use nessa_artifacts::application::ArtifactStore;
use nessa_docs::application::LiveDocs;
use nessa_gateway_cloud::nessa_cloud::shared_docs::{
    LedgerPages, PagesContent, SharedDocParts, SharedDocuments,
};
use nessa_publish::application::Ledger;
use nessa_shared_docs::application::LocalNames;

use super::cloud_account::CloudAccount;

pub(super) struct Inputs {
    pub(super) account: CloudAccount,
    pub(super) docs: Arc<LiveDocs>,
    pub(super) names: Arc<dyn LocalNames>,
    pub(super) artifacts: ArtifactStore,
}

pub(super) fn start(inputs: Inputs, ledger: Arc<dyn Ledger>) -> Option<Arc<PagesContent>> {
    let Inputs {
        account,
        docs,
        names,
        artifacts,
    } = inputs;
    let program = match std::env::current_exe() {
        Ok(program) => program,
        Err(error) => {
            tracing::error!(%error, "shared documents are off this run: this program was not found");
            return None;
        }
    };
    let pages = LedgerPages {
        signed_in: account.signed_in.clone(),
        ledger,
        artifacts,
    };
    let documents = SharedDocuments::start(SharedDocParts {
        calls: account.calls,
        signed_in: account.signed_in,
        docs,
        pages: Arc::new(pages.clone()),
        names,
        entropy: account.entropy,
        program,
    });
    Some(Arc::new(PagesContent { documents, pages }))
}
