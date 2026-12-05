use super::{
    ChannelError, ConversationCaller, ConversationError, ConversationService, TeamRegistryError,
};
use crate::application::agent_profiles::{
    profile_for_turn, AgentProfile, BindingApplied, TeamProfiles, TurnProfileRefusal,
};
use crate::application::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    ProfileFact, RequestShape,
};
use crate::domain::{Conversation, ProfileId};
use nessa_auth::domain::{AppNamespace, GroupId, Owner, OwnerRef};
use nessa_deployment::application::Revision;
use nessa_mcp_authorization::application::team_connectors::TeamStoreError;
use nessa_protocol::conversation::domain::ConversationId;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TurnProfile {
    pub profile: AgentProfile,
    pub revision: Revision,
}

#[derive(Debug)]
pub(super) struct ProfileMoves {
    unbind: Vec<ConversationId>,
    bind: Vec<(ConversationId, ProfileId, GroupId)>,
    before: Vec<(ConversationId, Option<(ProfileId, GroupId)>)>,
}

fn unavailable(error: TeamStoreError) -> ConversationError {
    tracing::warn!(%error, "team profiles could not be read or saved");
    ConversationError::Unavailable
}

impl ConversationService {
    pub fn bind_team_profiles(&self, team: TeamProfiles) {
        let _ = self.inner.team_profiles.set(team);
    }

    pub(super) fn team_profiles(&self) -> Option<&TeamProfiles> {
        self.inner.team_profiles.get()
    }

    fn profile_ask<'a>(
        &self,
        caller: &'a ConversationCaller,
        owner: &'a Owner,
        deleted: bool,
        fact: ProfileFact<'a>,
    ) -> AccessDecision {
        self.inner.access_policy.evaluate(&AccessAsk {
            subject: AccessSubject::Person {
                organization: &caller.organization_id,
                principal: &caller.principal_id,
                app_namespace: &AppNamespace::DEFAULT,
            },
            action: AccessAction::SetProfile,
            resource: AccessResource::Conversation {
                id: None,
                owner,
                app_namespace: &AppNamespace::DEFAULT,
                deleted,
                created_by: None,
                asked_of: None,
                agent: None,
            },
            held: None,
            request: RequestShape {
                profile: Some(fact),
                ..RequestShape::default()
            },
            target: None,
        })
    }

    pub(super) fn may_bind(
        &self,
        caller: &ConversationCaller,
        owner: &Owner,
        deleted: bool,
        profile: &AgentProfile,
        root: &GroupId,
    ) -> Result<bool, TeamRegistryError> {
        let profile_owner = OwnerRef::Group(profile.owner.clone());
        let fact = ProfileFact {
            owner: &profile_owner,
            owner_is_root: &profile.owner == root,
            connectors: &[],
        };
        match self.profile_ask(caller, owner, deleted, fact) {
            AccessDecision::Allow { .. } => Ok(true),
            AccessDecision::Deny(AccessDenial::Unavailable) => Err(TeamRegistryError::Unavailable),
            AccessDecision::Deny(_) => Ok(false),
        }
    }

    pub async fn set_profile(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        profile: ProfileId,
    ) -> Result<bool, ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        let team = self.team_profiles().ok_or(ConversationError::Unavailable)?;
        let _steady = self.inner.owner_moves.steady().await;
        let record = crate::application::load_conversation(self.inner.metadata.as_ref(), &id)
            .await?
            .filter(|record| record.organization() == &caller.organization_id)
            .ok_or(ConversationError::NotFound)?;
        self.access()
            .admit(&record, &caller)
            .map_err(ConversationError::from)?;
        let set = team
            .profiles
            .read(&caller.organization_id)
            .await
            .map_err(unavailable)?;
        let chosen = set
            .profiles
            .get(&profile)
            .ok_or(ConversationError::ProfileNotUsable)?;
        let root = team
            .roots
            .groups(&caller.organization_id)
            .await
            .map_err(unavailable)?
            .root;
        let profile_owner = OwnerRef::Group(chosen.owner.clone());
        let fact = ProfileFact {
            owner: &profile_owner,
            owner_is_root: chosen.owner == root,
            connectors: &[],
        };
        match self.profile_ask(&caller, record.owner(), record.deletion().is_some(), fact) {
            AccessDecision::Allow { .. } => {}
            AccessDecision::Deny(AccessDenial::Unavailable) => {
                return Err(ConversationError::Unavailable)
            }
            AccessDecision::Deny(_) => return Err(ConversationError::ProfileNotUsable),
        }
        let before = team.bindings.bound(&id).await.map_err(unavailable)?;
        if before.as_ref() == Some(&profile) {
            return Ok(false);
        }
        match team
            .bindings
            .bind(&caller.organization_id, &id, &profile, &chosen.owner)
            .await
            .map_err(unavailable)?
        {
            BindingApplied::Committed => Ok(true),
            BindingApplied::ProfileGone => Err(ConversationError::ProfileNotUsable),
        }
    }

    pub(super) async fn turn_profile(
        &self,
        record: &Conversation,
    ) -> Result<Option<TurnProfile>, ConversationError> {
        let OwnerRef::Group(owner) = record.owner().subject() else {
            return Ok(None);
        };
        let Some(team) = self.team_profiles() else {
            return Ok(None);
        };
        let organization = record.organization();
        let bound = team
            .bindings
            .bound(record.id())
            .await
            .map_err(unavailable)?;
        let set = team
            .profiles
            .read(organization)
            .await
            .map_err(unavailable)?;
        let root = team
            .roots
            .groups(organization)
            .await
            .map_err(unavailable)?
            .root;
        match profile_for_turn(owner, bound.as_ref(), &set, &root) {
            Ok(profile) => Ok(Some(TurnProfile {
                profile: profile.clone(),
                revision: set.revision,
            })),
            Err(TurnProfileRefusal::Required) => Err(ConversationError::ProfileRequired),
            Err(TurnProfileRefusal::NotUsable) => Err(ConversationError::ProfileNotUsable),
        }
    }

    pub(super) async fn plan_profile_moves(
        &self,
        caller: &ConversationCaller,
        moving: &[ConversationId],
        to: &Owner,
        chosen: Option<&ProfileId>,
    ) -> Result<Option<ProfileMoves>, ChannelError> {
        let Some(team) = self.team_profiles() else {
            return match chosen {
                Some(_) => Err(ChannelError::ProfileNotUsable),
                None => Ok(None),
            };
        };
        let organization = &caller.organization_id;
        let mut moves = ProfileMoves {
            unbind: Vec::new(),
            bind: Vec::new(),
            before: Vec::new(),
        };
        let set = team
            .profiles
            .read(organization)
            .await
            .map_err(|_| ChannelError::Unavailable)?;
        let root = team
            .roots
            .groups(organization)
            .await
            .map_err(|_| ChannelError::Unavailable)?
            .root;
        let may_use = |profile: &AgentProfile| {
            let profile_owner = OwnerRef::Group(profile.owner.clone());
            let fact = ProfileFact {
                owner: &profile_owner,
                owner_is_root: profile.owner == root,
                connectors: &[],
            };
            match self.profile_ask(caller, to, false, fact) {
                AccessDecision::Allow { .. } => Ok(true),
                AccessDecision::Deny(AccessDenial::Unavailable) => Err(ChannelError::Unavailable),
                AccessDecision::Deny(_) => Ok(false),
            }
        };
        if chosen.is_some() || !matches!(to.subject(), OwnerRef::Group(_)) {
            for id in moving {
                let bound = team
                    .bindings
                    .bound(id)
                    .await
                    .map_err(|_| ChannelError::Unavailable)?;
                let kept = bound.and_then(|bound| {
                    set.profiles
                        .get(&bound)
                        .map(|profile| (bound, profile.owner.clone()))
                });
                moves.before.push((id.clone(), kept));
            }
        }
        if let Some(chosen) = chosen {
            let profile = set
                .profiles
                .get(chosen)
                .ok_or(ChannelError::ProfileNotUsable)?;
            if !may_use(profile)? {
                return Err(ChannelError::ProfileNotUsable);
            }
            moves.bind = moving
                .iter()
                .map(|id| (id.clone(), chosen.clone(), profile.owner.clone()))
                .collect();
            return Ok(Some(moves));
        }
        if !matches!(to.subject(), OwnerRef::Group(_)) {
            moves.unbind = moving.to_vec();
            return Ok(Some(moves));
        }
        for id in moving {
            let Some(bound) = team
                .bindings
                .bound(id)
                .await
                .map_err(|_| ChannelError::Unavailable)?
            else {
                continue;
            };
            let usable = match set.profiles.get(&bound) {
                Some(profile) => may_use(profile)?,
                None => false,
            };
            if !usable {
                return Err(ChannelError::ProfileNotUsable);
            }
        }
        Ok(Some(moves))
    }

    pub(super) async fn apply_profile_moves(
        &self,
        caller: &ConversationCaller,
        moves: Option<&ProfileMoves>,
    ) -> Result<(), ChannelError> {
        let applied = self.write_profile_moves(caller, moves).await;
        if applied.is_err() {
            self.undo_profile_moves(caller, moves).await;
        }
        applied
    }

    async fn write_profile_moves(
        &self,
        caller: &ConversationCaller,
        moves: Option<&ProfileMoves>,
    ) -> Result<(), ChannelError> {
        let (Some(team), Some(moves)) = (self.team_profiles(), moves) else {
            return Ok(());
        };
        for id in &moves.unbind {
            team.bindings
                .unbind(id)
                .await
                .map_err(|_| ChannelError::Unavailable)?;
        }
        for (id, profile, owner) in &moves.bind {
            match team
                .bindings
                .bind(&caller.organization_id, id, profile, owner)
                .await
                .map_err(|_| ChannelError::Unavailable)?
            {
                BindingApplied::Committed => {}
                BindingApplied::ProfileGone => return Err(ChannelError::ProfileNotUsable),
            }
        }
        Ok(())
    }

    pub(super) async fn undo_profile_moves(
        &self,
        caller: &ConversationCaller,
        moves: Option<&ProfileMoves>,
    ) {
        let (Some(team), Some(moves)) = (self.team_profiles(), moves) else {
            return;
        };
        for (id, before) in &moves.before {
            let restored = match before {
                Some((profile, owner)) => team
                    .bindings
                    .bind(&caller.organization_id, id, profile, owner)
                    .await
                    .map(|_| ()),
                None => team.bindings.unbind(id).await,
            };
            if let Err(error) = restored {
                tracing::warn!(%error, "a profile binding was not restored after a transfer failed");
            }
        }
    }

    pub(super) fn refuse_hosted_person_work(
        &self,
        proposed: &Conversation,
        caller: &ConversationCaller,
    ) -> Result<(), ConversationError> {
        let decision = self.inner.access_policy.evaluate(&AccessAsk::person(
            AccessAction::Act,
            proposed,
            &caller.organization_id,
            &caller.principal_id,
        ));
        match decision {
            AccessDecision::Deny(AccessDenial::Forbidden { policies })
                if crate::application::access_policy::hosted_refusal(&policies) =>
            {
                Err(ConversationError::OwnerRequired)
            }
            _ => Ok(()),
        }
    }

    pub(super) async fn inherit_profile(
        &self,
        caller: &ConversationCaller,
        source: &ConversationId,
        created: &ConversationId,
    ) {
        if let Err(error) = self.write_inherited_profile(caller, source, created).await {
            tracing::warn!(
                ?error,
                "a new conversation did not take its source's profile"
            );
        }
    }

    async fn write_inherited_profile(
        &self,
        caller: &ConversationCaller,
        source: &ConversationId,
        created: &ConversationId,
    ) -> Result<(), ConversationError> {
        let Some(team) = self.team_profiles() else {
            return Ok(());
        };
        let Some(record) = self.inner.metadata.load(created).await? else {
            return Ok(());
        };
        let OwnerRef::Group(_) = record.owner().subject() else {
            return Ok(());
        };
        if team
            .bindings
            .bound(created)
            .await
            .map_err(unavailable)?
            .is_some()
        {
            return Ok(());
        }
        let Some(bound) = team.bindings.bound(source).await.map_err(unavailable)? else {
            return Ok(());
        };
        let organization = record.organization();
        let set = team
            .profiles
            .read(organization)
            .await
            .map_err(unavailable)?;
        let Some(profile) = set.profiles.get(&bound) else {
            return Ok(());
        };
        let root = team
            .roots
            .groups(organization)
            .await
            .map_err(unavailable)?
            .root;
        let profile_owner = OwnerRef::Group(profile.owner.clone());
        let fact = ProfileFact {
            owner: &profile_owner,
            owner_is_root: profile.owner == root,
            connectors: &[],
        };
        match self.profile_ask(caller, record.owner(), false, fact) {
            AccessDecision::Allow { .. } => {}
            AccessDecision::Deny(AccessDenial::Unavailable) => {
                return Err(ConversationError::Unavailable)
            }
            AccessDecision::Deny(_) => return Ok(()),
        }
        team.bindings
            .bind(organization, created, &bound, &profile.owner)
            .await
            .map_err(unavailable)?;
        Ok(())
    }

    pub(super) async fn forget_profile(
        &self,
        id: &ConversationId,
    ) -> Result<(), ConversationError> {
        match self.team_profiles() {
            Some(team) => team.bindings.unbind(id).await.map_err(unavailable),
            None => Ok(()),
        }
    }
}
