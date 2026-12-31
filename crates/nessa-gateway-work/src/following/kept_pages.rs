use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use nessa_artifacts::application::KeptPage;
use nessa_auth_ports::application::session::AuthenticatedSession;
use nessa_chat_artifacts::ChatArtifacts;
use nessa_chat_ports::{ChatCaller, ChatPortError};
use nessa_contract_work::methods::names::KEPT_PAGES_FOLLOW;
use nessa_contract_work::shapes::{KeptPage as ShownPage, KeptPagesFollowed};
use nessa_conversation::application::ConversationCaller;
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Woken};
use nessa_gateway_frame::follows::Admitted;
use nessa_gateway_frame::FollowCheck;
use nessa_product_values::SharedRefusal;
use tokio::sync::watch;

use super::artifact::{closed_to_not_read, ArtifactFollowDoor};

const GATHERS: Duration = Duration::from_millis(50);

pub struct KeptPagesCheck(pub Arc<dyn ArtifactFollowDoor>);

#[async_trait]
impl FollowCheck for KeptPagesCheck {
    type Proof = ();

    async fn check(&self, session: &AuthenticatedSession) -> Result<(), NotRead> {
        let open = self.0.without_a_chat(session).await;
        open.map_err(closed_to_not_read)
    }
}

pub struct KeptPages {
    artifacts: Arc<ChatArtifacts>,
    changes: watch::Receiver<u64>,
}

impl KeptPages {
    pub fn new(artifacts: Arc<ChatArtifacts>) -> Option<Self> {
        let changes = artifacts.artifact_store()?.changes();
        Some(Self { artifacts, changes })
    }
}

fn shown(page: KeptPage) -> ShownPage {
    ShownPage {
        artifact_id: page.artifact.to_string(),
        version: page.version.into(),
        title: page.title,
        digest: page.file.digest().to_string(),
        size: page.file.size(),
    }
}

fn not_read(why: &ChatPortError) -> NotRead {
    match why {
        ChatPortError::MethodUnavailable => NotRead::Refused(SharedRefusal::NotSupported.into()),
        _ => NotRead::Again(Some(SharedRefusal::Unavailable.into())),
    }
}

#[async_trait]
impl Followed for KeptPages {
    type Caller = Admitted<()>;
    type Change = KeptPagesFollowed;

    async fn changed(&mut self) -> Woken {
        match self.changes.changed().await {
            Ok(()) => Woken::Changed,
            Err(_) => Woken::Closed,
        }
    }

    async fn read(
        &mut self,
        caller: &Admitted<()>,
        _: Option<&Place>,
    ) -> Result<Read<KeptPagesFollowed>, NotRead> {
        let who = ConversationCaller::signed_in(&caller.session, KEPT_PAGES_FOLLOW.to_owned());
        let pages = self.artifacts.kept_pages(&ChatCaller::from(&who)).await;
        let pages = pages.map_err(|why| not_read(&why))?;
        Ok(Read::picture(KeptPagesFollowed {
            pages: pages.into_iter().map(shown).collect(),
        }))
    }

    fn gathers(&self) -> Duration {
        GATHERS
    }
}
