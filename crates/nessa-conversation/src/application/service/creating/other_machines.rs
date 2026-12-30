use super::super::{ConversationCaller, ConversationError, ConversationId, ConversationService};
use crate::application::{AskForBase, AskForPlace, Base, PlaceRefused, PlacedThread};
use crate::domain::Channel;
use nessa_types::agents::AgentId;
use std::path::PathBuf;

impl ConversationService {
    pub(super) async fn place_on_a_machine(
        &self,
        id: &ConversationId,
        place: &str,
        folder: Option<PathBuf>,
        agent: AgentId,
        caller: &ConversationCaller,
    ) -> Result<PlacedThread, ConversationError> {
        let machines = self.inner.environment.other_machines().ok_or_else(|| {
            ConversationError::PlaceRefused(PlaceRefused(
                "this Nessa has no other machines to run a thread on".into(),
            ))
        })?;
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

    pub(super) async fn start_from(
        &self,
        id: &ConversationId,
        base: Option<Base>,
        channel: Option<&Channel>,
        caller: &ConversationCaller,
    ) -> Result<(), ConversationError> {
        let Some(copies) = self.inner.environment.working_copies() else {
            return match base {
                Some(Base::ByItself) => Ok(()),
                _ => Err(ConversationError::EnvironmentNotConfigured),
            };
        };
        let is_a_task = channel
            .is_some_and(|channel| !channel.id().is_default() && channel.coordinator_id() != *id);
        let base = base.filter(|base| is_a_task || *base != Base::ByItself);
        copies
            .start(AskForBase {
                chat: id.clone(),
                folder: self.start_folder(channel),
                base,
                initiator: caller.principal_id.as_str().to_owned(),
            })
            .await
            .map_err(ConversationError::BaseRefused)
    }

    pub(super) fn has_own_copy(&self, id: &ConversationId) -> Result<bool, ConversationError> {
        match self.inner.environment.working_copies() {
            Some(copies) => copies.keeps(id),
            None => Ok(false),
        }
    }

    pub(super) fn start_folder(&self, channel: Option<&Channel>) -> Option<PathBuf> {
        match channel.filter(|channel| !channel.id().is_default()) {
            Some(channel) => Some(channel.folder().path.as_path().to_path_buf()),
            None => self.inner.workspace.as_ref().map(PathBuf::from),
        }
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
        let returned = |chat: &ConversationId| match self.inner.environment.other_machines() {
            Some(machines) => machines.own_folder(chat),
            None => Ok(None),
        };
        if let Some(folder) = returned(id)? {
            return Ok(Some(folder));
        }
        let Some(copies) = self.inner.environment.working_copies() else {
            return Ok(None);
        };
        let family = self.thread_family(id);
        match copies.folder(&family)? {
            Some(copy) => Ok(Some(returned(&family)?.unwrap_or(copy))),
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
