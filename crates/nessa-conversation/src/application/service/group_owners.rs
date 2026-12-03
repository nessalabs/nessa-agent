//! Work a group owns. A person reaches their own work and the work of every
//! group in their closure, read from the auth registry each time it is asked
//! and never kept here. Whether a row may be shown or acted on is still
//! Cedar's, which reads the closure again for every question.
//!
//! Work moves between owners with `owner.transfer`: the caller must be in
//! the owner it leaves and the owner it goes to, both asked of the policy.
//! A channel moves with every conversation in it; a conversation moves alone
//! only from a default channel, to the new owner's.
//!
//! ```text
//! list ──▶ reached_owners(caller) ──▶ [person, closure groups…] (read now)
//!      ──▶ one listing per owner ──▶ merged ──▶ Cedar per row
//! transfer(channel) ──▶ owner_moves held ──▶ Cedar on both owners
//!      ──▶ channel row moves ──▶ each conversation in it: usage ledgered,
//!      then moved ──▶ owner_moves released
//! create in a channel ──▶ row written ──▶ owner_moves held ──▶ channel
//!      owner read again ──▶ moved after it if the channel moved meanwhile
//! ```
use super::{ChannelError, ConversationCaller, ConversationError, ConversationService};
use crate::application::{AccessAction, AccessResource, OwnerTransfer};
use crate::domain::{Channel, ChannelId, Conversation};
use nessa_auth::application::{group_admin::GroupClosureReader, ports::AccessError};
use nessa_auth::domain::{AppNamespace, Owner, OwnerRef};
use nessa_protocol::conversation::domain::ConversationId;
use std::sync::Arc;

/// What `owner.transfer` moves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransferredWork {
    Conversation(ConversationId),
    Channel(ChannelId),
}

/// What a transfer did: the owner the work left, and how many
/// conversations moved with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnerTransferred {
    pub from: Owner,
    pub to: Owner,
    pub conversations: usize,
}

/// Work another store keeps under a channel's project for its owner, which
/// does not move with the channel (issues and their source).
pub trait ChannelWork: Send + Sync {
    /// Whether `owner` keeps any work under `channel`'s project now.
    ///
    /// # Errors
    /// `Unavailable` when the store cannot answer.
    fn holds(&self, owner: &Owner, channel: &ChannelId) -> Result<bool, ConversationError>;
}

impl ConversationService {
    /// Bind the stores that keep work under a channel's project. A channel
    /// whose project holds any is not transferred. A second bind is ignored.
    pub fn bind_channel_work(&self, work: Vec<Arc<dyn ChannelWork>>) {
        let _ = self.inner.channel_work.set(work);
    }

    /// Held while work under a channel's project is written in another
    /// store: no owner moves until it is dropped. Take it after any call
    /// that may make a conversation, never around one.
    pub async fn owners_steady(&self) -> tokio::sync::OwnedRwLockReadGuard<()> {
        self.inner.owner_moves.clone().read_owned().await
    }

    /// Bind the one read of group membership. Unbound, a person reaches only
    /// their own work. A second bind is ignored.
    pub fn bind_group_closure(&self, groups: Arc<dyn GroupClosureReader>) {
        let _ = self.inner.group_closure.set(groups);
    }

    /// The catalogues a list of `caller`'s reads: `first`, then each group's
    /// in their closure now.
    ///
    /// # Errors
    /// `Unavailable` when the registry could not be read.
    pub fn reached_catalogues(
        &self,
        caller: &ConversationCaller,
        first: Owner,
    ) -> Result<Vec<Owner>, ConversationError> {
        self.reached_owners(caller, first)
    }

    /// `first`, then every group in `caller`'s closure now, root first. A
    /// caller with no membership, or a disabled one, is in no group.
    ///
    /// # Errors
    /// `Unavailable` when the registry could not be read.
    pub(super) fn reached_owners(
        &self,
        caller: &ConversationCaller,
        first: Owner,
    ) -> Result<Vec<Owner>, ConversationError> {
        let mut owners = vec![first];
        let Some(groups) = self.inner.group_closure.get() else {
            return Ok(owners);
        };
        match groups.closure(&caller.organization_id, &caller.principal_id) {
            Ok(closure) => {
                owners.extend(closure.groups.into_iter().map(|group| {
                    Owner::new(caller.organization_id.clone(), OwnerRef::Group(group))
                }))
            }
            Err(AccessError::Denied | AccessError::InactiveMembership) => {}
            Err(_) => return Err(ConversationError::Unavailable),
        }
        Ok(owners)
    }

    /// Give `work` to `to`. The caller must be in the owner it leaves and in
    /// `to`, in one organization. Usage a conversation has settled is
    /// ledgered to the owner it leaves before it moves. Repeating a transfer
    /// that was cut short finishes it.
    ///
    /// # Errors
    /// `Forbidden` when the policy refuses either side or there is no such
    /// work, `InvalidInput` for a conversation in a stored channel (move the
    /// channel) or a person's default-channel coordinator, `RequestConflict` when the work changed owner meanwhile.
    pub async fn transfer_owner(
        &self,
        caller: &ConversationCaller,
        work: &TransferredWork,
        to: Owner,
    ) -> Result<OwnerTransferred, ChannelError> {
        let _admission = self.admit().await.map_err(|_| ChannelError::Unavailable)?;
        let _moving = self.inner.owner_moves.write().await;
        caller.actor().map_err(|_| ChannelError::InvalidInput)?;
        if to.organization() != &caller.organization_id {
            return Err(ChannelError::Forbidden);
        }
        match work {
            TransferredWork::Conversation(id) => {
                let record = self
                    .inner
                    .metadata
                    .load(id)
                    .await?
                    .filter(|record| record.organization() == &caller.organization_id)
                    .ok_or(ChannelError::Forbidden)?;
                if let Some(store) = self.channel_store() {
                    if store.channel_of(id).await?.is_some()
                        || store.default_coordinator_of(id).await?.is_some()
                    {
                        return Err(ChannelError::InvalidInput);
                    }
                }
                self.admit_channel(
                    caller,
                    AccessAction::OwnerTransfer,
                    AccessResource::Conversation {
                        owner: record.owner(),
                        app_namespace: record.app_namespace(),
                        deleted: record.deletion().is_some(),
                        created_by: None,
                        asked_of: None,
                    },
                )?;
                self.admit_channel(
                    caller,
                    AccessAction::OwnerTransfer,
                    AccessResource::Catalogue {
                        owner: &to,
                        app_namespace: record.app_namespace(),
                    },
                )?;
                let from = record.owner().clone();
                let moved = usize::from(self.move_conversation(caller, &record, &to).await?);
                Ok(OwnerTransferred {
                    from,
                    to,
                    conversations: moved,
                })
            }
            TransferredWork::Channel(id) => {
                let store = self
                    .channel_store()
                    .cloned()
                    .ok_or(ChannelError::NotConfigured)?;
                let channel = store
                    .get(id)
                    .await?
                    .filter(|channel| channel.owner().organization() == &caller.organization_id)
                    .ok_or(ChannelError::Forbidden)?;
                let from = channel.owner().clone();
                self.admit_channel(
                    caller,
                    AccessAction::OwnerTransfer,
                    AccessResource::Channel { owner: &from },
                )?;
                if from != to {
                    self.admit_channel(
                        caller,
                        AccessAction::OwnerTransfer,
                        AccessResource::Catalogue {
                            owner: &to,
                            app_namespace: &AppNamespace::DEFAULT,
                        },
                    )?;
                    for work in self.inner.channel_work.get().into_iter().flatten() {
                        if work.holds(&from, id)? {
                            return Err(ChannelError::HoldsIssues);
                        }
                    }
                    let transfer = OwnerTransfer {
                        from: from.clone(),
                        to: to.clone(),
                        initiator: caller.principal_id.clone(),
                        surface: caller.surface_id.clone(),
                        action: caller.action_id.clone(),
                        at_ms: self.inner.clock.unix_milliseconds(),
                    };
                    if !store.transfer(id, &transfer).await? {
                        return Err(ChannelError::RequestConflict);
                    }
                }
                // After the channel row, under `owner_moves`: a conversation
                // made in it meanwhile is either seen here or follows the
                // new owner itself once this move is done
                // (`follow_channel_owner`).
                let mut moved = 0;
                for conversation in store.conversations_in(id).await? {
                    let Some(record) = self.inner.metadata.load(&conversation).await? else {
                        continue;
                    };
                    if record.owner() != &to
                        && record.deletion().is_none()
                        && self.move_conversation(caller, &record, &to).await?
                    {
                        moved += 1;
                    }
                }
                Ok(OwnerTransferred {
                    from,
                    to,
                    conversations: moved,
                })
            }
        }
    }

    /// A conversation just made in `channel` under the owner the channel
    /// had when it was read, moved to the owner the channel has now if a
    /// transfer moved the channel in between.
    pub(super) async fn follow_channel_owner(
        &self,
        caller: &ConversationCaller,
        record: Conversation,
        channel: Option<&Channel>,
    ) -> Result<Conversation, ConversationError> {
        let (Some(channel), Some(store)) = (channel, self.channel_store()) else {
            return Ok(record);
        };
        let _moving = self.inner.owner_moves.write().await;
        let Some(now) = store.get(channel.id()).await? else {
            return Ok(record);
        };
        if now.owner() == record.owner() {
            return Ok(record);
        }
        self.move_conversation(caller, &record, now.owner()).await?;
        self.inner
            .metadata
            .load(record.id())
            .await?
            .ok_or(ConversationError::Metadata)
    }

    /// Ledger what `record` has settled to the owner it has, then move it.
    async fn move_conversation(
        &self,
        caller: &ConversationCaller,
        record: &Conversation,
        to: &Owner,
    ) -> Result<bool, ConversationError> {
        self.record_settled_usage(record.id(), None).await?;
        self.inner
            .metadata
            .transfer(
                record.id(),
                &OwnerTransfer {
                    from: record.owner().clone(),
                    to: to.clone(),
                    initiator: caller.principal_id.clone(),
                    surface: caller.surface_id.clone(),
                    action: caller.action_id.clone(),
                    at_ms: self.inner.clock.unix_milliseconds(),
                },
            )
            .await
    }

    /// Whether `id` is no longer a live conversation of `owner`'s: never
    /// saved, deleted, or moved to another owner. Asked by sweeps that act
    /// for an owner, which for a group is nobody's person.
    ///
    /// # Errors
    /// When the record cannot be read.
    pub async fn left_owner(
        &self,
        id: &ConversationId,
        owner: &Owner,
    ) -> Result<bool, ConversationError> {
        let _admission = self.admit().await?;
        Ok(self
            .inner
            .metadata
            .load(id)
            .await?
            .is_none_or(|record| record.deletion().is_some() || record.owner() != owner))
    }

    /// `id`'s maker, acting through `surface` under `action`: whom work
    /// relayed into a conversation is sent as when no request is in hand.
    /// That is the owner of a person's conversation and the person who made
    /// a group's. `None` when it is not saved.
    ///
    /// # Errors
    /// When the record cannot be read.
    pub async fn maker_of(
        &self,
        id: &ConversationId,
        surface: &str,
        action: &str,
    ) -> Result<Option<ConversationCaller>, ConversationError> {
        match self.inner.metadata.load(id).await? {
            Some(record) => ConversationCaller::owner_of(&record, surface, action).map(Some),
            None => Ok(None),
        }
    }
}
