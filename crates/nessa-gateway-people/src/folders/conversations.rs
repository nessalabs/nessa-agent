use async_trait::async_trait;
use nessa_conversation::application::{
    ConversationService, DirectoryChange, DirectoryTarget, FolderGrantError,
};
use nessa_conversation::domain::{DirectoryCapability, DirectoryConstraint, DirectorySubject};

use super::{FolderAsk, FolderGrants, LinkedFolders};
use nessa_conversation::{application::ConversationCaller, domain::ChannelId};
use nessa_gateway_frame::Caller;

fn change(ask: FolderAsk<'_>) -> DirectoryChange {
    DirectoryChange {
        initiator: ask.caller.principal().as_str().to_owned(),
        surface: ask.caller.credential().as_str().to_owned(),
        request: ask.request,
    }
}

fn revision(kept: i64) -> Result<u64, FolderGrantError> {
    u64::try_from(kept).map_err(|_| FolderGrantError::Unavailable)
}

#[async_trait]
impl FolderGrants for ConversationService {
    async fn share(
        &self,
        ask: FolderAsk<'_>,
        receiver: &str,
        target: DirectoryTarget,
        path: String,
        capabilities: Vec<DirectoryCapability>,
    ) -> Result<u64, FolderGrantError> {
        let paired = ask.paired;
        let change = change(ask);
        let shared = self.share_folder(receiver, path, capabilities, change, paired, target);
        revision(shared.await?)
    }

    async fn revoke(
        &self,
        ask: FolderAsk<'_>,
        receiver: &str,
        target: DirectoryTarget,
    ) -> Result<Option<u64>, FolderGrantError> {
        let paired = ask.paired;
        let revoked = self.revoke_folder(receiver, change(ask), paired, target);
        revoked.await?.map(revision).transpose()
    }

    async fn list(
        &self,
        ask: FolderAsk<'_>,
    ) -> Result<Vec<(DirectorySubject, DirectoryConstraint)>, FolderGrantError> {
        let paired = ask.paired;
        self.folder_grants(change(ask), paired).await
    }
}

const SURFACE: &str = "folders";
const LINKS: &str = "folders.link";

fn by(caller: &Caller) -> ConversationCaller {
    ConversationCaller {
        organization_id: caller.organization().clone(),
        principal_id: caller.principal().clone(),
        surface_id: SURFACE.into(),
        action_id: LINKS.into(),
        person: None,
    }
}

#[async_trait]
impl LinkedFolders for ConversationService {
    async fn link(
        &self,
        ask: FolderAsk<'_>,
        project: &ChannelId,
        path: String,
    ) -> Result<String, FolderGrantError> {
        let (caller, paired) = (by(ask.caller), ask.paired);
        let linked = self.link_folder(&caller, project, path, change(ask), paired);
        Ok(linked.await?.path)
    }

    async fn unlink(
        &self,
        ask: FolderAsk<'_>,
        project: &ChannelId,
        path: &str,
    ) -> Result<(), FolderGrantError> {
        let (caller, paired) = (by(ask.caller), ask.paired);
        let unlinked = self.unlink_folder(&caller, project, path, change(ask), paired);
        unlinked.await.map(drop)
    }

    async fn links(
        &self,
        ask: FolderAsk<'_>,
        project: &ChannelId,
    ) -> Result<Vec<String>, FolderGrantError> {
        let (caller, paired) = (by(ask.caller), ask.paired);
        let links = self.linked_folders(&caller, project, change(ask), paired);
        let links = links.await?;
        Ok(links.into_iter().map(|link| link.path).collect())
    }

    async fn answer(
        &self,
        ask: FolderAsk<'_>,
        id: &str,
        allow: bool,
    ) -> Result<(), FolderGrantError> {
        let (caller, paired) = (by(ask.caller), ask.paired);
        let answered = self.answer_folder_ask(&caller, id, allow, change(ask), paired);
        answered.await
    }
}
