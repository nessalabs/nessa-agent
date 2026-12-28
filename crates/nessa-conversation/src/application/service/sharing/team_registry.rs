use super::super::{ConversationCaller, ConversationService};
use crate::application::agent_profiles::{
    AgentProfile, OrganizationGroups, ProfileApplied, ProfileChange, ProfileRefusal, TeamProfiles,
};
use crate::application::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    ConnectorFact, ConversationError, RequestShape,
};
use crate::domain::ChannelId;
use crate::domain::ProfileId;
use nessa_auth_ports::{
    domain::AppNamespace, domain::GroupId, domain::MembershipRole, domain::OwnerRef,
};
use nessa_conversation_core::ConversationId;
use nessa_deployment_core::Revision;
use nessa_mcp_authorization::application::team_connectors::{
    ConnectorApplied, ConnectorChange, ConnectorId, ConnectorRefusal, ConnectorSet, TeamConnector,
    TeamStoreError, GITHUB_APP_KIND,
};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TeamRegistryError {
    Invalid,
    Forbidden,
    OwnerNotFound,
    NotAttachable,
    AgentUnsupported,
    ModelUnknown,
    ProfileNotFound,
    ProfileInUse,
    ProfileCapacity,
    ConnectorNotFound,
    ConnectorInUse,
    ConnectorCapacity,
    Stale(Revision),
    Reused,
    Unavailable,
    Unsettled,
}

impl From<ProfileRefusal> for TeamRegistryError {
    fn from(refusal: ProfileRefusal) -> Self {
        match refusal {
            ProfileRefusal::NotFound => Self::ProfileNotFound,
            ProfileRefusal::AgentUnsupported => Self::AgentUnsupported,
            ProfileRefusal::OwnerFixed => Self::Invalid,
            ProfileRefusal::InUse => Self::ProfileInUse,
            ProfileRefusal::Capacity => Self::ProfileCapacity,
            ProfileRefusal::ConnectorNotFound => Self::ConnectorNotFound,
        }
    }
}

impl From<ConnectorRefusal> for TeamRegistryError {
    fn from(refusal: ConnectorRefusal) -> Self {
        match refusal {
            ConnectorRefusal::NotFound => Self::ConnectorNotFound,
            ConnectorRefusal::InUse => Self::ConnectorInUse,
            ConnectorRefusal::Capacity => Self::ConnectorCapacity,
            ConnectorRefusal::IdTaken => Self::Reused,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegistryApplied {
    pub applied: bool,
    pub revision: Revision,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ListedProfile {
    pub profile: AgentProfile,
    pub bound: u64,
}

#[derive(Clone, Copy, Debug)]
pub enum ProfileTarget<'a> {
    Conversation(&'a ConversationId),
    Channel(&'a ChannelId),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConversationProfiles {
    pub revision: Revision,
    pub profiles: Vec<ListedProfile>,
    pub bound: Option<ProfileId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ListedConnector {
    pub connector: TeamConnector,
    pub attached_to: Vec<ProfileId>,
}

#[derive(Clone, Copy, Debug)]
pub struct RegistryCaller<'a> {
    pub caller: &'a ConversationCaller,
    pub role: MembershipRole,
}

fn unseen() -> Revision {
    Revision::new(u64::MAX)
}

impl From<TeamStoreError> for TeamRegistryError {
    fn from(error: TeamStoreError) -> Self {
        store(error)
    }
}

fn store(error: TeamStoreError) -> TeamRegistryError {
    tracing::warn!(%error, "team registry could not be read or saved");
    TeamRegistryError::Unavailable
}

fn saving(error: TeamStoreError) -> TeamRegistryError {
    let settled = matches!(error, TeamStoreError::Deposed);
    let unavailable = store(error);
    if settled {
        unavailable
    } else {
        TeamRegistryError::Unsettled
    }
}

fn asked_before(
    repeat: Result<RegistryApplied, TeamRegistryError>,
) -> Option<Result<RegistryApplied, TeamRegistryError>> {
    match repeat {
        Err(TeamRegistryError::Stale(_)) => None,
        Err(TeamRegistryError::Unsettled) => Some(Err(TeamRegistryError::Unavailable)),
        settled => Some(settled),
    }
}

const GITHUB_APP_RESOURCE: &str = "github-app";

impl ConversationService {
    pub(super) fn team(&self) -> Result<&TeamProfiles, TeamRegistryError> {
        self.team_profiles().ok_or(TeamRegistryError::Unavailable)
    }

    pub(super) async fn organization_groups(
        &self,
        caller: &ConversationCaller,
    ) -> Result<OrganizationGroups, TeamRegistryError> {
        self.team()?
            .roots
            .groups(&caller.organization_id)
            .await
            .map_err(store)
    }

    fn registry_ask(
        &self,
        who: RegistryCaller<'_>,
        action: AccessAction,
        resource: AccessResource<'_>,
        connector: Option<ConnectorFact<'_>>,
    ) -> Result<bool, TeamRegistryError> {
        let decision = self.inner.access_policy.evaluate(&AccessAsk {
            subject: AccessSubject::Person {
                organization: &who.caller.organization_id,
                principal: &who.caller.principal_id,
                app_namespace: &AppNamespace::DEFAULT,
            },
            action,
            resource,
            held: None,
            request: RequestShape {
                actor_role: Some(who.role),
                connector,
                ..RequestShape::default()
            },
            target: None,
        });
        match decision {
            AccessDecision::Allow { .. } => Ok(true),
            AccessDecision::Deny(AccessDenial::Unavailable) => Err(TeamRegistryError::Unavailable),
            AccessDecision::Deny(_) => Ok(false),
        }
    }

    pub(super) fn reads_profiles(
        &self,
        who: RegistryCaller<'_>,
        owner: &GroupId,
        groups: &OrganizationGroups,
    ) -> Result<bool, TeamRegistryError> {
        self.profile_allowed(who, AccessAction::ProfileRead, owner, groups, None)
    }

    fn profile_allowed(
        &self,
        who: RegistryCaller<'_>,
        action: AccessAction,
        owner: &GroupId,
        groups: &OrganizationGroups,
        connector: Option<ConnectorFact<'_>>,
    ) -> Result<bool, TeamRegistryError> {
        let owner_ref = OwnerRef::Group(owner.clone());
        self.registry_ask(
            who,
            action,
            AccessResource::Profile {
                organization: &who.caller.organization_id,
                owner: &owner_ref,
                owner_is_root: owner == &groups.root,
            },
            connector,
        )
    }

    fn connector_allowed(
        &self,
        who: RegistryCaller<'_>,
        action: AccessAction,
        connector: &TeamConnector,
        groups: &OrganizationGroups,
    ) -> Result<bool, TeamRegistryError> {
        self.connector_shape_allowed(
            who,
            action,
            (&connector.id, &connector.owner, connector.kind.name()),
            groups,
        )
    }

    fn connector_shape_allowed(
        &self,
        who: RegistryCaller<'_>,
        action: AccessAction,
        (id, owner, kind): (&ConnectorId, &GroupId, &'static str),
        groups: &OrganizationGroups,
    ) -> Result<bool, TeamRegistryError> {
        let owner_ref = OwnerRef::Group(owner.clone());
        self.registry_ask(
            who,
            action,
            AccessResource::Connector {
                organization: &who.caller.organization_id,
                id: id.as_str(),
                owner: &owner_ref,
                owner_is_root: *owner == groups.root,
                kind,
            },
            None,
        )
    }

    pub async fn connector_made(
        &self,
        who: RegistryCaller<'_>,
        id: &ConnectorId,
    ) -> Result<Option<TeamConnector>, TeamRegistryError> {
        let set = self
            .team()?
            .connectors
            .read(&who.caller.organization_id)
            .await
            .map_err(store)?;
        Ok(set.connectors.get(id).cloned())
    }

    pub async fn may_create_connector(
        &self,
        who: RegistryCaller<'_>,
        id: &ConnectorId,
        owner: &GroupId,
        kind: &'static str,
    ) -> Result<(), TeamRegistryError> {
        let groups = self.organization_groups(who.caller).await?;
        if !groups.live.contains(owner) {
            return Err(TeamRegistryError::OwnerNotFound);
        }
        if self.connector_shape_allowed(
            who,
            AccessAction::ConnectorManage,
            (id, owner, kind),
            &groups,
        )? {
            Ok(())
        } else {
            Err(TeamRegistryError::Forbidden)
        }
    }

    pub async fn list_profiles(
        &self,
        who: RegistryCaller<'_>,
        owner: Option<&GroupId>,
    ) -> Result<(Revision, Vec<ListedProfile>), TeamRegistryError> {
        let team = self.team()?;
        let organization = &who.caller.organization_id;
        let groups = self.organization_groups(who.caller).await?;
        let set = team.profiles.read(organization).await.map_err(store)?;
        let counts = team
            .profiles
            .bound_counts(organization)
            .await
            .map_err(store)?;
        let mut listed = Vec::new();
        for profile in set.profiles.into_values() {
            if owner.is_some_and(|owner| owner != &profile.owner) {
                continue;
            }
            if !self.reads_profiles(who, &profile.owner, &groups)? {
                continue;
            }
            let bound = counts.get(&profile.id).copied().unwrap_or(0);
            listed.push(ListedProfile { profile, bound });
        }
        Ok((set.revision, listed))
    }

    pub async fn profiles_for(
        &self,
        who: RegistryCaller<'_>,
        target: ProfileTarget<'_>,
    ) -> Result<ConversationProfiles, TeamRegistryError> {
        let team = self.team()?;
        let caller = who.caller;
        let organization = &caller.organization_id;
        let (owner, deleted, conversation) = match target {
            ProfileTarget::Conversation(id) => {
                let record =
                    crate::application::load_conversation(self.inner.metadata.as_ref(), id)
                        .await
                        .map_err(|_| TeamRegistryError::Unavailable)?
                        .filter(|record| record.organization() == organization)
                        .ok_or(TeamRegistryError::Invalid)?;
                self.access()
                    .admit(&record, caller)
                    .map_err(|refusal| listing_refusal(ConversationError::from(refusal)))?;
                (
                    record.owner().clone(),
                    record.deletion().is_some(),
                    Some(id),
                )
            }
            ProfileTarget::Channel(id) => match self
                .channel_use_owner(caller, id)
                .await
                .map_err(listing_refusal)?
            {
                Some(owner) => (owner, false, None),
                None => {
                    let set = team.profiles.read(organization).await.map_err(store)?;
                    return Ok(ConversationProfiles {
                        revision: set.revision,
                        profiles: Vec::new(),
                        bound: None,
                    });
                }
            },
        };
        let set = team.profiles.read(organization).await.map_err(store)?;
        let counts = team
            .profiles
            .bound_counts(organization)
            .await
            .map_err(store)?;
        let root = self.organization_groups(caller).await?.root;
        let mut usable = Vec::new();
        for profile in set.profiles.into_values() {
            if self
                .may_bind(caller, &owner, deleted, &profile, &root)
                .ok_or(TeamRegistryError::Unavailable)?
            {
                usable.push(profile);
            }
        }
        if let OwnerRef::Group(group) = owner.subject() {
            let runs = self
                .runnable_by(organization, group, &root, &usable)
                .await?;
            usable.retain(runs);
        }
        let listed = usable
            .into_iter()
            .map(|profile| ListedProfile {
                bound: counts.get(&profile.id).copied().unwrap_or(0),
                profile,
            })
            .collect();
        let bound = match conversation {
            Some(id) => team.bindings.bound(id).await.map_err(store)?,
            None => None,
        };
        Ok(ConversationProfiles {
            revision: set.revision,
            profiles: listed,
            bound,
        })
    }

    pub async fn change_profile(
        &self,
        who: RegistryCaller<'_>,
        expected: Revision,
        request: &str,
        change: ProfileChange,
        creates: bool,
        now: Result<(), TeamRegistryError>,
    ) -> Result<RegistryApplied, TeamRegistryError> {
        let team = self.team()?;
        let organization = &who.caller.organization_id;
        let request = &kept_request(who.caller, request);
        let repeat = self.profile_settled(organization, unseen(), request, change.clone());
        if let Some(settled) = asked_before(repeat.await) {
            return settled;
        }
        now?;
        let groups = self.organization_groups(who.caller).await?;
        let set = team.profiles.read(organization).await.map_err(store)?;
        if set.revision != expected {
            return Err(TeamRegistryError::Stale(set.revision));
        }
        let owner = match (&change, set.profiles.get(change.profile())) {
            (ProfileChange::Save(profile), None) if creates => {
                if !groups.live.contains(&profile.owner) {
                    return Err(TeamRegistryError::OwnerNotFound);
                }
                profile.owner.clone()
            }
            (_, Some(kept)) if self.reads_profiles(who, &kept.owner, &groups)? => {
                if creates {
                    return Err(TeamRegistryError::Reused);
                }
                kept.owner.clone()
            }
            (ProfileChange::Remove(_), None) => {
                return self
                    .profile_settled(organization, expected, request, change)
                    .await
            }
            (_, _) => return Err(TeamRegistryError::ProfileNotFound),
        };
        let allowed = match &change {
            ProfileChange::Attach(_, connector) => {
                let connectors = team.connectors.read(organization).await.map_err(store)?;
                let Some(attached) = connectors.connectors.get(connector) else {
                    return Err(TeamRegistryError::ConnectorNotFound);
                };
                if !self.connector_allowed(who, AccessAction::ConnectorRead, attached, &groups)? {
                    return Err(TeamRegistryError::ConnectorNotFound);
                }
                let connector_owner = OwnerRef::Group(attached.owner.clone());
                let fact = ConnectorFact {
                    id: attached.id.as_str(),
                    owner: &connector_owner,
                    owner_is_root: attached.owner == groups.root,
                };
                if !self.profile_allowed(who, AccessAction::ProfileManage, &owner, &groups, None)? {
                    return Err(TeamRegistryError::Forbidden);
                }
                if !self.profile_allowed(
                    who,
                    AccessAction::ConnectorAttach,
                    &owner,
                    &groups,
                    Some(fact),
                )? {
                    return Err(TeamRegistryError::NotAttachable);
                }
                true
            }
            _ => self.profile_allowed(who, AccessAction::ProfileManage, &owner, &groups, None)?,
        };
        if !allowed {
            return Err(TeamRegistryError::Forbidden);
        }
        self.profile_settled(organization, expected, request, change)
            .await
    }

    async fn profile_settled(
        &self,
        organization: &nessa_auth_ports::domain::OrganizationId,
        expected: Revision,
        request: &str,
        change: ProfileChange,
    ) -> Result<RegistryApplied, TeamRegistryError> {
        match self
            .team()?
            .profiles
            .apply(organization, expected, request, change)
            .await
            .map_err(saving)?
        {
            ProfileApplied::Committed(revision) => Ok(RegistryApplied {
                applied: true,
                revision,
            }),
            ProfileApplied::Repeated { revision, .. } => Ok(RegistryApplied {
                applied: false,
                revision,
            }),
            ProfileApplied::Stale(revision) => Err(TeamRegistryError::Stale(revision)),
            ProfileApplied::Reused => Err(TeamRegistryError::Reused),
            ProfileApplied::Refused(refusal) => Err(refusal.into()),
        }
    }

    pub async fn list_connectors(
        &self,
        who: RegistryCaller<'_>,
        owner: Option<&GroupId>,
    ) -> Result<(Revision, Vec<ListedConnector>), TeamRegistryError> {
        let team = self.team()?;
        let organization = &who.caller.organization_id;
        let groups = self.organization_groups(who.caller).await?;
        let set: ConnectorSet = team.connectors.read(organization).await.map_err(store)?;
        let profiles = team.profiles.read(organization).await.map_err(store)?;
        let mut attached: BTreeMap<&ConnectorId, Vec<ProfileId>> = BTreeMap::new();
        for profile in profiles.profiles.values() {
            if !self.profile_allowed(
                who,
                AccessAction::ProfileRead,
                &profile.owner,
                &groups,
                None,
            )? {
                continue;
            }
            for connector in &profile.connectors {
                attached
                    .entry(connector)
                    .or_default()
                    .push(profile.id.clone());
            }
        }
        let mut listed = Vec::new();
        for connector in set.connectors.values() {
            if owner.is_some_and(|owner| owner != &connector.owner) {
                continue;
            }
            if !self.connector_allowed(who, AccessAction::ConnectorRead, connector, &groups)? {
                continue;
            }
            listed.push(ListedConnector {
                connector: connector.clone(),
                attached_to: attached.get(&connector.id).cloned().unwrap_or_default(),
            });
        }
        Ok((set.revision, listed))
    }

    pub async fn change_connector(
        &self,
        who: RegistryCaller<'_>,
        expected: Revision,
        request: &str,
        change: ConnectorChange,
    ) -> Result<RegistryApplied, TeamRegistryError> {
        let team = self.team()?;
        let organization = &who.caller.organization_id;
        let request = &kept_request(who.caller, request);
        let repeat = self.connector_settled(organization, unseen(), request, change.clone());
        if let Some(settled) = asked_before(repeat.await) {
            return settled;
        }
        let groups = self.organization_groups(who.caller).await?;
        let set = team.connectors.read(organization).await.map_err(store)?;
        if set.revision != expected {
            return Err(TeamRegistryError::Stale(set.revision));
        }
        let subject = match (&change, set.connectors.get(change.connector())) {
            (ConnectorChange::Create(connector), None) => {
                if !groups.live.contains(&connector.owner) {
                    return Err(TeamRegistryError::OwnerNotFound);
                }
                connector.clone()
            }
            (_, Some(kept))
                if self.connector_allowed(who, AccessAction::ConnectorRead, kept, &groups)? =>
            {
                if matches!(change, ConnectorChange::Create(_)) {
                    return Err(TeamRegistryError::Reused);
                }
                kept.clone()
            }
            (ConnectorChange::Remove(_), None) => {
                return self
                    .connector_settled(organization, expected, request, change)
                    .await
            }
            (_, _) => return Err(TeamRegistryError::ConnectorNotFound),
        };
        if !self.connector_allowed(who, AccessAction::ConnectorManage, &subject, &groups)? {
            return Err(TeamRegistryError::Forbidden);
        }
        self.connector_settled(organization, expected, request, change)
            .await
    }

    pub async fn connector_present(
        &self,
        organization: &nessa_auth_ports::domain::OrganizationId,
        id: &ConnectorId,
    ) -> Result<bool, TeamRegistryError> {
        let set = self
            .team()?
            .connectors
            .read(organization)
            .await
            .map_err(store)?;
        Ok(set.connectors.contains_key(id))
    }

    pub async fn may_manage_github_app(
        &self,
        who: RegistryCaller<'_>,
    ) -> Result<(), TeamRegistryError> {
        let groups = self.organization_groups(who.caller).await?;
        let root = OwnerRef::Group(groups.root.clone());
        let allowed = self.registry_ask(
            who,
            AccessAction::ConnectorManage,
            AccessResource::Connector {
                organization: &who.caller.organization_id,
                id: GITHUB_APP_RESOURCE,
                owner: &root,
                owner_is_root: true,
                kind: GITHUB_APP_KIND,
            },
            None,
        )?;
        if allowed {
            Ok(())
        } else {
            Err(TeamRegistryError::Forbidden)
        }
    }

    pub async fn connector_to_manage(
        &self,
        who: RegistryCaller<'_>,
        expected: Revision,
        id: &ConnectorId,
    ) -> Result<TeamConnector, TeamRegistryError> {
        let team = self.team()?;
        let groups = self.organization_groups(who.caller).await?;
        let set = team
            .connectors
            .read(&who.caller.organization_id)
            .await
            .map_err(store)?;
        if set.revision != expected {
            return Err(TeamRegistryError::Stale(set.revision));
        }
        let Some(kept) = set.connectors.get(id) else {
            return Err(TeamRegistryError::ConnectorNotFound);
        };
        if !self.connector_allowed(who, AccessAction::ConnectorRead, kept, &groups)? {
            return Err(TeamRegistryError::ConnectorNotFound);
        }
        if !self.connector_allowed(who, AccessAction::ConnectorManage, kept, &groups)? {
            return Err(TeamRegistryError::Forbidden);
        }
        Ok(kept.clone())
    }

    async fn connector_settled(
        &self,
        organization: &nessa_auth_ports::domain::OrganizationId,
        expected: Revision,
        request: &str,
        change: ConnectorChange,
    ) -> Result<RegistryApplied, TeamRegistryError> {
        match self
            .team()?
            .connectors
            .apply(organization, expected, request, change)
            .await
            .map_err(saving)?
        {
            ConnectorApplied::Committed(revision) => Ok(RegistryApplied {
                applied: true,
                revision,
            }),
            ConnectorApplied::Repeated { revision, .. } => Ok(RegistryApplied {
                applied: false,
                revision,
            }),
            ConnectorApplied::Stale(revision) => Err(TeamRegistryError::Stale(revision)),
            ConnectorApplied::Reused => Err(TeamRegistryError::Reused),
            ConnectorApplied::Refused(refusal) => Err(refusal.into()),
        }
    }
}

fn listing_refusal(error: ConversationError) -> TeamRegistryError {
    match error {
        ConversationError::Unavailable
        | ConversationError::Metadata
        | ConversationError::Storage(_) => TeamRegistryError::Unavailable,
        _ => TeamRegistryError::Invalid,
    }
}

fn kept_request(caller: &ConversationCaller, request: &str) -> String {
    format!("{}\u{1f}{request}", caller.principal_id.as_str())
}
