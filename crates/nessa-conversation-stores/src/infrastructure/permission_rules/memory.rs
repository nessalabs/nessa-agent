use async_trait::async_trait;
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_domain::agent_execution::permissions::TurnStanding;
use nessa_agent_domain::agent_execution::permissions::{PermissionEffect, PermissionId};
use nessa_agent_ports::agent_execution::permissions::{
    ActionContext, ApprovalRuleReference, PermissionCaller, PermissionRules, RememberError,
    RememberRequest, ReviewNotice, ReviewNotices, ReviewedMcpCall, SettledRule,
};
use nessa_agent_ports::agent_execution::providers::ApprovalMode;
use nessa_auth_ports::application::ports::Clock;
use nessa_data::local::OpenError;
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tokio::sync::watch;

use crate::application::{
    rule_principal, standing_principal, ListedPermissionRule, OwnCall, PermissionRuleCatalog,
    PermissionRulePolicyEvaluator, PublishedReview, ReviewBoard, RuleCatalogError, RuleChange,
    RulePrincipal, RuleSettlement, RuleSubject, StoredPermissionRule, MAX_WAITING_REVIEWS,
};

use super::cedar::CedarPermissionRuleEvaluator;
use super::store::{LoadError, RememberWrite, RuleStore, WriteError};

const MAX_ARMS: usize = 1024;
const MAX_RULES: usize = 256;

#[derive(Debug)]
pub enum RulesOpenError {
    Store(OpenError),
    Policy,
}

struct Arms {
    order: VecDeque<String>,
    standings: HashMap<String, TurnStanding>,
}

impl Arms {
    fn of(&self, conversation: &str, execution: &ExecutionId) -> TurnStanding {
        self.standings
            .get(&scope_key(conversation, execution))
            .copied()
            .unwrap_or(TurnStanding::Other)
    }
}

struct NotedCallers {
    order: VecDeque<String>,
    callers: HashMap<String, PermissionCaller>,
}

struct LiveRules {
    store: RuleStore,
    rows: Vec<StoredPermissionRule>,
}

struct WaitingReviews {
    notices: Vec<PublishedReview>,
    generation: u64,
    visibility: u64,
}

pub struct PermissionMemory {
    rules: Mutex<LiveRules>,
    arms: Mutex<Arms>,
    noted: Mutex<NotedCallers>,
    waiting: Mutex<WaitingReviews>,
    generation: watch::Sender<u64>,
    visibility: watch::Sender<u64>,
    evaluator: CedarPermissionRuleEvaluator,
    clock: Arc<dyn Clock>,
}

impl PermissionMemory {
    pub fn open(path: &Path, clock: Arc<dyn Clock>) -> Result<Self, RulesOpenError> {
        let evaluator =
            CedarPermissionRuleEvaluator::validated().map_err(|_| RulesOpenError::Policy)?;
        let store = RuleStore::open(path).map_err(RulesOpenError::Store)?;
        let rows = store.load(MAX_RULES).map_err(|error| match error {
            LoadError::Database(cause) => RulesOpenError::Store(OpenError::Database(cause)),
            LoadError::TooManyRules => RulesOpenError::Store(OpenError::Damaged(format!(
                "permission rule count exceeds {MAX_RULES}"
            ))),
            LoadError::NotARule => RulesOpenError::Store(OpenError::Damaged(
                "a permission rule row is not a rule".to_owned(),
            )),
        })?;
        let (generation, _) = watch::channel(0);
        let (visibility, _) = watch::channel(0);
        Ok(Self {
            rules: Mutex::new(LiveRules { store, rows }),
            arms: Mutex::new(Arms {
                order: VecDeque::new(),
                standings: HashMap::new(),
            }),
            noted: Mutex::new(NotedCallers {
                order: VecDeque::new(),
                callers: HashMap::new(),
            }),
            waiting: Mutex::new(WaitingReviews {
                notices: Vec::new(),
                generation: 0,
                visibility: 0,
            }),
            generation,
            visibility,
            evaluator,
            clock,
        })
    }
}

#[async_trait]
impl ReviewBoard for PermissionMemory {
    fn current(&self) -> (u64, Vec<PublishedReview>) {
        let waiting = lock(&self.waiting);
        (waiting.generation, waiting.notices.clone())
    }

    fn is_current(&self, generation: u64, visibility: u64) -> bool {
        let waiting = lock(&self.waiting);
        generation != u64::MAX
            && visibility != u64::MAX
            && waiting.generation == generation
            && waiting.visibility == visibility
    }

    async fn wait_after(&self, seen: u64) {
        let mut updates = self.generation.subscribe();
        loop {
            drop(updates.borrow_and_update());
            if lock(&self.waiting).generation != seen {
                return;
            }
            if updates.changed().await.is_err() {
                return;
            }
        }
    }

    fn visibility(&self) -> u64 {
        lock(&self.waiting).visibility
    }

    fn recheck_visibility(&self) {
        let next = {
            let mut waiting = lock(&self.waiting);
            waiting.visibility = waiting.visibility.saturating_add(1);
            waiting.visibility
        };
        publish_version(&self.visibility, next);
    }

    async fn wait_for_visibility(&self, seen: u64) {
        let mut updates = self.visibility.subscribe();
        loop {
            drop(updates.borrow_and_update());
            if lock(&self.waiting).visibility != seen {
                return;
            }
            if updates.changed().await.is_err() {
                return;
            }
        }
    }
}

fn publish_version(projection: &watch::Sender<u64>, version: u64) {
    projection.send_if_modified(|published| {
        if *published < version {
            *published = version;
            true
        } else {
            false
        }
    });
}

impl PermissionRules for PermissionMemory {
    fn settle(
        &self,
        caller: PermissionCaller,
        workspace: &str,
        source: &str,
        tool: &str,
        site: Option<&str>,
    ) -> Option<SettledRule> {
        if workspace.is_empty()
            || tool.is_empty()
            || crate::domain::ToolSource::named(source).is_none()
            || site.is_some_and(|site| crate::domain::Site::parse(site).is_none())
        {
            return None;
        }
        let rules = lock(&self.rules).rows.clone();
        let settlement = self
            .evaluator
            .settle(
                rule_principal(caller),
                workspace,
                source,
                tool,
                site,
                &rules,
            )
            .ok()?;
        let (rule_id, effect) = match settlement {
            RuleSettlement::Ask => return None,
            RuleSettlement::Allow { rule_id } => (rule_id, PermissionEffect::Allow),
            RuleSettlement::Deny { rule_id } => (rule_id, PermissionEffect::Deny),
        };
        let rule = rules
            .iter()
            .find(|rule| rule.id == rule_id && rule.effect == effect)?;
        let reference =
            ApprovalRuleReference::new(&rule.id, &rule.revision, rule.granted_by.clone()).ok()?;
        Some(SettledRule::new(reference, effect))
    }

    fn settle_own_call(
        &self,
        conversation: &str,
        execution: &ExecutionId,
        workspace: &str,
        source: &str,
        call: &ReviewedMcpCall,
    ) -> Option<SettledRule> {
        let standing = lock(&self.arms).of(conversation, execution);
        let rules = lock(&self.rules).rows.clone();
        let who = standing_principal(standing);
        let person = self
            .evaluator
            .settle(who, workspace, source, &call.name, None, &rules)
            .ok()?;
        if matches!(person, RuleSettlement::Deny { .. }) {
            return None;
        }
        let own = OwnCall::of(call.tool.server(), call.tool.tool(), &call.arguments_json);
        let rule = self.evaluator.own_call_rule(standing, &own).ok()??;
        let nessa = ActionContext::new("nessa", "host", rule.as_str()).ok()?;
        let reference = ApprovalRuleReference::new(rule, "1", nessa).ok()?;
        Some(SettledRule::new(reference, PermissionEffect::Allow))
    }

    fn preset_allows(&self, caller: PermissionCaller, preset: ApprovalMode) -> bool {
        self.evaluator
            .may_act_without_review(rule_principal(caller), preset)
            .unwrap_or(false)
    }

    fn offers_remember(&self, conversation: &str, execution: &ExecutionId) -> bool {
        lock(&self.arms).of(conversation, execution).is_owner()
    }

    fn arm(&self, conversation: &str, execution: &ExecutionId, standing: TurnStanding) {
        let mut arms = lock(&self.arms);
        let id = scope_key(conversation, execution);
        if arms.standings.insert(id.clone(), standing).is_none() {
            arms.order.push_back(id);
            while arms.order.len() > MAX_ARMS {
                if let Some(old) = arms.order.pop_front() {
                    arms.standings.remove(&old);
                }
            }
        }
    }

    fn note_answerer(
        &self,
        conversation: &str,
        execution: &ExecutionId,
        request_id: &str,
        caller: PermissionCaller,
    ) {
        let mut noted = lock(&self.noted);
        let key = noted_key(conversation, execution, request_id);
        if noted.callers.insert(key.clone(), caller).is_none() {
            noted.order.push_back(key);
            while noted.order.len() > MAX_ARMS {
                if let Some(old) = noted.order.pop_front() {
                    noted.callers.remove(&old);
                }
            }
        }
    }

    fn answerer(
        &self,
        conversation: &str,
        execution: &ExecutionId,
        request_id: &str,
    ) -> Option<PermissionCaller> {
        lock(&self.noted)
            .callers
            .remove(&noted_key(conversation, execution, request_id))
    }

    fn remember(&self, request: RememberRequest<'_>) -> Result<SettledRule, RememberError> {
        let site = match request.site {
            None => "",
            Some(site) => {
                if crate::domain::Site::parse(site).is_none() {
                    return Err(RememberError::Refused);
                }
                site
            }
        };
        if !self.offers_remember(request.conversation_id, request.execution_id)
            || request.workspace.is_empty()
            || request.tool.is_empty()
            || crate::domain::ToolSource::named(request.source).is_none()
        {
            return Err(RememberError::Refused);
        }
        match self.evaluator.may(
            rule_principal(request.caller),
            RuleChange::Grant,
            Some(RuleSubject {
                tool: request.tool,
                site: if site.is_empty() { None } else { Some(site) },
            }),
        ) {
            Ok(true) => {}
            Ok(false) => return Err(RememberError::Refused),
            Err(_) => return Err(RememberError::Unavailable),
        }
        let mut rules = lock(&self.rules);
        let replacing = rules.rows.iter().any(|rule| {
            rule.workspace == request.workspace
                && rule.source == request.source
                && rule.tool == request.tool
                && rule.site.as_deref() == if site.is_empty() { None } else { Some(site) }
        });
        if !replacing && rules.rows.len() >= MAX_RULES {
            return Err(RememberError::Unavailable);
        }
        let id = format!("pr_{}", uuid::Uuid::new_v4().simple());
        let observed = self.clock.unix_milliseconds();
        let stored = rules
            .store
            .remember(RememberWrite {
                workspace: request.workspace,
                source: request.source,
                tool: request.tool,
                site,
                effect: request.effect,
                granted_by: request.granted_by,
                fresh_id: id,
                observed_at_ms: observed,
            })
            .map_err(|error| match error {
                WriteError::Database | WriteError::Revision => RememberError::Unavailable,
            })?;
        replace_row(&mut rules.rows, stored.clone());
        let reference = ApprovalRuleReference::new(&stored.id, &stored.revision, stored.granted_by)
            .map_err(|_| RememberError::Unavailable)?;
        Ok(SettledRule::new(reference, stored.effect))
    }
}

impl ReviewNotices for PermissionMemory {
    fn waiting(&self, notice: &ReviewNotice) {
        let execution_id = notice.execution_id.as_str().to_owned();
        let permission_id = notice.permission_id.as_str().to_owned();
        let mut waiting = lock(&self.waiting);
        if let Some(existing) = waiting.notices.iter_mut().find(|item| {
            item.conversation_id == notice.conversation_id
                && item.execution_id == execution_id
                && item.permission_id == permission_id
        }) {
            if existing.tool == notice.tool {
                return;
            }
            existing.tool.clone_from(&notice.tool);
        } else {
            waiting.notices.push(PublishedReview {
                conversation_id: notice.conversation_id.clone(),
                execution_id,
                permission_id,
                tool: notice.tool.clone(),
            });
            while waiting.notices.len() > MAX_WAITING_REVIEWS {
                waiting.notices.remove(0);
            }
        }
        waiting.generation = waiting.generation.saturating_add(1);
        let generation = waiting.generation;
        drop(waiting);
        publish_version(&self.generation, generation);
    }

    fn clear(&self, conversation: &str, execution: &ExecutionId, permission: &PermissionId) {
        let mut waiting = lock(&self.waiting);
        let before = waiting.notices.len();
        waiting.notices.retain(|item| {
            item.conversation_id != conversation
                || item.execution_id != execution.as_str()
                || item.permission_id != permission.as_str()
        });
        if waiting.notices.len() != before {
            waiting.generation = waiting.generation.saturating_add(1);
            let generation = waiting.generation;
            drop(waiting);
            publish_version(&self.generation, generation);
        }
    }
}

impl PermissionRuleCatalog for PermissionMemory {
    fn authorize(
        &self,
        principal: RulePrincipal,
        change: RuleChange,
    ) -> Result<(), RuleCatalogError> {
        let grant = match change {
            RuleChange::Grant => Some(RuleSubject {
                tool: "rule",
                site: None,
            }),
            RuleChange::Revoke | RuleChange::List => None,
        };
        match self.evaluator.may(principal, change, grant) {
            Ok(true) => Ok(()),
            Ok(false) => Err(RuleCatalogError::Refused),
            Err(_) => Err(RuleCatalogError::Unavailable),
        }
    }

    fn list(
        &self,
        principal: RulePrincipal,
    ) -> Result<Vec<ListedPermissionRule>, RuleCatalogError> {
        match self.evaluator.may(principal, RuleChange::List, None) {
            Ok(true) => {}
            Ok(false) => return Err(RuleCatalogError::Refused),
            Err(_) => return Err(RuleCatalogError::Unavailable),
        }
        let rules = lock(&self.rules);
        Ok(rules
            .rows
            .iter()
            .map(|rule| ListedPermissionRule {
                id: rule.id.clone(),
                revision: rule.revision.clone(),
                workspace: rule.workspace.clone(),
                source: rule.source.clone(),
                tool: rule.tool.clone(),
                site: rule.site.clone(),
                effect: match rule.effect {
                    PermissionEffect::Allow => "allow",
                    PermissionEffect::Deny => "deny",
                },
            })
            .collect())
    }

    fn revoke(
        &self,
        id: &str,
        principal: RulePrincipal,
        actor: &ActionContext,
    ) -> Result<bool, RuleCatalogError> {
        match self.evaluator.may(principal, RuleChange::Revoke, None) {
            Ok(true) => {}
            Ok(false) => return Err(RuleCatalogError::Refused),
            Err(_) => return Err(RuleCatalogError::Unavailable),
        }
        let mut rules = lock(&self.rules);
        let observed = self.clock.unix_milliseconds();
        let removed = rules
            .store
            .revoke(id, actor, observed)
            .map_err(|_| RuleCatalogError::Unavailable)?;
        if removed {
            rules.rows.retain(|rule| rule.id != id);
        }
        Ok(removed)
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn replace_row(rows: &mut Vec<StoredPermissionRule>, stored: StoredPermissionRule) {
    if let Some(row) = rows.iter_mut().find(|row| row.id == stored.id) {
        *row = stored;
        return;
    }
    if let Some(index) = rows.iter().position(|row| {
        row.workspace == stored.workspace
            && row.source == stored.source
            && row.tool == stored.tool
            && row.site == stored.site
    }) {
        rows[index] = stored;
        return;
    }
    rows.push(stored);
}

fn scope_key(conversation: &str, execution: &ExecutionId) -> String {
    format!("{conversation}\0{}", execution.as_str())
}

fn noted_key(conversation: &str, execution: &ExecutionId, request_id: &str) -> String {
    format!("{}\0{request_id}", scope_key(conversation, execution))
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../../tests/conversation/permission_rule_memory.rs"]
mod tests;

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../../tests/conversation/permission_rule_site.rs"]
mod permission_rule_site;
