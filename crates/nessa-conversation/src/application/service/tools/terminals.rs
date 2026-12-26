//! Where a terminal the person opens runs (issue #1398, ADR 1417,
//! `docs/design/terminals.md`, "Where it runs"). A request names a channel
//! (⌘J) or a conversation (Run), never a folder or a host: each gateway
//! serves native local terminals (`Here`) for channels and conversations on
//! its own machine; remote machines run their own `nessa-server` gateway.
use super::super::{load_conversation, ConversationCaller, ConversationError, ConversationService};
use crate::application::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    RequestShape,
};
use crate::domain::ChannelId;
use nessa_agent_domain::agent_execution::leases::EnvironmentRef;
use nessa_auth::application::app_credential::is_app_principal;
use nessa_auth::domain::Owner;
use nessa_conversation_core::ConversationId;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

/// What a terminal is asked to start from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TerminalOrigin {
    /// ⌘J in a channel: the channel's folder, where its main agent runs.
    /// `None` is the default channel.
    Channel(Option<ChannelId>),
    /// Run in a conversation: where that conversation's agent works.
    Conversation(ConversationId),
}

/// Where a terminal runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TerminalPlace {
    /// This gateway's machine, in `folder`: every agent runs here, and
    /// another machine runs a gateway of its own (ADR 1417).
    Here { folder: PathBuf },
}

/// Where each open conversation's agent works now, as its opening found it.
#[derive(Default)]
pub(in crate::application::service) struct AgentWorkplaces(
    Mutex<HashMap<ConversationId, TerminalPlace>>,
);

impl AgentWorkplaces {
    fn note(&self, id: &ConversationId, place: TerminalPlace) {
        if let Ok(mut places) = self.0.lock() {
            places.insert(id.clone(), place);
        }
    }

    pub(in crate::application::service) fn get(
        &self,
        id: &ConversationId,
    ) -> Option<TerminalPlace> {
        self.0
            .lock()
            .ok()
            .and_then(|places| places.get(id).cloned())
    }
}

/// Where a conversation's agent works, as far as this gateway can say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConversationFolder {
    Folder(PathBuf),
    /// An earlier build placed it on another machine.
    Elsewhere,
    /// It has no folder here.
    Missing,
}

impl ConversationService {
    /// Where `id`'s agent works: nowhere here when an earlier build placed
    /// it elsewhere, else where its opening found it, else its channel's
    /// folder (the gateway's workspace for the default channel). Admits
    /// nothing.
    pub async fn conversation_folder(
        &self,
        id: &ConversationId,
    ) -> Result<ConversationFolder, ConversationError> {
        if self.inner.environment.elsewhere(id).await? {
            return Ok(ConversationFolder::Elsewhere);
        }
        if let Some(placed) = self.placed_thread(id)? {
            return Ok(ConversationFolder::Folder(placed.folder));
        }
        if let Some(folder) = self.own_folder(id)? {
            return Ok(ConversationFolder::Folder(folder));
        }
        if let Some(TerminalPlace::Here { folder }) = self.inner.tools.workplaces.get(id) {
            return Ok(ConversationFolder::Folder(folder));
        }
        let channel = self.channel_id_of(id).await?;
        let folder = match channel.filter(|channel| !channel.is_default()) {
            None => self.inner.workspace.as_ref().map(PathBuf::from),
            Some(channel) => self.channel_folder(&channel).await?,
        };
        Ok(folder.map_or(ConversationFolder::Missing, ConversationFolder::Folder))
    }

    /// Remember where `id`'s agent works, as its opening found it.
    pub(in crate::application::service) fn note_workplace(
        &self,
        id: &ConversationId,
        environment: &EnvironmentRef,
        workspace: Option<&String>,
    ) {
        if let Some(place) = workplace_for(environment, workspace) {
            self.inner.tools.workplaces.note(id, place);
        }
    }

    /// Where a terminal `caller` asks for from `origin` runs.
    ///
    /// Cedar `terminal.use` decides: a person, on their own catalogue for a
    /// channel's terminal (which must also be a channel they may use), or on
    /// a conversation of theirs for Run. A terminal runs as the owner, in the
    /// owner's folder.
    ///
    /// # Errors
    /// `NotFound` when the policy refuses or the conversation is not the
    /// caller's; `ChannelNotFound` when the channel is not; `Unavailable`
    /// when there is no folder to start in; `EnvironmentNotConfigured` for a
    /// conversation an earlier build placed on another machine.
    pub async fn terminal_place(
        &self,
        caller: &ConversationCaller,
        origin: &TerminalOrigin,
    ) -> Result<TerminalPlace, ConversationError> {
        match origin {
            TerminalOrigin::Channel(channel) => {
                let owner = self.writing_app(caller)?.map_or_else(
                    || caller.owner(),
                    |app| Owner::person(caller.organization_id.clone(), app.acts_for),
                );
                self.admit_terminal(
                    caller,
                    AccessResource::Catalogue {
                        owner: &owner,
                        app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
                    },
                )?;
                self.channel_terminal_place(caller, channel.as_ref()).await
            }
            TerminalOrigin::Conversation(id) => {
                let record = load_conversation(self.inner.metadata.as_ref(), id)
                    .await?
                    .ok_or(ConversationError::NotFound)?;
                // Cedar decides on the conversation's own facts.
                self.admit_terminal(caller, AccessResource::of(&record))?;
                // An earlier build placed it on another machine, whose files
                // its commands were meant for: it runs nothing here, the
                // same as a send to it (ADR 1417).
                if self.inner.environment.elsewhere(id).await? {
                    return Err(ConversationError::EnvironmentNotConfigured);
                }
                self.inner.environment.has_not_moved(id).await?;
                if let Some(folder) = self.own_folder(id)? {
                    return Ok(TerminalPlace::Here { folder });
                }
                if let Some(place) = self.inner.tools.workplaces.get(id) {
                    return Ok(place);
                }
                // Not open now: where its agent would work, by its channel.
                let channel = self.channel_id_of(id).await?;
                self.channel_terminal_place(caller, channel.as_ref()).await
            }
        }
    }

    async fn channel_terminal_place(
        &self,
        caller: &ConversationCaller,
        channel: Option<&ChannelId>,
    ) -> Result<TerminalPlace, ConversationError> {
        match channel.filter(|id| !id.is_default()) {
            None => self
                .inner
                .workspace
                .as_ref()
                .map(|folder| TerminalPlace::Here {
                    folder: PathBuf::from(folder),
                })
                .ok_or(ConversationError::Unavailable),
            Some(id) => {
                let action = if is_app_principal(&caller.principal_id) {
                    AccessAction::TerminalUse
                } else {
                    AccessAction::ChannelUse
                };
                let channel = self.channel_for_action(caller, id, action).await?;
                Ok(TerminalPlace::Here {
                    folder: channel.folder().path.as_path().to_path_buf(),
                })
            }
        }
    }

    /// Use the conversation owner's existing run permission for access to
    /// services started by its attached harness. An idle record cannot
    /// create a new agent just by asking to preview its port.
    pub async fn preview_group(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
    ) -> Result<tokio::sync::watch::Receiver<u32>, ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.admit_terminal(caller, AccessResource::of(&record))?;
        self.live_now(id, caller)
            .await?
            .and_then(|live| live.agent.state().program_group())
            .ok_or(ConversationError::Unavailable)
    }

    fn admit_terminal(
        &self,
        caller: &ConversationCaller,
        resource: AccessResource<'_>,
    ) -> Result<(), ConversationError> {
        let ask = AccessAsk {
            subject: AccessSubject::Person {
                organization: &caller.organization_id,
                principal: &caller.principal_id,
                app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
            },
            action: AccessAction::TerminalUse,
            resource,
            held: None,
            request: RequestShape::default(),
            target: None,
        };
        match self.inner.access_policy.evaluate(&ask) {
            AccessDecision::Allow { .. } => Ok(()),
            AccessDecision::Deny(AccessDenial::Unavailable) => Err(ConversationError::Unavailable),
            AccessDecision::Deny(_) => Err(ConversationError::NotFound),
        }
    }
}

/// Where an agent opened in `environment` with `workspace` works: here,
/// in its folder. `None` with no folder, or for a lease an earlier build
/// placed elsewhere, which never opens now.
fn workplace_for(
    environment: &EnvironmentRef,
    workspace: Option<&String>,
) -> Option<TerminalPlace> {
    match (environment, workspace) {
        (EnvironmentRef::Here, Some(folder)) => Some(TerminalPlace::Here {
            folder: PathBuf::from(folder),
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_workplace_is_here_in_its_folder() {
        let folder = "/tmp/project".to_owned();
        assert_eq!(
            workplace_for(&EnvironmentRef::Here, Some(&folder)),
            Some(TerminalPlace::Here {
                folder: PathBuf::from("/tmp/project"),
            })
        );
        assert_eq!(workplace_for(&EnvironmentRef::Here, None), None);
        assert_eq!(workplace_for(&EnvironmentRef::Boat, Some(&folder)), None);
    }
}
