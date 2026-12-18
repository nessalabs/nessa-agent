use super::channels::{ChannelError, CopyRefusal, FolderPack, SeedChunk, SeedState};
use super::{ConversationCaller, ConversationError, ConversationService};
use crate::application::{AccessAction, AccessResource};
use crate::domain::{ChannelId, ChannelPath};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

fn copy_key(caller: &ConversationCaller, id: &ChannelId) -> String {
    let mut digest = Sha256::new();
    digest.update(b"nessa.channel.copy\0");
    for part in [
        caller.organization_id.as_str(),
        caller.principal_id.as_str(),
        id.as_str(),
    ] {
        digest.update((part.len() as u64).to_be_bytes());
        digest.update(part.as_bytes());
    }
    format!("{:x}", digest.finalize())
}

impl ConversationService {
    async fn copied_folder(
        &self,
        caller: &ConversationCaller,
        id: &ChannelId,
    ) -> Result<(ChannelPath, bool), ChannelError> {
        if id.is_default() {
            self.admit_channel(
                caller,
                AccessAction::ChannelSettings,
                AccessResource::Channel {
                    id: None,
                    owner: &caller.owner(),
                },
            )?;
            let folder = self
                .inner
                .workspace
                .as_ref()
                .ok_or(ChannelError::NotConfigured)?;
            let path =
                ChannelPath::new(PathBuf::from(folder)).map_err(|_| ChannelError::NotConfigured)?;
            return Ok((path, false));
        }
        self.channel_store().ok_or(ChannelError::Forbidden)?;
        let found = match self
            .channel_for_action(caller, id, AccessAction::ChannelSettings)
            .await
        {
            Ok(found) => found,
            Err(ConversationError::Unavailable) => return Err(ChannelError::Unavailable),
            Err(ConversationError::ChannelNotFound) => return Err(ChannelError::Forbidden),
            Err(error) => return Err(error.into()),
        };
        let twin = found.twin_of().is_some() && found.folder().made;
        Ok((found.folder().path.clone(), twin))
    }

    fn copy_folders(&self) -> Result<std::sync::Arc<dyn super::ChannelFolders>, ChannelError> {
        self.channel_folders().ok_or(ChannelError::NotConfigured)
    }

    pub async fn pack_channel_folder(
        &self,
        caller: &ConversationCaller,
        id: &ChannelId,
    ) -> Result<FolderPack, ChannelError> {
        let _admission = self.admit().await.map_err(|_| ChannelError::Unavailable)?;
        let (folder, _) = self.copied_folder(caller, id).await?;
        let folders = self.copy_folders()?;
        let key = copy_key(caller, id);
        tokio::task::spawn_blocking(move || folders.pack(&key, &folder))
            .await
            .map_err(|_| ChannelError::Unavailable)?
            .map_err(ChannelError::Copy)
    }

    pub async fn read_channel_pack(
        &self,
        caller: &ConversationCaller,
        id: &ChannelId,
        digest: String,
        offset: u64,
    ) -> Result<Vec<u8>, ChannelError> {
        let _admission = self.admit().await.map_err(|_| ChannelError::Unavailable)?;
        self.copied_folder(caller, id).await?;
        let folders = self.copy_folders()?;
        let key = copy_key(caller, id);
        tokio::task::spawn_blocking(move || folders.read_pack(&key, &digest, offset))
            .await
            .map_err(|_| ChannelError::Unavailable)?
            .map_err(ChannelError::Copy)
    }

    pub async fn seed_channel_folder(
        &self,
        caller: &ConversationCaller,
        id: &ChannelId,
        chunk: SeedChunk,
    ) -> Result<SeedState, ChannelError> {
        let _admission = self.admit().await.map_err(|_| ChannelError::Unavailable)?;
        let (folder, twin) = self.copied_folder(caller, id).await?;
        if !twin {
            return Err(ChannelError::InvalidInput);
        }
        let folders = self.copy_folders()?;
        let key = copy_key(caller, id);
        let _one_at_a_time = self.inner.channel_switches.lock().await;
        tokio::task::spawn_blocking(move || folders.receive(&key, &folder, &chunk))
            .await
            .map_err(|_| ChannelError::Unavailable)?
            .map_err(|refusal| match refusal {
                CopyRefusal::Invalid => ChannelError::InvalidInput,
                other => ChannelError::Copy(other),
            })
    }

    pub async fn channel_icon<T, F>(
        &self,
        caller: &ConversationCaller,
        id: &ChannelId,
        fit: F,
    ) -> Result<Option<T>, ChannelError>
    where
        T: Send + 'static,
        F: Fn(Vec<u8>) -> Option<T> + Send + 'static,
    {
        let _admission = self.admit().await.map_err(|_| ChannelError::Unavailable)?;
        let roots = self.icon_roots(caller, id).await?;
        let folders = self.copy_folders()?;
        tokio::task::spawn_blocking(move || {
            let mut found = Vec::new();
            for (index, root) in roots.iter().enumerate().take(crate::domain::MAX_ICON_ROOTS) {
                found.extend(folders.icon_candidates(index, root));
            }
            let mut ranked: Vec<_> = found
                .iter()
                .filter_map(|candidate| {
                    crate::domain::rank_icon(candidate).map(|_| candidate.clone())
                })
                .collect();
            for _ in 0..crate::domain::MAX_ICON_TRIES {
                let Some(best) = crate::domain::choose_icon(&ranked).cloned() else {
                    break;
                };
                let root = roots.get(best.root)?;
                if let Some(fitted) = folders.read_icon(root, &best.relative).and_then(&fit) {
                    return Some(fitted);
                }
                ranked.retain(|candidate| candidate != &best);
            }
            None
        })
        .await
        .map_err(|_| ChannelError::Unavailable)
    }

    async fn icon_roots(
        &self,
        caller: &ConversationCaller,
        id: &ChannelId,
    ) -> Result<Vec<ChannelPath>, ChannelError> {
        if id.is_default() {
            self.admit_channel(
                caller,
                AccessAction::ChannelUse,
                AccessResource::Channel {
                    id: None,
                    owner: &caller.owner(),
                },
            )?;
            let folder = self
                .inner
                .workspace
                .as_ref()
                .ok_or(ChannelError::NotConfigured)?;
            let path =
                ChannelPath::new(PathBuf::from(folder)).map_err(|_| ChannelError::NotConfigured)?;
            return Ok(vec![path]);
        }
        self.channel_store().ok_or(ChannelError::Forbidden)?;
        let found = match self
            .channel_for_action(caller, id, AccessAction::ChannelUse)
            .await
        {
            Ok(found) => found,
            Err(ConversationError::Unavailable) => return Err(ChannelError::Unavailable),
            Err(ConversationError::ChannelNotFound) => return Err(ChannelError::Forbidden),
            Err(error) => return Err(error.into()),
        };
        let mut roots = vec![found.folder().path.clone()];
        roots.extend(found.resources().paths().iter().cloned());
        Ok(roots)
    }
}
