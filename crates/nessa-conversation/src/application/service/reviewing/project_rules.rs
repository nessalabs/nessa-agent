use nessa_agent_domain::agent_execution::executions::Initiator;
use nessa_agent_domain::agent_execution::prompts::{ProjectRuleContext, UserMessage};
use nessa_agent_ports::agent_execution::sessions::NoteDelivery;
use nessa_auth_ports::domain::{AppNamespace, OrganizationId, Owner, OwnerRef, PrincipalId};
use nessa_conversation_core::decision_explain::cut_utf8_prefix;
use nessa_conversation_core::project_rules::{
    can_open_rule_question, has_stale_rule_basis, normalize_topic_key, proposal_is_stale,
    resolve_rule_question_target, rules_are_personal, validate_cited_bases, BasisValidation,
    RuleBasisRef, RuleSnapshot, RuleState, RuleWriteError, ALL_PROJECTS, MAX_RULES_IN_FORCE,
    MAX_RULE_ID_BYTES, MAX_RULE_SOURCE_LABEL_BYTES, MAX_RULE_TEXT_BYTES,
};
use nessa_conversation_core::ConversationId;
use nessa_session_view::domain::{ConversationSummary, SettledAsk};
use nessa_session_view::view::{
    is_interaction_key, AssumptionBasis, AutoPick, DecisionActor, OwnerAsk, OwnerAskChoice,
    OwnerAskKind, OwnerDecisionOutcome, MAX_ASK_LINE_BYTES, MAX_ASK_QUESTION_BYTES,
    MAX_AUTO_PICK_SECONDS, MIN_AUTO_PICK_SECONDS,
};
use serde_json::{json, Value};

use super::super::{load_conversation, ConversationCaller, ConversationError, ConversationService};
use crate::application::access_policy::{
    AccessAction, AccessAsk, AccessDecision, AccessResource, AccessSubject, RequestShape,
    RuleChangeActor, RuleChangeFact, RuleChangeOp,
};
use crate::application::{
    HelperSettingsChange, ProjectRuleWrite, RuleBasisRefusal, RuleQuestionResolution,
    StoredHelperSettings, StoredProjectRule, StoredProjectRuleProposal, StoredRuleQuestion,
    StoredRuleSource,
};
use crate::domain::ChannelId;

pub const PROJECT_RULES_TOOL: &str = "project_rules";
pub const RULE_QUESTION_CONFIRM_LABEL: &str = "Make it a rule";
pub const RULE_QUESTION_DECLINE_LABEL: &str = "Ask me each time";
pub const RULE_QUESTION_ONCE_LABEL: &str = "Just this once";
const MAX_VISION_URL_BYTES: usize = 512;
const MAX_CONTENT_HASH_BYTES: usize = 128;
const MAX_SOURCE_JSON_BYTES: usize = 2048;
const _: () = assert!(UserMessage::MAX_PROJECT_RULES == MAX_RULES_IN_FORCE);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleChangeNotice {
    pub organization_id: OrganizationId,
    pub project_id: String,
    pub owner_principal: Option<PrincipalId>,
    pub rule_id: Option<String>,
    pub rev: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionExplainedEvent {
    pub organization_id: OrganizationId,
    pub project_id: String,
    pub conversation_id: ConversationId,
    pub ask_id: String,
    pub asked_of: Option<String>,
    pub reason: String,
    pub explained_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleConfirmedEvent {
    pub organization_id: OrganizationId,
    pub project_id: String,
    pub personal_to: Option<PrincipalId>,
    pub rule_id: String,
    pub rev: u64,
    pub text: String,
    pub source: StoredRuleSource,
}

pub trait DecisionHelperHook: Send + Sync {
    fn on_decision_explained(&self, event: DecisionExplainedEvent);
    fn on_rule_confirmed(&self, event: RuleConfirmedEvent);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectRuleProposalView {
    pub proposal: StoredProjectRuleProposal,
    pub stale: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectRulesRead {
    pub project_id: String,
    pub rules: Vec<StoredProjectRule>,
    pub proposals: Vec<ProjectRuleProposalView>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleChangeRequest {
    pub project_id: String,
    pub op: RuleChangeOp,
    pub rule_id: Option<String>,
    pub proposal_id: Option<String>,
    pub base_rev: Option<u64>,
    pub text: Option<String>,
    pub source: Option<StoredRuleSource>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleChangeOutcome {
    pub project_id: String,
    pub rule: Option<StoredProjectRule>,
    pub proposal: Option<ProjectRuleProposalView>,
    pub ask_id: Option<String>,
}

struct ResolvedProject {
    project_id: String,
    channel_id: Option<ChannelId>,
    owner: Owner,
    made_for: Option<PrincipalId>,
    coordinator_id: Option<ConversationId>,
}

pub fn rule_told_to_agent(rule: &StoredProjectRule) -> serde_json::Value {
    let mut told = json!({ "id": rule.id, "rev": rule.rev, "text": rule.text });
    if rule.project_id == ALL_PROJECTS {
        told["forAllProjects"] = json!(true);
    }
    told
}

fn clean_rule_text(raw: Option<String>) -> Result<String, ConversationError> {
    let raw = raw.ok_or(ConversationError::InvalidInput)?;
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > MAX_RULE_TEXT_BYTES
        || trimmed.chars().any(char::is_control)
    {
        return Err(ConversationError::InvalidInput);
    }
    Ok(trimmed.to_owned())
}

fn clean_rule_id(raw: &str) -> Result<&str, ConversationError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > MAX_RULE_ID_BYTES
        || trimmed.chars().any(char::is_control)
    {
        return Err(ConversationError::InvalidInput);
    }
    Ok(trimmed)
}

fn owner_scope_for_owner<'a>(project_id: &str, owner: &'a Owner) -> &'a str {
    if rules_are_personal(project_id) {
        match owner.subject() {
            OwnerRef::Person(principal) => principal.as_str(),
            OwnerRef::Group(group) => group.as_str(),
        }
    } else {
        ""
    }
}

fn notice_owner_for(project_id: &str, owner: &Owner) -> Option<PrincipalId> {
    if rules_are_personal(project_id) {
        match owner.subject() {
            OwnerRef::Person(principal) => Some(principal.clone()),
            OwnerRef::Group(_) => None,
        }
    } else {
        None
    }
}

fn clean_optional_bounded(
    raw: Option<String>,
    max_bytes: usize,
) -> Result<Option<String>, ConversationError> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > max_bytes || trimmed.chars().any(char::is_control) {
        return Err(ConversationError::InvalidInput);
    }
    Ok(Some(trimmed.to_owned()))
}

fn default_source(source: Option<StoredRuleSource>) -> Result<StoredRuleSource, ConversationError> {
    let source = source.unwrap_or_else(|| StoredRuleSource {
        kind: "manual".to_owned(),
        label: "Project rule".to_owned(),
        ask_id: None,
        assumption: None,
        vision_url: None,
        content_hash: None,
    });
    if !matches!(
        source.kind.as_str(),
        "vision_doc"
            | "decision_ask"
            | "confirmed_assumption"
            | "rule_question"
            | "helper_note"
            | "manual"
    ) {
        return Err(ConversationError::InvalidInput);
    }
    let label = source.label.trim();
    if label.is_empty()
        || label.len() > MAX_RULE_SOURCE_LABEL_BYTES
        || label.chars().any(char::is_control)
    {
        return Err(ConversationError::InvalidInput);
    }
    if let Some(ask_id) = source.ask_id.as_deref() {
        if !is_interaction_key(ask_id) {
            return Err(ConversationError::InvalidInput);
        }
    }
    if let Some(assumption) = source.assumption {
        if assumption > 3 {
            return Err(ConversationError::InvalidInput);
        }
    }
    let vision_url = clean_optional_bounded(source.vision_url, MAX_VISION_URL_BYTES)?;
    let content_hash = clean_optional_bounded(source.content_hash, MAX_CONTENT_HASH_BYTES)?;
    let cleaned = StoredRuleSource {
        kind: source.kind,
        label: label.to_owned(),
        ask_id: source.ask_id,
        assumption: source.assumption,
        vision_url,
        content_hash,
    };
    let encoded = serde_json::to_string(&cleaned).map_err(|_| ConversationError::InvalidInput)?;
    if encoded.len() > MAX_SOURCE_JSON_BYTES {
        return Err(ConversationError::InvalidInput);
    }
    Ok(cleaned)
}

fn new_rule_id() -> String {
    format!("rul_{}", uuid::Uuid::new_v4().simple())
}

fn new_proposal_id() -> String {
    format!("prp_{}", uuid::Uuid::new_v4().simple())
}

fn new_ask_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

pub(crate) fn snapshots_of(rules: &[StoredProjectRule]) -> Vec<RuleSnapshot<&str>> {
    rules
        .iter()
        .map(|rule| RuleSnapshot {
            id: rule.id.as_str(),
            state: rule.state,
            rev: rule.rev,
        })
        .collect()
}

pub(crate) fn decorate_proposals(
    rules: &[StoredProjectRule],
    proposals: Vec<StoredProjectRuleProposal>,
) -> Vec<ProjectRuleProposalView> {
    let snapshots = snapshots_of(rules);
    proposals
        .into_iter()
        .map(|proposal| {
            let target = proposal.rule_id.as_deref().map(|id| RuleBasisRef {
                id,
                rev: proposal.base_rev,
            });
            let stale = proposal_is_stale(&snapshots, target.as_ref());
            ProjectRuleProposalView { proposal, stale }
        })
        .collect()
}

pub fn format_stale_rule_basis(refusal: &RuleBasisRefusal) -> Value {
    match (
        refusal.current_state,
        refusal.current_rev,
        refusal.current_text.as_deref(),
    ) {
        (Some(RuleState::Confirmed), Some(current_rev), Some(current_text)) => json!({
            "error": "stale_rule_basis",
            "ruleId": refusal.rule_id,
            "citedRev": refusal.cited_rev,
            "currentState": "confirmed",
            "currentRev": current_rev,
            "currentText": current_text,
            "message": format!(
                "Rule {} is now at rev {} (you cited rev {}): \"{}\". Re-read rules with project_rules and ask again.",
                refusal.rule_id, current_rev, refusal.cited_rev, current_text
            )
        }),
        (Some(state), Some(current_rev), Some(current_text)) => json!({
            "error": "stale_rule_basis",
            "ruleId": refusal.rule_id,
            "citedRev": refusal.cited_rev,
            "currentState": state.as_str(),
            "currentRev": current_rev,
            "currentText": current_text,
            "message": format!(
                "Rule {} is {} at rev {} (\"{}\") and is no longer confirmed. Re-read rules with project_rules and ask again.",
                refusal.rule_id, state.as_str(), current_rev, current_text
            )
        }),
        _ => json!({
            "error": "stale_rule_basis",
            "ruleId": refusal.rule_id,
            "citedRev": refusal.cited_rev,
            "currentState": "missing",
            "message": format!(
                "Rule {} is not a confirmed rule in this project. Call project_rules to see current confirmed rules.",
                refusal.rule_id
            )
        }),
    }
}

impl ConversationService {
    pub fn subscribe_rule_changes(&self) -> tokio::sync::broadcast::Receiver<RuleChangeNotice> {
        self.inner.reviewing.rule_changes.subscribe()
    }

    pub(in crate::application::service) fn notify_decision_explained(
        &self,
        event: DecisionExplainedEvent,
    ) {
        if let Some(hook) = self.inner.reviewing.decision_helper_hook.as_ref() {
            hook.on_decision_explained(event);
        }
        self.inner.reviewing.owed_helper_turns_wakeup.notify_one();
    }

    fn notify_rule_confirmed(&self, event: RuleConfirmedEvent) {
        if let Some(hook) = self.inner.reviewing.decision_helper_hook.as_ref() {
            hook.on_rule_confirmed(event.clone());
        }
        let service = self.clone();
        self.spawn_task(async move {
            service.convert_notes_on_rule_confirmed(&event).await;
        });
    }

    fn project_person(
        &self,
        caller: &ConversationCaller,
    ) -> Result<PrincipalId, ConversationError> {
        match &caller.person {
            Some(person) => Ok(person.clone()),
            None => self.catalogue_person(caller).map_err(|error| match error {
                ConversationError::NotFound => ConversationError::ChannelNotFound,
                other => other,
            }),
        }
    }

    async fn resolve_project(
        &self,
        caller: &ConversationCaller,
        project_id: &str,
    ) -> Result<ResolvedProject, ConversationError> {
        if rules_are_personal(project_id) {
            let person = self.project_person(caller)?;
            return Ok(ResolvedProject {
                project_id: project_id.to_owned(),
                channel_id: None,
                owner: Owner::person(caller.organization_id.clone(), person),
                made_for: None,
                coordinator_id: None,
            });
        }
        let channel_id = ChannelId::new(project_id).map_err(|_| ConversationError::InvalidInput)?;
        let Some(channels) = self.channel_store() else {
            return Err(ConversationError::ChannelNotFound);
        };
        let Some(channel) = channels.get(&channel_id).await? else {
            return Err(ConversationError::ChannelNotFound);
        };
        if channel.owner().organization() != &caller.organization_id {
            return Err(ConversationError::ChannelNotFound);
        }
        Ok(ResolvedProject {
            project_id: channel.id().as_str().to_owned(),
            channel_id: Some(channel_id),
            owner: channel.owner().clone(),
            made_for: channel.made_for_app().cloned(),
            coordinator_id: Some(channel.coordinator_id()),
        })
    }

    pub async fn admits_project_read(
        &self,
        caller: &ConversationCaller,
        project_id: &str,
    ) -> Result<bool, ConversationError> {
        if project_id == ALL_PROJECTS {
            return Ok(false);
        }
        self.admits_rules_read(caller, project_id).await
    }

    pub async fn admits_rules_read(
        &self,
        caller: &ConversationCaller,
        project_id: &str,
    ) -> Result<bool, ConversationError> {
        let resolved = match self.resolve_project(caller, project_id).await {
            Ok(resolved) => resolved,
            Err(ConversationError::ChannelNotFound | ConversationError::InvalidInput) => {
                return Ok(false);
            }
            Err(error) => return Err(error),
        };
        self.admits_reading(caller, &resolved)
    }

    fn admits_reading(
        &self,
        caller: &ConversationCaller,
        resolved: &ResolvedProject,
    ) -> Result<bool, ConversationError> {
        let decision = self.inner.access_policy.evaluate(&AccessAsk {
            subject: AccessSubject::Person {
                organization: &caller.organization_id,
                principal: caller.answerer(),
                app_namespace: &AppNamespace::DEFAULT,
            },
            action: AccessAction::ChannelRead,
            resource: AccessResource::Channel {
                id: resolved.channel_id.as_ref(),
                owner: &resolved.owner,
                made_for: resolved.made_for.as_ref(),
            },
            held: None,
            request: RequestShape::default(),
            target: None,
        });
        match decision {
            AccessDecision::Allow { .. } => Ok(true),
            AccessDecision::Deny(crate::application::AccessDenial::Unavailable) => {
                Err(ConversationError::Unavailable)
            }
            AccessDecision::Deny(_) => Ok(false),
        }
    }

    pub async fn project_rules(
        &self,
        caller: ConversationCaller,
        project_id: String,
        rule_id: Option<String>,
        include_inactive: bool,
        include_history: bool,
    ) -> Result<ProjectRulesRead, ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        let filter_rule_id = rule_id
            .as_deref()
            .map(clean_rule_id)
            .transpose()?
            .map(ToOwned::to_owned);
        if !self.admits_rules_read(&caller, &project_id).await? {
            return Err(ConversationError::ChannelNotFound);
        }
        let person = self.project_person(&caller)?;
        let resolved = self.resolve_project(&caller, &project_id).await?;
        let mut all_rules = self
            .rules_in_force(
                &caller.organization_id,
                &project_id,
                &resolved.owner,
                true,
                include_history,
            )
            .await?;
        if all_rules.iter().any(|rule| rule.project_id != project_id) {
            let for_all_projects = ResolvedProject {
                project_id: ALL_PROJECTS.to_owned(),
                channel_id: None,
                owner: resolved.owner.clone(),
                made_for: None,
                coordinator_id: None,
            };
            if !self.admits_reading(&caller, &for_all_projects)? {
                all_rules.retain(|rule| rule.project_id == project_id);
            }
        }
        let proposals = self
            .inner
            .summaries
            .list_project_rule_proposals(
                &caller.organization_id,
                Some(&project_id),
                person.as_str(),
            )
            .await?;
        let mut decorated_proposals = decorate_proposals(&all_rules, proposals);
        if let Some(target_id) = filter_rule_id.as_deref() {
            decorated_proposals.retain(|view| view.proposal.rule_id.as_deref() == Some(target_id));
        }
        let rules = all_rules
            .into_iter()
            .filter(|rule| {
                (include_inactive || rule.state == RuleState::Confirmed)
                    && filter_rule_id
                        .as_deref()
                        .is_none_or(|target_id| rule.id == target_id)
            })
            .collect();
        Ok(ProjectRulesRead {
            project_id,
            rules,
            proposals: decorated_proposals,
        })
    }

    async fn rules_in_force(
        &self,
        organization: &OrganizationId,
        project_id: &str,
        owner: &Owner,
        include_inactive: bool,
        include_history: bool,
    ) -> Result<Vec<StoredProjectRule>, ConversationError> {
        let mut rules = self
            .inner
            .summaries
            .list_project_rules(
                organization,
                project_id,
                owner_scope_for_owner(project_id, owner),
                include_inactive,
                include_history,
            )
            .await?;
        if self.takes_all_projects_rules(project_id, owner).await? {
            rules.extend(
                self.inner
                    .summaries
                    .list_project_rules(
                        organization,
                        ALL_PROJECTS,
                        owner_scope_for_owner(ALL_PROJECTS, owner),
                        include_inactive,
                        include_history,
                    )
                    .await?,
            );
        }
        Ok(rules)
    }

    async fn takes_all_projects_rules(
        &self,
        project_id: &str,
        owner: &Owner,
    ) -> Result<bool, ConversationError> {
        let own = |owner: &Owner| matches!(owner.subject(), OwnerRef::Person(_));
        if project_id == ALL_PROJECTS || !own(owner) {
            return Ok(false);
        }
        if rules_are_personal(project_id) {
            return Ok(true);
        }
        let Some(channels) = self.channel_store() else {
            return Ok(false);
        };
        let id = ChannelId::new(project_id).map_err(|_| ConversationError::InvalidInput)?;
        Ok(channels
            .get(&id)
            .await?
            .is_some_and(|channel| own(channel.owner())))
    }

    pub async fn project_rules_for_agent(
        &self,
        conversation: &ConversationId,
    ) -> Result<(String, Vec<StoredProjectRule>), ConversationError> {
        let Some(record) = load_conversation(self.inner.metadata.as_ref(), conversation).await?
        else {
            return Err(ConversationError::NotFound);
        };
        if record.deletion().is_some() {
            return Err(ConversationError::Deleted);
        }
        let project_id = self.project_id_of(conversation).await?;
        let rules = self
            .rules_in_force(
                record.organization(),
                &project_id,
                record.owner(),
                false,
                false,
            )
            .await?;
        Ok((project_id, rules))
    }

    pub(in crate::application::service) async fn confirmed_project_rule_contexts(
        &self,
        conversation: &ConversationId,
    ) -> Result<Vec<ProjectRuleContext>, ConversationError> {
        let Some(record) = load_conversation(self.inner.metadata.as_ref(), conversation).await?
        else {
            return Ok(Vec::new());
        };
        let project_id = self.project_id_of(conversation).await?;
        let rules = self
            .rules_in_force(
                record.organization(),
                &project_id,
                record.owner(),
                false,
                false,
            )
            .await?;
        let mut contexts = Vec::with_capacity(rules.len());
        for rule in rules {
            if let Ok(ctx) = ProjectRuleContext::new(rule.id, rule.rev, rule.text) {
                contexts.push(ctx);
            }
        }
        Ok(contexts)
    }

    pub(in crate::application::service) async fn validate_ask_rule_bases(
        &self,
        organization: &OrganizationId,
        project_id: &str,
        owner: &Owner,
        ask: &OwnerAsk,
    ) -> Result<(), ConversationError> {
        let cited: Vec<RuleBasisRef<&str>> = ask
            .assumptions
            .iter()
            .filter_map(|assumption| {
                assumption
                    .basis
                    .rule_ref()
                    .map(|(id, rev)| RuleBasisRef { id, rev })
            })
            .collect();
        if cited.is_empty() {
            return Ok(());
        }
        let rules = self
            .rules_in_force(organization, project_id, owner, true, false)
            .await?;
        let snapshots = snapshots_of(&rules);
        match validate_cited_bases(&snapshots, &cited) {
            BasisValidation::Valid => Ok(()),
            BasisValidation::Stale { id, current_rev } => {
                let cited_rev = cited
                    .iter()
                    .find(|item| item.id == id)
                    .map_or(0, |item| item.rev);
                let current_text = rules
                    .iter()
                    .find(|rule| rule.id == id)
                    .map(|rule| rule.text.clone());
                Err(ConversationError::StaleRuleBasis(RuleBasisRefusal {
                    rule_id: id.to_owned(),
                    cited_rev,
                    current_state: Some(RuleState::Confirmed),
                    current_rev: Some(current_rev),
                    current_text,
                }))
            }
            BasisValidation::NotConfirmed {
                id,
                state,
                current_rev,
            } => {
                let cited_rev = cited
                    .iter()
                    .find(|item| item.id == id)
                    .map_or(0, |item| item.rev);
                let current_text = rules
                    .iter()
                    .find(|rule| rule.id == id)
                    .map(|rule| rule.text.clone());
                Err(ConversationError::StaleRuleBasis(RuleBasisRefusal {
                    rule_id: id.to_owned(),
                    cited_rev,
                    current_state: state,
                    current_rev,
                    current_text,
                }))
            }
        }
    }

    pub(in crate::application::service) async fn has_stale_rule_basis(
        &self,
        organization: &OrganizationId,
        project_id: &str,
        owner: &Owner,
        ask: &OwnerAsk,
    ) -> Result<bool, ConversationError> {
        let cited: Vec<RuleBasisRef<&str>> = ask
            .assumptions
            .iter()
            .filter_map(|assumption| {
                assumption
                    .basis
                    .rule_ref()
                    .map(|(id, rev)| RuleBasisRef { id, rev })
            })
            .collect();
        if cited.is_empty() {
            return Ok(false);
        }
        let rules = self
            .rules_in_force(organization, project_id, owner, true, false)
            .await?;
        let snapshots = snapshots_of(&rules);
        Ok(has_stale_rule_basis(&snapshots, &cited))
    }

    pub async fn change_rule(
        &self,
        caller: ConversationCaller,
        request: RuleChangeRequest,
    ) -> Result<RuleChangeOutcome, ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        let resolved = self.resolve_project(&caller, &request.project_id).await?;
        let subject = AccessSubject::Person {
            organization: &caller.organization_id,
            principal: caller.answerer(),
            app_namespace: &AppNamespace::DEFAULT,
        };
        let fact = RuleChangeFact {
            actor: RuleChangeActor::Person,
            operation: request.op,
        };
        self.apply_rule_change(&caller, &resolved, subject, fact, request)
            .await
    }

    pub async fn change_rule_as_helper(
        &self,
        caller: ConversationCaller,
        source_conversation: &ConversationId,
        request: RuleChangeRequest,
    ) -> Result<RuleChangeOutcome, ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        let source_record = load_conversation(self.inner.metadata.as_ref(), source_conversation)
            .await?
            .ok_or(ConversationError::NotFound)?;
        let resolved = self.resolve_project(&caller, &request.project_id).await?;
        let conv_str = source_conversation.to_string();
        let subject = AccessSubject::AgentTurn {
            organization: &caller.organization_id,
            principal: caller.answerer(),
            owner_initiated: true,
            conversation: &conv_str,
            is_helper: source_record.is_decision_helper(),
        };
        let fact = RuleChangeFact {
            actor: RuleChangeActor::Helper,
            operation: request.op,
        };
        self.apply_rule_change(&caller, &resolved, subject, fact, request)
            .await
    }

    async fn apply_rule_change(
        &self,
        caller: &ConversationCaller,
        resolved: &ResolvedProject,
        subject: AccessSubject<'_>,
        fact: RuleChangeFact,
        request: RuleChangeRequest,
    ) -> Result<RuleChangeOutcome, ConversationError> {
        if !self.access().may_change_rule(
            &resolved.owner,
            resolved.channel_id.as_ref(),
            resolved.made_for.as_ref(),
            subject,
            fact,
        )? {
            return Err(ConversationError::ChannelNotFound);
        }
        if resolved.project_id == ALL_PROJECTS
            && matches!(
                request.op,
                RuleChangeOp::Propose | RuleChangeOp::Reject | RuleChangeOp::AskQuestion
            )
        {
            return Err(ConversationError::InvalidInput);
        }
        let now_ms = self.inner.clock.unix_milliseconds();
        let owner_scope = owner_scope_for_owner(&resolved.project_id, &resolved.owner);
        let notice_owner = notice_owner_for(&resolved.project_id, &resolved.owner);
        if request.op == RuleChangeOp::AskQuestion {
            let ask_id = self
                .open_rule_question_admitted(caller, resolved, request, now_ms)
                .await?;
            self.broadcast_rule_change(
                &caller.organization_id,
                &resolved.project_id,
                notice_owner,
                None,
                0,
            )
            .await;
            return Ok(RuleChangeOutcome {
                project_id: resolved.project_id.clone(),
                rule: None,
                proposal: None,
                ask_id: Some(ask_id),
            });
        }

        let actor_id = match fact.actor {
            RuleChangeActor::Person => caller.answerer().as_str().to_owned(),
            RuleChangeActor::Helper => "decision-helper".to_owned(),
            RuleChangeActor::Agent => "agent".to_owned(),
        };
        let write = match request.op {
            RuleChangeOp::Propose => {
                let text = clean_rule_text(request.text)?;
                let rule_id = match request.rule_id {
                    Some(id) => Some(clean_rule_id(&id)?.to_owned()),
                    None => None,
                };
                let base_rev = match (&rule_id, request.base_rev) {
                    (Some(_), Some(rev)) if rev >= 1 => rev,
                    (None, None | Some(0)) => 0,
                    _ => return Err(ConversationError::InvalidInput),
                };
                ProjectRuleWrite::Propose {
                    proposal_id: new_proposal_id(),
                    rule_id,
                    base_rev,
                    text,
                    proposer: actor_id.clone(),
                    source: default_source(request.source)?,
                    at_ms: now_ms,
                }
            }
            RuleChangeOp::Confirm => {
                if let Some(proposal_id) = request.proposal_id {
                    let proposal_id = clean_rule_id(&proposal_id)?.to_owned();
                    let override_text = match request.text {
                        Some(raw) => Some(clean_rule_text(Some(raw))?),
                        None => None,
                    };
                    let topic_key = override_text.as_deref().map(normalize_topic_key);
                    ProjectRuleWrite::AcceptProposal {
                        proposal_id,
                        new_rule_id: new_rule_id(),
                        expected_base_rev: request.base_rev,
                        override_text,
                        topic_key,
                        actor_id: actor_id.clone(),
                        at_ms: now_ms,
                    }
                } else {
                    let text = clean_rule_text(request.text)?;
                    let topic_key = Some(normalize_topic_key(&text));
                    ProjectRuleWrite::ConfirmNew {
                        rule_id: new_rule_id(),
                        base_rev: request.base_rev,
                        text,
                        source: default_source(request.source)?,
                        topic_key,
                        actor_id: actor_id.clone(),
                        at_ms: now_ms,
                    }
                }
            }
            RuleChangeOp::Reject => {
                let proposal_id = request
                    .proposal_id
                    .as_deref()
                    .map(clean_rule_id)
                    .transpose()?
                    .ok_or(ConversationError::InvalidInput)?
                    .to_owned();
                ProjectRuleWrite::RejectProposal {
                    proposal_id,
                    actor_id: actor_id.clone(),
                    at_ms: now_ms,
                }
            }
            RuleChangeOp::Edit => {
                let rule_id = request
                    .rule_id
                    .as_deref()
                    .map(clean_rule_id)
                    .transpose()?
                    .ok_or(ConversationError::InvalidInput)?
                    .to_owned();
                let base_rev = request.base_rev.ok_or(ConversationError::InvalidInput)?;
                let text = clean_rule_text(request.text)?;
                let topic_key = Some(normalize_topic_key(&text));
                ProjectRuleWrite::Edit {
                    rule_id,
                    base_rev,
                    text,
                    topic_key,
                    actor_id: actor_id.clone(),
                    at_ms: now_ms,
                }
            }
            RuleChangeOp::Retire => {
                let rule_id = request
                    .rule_id
                    .as_deref()
                    .map(clean_rule_id)
                    .transpose()?
                    .ok_or(ConversationError::InvalidInput)?
                    .to_owned();
                let base_rev = request.base_rev.ok_or(ConversationError::InvalidInput)?;
                ProjectRuleWrite::Retire {
                    rule_id,
                    base_rev,
                    actor_id: actor_id.clone(),
                    at_ms: now_ms,
                }
            }
            RuleChangeOp::Decline => {
                let rule_id = match request.rule_id {
                    Some(id) => Some(clean_rule_id(&id)?.to_owned()),
                    None => None,
                };
                let text = match request.text {
                    Some(raw) => Some(clean_rule_text(Some(raw))?),
                    None => None,
                };
                let topic_key = text.as_deref().map(normalize_topic_key);
                ProjectRuleWrite::Decline {
                    rule_id,
                    new_rule_id: new_rule_id(),
                    base_rev: request.base_rev,
                    text,
                    source: default_source(request.source)?,
                    topic_key,
                    actor_id: actor_id.clone(),
                    at_ms: now_ms,
                }
            }
            RuleChangeOp::AskQuestion => unreachable!(),
        };

        let written = self
            .inner
            .summaries
            .apply_project_rule_write(
                &caller.organization_id,
                &resolved.project_id,
                owner_scope,
                write,
            )
            .await?;

        let chat_line = chat_line_for(request.op, written.rule.as_ref(), written.proposal.as_ref());
        if let Some(line) = chat_line {
            let suffix = written
                .rule
                .as_ref()
                .map(|r| format!("{}-r{}", r.id, r.rev))
                .or_else(|| {
                    written
                        .proposal
                        .as_ref()
                        .map(|p| format!("{}-{}", p.id, p.state))
                })
                .unwrap_or_else(|| now_ms.to_string());
            self.post_project_chat_line(caller, resolved, &suffix, line)
                .await;
        }

        if let Some(rule) = written.rule.as_ref() {
            if rule.state == RuleState::Confirmed {
                self.notify_rule_confirmed(RuleConfirmedEvent {
                    organization_id: caller.organization_id.clone(),
                    project_id: resolved.project_id.clone(),
                    personal_to: rules_are_personal(&resolved.project_id)
                        .then(|| caller.answerer().clone()),
                    rule_id: rule.id.clone(),
                    rev: rule.rev,
                    text: rule.text.clone(),
                    source: rule.source.clone(),
                });
            }
        }

        let (rule_id, rev) = match written.rule.as_ref() {
            Some(rule) => (Some(rule.id.clone()), rule.rev),
            None => (None, 0),
        };
        self.broadcast_rule_change(
            &caller.organization_id,
            &resolved.project_id,
            notice_owner,
            rule_id,
            rev,
        )
        .await;

        let proposal = written.proposal.map(|proposal| ProjectRuleProposalView {
            proposal,
            stale: false,
        });
        Ok(RuleChangeOutcome {
            project_id: resolved.project_id.clone(),
            rule: written.rule,
            proposal,
            ask_id: None,
        })
    }

    async fn open_rule_question_admitted(
        &self,
        caller: &ConversationCaller,
        resolved: &ResolvedProject,
        request: RuleChangeRequest,
        now_ms: u64,
    ) -> Result<String, ConversationError> {
        let rule_text = clean_rule_text(request.text)?;
        let source = default_source(request.source)?;
        let source_ask_id = source
            .ask_id
            .clone()
            .ok_or(ConversationError::InvalidInput)?;
        let owner_scope = owner_scope_for_owner(&resolved.project_id, &resolved.owner);

        let settings = self
            .inner
            .summaries
            .helper_settings(
                &caller.organization_id,
                caller.answerer(),
                Some(&resolved.project_id),
            )
            .await?;
        let setting_enabled = settings.effective().rule_questions;

        let open_count = self
            .inner
            .summaries
            .open_rule_questions(
                &caller.organization_id,
                Some(&resolved.project_id),
                caller.answerer().as_str(),
            )
            .await?
            .len();

        let source_row = self
            .inner
            .summaries
            .decision_by_ask(None, &source_ask_id)
            .await?;
        let (settled_had_guess, target_conversation) = match source_row {
            Some(row)
                if row.organization_id == caller.organization_id.as_str()
                    && row.project_id == resolved.project_id =>
            {
                let same_owner = if resolved.project_id == ChannelId::DEFAULT {
                    load_conversation(self.inner.metadata.as_ref(), &row.conversation_id)
                        .await?
                        .is_some_and(|conv| conv.owner() == &resolved.owner)
                } else {
                    true
                };
                if same_owner {
                    let decided = matches!(row.outcome, Some(OwnerDecisionOutcome::Decided { .. }));
                    let had_guess =
                        decided
                            && row.ask.assumptions.iter().any(|assumption| {
                                matches!(assumption.basis, AssumptionBasis::Guess)
                            });
                    (had_guess, Some(row.conversation_id))
                } else {
                    (false, None)
                }
            }
            _ => (false, None),
        };

        let already_asked = self
            .inner
            .summaries
            .rule_question_exists_for_source(
                &caller.organization_id,
                &resolved.project_id,
                owner_scope,
                &source_ask_id,
            )
            .await?;

        let target_rule_id = request
            .rule_id
            .as_deref()
            .map(clean_rule_id)
            .transpose()?
            .map(ToOwned::to_owned);
        let topic_key = normalize_topic_key(&rule_text);
        let existing_rules = self
            .inner
            .summaries
            .list_project_rules(
                &caller.organization_id,
                &resolved.project_id,
                owner_scope,
                true,
                false,
            )
            .await?;
        let topic_declined = existing_rules.iter().any(|rule| {
            rule.state == RuleState::Declined
                && (target_rule_id.as_deref().is_some_and(|id| rule.id == id)
                    || rule.topic_key.as_deref() == Some(topic_key.as_str())
                    || normalize_topic_key(&rule.text) == topic_key)
        });
        let topic_state = if topic_declined {
            Some(RuleState::Declined)
        } else {
            None
        };

        if can_open_rule_question(
            setting_enabled,
            open_count,
            settled_had_guess,
            already_asked,
            topic_state,
        )
        .is_err()
        {
            return Err(ConversationError::RuleQuestionNotAllowed);
        }

        let snapshots = snapshots_of(&existing_rules);
        let captured_base_rev = resolve_rule_question_target(
            &snapshots,
            target_rule_id.as_deref().as_ref(),
            request.base_rev,
        )
        .map_err(|error| match error {
            RuleWriteError::NotFound => ConversationError::RuleNotFound,
            RuleWriteError::AlreadyTerminal => ConversationError::RuleQuestionNotAllowed,
            RuleWriteError::StaleRevision { current_rev: 0 } => ConversationError::InvalidInput,
            RuleWriteError::StaleRevision { .. } => ConversationError::RuleStale,
            RuleWriteError::RevisionOverflow => ConversationError::RuleLimitReached,
        })?;

        let target_conversation = target_conversation
            .or_else(|| resolved.coordinator_id.clone())
            .ok_or(ConversationError::RuleQuestionNotAllowed)?;
        let ask_id = new_ask_id();
        let question_text = format!("Make \"{rule_text}\" a rule for this project?");
        let question_text = if question_text.len() > MAX_ASK_QUESTION_BYTES
            || question_text.split_whitespace().count() > 20
        {
            "Make this a rule for this project?".to_owned()
        } else {
            question_text
        };
        let bounded_line = cut_utf8_prefix(&rule_text, MAX_ASK_LINE_BYTES)
            .unwrap_or(&rule_text)
            .trim()
            .to_owned();

        let ask = OwnerAsk {
            ask_id: ask_id.clone(),
            question: question_text.clone(),
            choices: vec![
                OwnerAskChoice {
                    label: RULE_QUESTION_CONFIRM_LABEL.to_owned(),
                    consequence: "Agents in this project will follow it without asking.".to_owned(),
                    undo: None,
                    effort: None,
                    pros: Vec::new(),
                    cons: Vec::new(),
                    detail: None,
                    picks: None,
                },
                OwnerAskChoice {
                    label: RULE_QUESTION_DECLINE_LABEL.to_owned(),
                    consequence: "Decline this rule and do not ask about it again.".to_owned(),
                    undo: None,
                    effort: None,
                    pros: Vec::new(),
                    cons: Vec::new(),
                    detail: None,
                    picks: None,
                },
                OwnerAskChoice {
                    label: RULE_QUESTION_ONCE_LABEL.to_owned(),
                    consequence: "Leave rules unchanged for now.".to_owned(),
                    undo: None,
                    effort: None,
                    pros: Vec::new(),
                    cons: Vec::new(),
                    detail: None,
                    picks: None,
                },
            ],
            recommended: 0,
            reason: bounded_line.clone(),
            asked_at_ms: now_ms,
            shown_at_ms: Some(now_ms),
            call_pause_ended_at_ms: None,
            access: None,
            summary: Some(bounded_line),
            auto_pick: Some(AutoPick::Never),
            background: None,
            steps: Vec::new(),
            assumptions: Vec::new(),
            asked_of: Some(caller.answerer().as_str().to_owned()),
            kind: OwnerAskKind::Rule,
            screening_deadline_ms: None,
            stakes: None,
            why_you: None,
        };
        ask.check().map_err(|_| ConversationError::InvalidInput)?;

        let _writes = self
            .inner
            .records
            .summary_writes()
            .lock(&target_conversation)
            .await;
        let Some(record) =
            load_conversation(self.inner.metadata.as_ref(), &target_conversation).await?
        else {
            return Err(ConversationError::NotFound);
        };
        if record.deletion().is_some() {
            return Err(ConversationError::Deleted);
        }
        let previous = self.inner.summaries.load(&target_conversation).await?;
        if previous.as_ref().and_then(|s| s.ask()).is_some() {
            return Err(ConversationError::RuleQuestionNotAllowed);
        }
        self.inner
            .summaries
            .record_rule_question(
                &caller.organization_id,
                &resolved.project_id,
                owner_scope,
                StoredRuleQuestion {
                    project_id: resolved.project_id.clone(),
                    owner_scope: owner_scope.to_owned(),
                    ask_id: ask_id.clone(),
                    conversation_id: target_conversation.clone(),
                    source_ask_id,
                    topic_key,
                    rule_id: target_rule_id,
                    base_rev: captured_base_rev,
                    rule_text,
                    question: question_text,
                    state: "open".to_owned(),
                    created_at_ms: now_ms,
                    resolved_at_ms: None,
                },
            )
            .await?;

        let next = ConversationSummary::after_asking(previous.as_ref(), ask);
        if let Err(error) = self
            .inner
            .summaries
            .record(&target_conversation, next, &resolved.project_id, None)
            .await
        {
            let _ = self
                .inner
                .summaries
                .resolve_rule_question(
                    &caller.organization_id,
                    &resolved.project_id,
                    owner_scope,
                    RuleQuestionResolution {
                        ask_id: &ask_id,
                        state: "withdrawn",
                        rule_id: None,
                        at_ms: now_ms,
                    },
                )
                .await;
            return Err(error.after_it_began());
        }
        self.inner.live_changes.publish(&target_conversation);
        Ok(ask_id)
    }

    async fn authorize_rule_question_change(
        &self,
        organization: &OrganizationId,
        project_id: &str,
        record_owner: &Owner,
        settled_by: DecisionActor,
        settled_by_principal: Option<&str>,
        op: RuleChangeOp,
    ) -> Option<(PrincipalId, Owner)> {
        if !matches!(
            settled_by,
            DecisionActor::Chat | DecisionActor::Pill | DecisionActor::Voice
        ) {
            return None;
        }
        let principal = settled_by_principal.and_then(|raw| PrincipalId::new(raw).ok())?;
        let (channel_id, channel_owner, made_for) = if project_id == ChannelId::DEFAULT {
            (None, record_owner.clone(), None)
        } else {
            let channel_id = ChannelId::new(project_id).ok()?;
            let channels = self.channel_store()?;
            let channel = channels.get(&channel_id).await.ok().flatten()?;
            if channel.owner().organization() != organization {
                return None;
            }
            (
                Some(channel_id),
                channel.owner().clone(),
                channel.made_for_app().cloned(),
            )
        };
        let subject = AccessSubject::Person {
            organization,
            principal: &principal,
            app_namespace: &AppNamespace::DEFAULT,
        };
        let fact = RuleChangeFact {
            actor: RuleChangeActor::Person,
            operation: op,
        };
        let allowed = self
            .access()
            .may_change_rule(
                &channel_owner,
                channel_id.as_ref(),
                made_for.as_ref(),
                subject,
                fact,
            )
            .ok()
            .unwrap_or(false);
        allowed.then_some((principal, channel_owner))
    }

    async fn withdraw_rule_question(
        &self,
        organization: &OrganizationId,
        project_id: &str,
        owner_scope: &str,
        notice_owner: Option<PrincipalId>,
        ask_id: &str,
        now_ms: u64,
    ) {
        let _ = self
            .inner
            .summaries
            .resolve_rule_question(
                organization,
                project_id,
                owner_scope,
                RuleQuestionResolution {
                    ask_id,
                    state: "withdrawn",
                    rule_id: None,
                    at_ms: now_ms,
                },
            )
            .await;
        self.broadcast_rule_change(organization, project_id, notice_owner, None, 0)
            .await;
    }

    pub(in crate::application::service) async fn on_rule_question_settled(
        &self,
        conversation_id: &ConversationId,
        project_id: &str,
        settled: &SettledAsk,
        settled_by_principal: Option<&str>,
    ) {
        if settled.ask.kind != OwnerAskKind::Rule {
            return;
        }
        let Ok(Some(record)) =
            load_conversation(self.inner.metadata.as_ref(), conversation_id).await
        else {
            return;
        };
        let organization = record.organization().clone();
        let Ok(Some(question)) = self
            .inner
            .summaries
            .rule_question_by_ask(&organization, &settled.ask.ask_id)
            .await
        else {
            return;
        };
        if question.state != "open"
            || question.project_id != project_id
            || question.conversation_id != *conversation_id
        {
            return;
        }
        let owner_scope = question.owner_scope.as_str();
        let notice_owner = notice_owner_for(project_id, record.owner());
        let now_ms = self.inner.clock.unix_milliseconds();

        match &settled.outcome {
            OwnerDecisionOutcome::Decided {
                text,
                choice,
                settled_by,
                ..
            } => {
                let chosen = choice
                    .and_then(|idx| settled.ask.choices.get(usize::from(idx)))
                    .map(|item| item.label.as_str())
                    .unwrap_or(text.as_str());
                if chosen.eq_ignore_ascii_case(RULE_QUESTION_DECLINE_LABEL) {
                    let Some((actor_principal, channel_owner)) = self
                        .authorize_rule_question_change(
                            &organization,
                            project_id,
                            record.owner(),
                            *settled_by,
                            settled_by_principal,
                            RuleChangeOp::Decline,
                        )
                        .await
                    else {
                        tracing::warn!(
                            project_id,
                            ask_id = %settled.ask.ask_id,
                            "projects.changeRule denied for settled rule question decline; closing question"
                        );
                        self.withdraw_rule_question(
                            &organization,
                            project_id,
                            owner_scope,
                            notice_owner,
                            &settled.ask.ask_id,
                            now_ms,
                        )
                        .await;
                        return;
                    };
                    let actor_id = actor_principal.as_str().to_owned();
                    let write = ProjectRuleWrite::Decline {
                        rule_id: question.rule_id.clone(),
                        new_rule_id: new_rule_id(),
                        base_rev: question.base_rev,
                        text: Some(question.rule_text.clone()),
                        source: StoredRuleSource {
                            kind: "rule_question".to_owned(),
                            label: "Declined rule question".to_owned(),
                            ask_id: Some(settled.ask.ask_id.clone()),
                            assumption: None,
                            vision_url: None,
                            content_hash: None,
                        },
                        topic_key: Some(question.topic_key.clone()),
                        actor_id: actor_id.clone(),
                        at_ms: now_ms,
                    };
                    match self
                        .inner
                        .summaries
                        .apply_project_rule_write(&organization, project_id, owner_scope, write)
                        .await
                    {
                        Ok(written) => {
                            let rule_id = written.rule.as_ref().map(|r| r.id.as_str());
                            let rev = written.rule.as_ref().map_or(0, |r| r.rev);
                            let _ = self
                                .inner
                                .summaries
                                .resolve_rule_question(
                                    &organization,
                                    project_id,
                                    owner_scope,
                                    RuleQuestionResolution {
                                        ask_id: &settled.ask.ask_id,
                                        state: "declined",
                                        rule_id,
                                        at_ms: now_ms,
                                    },
                                )
                                .await;
                            if let Some(line) =
                                chat_line_for(RuleChangeOp::Decline, written.rule.as_ref(), None)
                            {
                                let suffix = written
                                    .rule
                                    .as_ref()
                                    .map(|r| format!("{}-r{}", r.id, r.rev))
                                    .unwrap_or_else(|| settled.ask.ask_id.clone());
                                self.post_settled_rule_chat_line(
                                    &organization,
                                    project_id,
                                    &channel_owner,
                                    &actor_id,
                                    &suffix,
                                    line,
                                )
                                .await;
                            }
                            self.broadcast_rule_change(
                                &organization,
                                project_id,
                                notice_owner,
                                rule_id.map(ToOwned::to_owned),
                                rev,
                            )
                            .await;
                        }
                        Err(error) => {
                            tracing::warn!(%error, project_id, ask_id = %settled.ask.ask_id, "declining rule from settled rule question failed; closing question");
                            self.withdraw_rule_question(
                                &organization,
                                project_id,
                                owner_scope,
                                notice_owner,
                                &settled.ask.ask_id,
                                now_ms,
                            )
                            .await;
                        }
                    }
                } else if chosen.eq_ignore_ascii_case(RULE_QUESTION_CONFIRM_LABEL) {
                    let Some((actor_principal, channel_owner)) = self
                        .authorize_rule_question_change(
                            &organization,
                            project_id,
                            record.owner(),
                            *settled_by,
                            settled_by_principal,
                            RuleChangeOp::Confirm,
                        )
                        .await
                    else {
                        tracing::warn!(
                            project_id,
                            ask_id = %settled.ask.ask_id,
                            "projects.changeRule denied for settled rule question confirm; closing question"
                        );
                        self.withdraw_rule_question(
                            &organization,
                            project_id,
                            owner_scope,
                            notice_owner,
                            &settled.ask.ask_id,
                            now_ms,
                        )
                        .await;
                        return;
                    };
                    let actor_id = actor_principal.as_str().to_owned();
                    let source = StoredRuleSource {
                        kind: "rule_question".to_owned(),
                        label: "From a rule question".to_owned(),
                        ask_id: Some(settled.ask.ask_id.clone()),
                        assumption: None,
                        vision_url: None,
                        content_hash: None,
                    };
                    let write = if let Some(target_rule_id) = question.rule_id.clone() {
                        let Some(base_rev) = question.base_rev else {
                            self.withdraw_rule_question(
                                &organization,
                                project_id,
                                owner_scope,
                                notice_owner,
                                &settled.ask.ask_id,
                                now_ms,
                            )
                            .await;
                            return;
                        };
                        ProjectRuleWrite::Edit {
                            rule_id: target_rule_id,
                            base_rev,
                            text: question.rule_text.clone(),
                            topic_key: Some(question.topic_key.clone()),
                            actor_id: actor_id.clone(),
                            at_ms: now_ms,
                        }
                    } else {
                        ProjectRuleWrite::ConfirmNew {
                            rule_id: new_rule_id(),
                            base_rev: None,
                            text: question.rule_text.clone(),
                            source: source.clone(),
                            topic_key: Some(question.topic_key.clone()),
                            actor_id: actor_id.clone(),
                            at_ms: now_ms,
                        }
                    };
                    match self
                        .inner
                        .summaries
                        .apply_project_rule_write(&organization, project_id, owner_scope, write)
                        .await
                    {
                        Ok(written) => {
                            if let Some(rule) = written.rule.as_ref() {
                                let _ = self
                                    .inner
                                    .summaries
                                    .resolve_rule_question(
                                        &organization,
                                        project_id,
                                        owner_scope,
                                        RuleQuestionResolution {
                                            ask_id: &settled.ask.ask_id,
                                            state: "confirmed",
                                            rule_id: Some(&rule.id),
                                            at_ms: now_ms,
                                        },
                                    )
                                    .await;
                                if let Some(line) =
                                    chat_line_for(RuleChangeOp::Confirm, Some(rule), None)
                                {
                                    let suffix = format!("{}-r{}", rule.id, rule.rev);
                                    self.post_settled_rule_chat_line(
                                        &organization,
                                        project_id,
                                        &channel_owner,
                                        &actor_id,
                                        &suffix,
                                        line,
                                    )
                                    .await;
                                }
                                self.notify_rule_confirmed(RuleConfirmedEvent {
                                    organization_id: organization.clone(),
                                    project_id: project_id.to_owned(),
                                    personal_to: notice_owner.clone(),
                                    rule_id: rule.id.clone(),
                                    rev: rule.rev,
                                    text: rule.text.clone(),
                                    source,
                                });
                                self.broadcast_rule_change(
                                    &organization,
                                    project_id,
                                    notice_owner,
                                    Some(rule.id.clone()),
                                    rule.rev,
                                )
                                .await;
                            } else {
                                self.withdraw_rule_question(
                                    &organization,
                                    project_id,
                                    owner_scope,
                                    notice_owner,
                                    &settled.ask.ask_id,
                                    now_ms,
                                )
                                .await;
                            }
                        }
                        Err(error) => {
                            tracing::warn!(%error, project_id, ask_id = %settled.ask.ask_id, "confirming rule from settled rule question failed; closing question");
                            self.withdraw_rule_question(
                                &organization,
                                project_id,
                                owner_scope,
                                notice_owner,
                                &settled.ask.ask_id,
                                now_ms,
                            )
                            .await;
                        }
                    }
                } else {
                    self.withdraw_rule_question(
                        &organization,
                        project_id,
                        owner_scope,
                        notice_owner,
                        &settled.ask.ask_id,
                        now_ms,
                    )
                    .await;
                }
            }
            OwnerDecisionOutcome::Replaced { .. }
            | OwnerDecisionOutcome::Withdrawn { .. }
            | OwnerDecisionOutcome::Returned { .. } => {
                self.withdraw_rule_question(
                    &organization,
                    project_id,
                    owner_scope,
                    notice_owner,
                    &settled.ask.ask_id,
                    now_ms,
                )
                .await;
            }
        }
    }

    pub async fn set_helper_settings(
        &self,
        caller: ConversationCaller,
        project_id: Option<String>,
        change: HelperSettingsChange,
        base_rev: u64,
    ) -> Result<StoredHelperSettings, ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        if base_rev == 0 {
            return Err(ConversationError::InvalidInput);
        }
        if let Some(project) = project_id.as_deref() {
            if !self.admits_project_read(&caller, project).await? {
                return Err(ConversationError::ChannelNotFound);
            }
        }
        let change = match change {
            HelperSettingsChange::SetEasyChoices { after_seconds, .. }
                if !(MIN_AUTO_PICK_SECONDS..=MAX_AUTO_PICK_SECONDS).contains(&after_seconds) =>
            {
                return Err(ConversationError::InvalidInput)
            }
            HelperSettingsChange::SetModel { agent, model } => {
                let (agent, model) = self.validate_helper_model_selection(&agent, &model).await?;
                HelperSettingsChange::SetModel { agent, model }
            }
            other => other,
        };
        let updated = self
            .inner
            .summaries
            .update_helper_settings(
                &caller.organization_id,
                caller.answerer(),
                project_id.as_deref(),
                change,
                base_rev,
            )
            .await?;
        self.inner.reviewing.screening_wakeup.notify_one();
        let notice_project = project_id.unwrap_or_else(|| ChannelId::DEFAULT.to_owned());
        self.broadcast_rule_change(
            &caller.organization_id,
            &notice_project,
            Some(caller.answerer().clone()),
            None,
            0,
        )
        .await;
        Ok(updated)
    }

    async fn post_settled_rule_chat_line(
        &self,
        organization: &OrganizationId,
        project_id: &str,
        owner: &Owner,
        actor_id: &str,
        suffix: &str,
        line: String,
    ) {
        let Ok(principal_id) = PrincipalId::new(actor_id) else {
            return;
        };
        let caller = ConversationCaller {
            organization_id: organization.clone(),
            principal_id: principal_id.clone(),
            surface_id: "rule-question".to_owned(),
            action_id: format!("rule-change-{suffix}"),
            person: None,
        };
        let (coordinator_id, made_for) = if project_id == ChannelId::DEFAULT {
            (None, None)
        } else {
            match (ChannelId::new(project_id).ok(), self.channel_store()) {
                (Some(channel_id), Some(channels)) => {
                    match channels.get(&channel_id).await.ok().flatten() {
                        Some(channel) => (
                            Some(channel.coordinator_id()),
                            channel.made_for_app().cloned(),
                        ),
                        None => (None, None),
                    }
                }
                _ => (None, None),
            }
        };
        let resolved = ResolvedProject {
            project_id: project_id.to_owned(),
            channel_id: ChannelId::new(project_id).ok(),
            owner: owner.clone(),
            made_for,
            coordinator_id,
        };
        self.post_project_chat_line(&caller, &resolved, suffix, line)
            .await;
    }

    async fn post_project_chat_line(
        &self,
        caller: &ConversationCaller,
        resolved: &ResolvedProject,
        suffix: &str,
        line: String,
    ) {
        let Some(coordinator_id) = resolved.coordinator_id.clone() else {
            return;
        };
        let Ok(Some(record)) =
            load_conversation(self.inner.metadata.as_ref(), &coordinator_id).await
        else {
            return;
        };
        if record.deletion().is_some() {
            return;
        }
        let mut note_caller = caller.clone();
        note_caller.action_id = format!("rule-change-{suffix}");
        let Ok(actor) = note_caller.actor() else {
            return;
        };
        if let Err(error) = self
            .leave_attributed_note(
                coordinator_id,
                note_caller,
                actor,
                Initiator::Owner,
                line,
                NoteDelivery::RecordOnly,
            )
            .await
        {
            tracing::warn!(%error, project_id = %resolved.project_id, "project chat line for rule change could not be recorded");
        }
    }

    pub(in crate::application::service) async fn broadcast_rule_change(
        &self,
        organization_id: &OrganizationId,
        project_id: &str,
        owner_principal: Option<PrincipalId>,
        rule_id: Option<String>,
        rev: u64,
    ) {
        let _ = self.inner.reviewing.rule_changes.send(RuleChangeNotice {
            organization_id: organization_id.clone(),
            project_id: project_id.to_owned(),
            owner_principal: owner_principal.clone(),
            rule_id,
            rev,
        });
        self.wake_auto_pick();
        if let Ok(waiting) = self
            .inner
            .summaries
            .waiting_ask_conversations_in_project(
                organization_id,
                project_id,
                owner_principal.as_ref().map(PrincipalId::as_str),
            )
            .await
        {
            for conversation_id in waiting {
                self.inner.live_changes.publish(&conversation_id);
            }
        }
    }
}

fn chat_line_for(
    op: RuleChangeOp,
    rule: Option<&StoredProjectRule>,
    proposal: Option<&StoredProjectRuleProposal>,
) -> Option<String> {
    match op {
        RuleChangeOp::Confirm => rule.map(|r| {
            if r.rev == 1 {
                format!("Rule added (rev {}): \"{}\"", r.rev, r.text)
            } else {
                format!("Rule updated (rev {}): \"{}\"", r.rev, r.text)
            }
        }),
        RuleChangeOp::Edit => rule.map(|r| format!("Rule updated (rev {}): \"{}\"", r.rev, r.text)),
        RuleChangeOp::Retire => {
            rule.map(|r| format!("Rule retired (rev {}): \"{}\"", r.rev, r.text))
        }
        RuleChangeOp::Decline => rule.map(|r| format!("Rule declined: \"{}\"", r.text)),
        RuleChangeOp::Propose => {
            proposal.map(|p| format!("Rule proposed: \"{}\"", p.proposed_text))
        }
        RuleChangeOp::Reject => {
            proposal.map(|p| format!("Rule proposal dismissed: \"{}\"", p.proposed_text))
        }
        RuleChangeOp::AskQuestion => None,
    }
}

#[cfg(test)]
#[path = "../../../../tests/conversation/project_rules.rs"]
mod tests;
