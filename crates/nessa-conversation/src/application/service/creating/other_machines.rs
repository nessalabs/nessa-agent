use super::super::{ConversationCaller, ConversationError, ConversationId, ConversationService};
use crate::application::{AskForPlace, PlaceRefused, PlacedThread};
use crate::domain::Channel;
use nessa_types::agents::AgentId;
use std::path::PathBuf;

impl ConversationService {
    pub(super) async fn place_on_a_machine(
        &self,
        id: &ConversationId,
        place: &str,
        channel: Option<&Channel>,
        agent: AgentId,
        caller: &ConversationCaller,
    ) -> Result<PlacedThread, ConversationError> {
        let machines = self.inner.environment.other_machines().ok_or_else(|| {
            ConversationError::PlaceRefused(PlaceRefused(
                "this Nessa has no other machines to run a thread on".into(),
            ))
        })?;
        let folder = match channel.filter(|channel| !channel.id().is_default()) {
            Some(channel) => Some(channel.folder().path.as_path().to_path_buf()),
            None => self.inner.workspace.as_ref().map(PathBuf::from),
        };
        machines
            .admit(AskForPlace {
                thread: id.clone(),
                place: place.to_owned(),
                folder,
                agent: agent.name().to_owned(),
                initiator: caller.principal_id.as_str().to_owned(),
            })
            .await
            .map_err(ConversationError::PlaceRefused)
    }

    pub(super) fn agent_to_start(
        &self,
        asked: Option<AgentId>,
        channel: Option<&Channel>,
    ) -> Result<AgentId, ConversationError> {
        let usual = || channel.map(|channel| channel.defaults().agent);
        self.inner.agents.select(asked.or_else(usual))
    }

    pub(in crate::application::service) fn own_folder(
        &self,
        id: &ConversationId,
    ) -> Result<Option<PathBuf>, ConversationError> {
        match self.inner.environment.other_machines() {
            Some(machines) => machines.own_folder(id),
            None => Ok(None),
        }
    }

    pub fn placed_thread(
        &self,
        id: &ConversationId,
    ) -> Result<Option<PlacedThread>, ConversationError> {
        match self.inner.environment.other_machines() {
            Some(machines) => machines.placed(id),
            None => Ok(None),
        }
    }
}
