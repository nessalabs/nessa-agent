use super::{ConversationCaller, ConversationError, ConversationService, ScorecardSteerPlace};
use crate::application::metadata_target::load_conversation;
use crate::domain::{ChannelId, Conversation, ConversationRole};
use nessa_auth_ports::{
    application::app_credential::is_app_principal,
    domain::{Owner, PrincipalId},
};
use nessa_chat_ports::scorecard::{
    build_session_scorecard_access_facts, map_scorecard_owner_parts, ScorecardCallerFacts,
    ScorecardSessionTargetFacts,
};
use nessa_conversation_core::{
    scorecard::{
        ScorecardAction, ScorecardCallerKind, ScorecardOwnerKind, ScorecardPolicyDecision,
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
        let (caller_facts, _) = self.resolve_scorecard_caller_facts(caller, None).await?;
        let caller_facts = caller_facts.with_project_eval_rights();
        let catalogue_owner_id = caller_facts.catalogue_owner_id.clone();

        match project_id {
            None | Some(ChannelId::DEFAULT) => {
                let facts = caller_facts.into_personal_eval_access_facts();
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
                let (proj_owner_kind, proj_owner_id) = map_scorecard_owner_parts(channel.owner());
                let facts = caller_facts.into_project_eval_access_facts(
                    pid,
                    channel.owner().organization().as_str(),
                    proj_owner_kind,
                    proj_owner_id,
                );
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
        let target_owner = map_scorecard_owner_parts(record.owner());
        let project_owner = self
            .resolve_project_owner_parts(&record, &project_id)
            .await?;
        let (caller_facts, visible_to_caller) = self
            .resolve_scorecard_caller_facts(caller, Some((&record, &target_owner.1)))
            .await?;
        let catalogue_owner_id = caller_facts.catalogue_owner_id.clone();
        let session_str = session_id.to_string();
        let facts = build_session_scorecard_access_facts(
            caller_facts,
            ScorecardSessionTargetFacts {
                action,
                send_place,
                session_id: &session_str,
                project_id: &project_id,
                target_organization: record.organization().as_str(),
                target_owner,
                project_owner,
                target_deleted: record.deletion().is_some(),
                target_decision_helper: record.role() == ConversationRole::DecisionHelper,
                target_made_for: record.made_for().map(|p| p.as_str().to_owned()),
            },
        );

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
                    return Ok(map_scorecard_owner_parts(channel.owner()));
                }
            }
        }
        Ok(map_scorecard_owner_parts(record.owner()))
    }

    async fn resolve_scorecard_caller_facts(
        &self,
        caller: &ConversationCaller,
        target: Option<(&Conversation, &str)>,
    ) -> Result<(ScorecardCallerFacts, bool), ConversationError> {
        let org = caller.organization_id.as_str().to_owned();
        if caller.surface_id == GRANT_READER_SURFACE || caller.person.is_some() {
            let answerer = caller.answerer().as_str().to_owned();
            let (caps, binding_owner, visible) = match target {
                Some((record, conv_owner_id)) => {
                    let may_read = caller.surface_id == GRANT_READER_SURFACE
                        || self.shared_reader_may_read(record, caller).await;
                    let caps = if may_read {
                        vec!["read".to_owned()]
                    } else {
                        Vec::new()
                    };
                    (caps, may_read.then(|| conv_owner_id.to_owned()), may_read)
                }
                None => (Vec::new(), None, false),
            };
            return Ok((
                ScorecardCallerFacts {
                    caller_id: answerer.clone(),
                    caller_organization: org,
                    caller_kind: ScorecardCallerKind::GrantReader,
                    member_groups: Vec::new(),
                    grant_capabilities: caps,
                    grant_binding_owner: binding_owner,
                    app_acts_for: None,
                    app_rights: Vec::new(),
                    catalogue_owner_id: answerer,
                },
                visible,
            ));
        }

        if is_app_principal(&caller.principal_id) {
            let missing_err = if target.is_some() {
                ConversationError::NotFound
            } else {
                ConversationError::CapabilitiesRefused {
                    policies: Vec::new(),
                }
            };
            let reach = self.writing_app(caller)?.ok_or(missing_err)?;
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
            let visible = target.is_some_and(|(record, _)| {
                record.made_for().is_some_and(|m| m.as_str() == app_id)
                    && record.owner()
                        == &Owner::person(caller.organization_id.clone(), reach.acts_for.clone())
            });
            return Ok((
                ScorecardCallerFacts {
                    caller_id: app_id,
                    caller_organization: org,
                    caller_kind: ScorecardCallerKind::App,
                    member_groups: groups,
                    grant_capabilities: Vec::new(),
                    grant_binding_owner: None,
                    app_acts_for: Some(acts_for.clone()),
                    app_rights: rights,
                    catalogue_owner_id: acts_for,
                },
                visible,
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
                        ScorecardCallerFacts {
                            caller_id: pid.clone(),
                            caller_organization: org,
                            caller_kind: ScorecardCallerKind::Helper,
                            member_groups: Vec::new(),
                            grant_capabilities: Vec::new(),
                            grant_binding_owner: None,
                            app_acts_for: None,
                            app_rights: Vec::new(),
                            catalogue_owner_id: pid,
                        },
                        true,
                    ));
                }
            }
        }

        let groups = self.groups_of_person(&caller.organization_id, &caller.principal_id)?;
        let pid = caller.principal_id.as_str().to_owned();
        let visible = target.is_some_and(|(record, _)| self.access().admit(record, caller).is_ok());
        Ok((
            ScorecardCallerFacts {
                caller_id: pid.clone(),
                caller_organization: org,
                caller_kind: ScorecardCallerKind::Person,
                member_groups: groups,
                grant_capabilities: Vec::new(),
                grant_binding_owner: None,
                app_acts_for: None,
                app_rights: Vec::new(),
                catalogue_owner_id: pid,
            },
            visible,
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
