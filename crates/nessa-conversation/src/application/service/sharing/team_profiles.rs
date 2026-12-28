use super::super::records::SelectionHeld;
use super::super::sending::turn_origins::TurnOrigin;
use super::super::{
    supervised, ChannelError, ConversationCaller, ConversationError, ConversationService,
};
use super::team_models::Running;
use crate::application::agent_profiles::{
    profile_for_turn, AgentProfile, BindingApplied, BindingRequest, TeamProfiles,
    TurnProfileRefusal,
};
use crate::application::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    ProfileFact, RequestShape,
};
use crate::application::{TeamTurnStart, TurnBy};
use crate::domain::{Conversation, ProfileId};
use nessa_agent_domain::agent_execution::executions::{ExecutionId, HostTurnFacts};
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_auth_ports::{domain::AppNamespace, domain::GroupId, domain::Owner, domain::OwnerRef};
use nessa_auth_ports::{domain::OrganizationId, domain::PrincipalId};
use nessa_conversation_core::ConversationId;
use nessa_mcp_authorization::application::team_connectors::TeamStoreError;
use nessa_session_view::domain::ConversationApprovalMode;
use nessa_types::agents::AgentId;
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::application::service) enum ChangedBy {
    Person,
    Profile { admitted: bool },
}

fn alignment_request(execution: &ExecutionId, from: &Conversation, to: &AgentProfile) -> String {
    let mut digest = Sha256::new();
    for part in [
        execution.as_str(),
        from.agent().as_ref().map_or("", AgentId::name),
        from.model().as_str(),
        to.id.as_str(),
        to.agent.name(),
        to.model.as_str(),
    ] {
        digest.update((part.len() as u64).to_be_bytes());
        digest.update(part.as_bytes());
    }
    let hex: String = digest
        .finalize()
        .iter()
        .take(16)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("profile-{hex}")
}

#[derive(Debug)]
pub(in crate::application::service) struct ProfileMoves {
    unbind: Vec<ConversationId>,
    bind: Vec<(ConversationId, ProfileId, GroupId)>,
}

fn unavailable(error: TeamStoreError) -> ConversationError {
    tracing::warn!(%error, "team profiles could not be read or saved");
    ConversationError::Unavailable
}

fn binding_result(result: BindingApplied) -> Result<bool, ConversationError> {
    match result {
        BindingApplied::Committed => Ok(true),
        BindingApplied::Unchanged => Ok(false),
        BindingApplied::RequestReused => Err(ConversationError::IdempotencyConflict),
        BindingApplied::ProfileGone => Err(ConversationError::ProfileNotUsable),
    }
}

impl ConversationService {
    pub fn bind_team_profiles(&self, team: TeamProfiles) {
        assert!(
            self.inner.sharing.team_profiles.set(team).is_ok(),
            "team_profiles wired once"
        );
    }

    pub(in crate::application::service) fn team_profiles(&self) -> Option<&TeamProfiles> {
        self.inner.sharing.team_profiles.get()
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
                project_lead: None,
                asked_of: None,
                agent: None,
                made_for: None,
                full_access: false,
                decision_helper: false,
            },
            held: None,
            request: RequestShape {
                profile: Some(fact),
                ..RequestShape::default()
            },
            target: None,
        })
    }

    pub(in crate::application::service) fn may_bind(
        &self,
        caller: &ConversationCaller,
        owner: &Owner,
        deleted: bool,
        profile: &AgentProfile,
        root: &GroupId,
    ) -> Option<bool> {
        let profile_owner = OwnerRef::Group(profile.owner.clone());
        let fact = ProfileFact {
            owner: &profile_owner,
            owner_is_root: &profile.owner == root,
            connectors: &[],
        };
        match self.profile_ask(caller, owner, deleted, fact) {
            AccessDecision::Allow { .. } => Some(true),
            AccessDecision::Deny(AccessDenial::Unavailable) => None,
            AccessDecision::Deny(_) => Some(false),
        }
    }

    pub async fn set_profile(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        profile: ProfileId,
        if_unbound: bool,
    ) -> Result<bool, ConversationError> {
        let service = self.clone();
        supervised(async move {
            service
                .set_profile_admitted(id, caller, profile, if_unbound)
                .await
        })
        .await
    }

    async fn set_profile_admitted(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        profile: ProfileId,
        if_unbound: bool,
    ) -> Result<bool, ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        let team = self.team_profiles().ok_or(ConversationError::Unavailable)?;
        let _mode = self.inner.records.mode_changes().lock(&id).await;
        let _steady = self.inner.owner_moves.steady().await;
        let record = crate::application::load_conversation(self.inner.metadata.as_ref(), &id)
            .await?
            .filter(|record| record.organization() == &caller.organization_id)
            .ok_or(ConversationError::NotFound)?;
        self.access()
            .admit(&record, &caller)
            .map_err(ConversationError::from)?;
        if record.deletion().is_some() {
            return Err(ConversationError::Deleted);
        }
        let request = BindingRequest {
            principal: caller.principal_id.clone(),
            id: caller.action_id.clone(),
            if_unbound,
        };
        if let Some(reply) = team
            .bindings
            .binding_reply(&caller.organization_id, &id, &profile, &request)
            .await
            .map_err(unavailable)?
        {
            return binding_result(reply);
        }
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
        match self.may_bind(
            &caller,
            record.owner(),
            record.deletion().is_some(),
            chosen,
            &root,
        ) {
            Some(true) => {}
            Some(false) => return Err(ConversationError::ProfileNotUsable),
            None => return Err(ConversationError::Unavailable),
        }
        let result = team
            .bindings
            .bind(
                &caller.organization_id,
                &id,
                &profile,
                &chosen.owner,
                Some(&request),
            )
            .await
            .map_err(unavailable)?;
        binding_result(result)
    }

    pub(in crate::application::service) async fn turn_profile(
        &self,
        record: &Conversation,
    ) -> Result<Option<TeamTurnStart>, ConversationError> {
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
            Ok(profile) => Ok(Some(TeamTurnStart {
                profile: profile.clone(),
                revision: set.revision,
                owner: owner.clone(),
                root,
            })),
            Err(TurnProfileRefusal::Required) => Err(ConversationError::ProfileRequired),
            Err(TurnProfileRefusal::NotUsable) => Err(ConversationError::ProfileNotUsable),
        }
    }

    pub(in crate::application::service) fn may_choose_runtime(
        &self,
        caller: &ConversationCaller,
        record: &Conversation,
    ) -> Result<(), ConversationError> {
        let decision = self.inner.access_policy.evaluate(&AccessAsk {
            subject: AccessSubject::Person {
                organization: &caller.organization_id,
                principal: &caller.principal_id,
                app_namespace: &AppNamespace::DEFAULT,
            },
            action: AccessAction::ChooseRuntime,
            resource: AccessResource::Conversation {
                id: None,
                owner: record.owner(),
                app_namespace: record.app_namespace(),
                deleted: record.deletion().is_some(),
                created_by: None,
                project_lead: None,
                asked_of: None,
                agent: None,
                made_for: record.made_for(),
                full_access: record.approval_mode() == ConversationApprovalMode::Full,
                decision_helper: record.is_decision_helper(),
            },
            held: None,
            request: RequestShape {
                team_profiles: self.team_profiles().is_some(),
                ..RequestShape::default()
            },
            target: None,
        });
        match decision {
            AccessDecision::Allow { .. } => Ok(()),
            AccessDecision::Deny(AccessDenial::Unavailable) => Err(ConversationError::Unavailable),
            AccessDecision::Deny(_) => Err(ConversationError::ProfileNotUsable),
        }
    }

    pub(in crate::application::service) fn profile_governs(&self, record: &Conversation) -> bool {
        self.profiles_govern(record.owner())
    }

    pub(in crate::application::service) fn profiles_govern(&self, owner: &Owner) -> bool {
        self.team_profiles().is_some() && matches!(owner.subject(), OwnerRef::Group(_))
    }

    pub(in crate::application::service) async fn align_to_profile(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        execution: &ExecutionId,
        admitted: bool,
    ) {
        if let Err(error) = self.try_align(id, caller, execution, admitted).await {
            tracing::warn!(conversation_id = %id, ?error, "a team chat was not moved to its profile's agent and model; the turn runs on what the chat runs");
        }
    }

    async fn try_align(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        execution: &ExecutionId,
        admitted: bool,
    ) -> Result<(), ConversationError> {
        if self.team_profiles().is_none() {
            return Ok(());
        }
        let hold = self
            .hold_selection(id, ChangedBy::Profile { admitted })
            .await?;
        let Some(record) = self.inner.metadata.load(id).await? else {
            return Ok(());
        };
        let Ok(Some(start)) = self.turn_profile(&record).await else {
            return Ok(());
        };
        self.align_profile_held(hold.held(), &record, caller, execution, &start)
            .await
    }

    pub(in crate::application::service) async fn align_profile_held(
        &self,
        held: SelectionHeld<'_>,
        record: &Conversation,
        caller: &ConversationCaller,
        execution: &ExecutionId,
        start: &TeamTurnStart,
    ) -> Result<(), ConversationError> {
        let id = record.id();
        let profile = &start.profile;
        if start.runs(record.agent(), record.model())
            || self.inner.metadata.pending_mode_change(id).await?.is_some()
            || self
                .inner
                .metadata
                .pending_model_change(id)
                .await?
                .is_some()
            || self
                .inner
                .metadata
                .pending_agent_switch(id)
                .await?
                .is_some()
            || self.holds_work(id).await?
            || !self
                .team_offers(start, Running::of(profile, record.organization()), None)
                .await?
        {
            return Ok(());
        }
        self.prepare_restored_history(id).await?;
        let aligning = ConversationCaller {
            action_id: alignment_request(execution, record, profile),
            ..caller.clone()
        };
        let by = ChangedBy::Profile { admitted: true };
        let changed = if record.agent() == Some(profile.agent) {
            self.select_model(
                held,
                id,
                &aligning,
                Some(profile.agent),
                profile.model.clone(),
                by,
            )
            .await
            .map(|_| true)
        } else {
            self.select_agent(
                held,
                id,
                &aligning,
                profile.agent,
                profile.model.clone(),
                by,
            )
            .await
            .map(|mode| mode.is_some())
        };
        match changed {
            Ok(true) | Err(ConversationError::TurnRunning) => Ok(()),
            Ok(false) => Err(ConversationError::ModelChangeNotApplied),
            Err(error) => Err(error),
        }
    }

    pub(in crate::application::service) async fn team_turn_facts(
        &self,
        start: &TeamTurnStart,
        id: &ConversationId,
        organization: &OrganizationId,
        asked_by: &ActionContext,
        origin: Option<&TurnOrigin>,
    ) -> Result<HostTurnFacts, ConversationError> {
        let team = self.team_profiles().ok_or(ConversationError::Unavailable)?;
        let origin_kind = origin
            .map(TurnOrigin::launch_kind)
            .ok_or(ConversationError::Unavailable)?;
        let record = self
            .inner
            .metadata
            .load(id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        let agent = record.agent().ok_or(ConversationError::AgentUnsupported)?;
        let accounts = team
            .accounts
            .read(organization)
            .await
            .map_err(unavailable)?;
        let provider = start.paid(agent, &accounts)?;
        let running = Running {
            organization,
            agent,
            model: record.model(),
        };
        self.admit_team_model(start, running, id, asked_by).await?;
        let prices = team.prices.stamp(provider, record.model()).await?;
        let initiator = &PrincipalId::new(asked_by.principal_id())
            .map_err(|_| ConversationError::InvalidInput)?;
        start
            .facts(
                agent,
                record.model(),
                &accounts,
                TurnBy {
                    organization,
                    initiator,
                    origin_kind,
                },
                prices,
            )?
            .encode()
            .map_err(|error| {
                tracing::warn!(%error, "a team turn's facts could not be written");
                ConversationError::Unavailable
            })
    }

    pub(in crate::application::service) async fn plan_profile_moves(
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
            self.may_bind(caller, to, false, profile, &root)
                .ok_or(ChannelError::Unavailable)
        };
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

    pub(in crate::application::service) async fn apply_profile_moves(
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
                .bind(&caller.organization_id, id, profile, owner, None)
                .await
                .map_err(|_| ChannelError::Unavailable)?
            {
                BindingApplied::Committed | BindingApplied::Unchanged => {}
                BindingApplied::RequestReused => return Err(ChannelError::Unavailable),
                BindingApplied::ProfileGone => return Err(ChannelError::ProfileNotUsable),
            }
        }
        Ok(())
    }

    pub(in crate::application::service) fn refuse_hosted_person_work(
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

    pub(crate) async fn inherit_profile(
        &self,
        caller: &ConversationCaller,
        source: &ConversationId,
        created: &ConversationId,
    ) -> Result<(), ConversationError> {
        let Some(team) = self.team_profiles() else {
            return Ok(());
        };
        let _steady = self.inner.owner_moves.steady().await;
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
        match self.may_bind(caller, record.owner(), false, profile, &root) {
            Some(true) => {}
            Some(false) => return Ok(()),
            None => return Err(ConversationError::Unavailable),
        }
        team.bindings
            .bind(organization, created, &bound, &profile.owner, None)
            .await
            .map_err(unavailable)?;
        Ok(())
    }

    pub(in crate::application::service) async fn forget_profile(
        &self,
        id: &ConversationId,
        organization: &OrganizationId,
    ) -> Result<(), ConversationError> {
        match self.team_profiles() {
            Some(team) => team
                .bindings
                .erase(organization, id)
                .await
                .map_err(unavailable),
            None => Ok(()),
        }
    }
}

impl ConversationService {
    pub async fn running_turn_facts(
        &self,
        conversation: &str,
        execution: &str,
    ) -> Option<nessa_agent_launch::protocol::TurnFactsRecord> {
        let id = ConversationId::new(conversation).ok()?;
        let live = self.live(&id).await?;
        let snapshot = live.agent.session().snapshot().await?;
        let record = super::super::sending::running::running_invocation(&snapshot)
            .filter(|record| record.request.execution_id.as_str() == execution)?;
        nessa_agent_launch::protocol::TurnFactsRecord::decode(
            record.host_facts.as_ref()?.as_bytes(),
        )
    }
}
