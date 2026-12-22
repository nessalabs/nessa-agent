use std::sync::Arc;

use nessa_account_key::application::KeyReaders;
use nessa_artifacts::application::ArtifactStore;
use nessa_docs::{application::LiveDocs, infrastructure::YrsMerge};
use nessa_gateway::nessa_cloud::shared_docs::{
    LedgerPages, PagesContent, SharedDocParts, SharedDocuments,
};
use nessa_publish::application::Ledger;
use nessa_shared_docs::application::LocalNames;

use super::account_key::AccountKey;

pub(super) struct Inputs {
    pub(super) account: AccountKey,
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
        access: account.access,
        account_keys: account.keys,
        signed_in: account.signed_in,
        docs,
        merge: Arc::new(YrsMerge),
        pages: Arc::new(pages.clone()),
        names,
        entropy: account.entropy,
        program,
    });
    let documents = match documents {
        Ok(documents) => documents,
        Err(problem) => {
            tracing::error!(
                ?problem,
                "shared documents are off this run: their client could not be built"
            );
            return None;
        }
    };
    let readers: Arc<dyn KeyReaders> = documents.key_readers.clone();
    account.readers.bind(&readers);
    Some(Arc::new(PagesContent { documents, pages }))
}
