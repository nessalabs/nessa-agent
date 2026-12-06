use super::running::running_invocation;
use super::{load_conversation, ConversationError, ConversationService};
use crate::application::{
    AccessAction, AccessAsk, AccessDecision, AccessResource, AccessSubject, ProfileFact,
    RequestShape,
};
use crate::mcp_servers::application::{TeamSession, TeamStandIn};
use nessa_auth::domain::{OrganizationId, OwnerRef, PrincipalId};
use nessa_mcp_authorization::application::team_connectors::{
    ConnectorId, ConnectorKind, TeamConnector,
};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::domain::agent_execution::executions::{ExecutionId, Initiator};

fn stand_in(organization: &OrganizationId, connector: &TeamConnector) -> Option<TeamStandIn> {
    match &connector.kind {
        ConnectorKind::RemoteMcp { url } => Some(TeamStandIn {
            organization: organization.clone(),
            connector: connector.id.clone(),
            name: connector.name.as_str().to_owned(),
            url: url.clone(),
        }),
        ConnectorKind::GithubApp { .. } => None,
    }
}

impl ConversationService {
    /// [`Self::team_session`] for a provider open, kept on the opening
    /// agent's slot as what that open was offered. Every agent opens under the slot `resolve_opening` put in place
    /// before starting it, so the slot found here is the opening agent's.
    pub async fn team_session_opened(&self, id: &ConversationId) -> TeamSession {
        let offered = self.team_session(id).await;
        if let Some(slot) = self.inner.conversations.lock().await.get(id) {
            *slot.offered.lock().expect("offered reach") = Some(offered.clone());
        }
        offered
    }

    /// Whether `live`, idle and not already holding `execution`, was opened
    /// offered other servers than `id`'s chat may reach now: its owner, its profile or the profile's
    /// connectors moved since. Such an agent is opened again before a new
    /// message, so the turn is offered what the chat reaches now.
    pub(super) async fn reach_moved(
        &self,
        id: &ConversationId,
        slot: &super::Slot,
        live: &super::LiveConversation,
        execution: &ExecutionId,
    ) -> bool {
        let offered = slot.offered.lock().expect("offered reach").clone();
        let Some(offered) = offered else {
            return false;
        };
        match self.team_session(id).await {
            TeamSession::Unknown => return false,
            now if now == offered => return false,
            _ => {}
        }
        let idle = match live.agent.session_manager().snapshot().await {
            Some(snapshot) => {
                running_invocation(&snapshot).is_none()
                    && !snapshot
                        .invocations
                        .iter()
                        .any(|record| &record.request.execution_id == execution)
            }
            None => true,
        };
        idle && live.agent.owed_turns().await.is_empty()
    }

    pub async fn team_session(&self, id: &ConversationId) -> TeamSession {
        match self.team_stand_ins(id).await {
            Ok(Some(stand_ins)) => TeamSession::Team(stand_ins),
            Ok(None) => TeamSession::Personal,
            Err(ConversationError::ProfileRequired | ConversationError::ProfileNotUsable) => {
                TeamSession::Team(Vec::new())
            }
            Err(error) => {
                tracing::warn!(
                    ?error,
                    "a chat's team connectors could not be read; it reaches nothing until they can"
                );
                TeamSession::Unknown
            }
        }
    }

    async fn team_stand_ins(
        &self,
        id: &ConversationId,
    ) -> Result<Option<Vec<TeamStandIn>>, ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        let OwnerRef::Group(chat_owner) = record.owner().subject() else {
            return Ok(None);
        };
        let Some(turn) = self.turn_profile(&record).await? else {
            return Ok(Some(Vec::new()));
        };
        let team = self.team_profiles().ok_or(ConversationError::Unavailable)?;
        let organization = record.organization();
        let set = team
            .connectors
            .read(organization)
            .await
            .map_err(|_| ConversationError::Unavailable)?;
        let root = team
            .roots
            .groups(organization)
            .await
            .map_err(|_| ConversationError::Unavailable)?
            .root;
        Ok(Some(
            turn.profile
                .connectors
                .iter()
                .filter_map(|connector| set.connectors.get(connector))
                .filter(|connector| &connector.owner == chat_owner || connector.owner == root)
                .filter_map(|connector| stand_in(organization, connector))
                .fold(Vec::<TeamStandIn>::new(), |mut kept, stand_in| {
                    if kept.iter().any(|each| each.name == stand_in.name) {
                        tracing::warn!(name = %stand_in.name, "two connectors on one profile share a name; only the first is offered");
                    } else {
                        kept.push(stand_in);
                    }
                    kept
                }),
        ))
    }

    pub async fn connector_use(
        &self,
        id: &ConversationId,
        connector: &ConnectorId,
    ) -> Result<TeamStandIn, ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        let turn = self
            .turn_profile(&record)
            .await?
            .ok_or(ConversationError::ProfileNotUsable)?;
        let team = self.team_profiles().ok_or(ConversationError::Unavailable)?;
        let organization = record.organization();
        let set = team
            .connectors
            .read(organization)
            .await
            .map_err(|_| ConversationError::Unavailable)?;
        let found = set
            .connectors
            .get(connector)
            .ok_or(ConversationError::ProfileNotUsable)?;
        let root = team
            .roots
            .groups(organization)
            .await
            .map_err(|_| ConversationError::Unavailable)?
            .root;
        let OwnerRef::Group(chat_owner) = record.owner().subject() else {
            return Err(ConversationError::ProfileNotUsable);
        };
        if !turn.profile.connectors.contains(connector)
            || !(&found.owner == chat_owner || found.owner == root)
        {
            return Err(ConversationError::ProfileNotUsable);
        }
        let live = self.live(id).await.ok_or(ConversationError::Unavailable)?;
        let snapshot = live
            .agent
            .session_manager()
            .snapshot()
            .await
            .ok_or(ConversationError::Unavailable)?;
        let running = running_invocation(&snapshot).ok_or(ConversationError::ProfileNotUsable)?;
        let started_by = match running.initiation.initiator() {
            Initiator::Shared(person) => person.person().to_owned(),
            Initiator::Owner | Initiator::Grant(_) | Initiator::Agent(_) => {
                running.actor.principal_id().to_owned()
            }
        };
        let principal =
            PrincipalId::new(started_by).map_err(|_| ConversationError::InvalidInput)?;
        let owner_initiated = matches!(running.initiation.initiator(), Initiator::Owner);
        let conversation = id.to_string();
        let connector_owner = OwnerRef::Group(found.owner.clone());
        let profile_owner = OwnerRef::Group(turn.profile.owner.clone());
        let attached: Vec<&str> = turn
            .profile
            .connectors
            .iter()
            .map(ConnectorId::as_str)
            .collect();
        let decision = self.inner.access_policy.evaluate(&AccessAsk {
            subject: AccessSubject::AgentTurn {
                organization,
                principal: &principal,
                owner_initiated,
                conversation: &conversation,
            },
            action: AccessAction::ConnectorUse,
            resource: AccessResource::Connector {
                organization,
                id: found.id.as_str(),
                owner: &connector_owner,
                owner_is_root: found.owner == root,
                kind: found.kind.name(),
            },
            held: None,
            request: RequestShape {
                profile: Some(ProfileFact {
                    owner: &profile_owner,
                    owner_is_root: turn.profile.owner == root,
                    connectors: &attached,
                }),
                ..RequestShape::default()
            },
            target: None,
        });
        match decision {
            AccessDecision::Allow { .. } => {
                stand_in(organization, found).ok_or(ConversationError::ProfileNotUsable)
            }
            _ => Err(ConversationError::ProfileNotUsable),
        }
    }
}
