use super::{ConversationCaller, ConversationError, ConversationService, ScorecardSteerPlace};
use crate::application::metadata_target::load_conversation;
use crate::domain::{ChannelId, Conversation, ConversationRole};
use nessa_auth_ports::{
    application::app_credential::is_app_principal,
    domain::{Owner, OwnerRef, PrincipalId},
};
use nessa_conversation_core::{
    scorecard::{
        ScorecardAccessFacts, ScorecardAction, ScorecardCallerKind, ScorecardOwnerKind,
        ScorecardPolicyDecision, ScorecardSendPlace,
    },
    ConversationId,
};

pub const GRANT_READER_SURFACE: &str = "scorecard-grant-reader";

pub(super) struct AuthorizedScorecardTarget {
    pub record: Conversation,
    pub project_id: String,
    pub catalogue_owner_id: String,
}

pub(super) enum AuthorizedSteerEvalScope {
    Personal {
        owner_id: String,
        default_project_only: bool,
    },
    Project {
        project_id: String,
    },
}

impl ConversationService {
    pub(super) async fn authorize_mark_steers_evaluated(
        &self,
        caller: &ConversationCaller,
        project_id: Option<&str>,
    ) -> Result<AuthorizedSteerEvalScope, ConversationError> {
        caller.actor()?;
        let policy = self
            .scorecard_policy()
            .ok_or(ConversationError::MethodUnavailable)?;

        let (
            caller_id,
            caller_kind,
            member_groups,
            grant_capabilities,
            app_acts_for,
            mut app_rights,
            catalogue_owner_id,
        ) = self.build_standalone_scorecard_caller_parts(caller).await?;

        if app_rights.iter().any(|r| r == "projects.change.everywhere")
            && !app_rights.iter().any(|r| r == "sessions.change.everywhere")
        {
            app_rights.push("sessions.change.everywhere".to_owned());
        }

        match project_id {
            None | Some(ChannelId::DEFAULT) => {
                let facts = ScorecardAccessFacts {
                    caller_id,
                    caller_organization: caller.organization_id.as_str().to_owned(),
                    caller_app_namespace: "nessa".to_owned(),
                    caller_kind,
                    member_groups,
                    grant_capabilities,
                    grant_binding_owner: None,
                    app_acts_for,
                    app_rights,
                    target_id: catalogue_owner_id.clone(),
                    target_organization: caller.organization_id.as_str().to_owned(),
                    target_app_namespace: "nessa".to_owned(),
                    target_owner_kind: ScorecardOwnerKind::Person,
                    target_owner_id: catalogue_owner_id.clone(),
                    target_deleted: false,
                    target_decision_helper: false,
                    target_made_for: None,
                    project_owner_kind: None,
                    project_owner_id: None,
                    send_place: Some(ScorecardSendPlace::Everywhere),
                    catalogue_owner_id: Some(catalogue_owner_id.clone()),
                };
                match policy.evaluate(ScorecardAction::SendSteers, &facts) {
                    ScorecardPolicyDecision::Allow { .. } => {
                        Ok(AuthorizedSteerEvalScope::Personal {
                            owner_id: catalogue_owner_id,
                            default_project_only: project_id == Some(ChannelId::DEFAULT),
                        })
                    }
                    ScorecardPolicyDecision::Unavailable => Err(ConversationError::Unavailable),
                    ScorecardPolicyDecision::Deny { policies } => {
                        Err(ConversationError::CapabilitiesRefused { policies })
                    }
                }
            }
            Some(pid) => {
                let channel_id =
                    ChannelId::new(pid).map_err(|_| ConversationError::ChannelNotFound)?;
                let store = self
                    .channel_store()
                    .ok_or(ConversationError::ChannelNotFound)?;
                let channel = store
                    .get(&channel_id)
                    .await?
                    .ok_or(ConversationError::ChannelNotFound)?;
                let (proj_owner_kind, proj_owner_id) = map_owner_parts(channel.owner());
                let facts = ScorecardAccessFacts {
                    caller_id,
                    caller_organization: caller.organization_id.as_str().to_owned(),
                    caller_app_namespace: "nessa".to_owned(),
                    caller_kind,
                    member_groups,
                    grant_capabilities,
                    grant_binding_owner: None,
                    app_acts_for,
                    app_rights,
                    target_id: pid.to_owned(),
                    target_organization: channel.owner().organization().as_str().to_owned(),
                    target_app_namespace: "nessa".to_owned(),
                    target_owner_kind: proj_owner_kind,
                    target_owner_id: proj_owner_id.clone(),
                    target_deleted: false,
                    target_decision_helper: false,
                    target_made_for: None,
                    project_owner_kind: Some(proj_owner_kind),
                    project_owner_id: Some(proj_owner_id),
                    send_place: Some(ScorecardSendPlace::Project),
                    catalogue_owner_id: Some(catalogue_owner_id),
                };
                match policy.evaluate(ScorecardAction::SendSteers, &facts) {
                    ScorecardPolicyDecision::Allow { .. } => {
                        Ok(AuthorizedSteerEvalScope::Project {
                            project_id: pid.to_owned(),
                        })
                    }
                    ScorecardPolicyDecision::Unavailable => Err(ConversationError::Unavailable),
                    ScorecardPolicyDecision::Deny { policies } => {
                        Err(ConversationError::CapabilitiesRefused { policies })
                    }
                }
            }
        }
    }

    pub(super) async fn authorize_scorecard(
        &self,
        caller: &ConversationCaller,
        session_id: &ConversationId,
        action: ScorecardAction,
        send_place: Option<ScorecardSteerPlace>,
    ) -> Result<AuthorizedScorecardTarget, ConversationError> {
        let policy = self
            .scorecard_policy()
            .ok_or(ConversationError::MethodUnavailable)?;
        let record = load_conversation(self.inner.metadata.as_ref(), session_id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        if record.deletion().is_some() {
            return Err(ConversationError::Deleted);
        }

        let project_id = self.project_id_of(session_id).await?;
        let (target_owner_kind, target_owner_id) = map_owner_parts(record.owner());
        let (proj_owner_kind, proj_owner_id) = self
            .resolve_project_owner_parts(&record, &project_id)
            .await?;

        let (
            caller_id,
            caller_kind,
            member_groups,
            grant_capabilities,
            grant_binding_owner,
            app_acts_for,
            app_rights,
            catalogue_owner_id,
            visible_to_caller,
        ) = self
            .build_scorecard_caller_parts(caller, &record, &target_owner_id)
            .await?;

        let (target_id, res_owner_kind, res_owner_id) = match action {
            ScorecardAction::SteersProject => {
                (project_id.clone(), proj_owner_kind, proj_owner_id.clone())
            }
            ScorecardAction::SteersEverywhere => (
                catalogue_owner_id.clone(),
                ScorecardOwnerKind::Person,
                catalogue_owner_id.clone(),
            ),
            _ => (
                session_id.to_string(),
                target_owner_kind,
                target_owner_id.clone(),
            ),
        };

        let facts = ScorecardAccessFacts {
            caller_id,
            caller_organization: caller.organization_id.as_str().to_owned(),
            caller_app_namespace: "nessa".to_owned(),
            caller_kind,
            member_groups,
            grant_capabilities,
            grant_binding_owner,
            app_acts_for,
            app_rights,
            target_id,
            target_organization: record.organization().as_str().to_owned(),
            target_app_namespace: "nessa".to_owned(),
            target_owner_kind: res_owner_kind,
            target_owner_id: res_owner_id,
            target_deleted: record.deletion().is_some(),
            target_decision_helper: record.role() == ConversationRole::DecisionHelper,
            target_made_for: record.made_for().map(|p| p.as_str().to_owned()),
            project_owner_kind: Some(proj_owner_kind),
            project_owner_id: Some(proj_owner_id),
            send_place: send_place.map(map_send_place),
            catalogue_owner_id: Some(catalogue_owner_id.clone()),
        };

        match policy.evaluate(action, &facts) {
            ScorecardPolicyDecision::Allow { .. } => Ok(AuthorizedScorecardTarget {
                record,
                project_id,
                catalogue_owner_id,
            }),
            ScorecardPolicyDecision::Unavailable => Err(ConversationError::Unavailable),
            ScorecardPolicyDecision::Deny { policies } => {
                if visible_to_caller {
                    Err(ConversationError::CapabilitiesRefused { policies })
                } else {
                    Err(ConversationError::NotFound)
                }
            }
        }
    }

    async fn resolve_project_owner_parts(
        &self,
        record: &Conversation,
        project_id: &str,
    ) -> Result<(ScorecardOwnerKind, String), ConversationError> {
        if project_id != ChannelId::DEFAULT {
            if let (Some(store), Ok(channel_id)) =
                (self.channel_store(), ChannelId::new(project_id))
            {
                if let Some(channel) = store.get(&channel_id).await? {
                    return Ok(map_owner_parts(channel.owner()));
                }
            }
        }
        Ok(map_owner_parts(record.owner()))
    }

    #[allow(clippy::type_complexity)]
    async fn build_standalone_scorecard_caller_parts(
        &self,
        caller: &ConversationCaller,
    ) -> Result<
        (
            String,
            ScorecardCallerKind,
            Vec<String>,
            Vec<String>,
            Option<String>,
            Vec<String>,
            String,
        ),
        ConversationError,
    > {
        if caller.surface_id == GRANT_READER_SURFACE || caller.person.is_some() {
            let answerer = caller.answerer().as_str().to_owned();
            return Ok((
                answerer.clone(),
                ScorecardCallerKind::GrantReader,
                Vec::new(),
                Vec::new(),
                None,
                Vec::new(),
                answerer,
            ));
        }

        if is_app_principal(&caller.principal_id) {
            let reach =
                self.writing_app(caller)?
                    .ok_or(ConversationError::CapabilitiesRefused {
                        policies: Vec::new(),
                    })?;
            let mut rights = Vec::new();
            for held in reach.rights.iter() {
                for inc in held.included() {
                    let s = inc.as_str().to_owned();
                    if !rights.contains(&s) {
                        rights.push(s);
                    }
                }
            }
            let groups = self.groups_of_person(&caller.organization_id, &reach.acts_for)?;
            let acts_for = reach.acts_for.as_str().to_owned();
            let app_id = format!("app:{}", reach.app.as_str());
            return Ok((
                app_id,
                ScorecardCallerKind::App,
                groups,
                Vec::new(),
                Some(acts_for.clone()),
                rights,
                acts_for,
            ));
        }

        if let Some(source_conv) = caller
            .surface_id
            .strip_prefix("agent-turn:")
            .and_then(|raw| ConversationId::new(raw).ok())
        {
            if let Some(source_record) =
                load_conversation(self.inner.metadata.as_ref(), &source_conv).await?
            {
                if source_record.role() == ConversationRole::DecisionHelper {
                    let pid = caller.principal_id.as_str().to_owned();
                    return Ok((
                        pid.clone(),
                        ScorecardCallerKind::Helper,
                        Vec::new(),
                        Vec::new(),
                        None,
                        Vec::new(),
                        pid,
                    ));
                }
            }
        }

        let groups = self.groups_of_person(&caller.organization_id, &caller.principal_id)?;
        let pid = caller.principal_id.as_str().to_owned();
        Ok((
            pid.clone(),
            ScorecardCallerKind::Person,
            groups,
            Vec::new(),
            None,
            Vec::new(),
            pid,
        ))
    }

    #[allow(clippy::type_complexity)]
    async fn build_scorecard_caller_parts(
        &self,
        caller: &ConversationCaller,
        record: &Conversation,
        conv_owner_id: &str,
    ) -> Result<
        (
            String,
            ScorecardCallerKind,
            Vec<String>,
            Vec<String>,
            Option<String>,
            Option<String>,
            Vec<String>,
            String,
            bool,
        ),
        ConversationError,
    > {
        if caller.surface_id == GRANT_READER_SURFACE || caller.person.is_some() {
            let answerer = caller.answerer().as_str().to_owned();
            let may_read = caller.surface_id == GRANT_READER_SURFACE
                || self.shared_reader_may_read(record, caller).await;
            let caps = if may_read {
                vec!["read".to_owned()]
            } else {
                Vec::new()
            };
            let binding_owner = may_read.then(|| conv_owner_id.to_owned());
            return Ok((
                answerer.clone(),
                ScorecardCallerKind::GrantReader,
                Vec::new(),
                caps,
                binding_owner,
                None,
                Vec::new(),
                answerer,
                may_read,
            ));
        }

        if is_app_principal(&caller.principal_id) {
            let reach = self
                .writing_app(caller)?
                .ok_or(ConversationError::NotFound)?;
            let mut rights = Vec::new();
            for held in reach.rights.iter() {
                for inc in held.included() {
                    let s = inc.as_str().to_owned();
                    if !rights.contains(&s) {
                        rights.push(s);
                    }
                }
            }
            let groups = self.groups_of_person(&caller.organization_id, &reach.acts_for)?;
            let acts_for = reach.acts_for.as_str().to_owned();
            let app_id = format!("app:{}", reach.app.as_str());
            let owns_session = record.made_for().is_some_and(|m| m.as_str() == app_id)
                && record.owner()
                    == &Owner::person(caller.organization_id.clone(), reach.acts_for.clone());
            return Ok((
                app_id,
                ScorecardCallerKind::App,
                groups,
                Vec::new(),
                None,
                Some(acts_for.clone()),
                rights,
                acts_for,
                owns_session,
            ));
        }

        if let Some(source_conv) = caller
            .surface_id
            .strip_prefix("agent-turn:")
            .and_then(|raw| ConversationId::new(raw).ok())
        {
            if let Some(source_record) =
                load_conversation(self.inner.metadata.as_ref(), &source_conv).await?
            {
                if source_record.role() == ConversationRole::DecisionHelper {
                    let pid = caller.principal_id.as_str().to_owned();
                    return Ok((
                        pid.clone(),
                        ScorecardCallerKind::Helper,
                        Vec::new(),
                        Vec::new(),
                        None,
                        None,
                        Vec::new(),
                        pid,
                        true,
                    ));
                }
            }
        }

        let groups = self.groups_of_person(&caller.organization_id, &caller.principal_id)?;
        let pid = caller.principal_id.as_str().to_owned();
        let may_read = self.access().admit(record, caller).is_ok();
        Ok((
            pid.clone(),
            ScorecardCallerKind::Person,
            groups,
            Vec::new(),
            None,
            None,
            Vec::new(),
            pid,
            may_read,
        ))
    }

    async fn shared_reader_may_read(
        &self,
        record: &Conversation,
        caller: &ConversationCaller,
    ) -> bool {
        if self.access().admit(record, caller).is_ok() {
            return true;
        }
        let Some(person) = caller.person.as_ref() else {
            return false;
        };
        let as_person = ConversationCaller {
            principal_id: person.clone(),
            person: None,
            ..caller.clone()
        };
        self.access().admit(record, &as_person).is_ok()
    }

    fn groups_of_person(
        &self,
        organization: &nessa_auth_ports::domain::OrganizationId,
        principal: &PrincipalId,
    ) -> Result<Vec<String>, ConversationError> {
        let Some(closure) = self.group_closure() else {
            return Ok(Vec::new());
        };
        closure
            .closure(organization, principal)
            .map(|c| {
                c.groups
                    .into_iter()
                    .map(|g| g.as_str().to_owned())
                    .collect()
            })
            .map_err(|_| ConversationError::Unavailable)
    }
}

fn map_owner_parts(owner: &Owner) -> (ScorecardOwnerKind, String) {
    match owner.subject() {
        OwnerRef::Person(p) => (ScorecardOwnerKind::Person, p.as_str().to_owned()),
        OwnerRef::Group(g) => (ScorecardOwnerKind::Group, g.as_str().to_owned()),
    }
}

fn map_send_place(place: ScorecardSteerPlace) -> ScorecardSendPlace {
    match place {
        ScorecardSteerPlace::Chat => ScorecardSendPlace::Chat,
        ScorecardSteerPlace::Project => ScorecardSendPlace::Project,
        ScorecardSteerPlace::Everywhere => ScorecardSendPlace::Everywhere,
    }
}
