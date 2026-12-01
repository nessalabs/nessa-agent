//! A project's folder, copied once into its twin on a box, carried by the
//! window (docs/state/services/desktop/workspace/project-place.md):
//!
//! ```text
//! Mac gateway: channel.folderPack ──▶ pack the root's folder (one per channel)
//!              channel.folderRead ──▶ one piece of that pack, by its digest
//! Box gateway: channel.folderSeed ──▶ stage a piece in order; the last one,
//!              when the digest holds, lands in the twin's folder, once
//! ```
//!
//! Each step is the channel owner's, as switching where the channel runs is
//! (`ChannelSettings`). Only a twin made in a folder of its own takes a copy.
use super::channels::{ChannelError, CopyRefusal, FolderPack, SeedChunk, SeedState};
use super::{ConversationCaller, ConversationError, ConversationService};
use crate::application::{AccessAction, AccessResource};
use crate::domain::{ChannelId, ChannelPath};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

/// Whose copy of which channel: the default channel is every owner's own.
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
    /// The folder of `id` as its owner `caller` may copy it, and whether it
    /// is a twin made in a folder of its own.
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
                    organization: &caller.organization_id,
                    owner: &caller.principal_id,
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

    /// Pack the folder of `id` to be copied into its twin, replacing the
    /// last pack of it.
    ///
    /// # Errors
    /// `Forbidden` for a channel the caller may not switch, `Copy(TooLarge)`
    /// when the pack would pass the most a copy may take.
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

    /// One piece of the last pack of `id`, while it is the one `digest`
    /// names.
    ///
    /// # Errors
    /// `Copy(Gone)` when the channel was packed again since, or never.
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

    /// Take one piece of a copy into the folder of the twin `id`. Pieces are
    /// taken one at a time and in order; the copy lands once.
    ///
    /// # Errors
    /// `InvalidInput` for a channel that is not a twin made in a folder of
    /// its own; `Copy(Mismatch)` when the staged bytes were not the ones
    /// named.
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
}
