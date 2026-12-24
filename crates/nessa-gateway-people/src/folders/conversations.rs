use async_trait::async_trait;
use nessa_conversation::application::{
    ConversationService, DirectoryChange, DirectoryTarget, FolderGrantError,
};
use nessa_conversation::domain::{DirectoryCapability, DirectoryConstraint, DirectorySubject};

use super::{FolderAsk, FolderGrants};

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
