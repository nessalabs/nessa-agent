use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_sign_in::application::SignedIn;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_artifacts::application::ArtifactStore;
use nessa_cloud_contract::{Mode, PageKind, PageReach, PageRole};
use nessa_docs::domain::{Author, AuthorKind, Caller, DocId, PersonId};
use nessa_publish::{application::Ledger, domain::PageRecord};
use nessa_shared_docs::application::{NotKnown, Shared, SharedApp, SharedDoc, SharedPages};
use tokio::sync::watch;

const SURFACE: &str = "nessa-cloud";

#[derive(Clone)]
pub struct LedgerPages {
    pub signed_in: Arc<SignedIn>,
    pub ledger: Arc<dyn Ledger>,
    pub artifacts: ArtifactStore,
}

impl LedgerPages {
    pub(super) async fn content(&self, record: &PageRecord) -> Result<Option<Shared>, NotKnown> {
        let page = record.page.clone();
        let mode = match record.reach {
            PageReach::Public => Mode::Public,
            PageReach::Link | PageReach::Private => Mode::Private,
        };
        if record.kind == PageKind::App {
            return Ok(Some(Shared::App(SharedApp { page, mode })));
        }
        let Some(id) = ArtifactId::read(&record.artifact) else {
            return Ok(None);
        };
        let artifact = self.artifacts.artifact(id).await.map_err(|error| {
            tracing::warn!(page = %record.page, %error, "a shared document's owner is not known");
            NotKnown
        })?;
        let Some(artifact) = artifact else {
            return Ok(None);
        };
        Ok(Some(Shared::Doc(SharedDoc {
            page,
            doc: DocId::new(record.artifact.clone()),
            owner: Caller {
                author: Author {
                    kind: AuthorKind::Person,
                    person: PersonId::new(record.owner.clone()),
                    surface: SURFACE.to_owned(),
                },
                organization: artifact.owner.owner.organization().clone(),
                app: artifact.owner.app,
            },
            mode,
        })))
    }
}

#[async_trait]
impl SharedPages for LedgerPages {
    async fn shared(&self) -> Result<Vec<Shared>, NotKnown> {
        let looked = self.signed_in.pass().await.map_err(|_| NotKnown)?;
        let Some(pass) = looked else {
            let is_leaving = self.signed_in.is_ending();
            return if is_leaving {
                Err(NotKnown)
            } else {
                Ok(Vec::new())
            };
        };
        let records = self.ledger.pages(&pass.session().account).await;
        let records = records.map_err(|_| NotKnown)?;
        let mut now = Vec::new();
        for record in records {
            if record.role == PageRole::Owner {
                now.extend(self.content(&record).await?);
            }
        }
        Ok(now)
    }

    fn changes(&self) -> watch::Receiver<()> {
        self.ledger.changes()
    }
}
