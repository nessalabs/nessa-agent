use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_key::application::SignedIn;
use nessa_artifacts::application::ArtifactStore;
use nessa_cloud_contract::{PageKind, PageReach, PageRole};
use nessa_docs::domain::{Author, AuthorKind, Caller, DocId, PersonId};
use nessa_publish::{application::Ledger, domain::PageRecord};
use nessa_sdk::application::agent_execution::sessions::ArtifactId;
use nessa_shared_docs::application::{
    NotKnown, Shared, SharedApp, SharedDoc, SharedNow, SharedPages,
};
use nessa_shared_docs::domain::PageLock;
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
        let (page, was_public) = (record.page.clone(), record.was_public);
        let lock = match record.reach {
            PageReach::Public => PageLock::Open,
            PageReach::Link => PageLock::LinkKey,
            PageReach::Private => PageLock::RoomKey,
        };
        if record.kind == PageKind::App {
            return Ok(Some(Shared::App(SharedApp {
                page,
                lock,
                was_public,
            })));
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
            lock,
            was_public,
        })))
    }
}

#[async_trait]
impl SharedPages for LedgerPages {
    async fn shared(&self) -> Result<SharedNow, NotKnown> {
        let looked = self.signed_in.pass().await.map_err(|_| NotKnown)?;
        let Some(pass) = looked else {
            let is_leaving = self.signed_in.is_ending();
            return if is_leaving {
                Err(NotKnown)
            } else {
                Ok(SharedNow::default())
            };
        };
        let records = self.ledger.pages(&pass.session().account).await;
        let records = records.map_err(|_| NotKnown)?;
        let mut now = SharedNow::default();
        for record in records {
            if record.role != PageRole::Owner {
                continue;
            }
            match self.content(&record).await? {
                Some(shared) => now.carried.push(shared),
                None if record.reach != PageReach::Public => {
                    now.private_without_content.push(record.page);
                }
                None => {}
            }
        }
        Ok(now)
    }

    fn changes(&self) -> watch::Receiver<()> {
        self.ledger.changes()
    }
}
