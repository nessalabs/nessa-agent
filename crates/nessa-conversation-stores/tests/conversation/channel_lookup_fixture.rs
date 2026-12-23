//! Faulty channel lookup ports for cross-boundary identity and refusal tests.
use crate::{
    application::{ChannelStore, ConversationFuture, PlaceWrite},
    domain::{Channel, ChannelId, ChannelPlace, ChannelTwin, DefaultCoordinator, PlaceBox},
};
use nessa_auth::application::owner_moves::OwnerMoving;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_protocol::conversation::domain::ConversationId;
use std::collections::HashMap;

pub struct ChannelLookup {
    pub channel: Box<Channel>,
}
impl ChannelStore for ChannelLookup {
    fn channel_of(&self, _: &ConversationId) -> ConversationFuture<'_, Option<ChannelId>> {
        Box::pin(async { Ok(None) })
    }
    fn get(&self, _: &ChannelId) -> ConversationFuture<'_, Option<Channel>> {
        Box::pin(async { Ok(Some(self.channel.as_ref().clone())) })
    }
    fn create(&self, _: Channel) -> ConversationFuture<'_, Channel> {
        panic!("lookup fixture cannot write")
    }
    fn by_request(
        &self,
        _: &nessa_auth::domain::Owner,
        _: &str,
    ) -> ConversationFuture<'_, Option<Channel>> {
        panic!("lookup fixture cannot list")
    }
    fn list(&self, _: &nessa_auth::domain::Owner) -> ConversationFuture<'_, Vec<Channel>> {
        panic!("lookup fixture cannot list")
    }
    fn place(&self, _: &ConversationId, _: &ChannelId) -> ConversationFuture<'_, ()> {
        panic!("lookup fixture cannot place")
    }
    fn channels_of(
        &self,
        _: Vec<ConversationId>,
    ) -> ConversationFuture<'_, HashMap<ConversationId, ChannelId>> {
        panic!("lookup fixture cannot list")
    }
    fn forget(&self, _: &ConversationId) -> ConversationFuture<'_, ()> {
        panic!("lookup fixture cannot delete")
    }
    fn remove(&self, _: &ChannelId) -> ConversationFuture<'_, bool> {
        panic!("lookup fixture cannot delete")
    }
    fn set_coordinator_on(
        &self,
        _: &ChannelId,
        _: bool,
    ) -> ConversationFuture<'_, Option<Channel>> {
        panic!("lookup fixture cannot write")
    }
    fn set_defaults(
        &self,
        _: &ChannelId,
        _: nessa_types::agents::AgentId,
        _: nessa_protocol::conversation::domain::ConversationModelId,
    ) -> ConversationFuture<'_, Option<Channel>> {
        panic!("lookup fixture cannot write")
    }
    fn default_coordinator(
        &self,
        _: &OrganizationId,
        _: &PrincipalId,
    ) -> ConversationFuture<'_, DefaultCoordinator> {
        panic!("lookup fixture cannot write")
    }
    fn set_default_coordinator_on(
        &self,
        _: &OrganizationId,
        _: &PrincipalId,
        _: bool,
    ) -> ConversationFuture<'_, DefaultCoordinator> {
        panic!("lookup fixture cannot write")
    }
    fn default_coordinator_of(
        &self,
        _: &ConversationId,
    ) -> ConversationFuture<'_, Option<(OrganizationId, PrincipalId)>> {
        Box::pin(async { Ok(None) })
    }
    fn channel_place(
        &self,
        _: &nessa_auth::domain::Owner,
        _: &ChannelId,
    ) -> ConversationFuture<'_, ChannelPlace> {
        Box::pin(async { Ok(ChannelPlace::here()) })
    }
    fn channel_places(
        &self,
        _: &nessa_auth::domain::Owner,
    ) -> ConversationFuture<'_, HashMap<ChannelId, ChannelPlace>> {
        panic!("lookup fixture cannot list")
    }
    fn set_channel_place(
        &self,
        _: &nessa_auth::domain::Owner,
        _: &ChannelId,
        _: u64,
        _: Option<ChannelTwin>,
    ) -> ConversationFuture<'_, PlaceWrite> {
        panic!("lookup fixture cannot write")
    }
    fn is_home_box(&self, _: &PlaceBox) -> ConversationFuture<'_, bool> {
        Box::pin(async { Ok(false) })
    }
    fn transfer(
        &self,
        _: &ChannelId,
        _: &crate::application::OwnerTransfer,
        _: &OwnerMoving,
    ) -> ConversationFuture<'_, bool> {
        Box::pin(async { Ok(false) })
    }
    fn conversations_in(&self, _: &ChannelId) -> ConversationFuture<'_, Vec<ConversationId>> {
        Box::pin(async { Ok(Vec::new()) })
    }
}
