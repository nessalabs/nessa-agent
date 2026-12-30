use async_trait::async_trait;
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_domain::agent_execution::permissions::{
    LastingChoices, PermissionEffect, PermissionId, ReviewedCall, RuleSubject, TurnStanding,
};
use nessa_agent_ports::agent_execution::permissions::{
    ActionContext, ApprovalRuleReference, PermissionCaller, PermissionRules, RememberError,
    RememberRequest, ReviewNotice, ReviewNotices, SettledRule,
};
use nessa_agent_ports::agent_execution::providers::ApprovalMode;
use nessa_auth_ports::application::ports::Clock;
use nessa_data::local::OpenError;
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tokio::sync::watch;

use crate::application::{
    asked_about, rule_principal, standing_principal, ListedPermissionRule, OwnCall,
    PermissionRuleCatalog, PermissionRulePolicyEvaluator, PublishedReview, ReviewBoard,
    RuleCatalogError, RuleChange, RuleDraft, RulePrincipal, RuleSettlement, StoredPermissionRule,
    MAX_WAITING_REVIEWS,
};

use crate::domain::RuleReach;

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

impl LiveRules {
    fn has_room_for(&self, workspace: &str, source: &str, tool: &str, reach: &RuleReach) -> bool {
        self.rows.len() < MAX_RULES
            || self.rows.iter().any(|rule| {
                rule.workspace == workspace
                    && rule.source == source
                    && rule.tool == tool
                    && &rule.reach == reach
            })
    }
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
        let mut store = RuleStore::open(path).map_err(RulesOpenError::Store)?;
        let rows = store.load(MAX_RULES).map_err(|error| match error {
            LoadError::Database(cause) => RulesOpenError::Store(OpenError::Database(cause)),
            LoadError::TooManyRules => RulesOpenError::Store(OpenError::Damaged(format!(
                "permission rule count exceeds {MAX_RULES}"
            ))),
            LoadError::NotARule => RulesOpenError::Store(OpenError::Damaged(
                "a permission rule row is not a rule".to_owned(),
            )),
        })?;
        let rows = keep_what_may_still_be_saved(&mut store, rows, &evaluator, &*clock)?;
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

fn keep_what_may_still_be_saved(
    store: &mut RuleStore,
    rows: Vec<StoredPermissionRule>,
    evaluator: &CedarPermissionRuleEvaluator,
    clock: &dyn Clock,
) -> Result<Vec<StoredPermissionRule>, RulesOpenError> {
    let nessa =
        ActionContext::new("nessa", "host", "narrow-rules").map_err(|_| RulesOpenError::Policy)?;
    let mut kept = Vec::with_capacity(rows.len());
    for rule in rows {
        let still = rule.effect == PermissionEffect::Deny
            || evaluator
                .may(
                    RulePrincipal::Owner,
                    RuleChange::Grant,
                    Some(draft_of(&rule)),
                )
                .map_err(|_| RulesOpenError::Policy)?;
        if still {
            kept.push(rule);
            continue;
        }
        store
            .remove(&rule.id, "too-broad", &nessa, clock.unix_milliseconds())
            .map_err(|_| {
                RulesOpenError::Store(OpenError::Damaged(
                    "a permission rule that is too broad could not be dropped".to_owned(),
                ))
            })?;
    }
    Ok(kept)
}

fn draft_of(rule: &StoredPermissionRule) -> RuleDraft<'_> {
    RuleDraft {
        tool: &rule.tool,
        reach: &rule.reach,
        effect: rule.effect,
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
        about: RuleSubject<'_>,
    ) -> Option<SettledRule> {
        if workspace.is_empty() || crate::domain::ToolSource::named(source).is_none() {
            return None;
        }
        let call = asked_about(about, workspace)?;
        let rules = lock(&self.rules).rows.clone();
        let settlement = self
            .evaluator
            .settle(rule_principal(caller), workspace, source, &call, &rules)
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

    fn lasting_choices(
        &self,
        workspace: &str,
        source: &str,
        call: &ReviewedCall,
    ) -> LastingChoices {
        let Some(asked) = asked_about(RuleSubject::Call(call), workspace) else {
            return LastingChoices::default();
        };
        let Some(reach) = asked.narrowest() else {
            return LastingChoices::default();
        };
        if !lock(&self.rules).has_room_for(workspace, source, asked.tool(), &reach) {
            return LastingChoices::default();
        }
        let offered = |effect| {
            let draft = RuleDraft {
                tool: asked.tool(),
                reach: &reach,
                effect,
            };
            self.evaluator
                .may(RulePrincipal::Owner, RuleChange::Grant, Some(draft))
                .unwrap_or(false)
                .then(|| asked.words(effect))?
        };
        LastingChoices {
            always: offered(PermissionEffect::Allow),
            never: offered(PermissionEffect::Deny),
        }
    }

    fn settle_own_call(
        &self,
        conversation: &str,
        execution: &ExecutionId,
        workspace: &str,
        source: &str,
        call: &ReviewedCall,
    ) -> Option<SettledRule> {
        let mcp = call.mcp.as_ref().filter(|_| call.session_servers_win)?;
        let asked = asked_about(RuleSubject::Call(call), workspace)?;
        let standing = lock(&self.arms).of(conversation, execution);
        let rules = lock(&self.rules).rows.clone();
        let who = standing_principal(standing);
        let person = self
            .evaluator
            .settle(who, workspace, source, &asked, &rules)
            .ok()?;
        if matches!(person, RuleSettlement::Deny { .. }) {
            return None;
        }
        let own = OwnCall::of(mcp.server(), mcp.tool(), &call.arguments_json);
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
        if !self.offers_remember(request.conversation_id, request.execution_id)
            || request.workspace.is_empty()
            || crate::domain::ToolSource::named(request.source).is_none()
        {
            return Err(RememberError::Refused);
        }
        let asked = asked_about(request.about, request.workspace).ok_or(RememberError::Refused)?;
        let reach = asked.narrowest().ok_or(RememberError::Refused)?;
        let draft = RuleDraft {
            tool: asked.tool(),
            reach: &reach,
            effect: request.effect,
        };
        match self.evaluator.may(
            rule_principal(request.caller),
            RuleChange::Grant,
            Some(draft),
        ) {
            Ok(true) => {}
            Ok(false) => return Err(RememberError::Refused),
            Err(_) => return Err(RememberError::Unavailable),
        }
        let mut rules = lock(&self.rules);
        if !rules.has_room_for(request.workspace, request.source, asked.tool(), &reach) {
            return Err(RememberError::Unavailable);
        }
        let id = format!("pr_{}", uuid::Uuid::new_v4().simple());
        let observed = self.clock.unix_milliseconds();
        let stored = rules
            .store
            .remember(RememberWrite {
                workspace: request.workspace,
                source: request.source,
                tool: asked.tool(),
                reach: &reach,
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
            RuleChange::Grant => Some(RuleDraft {
                tool: "rule",
                reach: &RuleReach::Tool,
                effect: PermissionEffect::Deny,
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
                reach: rule.reach.clone(),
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
            .remove(id, "revoke", actor, observed)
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
            && row.reach == stored.reach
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
mod tests {
    use super::*;
    use nessa_agent_domain::agent_execution::executions::ExecutionId;
    use nessa_agent_ports::agent_execution::permissions::RememberRequest;
    use nessa_data::local::rusqlite::Connection;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::{
        sync::{mpsc as thread_channel, Barrier},
        thread,
        time::{Duration, Instant},
    };

    struct FixedClock {
        now: AtomicU64,
    }

    impl Clock for FixedClock {
        fn unix_milliseconds(&self) -> u64 {
            self.now.load(Ordering::SeqCst)
        }
    }

    fn clock() -> Arc<dyn Clock> {
        Arc::new(FixedClock {
            now: AtomicU64::new(1_700_000_000_000),
        })
    }

    fn execution() -> ExecutionId {
        ExecutionId::new("turn-1").unwrap()
    }

    fn actor() -> ActionContext {
        ActionContext::new("owner", "surface", "request").unwrap()
    }

    fn open() -> (tempfile::TempDir, PermissionMemory) {
        let directory = tempfile::tempdir().unwrap();
        let private = directory.path().join("rules");
        nessa_local_storage::create_directory(&private).unwrap();
        let path = private.join("permission-rules.sqlite3");
        let memory = PermissionMemory::open(&path, clock()).unwrap();
        (directory, memory)
    }

    #[test]
    fn review_board_snapshot_owns_versions_before_notification() {
        for clearing in [false, true] {
            let (_directory, memory) = open();
            let notice = ReviewNotice {
                conversation_id: "conversation".into(),
                execution_id: execution(),
                permission_id: PermissionId::new("permission").unwrap(),
                tool: "Read".into(),
            };
            if clearing {
                memory.waiting(&notice);
            }
            let before = memory.current().0;
            let visibility = memory.visibility();
            thread::scope(|scope| {
                let memory = &memory;
                let projection = memory.generation.borrow();
                let writer = scope.spawn(|| {
                    if clearing {
                        memory.clear(
                            &notice.conversation_id,
                            &notice.execution_id,
                            &notice.permission_id,
                        );
                    } else {
                        memory.waiting(&notice);
                    }
                });
                let (send, receive) = thread_channel::sync_channel(1);
                let reader = scope.spawn(move || {
                    let deadline = Instant::now() + Duration::from_secs(2);
                    loop {
                        let (generation, notices) = memory.current();
                        if notices.len() == usize::from(!clearing) {
                            send.send((generation, memory.is_current(before, visibility)))
                                .unwrap();
                            return;
                        }
                        assert!(
                            Instant::now() < deadline,
                            "the actual board mutation must progress"
                        );
                        thread::yield_now();
                    }
                });
                let observed = receive.recv_timeout(Duration::from_secs(3));
                drop(projection);
                writer.join().unwrap();
                reader.join().unwrap();
                let (generation, old_current) = observed.expect(
                    "board snapshot must read authoritative state independently of wake projection",
                );
                assert_eq!(
                    generation,
                    before + 1,
                    "a snapshot generation must own its notice contents"
                );
                assert!(
                    !old_current,
                    "an earlier token must be invalid before notification catches up"
                );
                assert_eq!(*memory.generation.borrow(), generation);
            });
        }
        let (_directory, memory) = open();
        thread::scope(|scope| {
            let memory = &memory;
            let projection = memory.visibility.borrow();
            let writer = scope.spawn(|| memory.recheck_visibility());
            let (send, receive) = thread_channel::sync_channel(1);
            let reader = scope.spawn(move || {
                let deadline = Instant::now() + Duration::from_secs(2);
                while memory.is_current(0, 0) {
                    assert!(
                        Instant::now() < deadline,
                        "the visibility source must progress"
                    );
                    thread::yield_now();
                }
                send.send(memory.visibility()).unwrap();
            });
            let observed = receive.recv_timeout(Duration::from_secs(3));
            drop(projection);
            writer.join().unwrap();
            reader.join().unwrap();
            assert_eq!(
                observed.expect("visibility reads must not wait for wake projection"),
                1,
                "the public visibility version must read committed source state"
            );
            assert!(memory.is_current(0, 1));
            assert_eq!(*memory.visibility.borrow(), 1);
        });
    }

    #[test]
    fn review_board_concurrent_mutations_keep_monotonic_versions() {
        const WRITERS: usize = 8;
        const CHANGES: usize = 64;
        let (_directory, memory) = open();
        let start = Barrier::new(WRITERS);
        thread::scope(|scope| {
            let memory = &memory;
            let start = &start;
            for writer in 0..WRITERS {
                scope.spawn(move || {
                    start.wait();
                    for change in 0..CHANGES {
                        memory.waiting(&ReviewNotice {
                            conversation_id: format!("conversation-{writer}"),
                            execution_id: execution(),
                            permission_id: PermissionId::new(format!(
                                "permission-{writer}-{change}"
                            ))
                            .unwrap(),
                            tool: "Read".into(),
                        });
                        memory.recheck_visibility();
                    }
                });
            }
        });
        let expected = u64::try_from(WRITERS * CHANGES).unwrap();
        assert_eq!(
            memory.current().0,
            expected,
            "each actual notice mutation owns one version"
        );
        assert_eq!(
            memory.visibility(),
            expected,
            "concurrent visibility changes must not lose increments"
        );
        assert_eq!(*memory.generation.borrow(), expected);
        assert_eq!(*memory.visibility.borrow(), expected);
        assert!(memory.is_current(expected, expected));
    }

    #[tokio::test]
    async fn review_board_late_projection_cannot_regress_waiters() {
        let (_directory, memory) = open();
        for permission in ["first", "second"] {
            memory.waiting(&ReviewNotice {
                conversation_id: "conversation".into(),
                execution_id: execution(),
                permission_id: PermissionId::new(permission).unwrap(),
                tool: "Read".into(),
            });
        }
        assert_eq!(memory.current().0, 2);
        publish_version(&memory.generation, 1);
        assert_eq!(
            *memory.generation.borrow(),
            2,
            "a late projection must not move the wake version backwards"
        );
        memory.generation.send_replace(1);
        let mut next = std::pin::pin!(memory.wait_after(2));
        assert!(
            futures_util::poll!(next.as_mut()).is_pending(),
            "a late projection must not regress a current waiter"
        );
        memory.clear(
            "conversation",
            &execution(),
            &PermissionId::new("first").unwrap(),
        );
        assert!(futures_util::poll!(next.as_mut()).is_ready());
        assert_eq!(memory.current().0, 3);
        memory.recheck_visibility();
        memory.recheck_visibility();
        publish_version(&memory.visibility, 1);
        assert_eq!(*memory.visibility.borrow(), 2);
        memory.visibility.send_replace(1);
        let mut visibility = std::pin::pin!(memory.wait_for_visibility(2));
        assert!(
            futures_util::poll!(visibility.as_mut()).is_pending(),
            "a lagging visibility projection is not a new source version"
        );
        memory.recheck_visibility();
        assert!(futures_util::poll!(visibility.as_mut()).is_ready());
        assert_eq!(memory.visibility(), 3);
    }

    #[test]
    fn review_board_exhausted_versions_refuse_candidate_validation() {
        let (_directory, memory) = open();
        assert!(memory.is_current(0, 0));
        lock(&memory.waiting).generation = u64::MAX;
        assert!(!memory.is_current(u64::MAX, 0));
        lock(&memory.waiting).generation = 0;
        lock(&memory.waiting).visibility = u64::MAX;
        assert!(!memory.is_current(0, u64::MAX));
    }

    fn asked(tool: &str) -> ReviewedCall {
        let command = r#"{"command":"npm test"}"#;
        ReviewedCall::named(tool, if tool == "Bash" { command } else { "{}" })
    }

    fn remember(
        memory: &PermissionMemory,
        tool: &str,
        effect: PermissionEffect,
    ) -> Result<SettledRule, RememberError> {
        let execution = execution();
        memory.arm("conversation", &execution, TurnStanding::OwnerPresent);
        memory.remember(RememberRequest {
            workspace: "/work",
            source: "claude",
            about: RuleSubject::Call(&asked(tool)),
            effect,
            granted_by: &actor(),
            caller: PermissionCaller::Owner,
            execution_id: &execution,
            conversation_id: "conversation",
        })
    }

    #[test]
    fn the_live_rules_keep_the_review_board_contract() {
        let (_directory, memory) = open();
        crate::application::contract_tests::review_board_contract(&memory);
    }

    #[test]
    fn the_live_rules_keep_the_rule_catalog_contract() {
        let (_directory, memory) = open();
        let stored = ["Bash", "mcp__app__write", "mcp__app__read"].map(|tool| {
            let settled = remember(&memory, tool, PermissionEffect::Allow).unwrap();
            settled.reference().rule_id().to_owned()
        });
        let [first, second, third] = &stored;
        crate::application::contract_tests::permission_rule_catalog_contract(
            &memory,
            [first, second, third],
        );
    }

    #[test]
    fn a_grant_and_its_audit_commit_together() {
        let (_dir, memory) = open();
        let stored = remember(&memory, "Bash", PermissionEffect::Allow).unwrap();
        let settled = memory
            .settle(
                PermissionCaller::Owner,
                "/work",
                "claude",
                RuleSubject::Call(&asked("Bash")),
            )
            .unwrap();
        assert_eq!(settled.reference().rule_id(), stored.reference().rule_id());
        let rules = lock(&memory.rules);
        let audits = rules.store.audits().unwrap();
        assert_eq!(audits.len(), 1);
        assert_eq!(audits[0].cause, "grant");
        assert_eq!(audits[0].before_effect, "absent");
        assert_eq!(audits[0].after_effect, "allow");
        assert_eq!(audits[0].principal_id, "owner");
        assert_eq!(audits[0].request_id, "request");
        assert_eq!(audits[0].rule_id, stored.reference().rule_id());
    }

    #[test]
    fn a_failed_audit_leaves_no_rule() {
        let (_dir, memory) = open();
        lock(&memory.rules).store.fail_next_audit();
        assert_eq!(
            remember(&memory, "Bash", PermissionEffect::Allow).unwrap_err(),
            RememberError::Unavailable
        );
        let rules = lock(&memory.rules);
        assert!(rules.rows.is_empty());
        assert!(rules.store.audits().unwrap().is_empty());
        assert!(rules.store.load(MAX_RULES).unwrap().is_empty());
    }

    #[test]
    fn a_revoke_and_its_audit_commit_together() {
        let (_dir, memory) = open();
        let stored = remember(&memory, "Bash", PermissionEffect::Deny).unwrap();
        assert!(memory
            .revoke(stored.reference().rule_id(), RulePrincipal::Owner, &actor())
            .unwrap());
        assert!(memory
            .settle(
                PermissionCaller::Owner,
                "/work",
                "claude",
                RuleSubject::Call(&asked("Bash"))
            )
            .is_none());
        let rules = lock(&memory.rules);
        assert!(rules.rows.is_empty());
        let audits = rules.store.audits().unwrap();
        assert_eq!(audits.len(), 2);
        assert_eq!(audits[1].cause, "revoke");
        assert_eq!(audits[1].before_effect, "deny");
        assert_eq!(audits[1].after_effect, "absent");
        assert_eq!(audits[1].revision, stored.reference().revision());
    }

    #[test]
    fn a_failed_revoke_audit_leaves_the_rule() {
        let (_dir, memory) = open();
        let stored = remember(&memory, "Bash", PermissionEffect::Allow).unwrap();
        lock(&memory.rules).store.fail_next_audit();
        assert_eq!(
            memory
                .revoke(stored.reference().rule_id(), RulePrincipal::Owner, &actor())
                .unwrap_err(),
            RuleCatalogError::Unavailable
        );
        drop(lock(&memory.rules));
        let settled = memory
            .settle(
                PermissionCaller::Grant,
                "/work",
                "claude",
                RuleSubject::Call(&asked("Bash")),
            )
            .unwrap();
        assert_eq!(settled.reference().rule_id(), stored.reference().rule_id());
        let rules = lock(&memory.rules);
        assert_eq!(rules.store.audits().unwrap().len(), 1);
    }

    #[test]
    fn a_replacement_records_the_effect_it_replaced() {
        let (_dir, memory) = open();
        let first = remember(&memory, "Bash", PermissionEffect::Allow).unwrap();
        let replaced = remember(&memory, "Bash", PermissionEffect::Deny).unwrap();
        assert_eq!(replaced.reference().rule_id(), first.reference().rule_id());
        assert_ne!(
            replaced.reference().revision(),
            first.reference().revision()
        );
        let audits = lock(&memory.rules).store.audits().unwrap();
        assert_eq!(audits.len(), 2);
        assert_eq!(audits[1].cause, "replace");
        assert_eq!(audits[1].before_effect, "allow");
        assert_eq!(audits[1].after_effect, "deny");
        assert_eq!(
            memory
                .settle(
                    PermissionCaller::Owner,
                    "/work",
                    "claude",
                    RuleSubject::Call(&asked("Bash"))
                )
                .unwrap()
                .effect(),
            PermissionEffect::Deny
        );
    }

    #[test]
    fn a_grant_caller_cannot_remember_list_or_revoke() {
        let (_dir, memory) = open();
        let execution = execution();
        memory.arm("conversation", &execution, TurnStanding::OwnerPresent);
        assert_eq!(
            memory
                .remember(RememberRequest {
                    workspace: "/work",
                    source: "claude",
                    about: RuleSubject::Call(&asked("Bash")),
                    effect: PermissionEffect::Allow,
                    granted_by: &actor(),
                    caller: PermissionCaller::Grant,
                    execution_id: &execution,
                    conversation_id: "conversation",
                })
                .unwrap_err(),
            RememberError::Refused
        );
        assert_eq!(
            memory.list(RulePrincipal::Grant).unwrap_err(),
            RuleCatalogError::Refused
        );
        assert_eq!(
            memory
                .revoke("pr_missing", RulePrincipal::Grant, &actor())
                .unwrap_err(),
            RuleCatalogError::Refused
        );
        assert!(lock(&memory.rules).store.audits().unwrap().is_empty());
    }

    #[test]
    fn an_unarmed_turn_is_refused_and_a_reopen_keeps_the_rule() {
        let (dir, memory) = open();
        let execution = execution();
        memory.arm("conversation", &execution, TurnStanding::Other);
        assert_eq!(
            memory
                .remember(RememberRequest {
                    workspace: "/work",
                    source: "claude",
                    about: RuleSubject::Call(&asked("Bash")),
                    effect: PermissionEffect::Allow,
                    granted_by: &actor(),
                    caller: PermissionCaller::Owner,
                    execution_id: &execution,
                    conversation_id: "conversation",
                })
                .unwrap_err(),
            RememberError::Refused
        );
        let stored = remember(&memory, "mcp__app__read", PermissionEffect::Allow).unwrap();
        let path = dir.path().join("rules").join("permission-rules.sqlite3");
        let reopened = PermissionMemory::open(&path, clock()).unwrap();
        assert_eq!(
            reopened
                .settle(
                    PermissionCaller::Owner,
                    "/work",
                    "claude",
                    RuleSubject::Call(&asked("mcp__app__read"))
                )
                .unwrap()
                .reference()
                .rule_id(),
            stored.reference().rule_id()
        );
        assert_eq!(reopened.list(RulePrincipal::Owner).unwrap().len(), 1);
    }

    #[test]
    fn the_same_execution_id_in_another_conversation_is_not_this_turn() {
        let (_dir, memory) = open();
        let execution = execution();
        memory.arm("one", &execution, TurnStanding::OwnerPresent);
        memory.arm("two", &execution, TurnStanding::Other);
        assert!(memory.offers_remember("one", &execution));
        assert!(!memory.offers_remember("two", &execution));
        assert_eq!(
            memory
                .remember(RememberRequest {
                    workspace: "/work",
                    source: "claude",
                    about: RuleSubject::Call(&asked("Bash")),
                    effect: PermissionEffect::Allow,
                    granted_by: &actor(),
                    caller: PermissionCaller::Owner,
                    execution_id: &execution,
                    conversation_id: "two",
                })
                .unwrap_err(),
            RememberError::Refused
        );
    }

    #[test]
    fn the_two_hundred_fifty_seventh_new_key_is_not_stored() {
        let (_dir, memory) = open();
        for index in 0..MAX_RULES {
            remember(
                &memory,
                &format!("mcp__app__tool-{index}"),
                PermissionEffect::Allow,
            )
            .unwrap();
        }
        assert_eq!(
            remember(&memory, "mcp__app__overflow", PermissionEffect::Allow).unwrap_err(),
            RememberError::Unavailable
        );
        assert!(memory
            .settle(
                PermissionCaller::Owner,
                "/work",
                "claude",
                RuleSubject::Call(&asked("mcp__app__overflow"))
            )
            .is_none());
        assert_eq!(memory.list(RulePrincipal::Owner).unwrap().len(), MAX_RULES);
    }

    #[test]
    fn an_oversized_catalog_is_refused_without_discarding_rules() {
        let (dir, memory) = open();
        drop(memory);
        let path = dir.path().join("rules").join("permission-rules.sqlite3");
        let db = Connection::open(&path).unwrap();
        let limit = i64::try_from(MAX_RULES).unwrap();
        db.execute(
            "WITH RECURSIVE ids(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM ids WHERE i < ?1)
             INSERT INTO permission_rule
             SELECT 'r'||i,'1','/work','claude','mcp__app__tool'||i,'tool','','allow','owner','surface','request' FROM ids",
            [limit],
        ).unwrap();
        assert_eq!(
            PermissionMemory::open(&path, clock())
                .unwrap()
                .list(RulePrincipal::Owner)
                .unwrap()
                .len(),
            MAX_RULES
        );
        db.execute("INSERT INTO permission_rule VALUES ('extra','1','/work','claude','extra','tool','','deny','owner','surface','request')", []).unwrap();
        assert!(matches!(
            PermissionMemory::open(&path, clock()),
            Err(RulesOpenError::Store(OpenError::Damaged(_)))
        ));
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM permission_rule", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            limit + 1
        );
    }

    #[test]
    fn a_row_that_is_not_a_rule_is_left_in_place() {
        let (directory, memory) = open();
        let path = directory
            .path()
            .join("rules")
            .join("permission-rules.sqlite3");
        lock(&memory.rules).store.insert_not_a_rule().unwrap();
        assert_eq!(
            remember(&memory, "Bash", PermissionEffect::Allow).unwrap_err(),
            RememberError::Unavailable
        );
        assert_eq!(
            memory
                .revoke("pr_not_a_rule", RulePrincipal::Owner, &actor())
                .unwrap_err(),
            RuleCatalogError::Unavailable
        );
        assert!(matches!(
            lock(&memory.rules).store.load(MAX_RULES).unwrap_err(),
            LoadError::NotARule
        ));
        assert!(lock(&memory.rules).store.audits().unwrap().is_empty());
        drop(memory);
        match PermissionMemory::open(&path, clock()) {
            Err(RulesOpenError::Store(OpenError::Damaged(reason))) => {
                assert!(reason.contains("not a rule"));
            }
            Err(RulesOpenError::Store(other)) => panic!("opened as {other}"),
            Err(RulesOpenError::Policy) => panic!("policy refused a stored row"),
            Ok(_) => panic!("opened a file that holds a row that is not a rule"),
        }
    }

    #[test]
    fn a_notice_carries_every_review_the_board_still_holds() {
        let (_dir, memory) = open();
        let execution = execution();
        for index in 0..100 {
            memory.waiting(&ReviewNotice {
                conversation_id: format!("conversation-{index}"),
                execution_id: execution.clone(),
                permission_id: PermissionId::new(format!("p{index}")).unwrap(),
                tool: "Read".into(),
            });
        }
        assert_eq!(memory.current().1.len(), 100);
        for index in 100..140 {
            memory.waiting(&ReviewNotice {
                conversation_id: format!("conversation-{index}"),
                execution_id: execution.clone(),
                permission_id: PermissionId::new(format!("p{index}")).unwrap(),
                tool: "Read".into(),
            });
        }
        let reviews = memory.current().1;
        assert_eq!(reviews.len(), 128);
        assert_eq!(reviews[0].permission_id, "p12");
        assert_eq!(reviews.last().unwrap().permission_id, "p139");
    }

    #[test]
    fn remember_and_revoke_leave_the_cache_agreeing_with_the_file() {
        let (directory, memory) = open();
        let memory = Arc::new(memory);
        let writer = {
            let memory = Arc::clone(&memory);
            std::thread::spawn(move || {
                for _ in 0..40 {
                    let _ = remember(&memory, "Bash", PermissionEffect::Allow);
                }
            })
        };
        let revoker = {
            let memory = Arc::clone(&memory);
            std::thread::spawn(move || {
                for _ in 0..40 {
                    if let Ok(listed) = memory.list(RulePrincipal::Owner) {
                        for rule in listed {
                            let _ = memory.revoke(&rule.id, RulePrincipal::Owner, &actor());
                        }
                    }
                }
            })
        };
        writer.join().unwrap();
        revoker.join().unwrap();
        let path = directory
            .path()
            .join("rules")
            .join("permission-rules.sqlite3");
        let reopened = PermissionMemory::open(&path, clock()).unwrap();
        assert_eq!(
            memory.list(RulePrincipal::Owner).unwrap(),
            reopened.list(RulePrincipal::Owner).unwrap()
        );
    }
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../../tests/conversation/permission_rule_site.rs"]
mod permission_rule_site;
