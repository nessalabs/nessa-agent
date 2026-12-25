use super::super::sending::running::running_invocation;
use super::super::{load_conversation, ConversationError, ConversationService};
use crate::application::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    ConnectorUseAudit, ConnectorUseAuditRecord, ProfileFact, RequestShape,
};
use crate::mcp_servers::application::{TeamSession, TeamStandIn};
use crate::mcp_servers::domain::team_server_name;
use nessa_agent_domain::agent_execution::executions::{ExecutionId, Initiator};
use nessa_auth::domain::{OrganizationId, OwnerRef, PrincipalId};
use nessa_conversation_core::ConversationId;
use nessa_mcp_authorization::application::team_connectors::{
    ConnectorId, ConnectorKind, TeamConnector, GITHUB_APP_KIND,
};
use std::sync::Arc;

pub const GIT_CREDENTIAL_METHOD: &str = "git/credential";

#[derive(Clone, Copy)]
enum Target<'a> {
    Connector(&'a ConnectorId),
    GitHost(&'a str),
}
const REMOTE_MCP: &str = "remote_mcp";

fn stand_in(organization: &OrganizationId, connector: &TeamConnector) -> Option<TeamStandIn> {
    match &connector.kind {
        ConnectorKind::RemoteMcp { url } => Some(TeamStandIn {
            organization: organization.clone(),
            connector: connector.id.clone(),
            name: team_server_name(connector.name.as_str(), connector.id.as_str()),
            url: url.clone(),
        }),
        ConnectorKind::GithubApp { .. } => None,
    }
}

/// Each stand-in under a name no other has: one whose name another shares,
/// or which is some connector's id, is offered under its own id, and ids
/// are unique and never a name another keeps.
fn unique_names(mut offered: Vec<TeamStandIn>) -> Vec<TeamStandIn> {
    let ids: Vec<String> = offered
        .iter()
        .map(|each| each.connector.as_str().to_owned())
        .collect();
    let shared: Vec<bool> = offered
        .iter()
        .map(|each| {
            offered
                .iter()
                .filter(|other| other.name == each.name)
                .count()
                > 1
                || ids.contains(&each.name)
        })
        .collect();
    for (stand_in, shared) in offered.iter_mut().zip(shared) {
        if shared {
            stand_in.name = stand_in.connector.as_str().to_owned();
        }
    }
    offered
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
    pub(in crate::application::service) async fn reach_moved(
        &self,
        id: &ConversationId,
        slot: &super::super::Slot,
        live: &super::super::LiveConversation,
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
        idle && live.handle.recovery().list().await.is_empty()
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
        let offered: Vec<TeamStandIn> = turn
            .profile
            .connectors
            .iter()
            .filter_map(|connector| set.connectors.get(connector))
            .filter(|connector| &connector.owner == chat_owner || connector.owner == root)
            .filter_map(|connector| stand_in(organization, connector))
            .collect();
        Ok(Some(unique_names(offered)))
    }

    /// Whether the turn running in `id` now may send `method` to
    /// `connector`, as Cedar's `connector.use` answers for the chat, its
    /// profile and the turn read now. Every answer, allowed or refused, is
    /// recorded before it is given; one that cannot be recorded is refused.
    pub async fn connector_use(
        &self,
        id: &ConversationId,
        connector: &ConnectorId,
        method: &str,
    ) -> Result<TeamStandIn, ConversationError> {
        let found = self
            .connector_used(id, Target::Connector(connector), method, REMOTE_MCP)
            .await?;
        let organization = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?
            .organization()
            .clone();
        stand_in(&organization, &found).ok_or(ConversationError::ProfileNotUsable)
    }

    pub async fn github_installation(
        &self,
        id: &ConversationId,
        host: &str,
    ) -> Result<u64, ConversationError> {
        let found = self
            .connector_used(
                id,
                Target::GitHost(host),
                GIT_CREDENTIAL_METHOD,
                GITHUB_APP_KIND,
            )
            .await?;
        match found.kind {
            ConnectorKind::GithubApp {
                installation,
                host: kept,
                ..
            } if kept == host => Ok(installation),
            _ => Err(ConversationError::ProfileNotUsable),
        }
    }

    pub async fn github_hosts(
        &self,
        id: &ConversationId,
    ) -> Result<Vec<String>, ConversationError> {
        let mut hosts: Vec<String> = self
            .github_connectors(id)
            .await?
            .into_iter()
            .map(|(_, host)| host)
            .collect();
        hosts.sort();
        hosts.dedup();
        Ok(hosts)
    }

    async fn github_connectors(
        &self,
        id: &ConversationId,
    ) -> Result<Vec<(ConnectorId, String)>, ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        let OwnerRef::Group(chat_owner) = record.owner().subject() else {
            return Ok(Vec::new());
        };
        let turn = match self.turn_profile(&record).await {
            Ok(Some(turn)) => turn,
            Ok(None)
            | Err(ConversationError::ProfileRequired | ConversationError::ProfileNotUsable) => {
                return Ok(Vec::new())
            }
            Err(error) => return Err(error),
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
        Ok(turn
            .profile
            .connectors
            .iter()
            .filter_map(|connector| set.connectors.get(connector))
            .filter(|connector| &connector.owner == chat_owner || connector.owner == root)
            .filter_map(|connector| match &connector.kind {
                ConnectorKind::GithubApp { host, .. } => Some((connector.id.clone(), host.clone())),
                ConnectorKind::RemoteMcp { .. } => None,
            })
            .collect())
    }

    async fn connector_used(
        &self,
        id: &ConversationId,
        target: Target<'_>,
        method: &str,
        kind: &'static str,
    ) -> Result<TeamConnector, ConversationError> {
        let audit = self
            .inner
            .sharing
            .connector_use_audit
            .get()
            .cloned()
            .ok_or(ConversationError::Audit)?;
        let mut evidence = ConnectorUseAuditRecord {
            conversation: id.clone(),
            organization: String::new(),
            connector: match target {
                Target::Connector(connector) => connector.as_str().to_owned(),
                Target::GitHost(_) => String::new(),
            },
            host: match target {
                Target::Connector(_) => None,
                Target::GitHost(host) => Some(host.to_owned()),
            },
            method: method.to_owned(),
            execution: None,
            principal: None,
            owner_initiated: false,
            allowed: false,
            undecided: false,
            policies: Vec::new(),
            reason: None,
        };
        let answer = self
            .decide_connector_use(id, target, kind, &mut evidence)
            .await;
        evidence.allowed = answer.is_ok();
        if let Err(error) = &answer {
            evidence.undecided = !matches!(
                error,
                ConversationError::NotFound
                    | ConversationError::ProfileNotUsable
                    | ConversationError::ProfileRequired
                    | ConversationError::InvalidInput
            );
            evidence.reason.get_or_insert_with(|| format!("{error:?}"));
        }
        audit.record(evidence).await?;
        answer
    }

    async fn decide_connector_use(
        &self,
        id: &ConversationId,
        target: Target<'_>,
        kind: &'static str,
        evidence: &mut ConnectorUseAuditRecord,
    ) -> Result<TeamConnector, ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        let organization = record.organization();
        evidence.organization = organization.as_str().to_owned();
        let snapshot = match self.live(id).await {
            Some(live) => live.agent.session_manager().snapshot().await,
            None => None,
        };
        let running = snapshot.as_ref().and_then(running_invocation);
        let started = running.map(|running| {
            let started_by = match running.initiation.initiator() {
                Initiator::Shared(person) => person.person().to_owned(),
                Initiator::Owner | Initiator::Grant(_) | Initiator::Agent(_) => {
                    running.actor.principal_id().to_owned()
                }
            };
            let owner_initiated = matches!(running.initiation.initiator(), Initiator::Owner);
            evidence.execution = Some(running.request.execution_id.as_str().to_owned());
            evidence.principal = Some(started_by.clone());
            evidence.owner_initiated = owner_initiated;
            (started_by, owner_initiated)
        });
        let turn = self
            .turn_profile(&record)
            .await?
            .ok_or(ConversationError::ProfileNotUsable)?;
        let team = self.team_profiles().ok_or(ConversationError::Unavailable)?;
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
        let found = match target {
            Target::Connector(connector) => set
                .connectors
                .get(connector)
                .ok_or(ConversationError::ProfileNotUsable)?,
            Target::GitHost(host) => {
                let OwnerRef::Group(chat_owner) = record.owner().subject() else {
                    evidence.reason = Some("personal_chat".into());
                    return Err(ConversationError::ProfileNotUsable);
                };
                let mut on_host = turn
                    .profile
                    .connectors
                    .iter()
                    .filter_map(|connector| set.connectors.get(connector))
                    .filter(|connector| {
                        &connector.owner == chat_owner || connector.owner == root
                    })
                    .filter(|connector| {
                        matches!(&connector.kind, ConnectorKind::GithubApp { host: kept, .. } if kept == host)
                    });
                match (on_host.next(), on_host.next()) {
                    (Some(found), None) => {
                        evidence.connector = found.id.as_str().to_owned();
                        found
                    }
                    (None, _) => {
                        evidence.reason = Some("no_connector_for_host".into());
                        return Err(ConversationError::ProfileNotUsable);
                    }
                    (Some(_), Some(_)) => {
                        evidence.reason = Some("several_connectors_for_host".into());
                        return Err(ConversationError::ProfileNotUsable);
                    }
                }
            }
        };
        if found.kind.name() != kind {
            evidence.reason = Some("other_connector_kind".into());
            return Err(ConversationError::ProfileNotUsable);
        }
        if snapshot.is_none() {
            return Err(ConversationError::Unavailable);
        }
        let (started_by, owner_initiated) = started.ok_or(ConversationError::ProfileNotUsable)?;
        let principal =
            PrincipalId::new(started_by).map_err(|_| ConversationError::InvalidInput)?;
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
                is_helper: record.is_decision_helper(),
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
                chat_owner: Some(record.owner().subject()),
                ..RequestShape::default()
            },
            target: None,
        });
        match decision {
            AccessDecision::Allow { policies } => {
                evidence.policies = policies;
                Ok(found.clone())
            }
            AccessDecision::Deny(AccessDenial::Forbidden { policies }) => {
                evidence.policies = policies;
                evidence.reason = Some("forbidden".into());
                Err(ConversationError::ProfileNotUsable)
            }
            AccessDecision::Deny(AccessDenial::NotPermitted) => {
                evidence.reason = Some("not_permitted".into());
                Err(ConversationError::ProfileNotUsable)
            }
            AccessDecision::Deny(AccessDenial::Unavailable) => {
                evidence.reason = Some("policy_unavailable".into());
                Err(ConversationError::Unavailable)
            }
        }
    }

    pub fn bind_connector_use_audit(&self, audit: Arc<dyn ConnectorUseAudit>) {
        let _ = self.inner.sharing.connector_use_audit.set(audit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(id: &str, name: &str) -> TeamStandIn {
        TeamStandIn {
            organization: OrganizationId::new("org").unwrap(),
            connector: ConnectorId::new(id).unwrap(),
            name: name.into(),
            url: "https://mcp.example/mcp".parse().unwrap(),
        }
    }

    #[test]
    fn spec_conn_008_offered_names_are_unique() {
        let offered = unique_names(vec![
            named("cn_aaaaaaaaaa", "linear"),
            named("cn_bbbbbbbbbb", "cn_cccccccccc"),
            named("cn_cccccccccc", "linear"),
            named("cn_dddddddddd", "slack"),
        ]);
        let names: Vec<&str> = offered.iter().map(|each| each.name.as_str()).collect();
        assert_eq!(
            names,
            ["cn_aaaaaaaaaa", "cn_bbbbbbbbbb", "cn_cccccccccc", "slack"]
        );
    }
}
