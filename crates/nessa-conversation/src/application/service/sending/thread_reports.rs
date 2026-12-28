use super::super::{
    ConversationCaller, ConversationError, ConversationService, SubmissionMode, SubmittedMessage,
    Writer,
};
#[cfg(any(test, feature = "test-support"))]
use super::settled_turns::outcome;
#[cfg(test)]
use super::settled_turns::settled;
use super::settled_turns::{
    in_record, invocation, Ended, Found, SettledHistory, SETTLING_LOOKS, SETTLING_LOOK_DELAY,
};
use crate::application::{AgentToolSource, ConversationFuture};
use crate::timer::clock;
#[cfg(any(test, feature = "test-support"))]
use nessa_agent_domain::agent_execution::executions::ExecutionOutcome;
#[cfg(test)]
use nessa_agent_domain::agent_execution::executions::InvocationStage;
use nessa_agent_domain::agent_execution::executions::{AgentSource, ExecutionId};
use nessa_agent_domain::agent_execution::prompts::MessageSender;
#[cfg(test)]
use nessa_agent_ports::agent_execution::{executions::ExecutionUpdate, sessions::InvocationRecord};
use nessa_auth_ports::{domain::OrganizationId, domain::PrincipalId};
use nessa_conversation_core::ConversationId;
use std::{
    collections::{HashMap, HashSet},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex, OnceLock, PoisonError,
    },
    time::Duration,
};

const DELIVERY_RETRY_FIRST: Duration = Duration::from_millis(100);
const DELIVERY_RETRY_MOST: Duration = Duration::from_secs(60);
const RESUME_LOOKS: usize = 16;

#[derive(Clone)]
pub struct ThreadReport {
    pub parent: ConversationId,
    pub caller: ConversationCaller,
    pub execution: String,
}

#[derive(Clone)]
pub struct PendingReport {
    pub child: ConversationId,
    pub execution: String,
    pub report: ThreadReport,
}

pub trait ThreadReportStore: Send + Sync {
    fn save(&self, report: &PendingReport) -> ConversationFuture<'_, bool>;
    fn settle(&self, child: &ConversationId, report: &str) -> ConversationFuture<'_, ()>;
    fn forget_conversation(&self, id: &ConversationId) -> ConversationFuture<'_, ()>;
    fn pending(&self) -> ConversationFuture<'_, Vec<PendingReport>>;
}

struct Watch {
    execution: String,
    report: ThreadReport,
    restored: bool,
    awaited: usize,
}

fn person(caller: &ConversationCaller) -> (&OrganizationId, &PrincipalId) {
    (&caller.organization_id, &caller.principal_id)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportRegistration {
    Registered,
    AlreadyWaiting,
    Refused,
}
impl ReportRegistration {
    pub fn reports(self) -> bool {
        self != Self::Refused
    }
}

#[derive(Default)]
pub struct ThreadReports {
    watches: Mutex<HashMap<ConversationId, Vec<Watch>>>,
    delivering: Arc<AtomicUsize>,
    looking: Mutex<HashMap<ConversationId, Option<bool>>>,
    fresh: Mutex<HashSet<String>>,
    registering: tokio::sync::Mutex<()>,
    pub(in crate::application::service) store: OnceLock<Arc<dyn ThreadReportStore>>,
    queuing: Arc<Mutex<HashMap<String, Queuing>>>,
}

struct Queuing {
    child: ConversationId,
    watched: String,
    parent: ConversationId,
    claimed: bool,
}

enum Watched {
    Finished(String),
    Settling,
    Waiting,
}

struct Delivering {
    count: Option<Arc<AtomicUsize>>,
    queuing: Arc<Mutex<HashMap<String, Queuing>>>,
    report: String,
}
impl Delivering {
    fn release(&mut self) {
        if let Some(count) = self.count.take() {
            count.fetch_sub(1, Ordering::SeqCst);
        }
    }

    fn claimed(&self) -> bool {
        self.queuing
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&self.report)
            .is_some_and(|queuing| queuing.claimed)
    }
}
impl Drop for Delivering {
    fn drop(&mut self) {
        self.queuing
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.report);
        self.release();
    }
}

struct Taken {
    child: ConversationId,
    watched_execution: String,
    report: ThreadReport,
    text: String,
    delivering: Delivering,
}

impl ThreadReports {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<ConversationId, Vec<Watch>>> {
        self.watches.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn store(&self) -> Option<&Arc<dyn ThreadReportStore>> {
        self.store.get()
    }

    pub(in crate::application::service) fn watched(&self, child: &ConversationId) -> bool {
        self.lock().contains_key(child)
    }

    fn holds(&self, child: &ConversationId, report: &str) -> bool {
        self.lock()
            .get(child)
            .is_some_and(|list| list.iter().any(|watch| watch.report.execution == report))
    }

    fn insert(
        &self,
        child: ConversationId,
        execution: String,
        report: ThreadReport,
        restored: bool,
    ) -> bool {
        let mut watches = self.lock();
        let list = watches.entry(child).or_default();
        if list
            .iter()
            .any(|watch| watch.report.execution == report.execution)
        {
            return false;
        }
        list.push(Watch {
            execution,
            report,
            restored,
            awaited: 0,
        });
        true
    }

    fn forget(&self, child: &ConversationId, report: &str) {
        let mut watches = self.lock();
        if let Some(list) = watches.get_mut(child) {
            list.retain(|watch| watch.report.execution != report);
            if list.is_empty() {
                watches.remove(child);
            }
        }
    }

    fn restored(&self, child: &ConversationId, execution: &str) -> bool {
        self.lock().get(child).is_some_and(|list| {
            list.iter()
                .any(|watch| watch.execution == execution && watch.restored)
        })
    }

    fn await_turn(
        &self,
        child: &ConversationId,
        execution: &str,
        parent: &ConversationId,
        by: isize,
    ) {
        let mut watches = self.lock();
        for watch in watches.get_mut(child).into_iter().flatten() {
            if watch.execution == execution && &watch.report.parent == parent {
                watch.awaited = watch.awaited.saturating_add_signed(by);
            }
        }
    }

    fn claim(
        &self,
        child: &ConversationId,
        execution: &str,
        parent: &ConversationId,
    ) -> Vec<String> {
        let mut watches = self.lock();
        let mut claimed = Vec::new();
        if let Some(list) = watches.get_mut(child) {
            list.retain(|watch| {
                let keep = watch.execution != execution || &watch.report.parent != parent;
                if !keep {
                    claimed.push(watch.report.execution.clone());
                }
                keep
            });
            if list.is_empty() {
                watches.remove(child);
            }
        }
        drop(watches);
        for queuing in self
            .queuing
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .values_mut()
        {
            if &queuing.child == child && queuing.watched == execution && &queuing.parent == parent
            {
                queuing.claimed = true;
            }
        }
        claimed
    }

    fn forget_conversation(&self, id: &ConversationId) {
        let mut gone: Vec<String> = Vec::new();
        {
            let mut watches = self.lock();
            if let Some(list) = watches.remove(id) {
                gone.extend(list.into_iter().map(|watch| watch.report.execution));
            }
            watches.retain(|_, list| {
                list.retain(|watch| {
                    let keep = &watch.report.parent != id;
                    if !keep {
                        gone.push(watch.report.execution.clone());
                    }
                    keep
                });
                !list.is_empty()
            });
        }
        let mut fresh = self.fresh();
        for report in gone {
            fresh.remove(&report);
        }
    }

    fn callers(&self, child: &ConversationId) -> Vec<ConversationCaller> {
        let watches = self.lock();
        let mut callers: Vec<ConversationCaller> = Vec::new();
        for watch in watches.get(child).into_iter().flatten() {
            let caller = &watch.report.caller;
            if !callers.iter().any(|seen| person(seen) == person(caller)) {
                callers.push(caller.clone());
            }
        }
        callers
    }

    fn drop_person(&self, child: &ConversationId, caller: &ConversationCaller) -> Vec<String> {
        let mut watches = self.lock();
        let mut dropped = Vec::new();
        if let Some(list) = watches.get_mut(child) {
            list.retain(|watch| {
                let keep = person(&watch.report.caller) != person(caller);
                if !keep {
                    dropped.push(watch.report.execution.clone());
                }
                keep
            });
            if list.is_empty() {
                watches.remove(child);
            }
        }
        dropped
    }

    fn take(
        &self,
        child: &ConversationId,
        admitted: &[ConversationCaller],
        finished: impl Fn(&str, bool) -> Option<String>,
    ) -> Vec<Taken> {
        let mut watches = self.lock();
        let Some(list) = watches.get_mut(child) else {
            return Vec::new();
        };
        let mut taken = Vec::new();
        list.retain(|watch| {
            let caller = &watch.report.caller;
            if !admitted.iter().any(|seen| person(seen) == person(caller)) {
                return true;
            }
            if watch.awaited > 0 {
                return true;
            }
            let Some(text) = finished(&watch.execution, watch.restored) else {
                return true;
            };
            self.delivering.fetch_add(1, Ordering::SeqCst);
            self.queuing
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(
                    watch.report.execution.clone(),
                    Queuing {
                        child: child.clone(),
                        watched: watch.execution.clone(),
                        parent: watch.report.parent.clone(),
                        claimed: false,
                    },
                );
            taken.push(Taken {
                child: child.clone(),
                watched_execution: watch.execution.clone(),
                report: watch.report.clone(),
                text,
                delivering: Delivering {
                    count: Some(self.delivering.clone()),
                    queuing: self.queuing.clone(),
                    report: watch.report.execution.clone(),
                },
            });
            false
        });
        if list.is_empty() {
            watches.remove(child);
        }
        taken
    }

    fn begin_look(&self, child: &ConversationId, failure: bool) -> bool {
        let mut looking = self.looking.lock().unwrap_or_else(PoisonError::into_inner);
        match looking.get_mut(child) {
            Some(again) => {
                *again = Some(again.unwrap_or(false) || failure);
                false
            }
            None => {
                looking.insert(child.clone(), None);
                true
            }
        }
    }

    fn end_look(&self, child: &ConversationId) -> Option<bool> {
        let mut looking = self.looking.lock().unwrap_or_else(PoisonError::into_inner);
        match looking.get_mut(child) {
            Some(again @ Some(_)) => again.take(),
            _ => {
                looking.remove(child);
                None
            }
        }
    }

    fn waiting_on(
        &self,
        child: &ConversationId,
        admitted: &[ConversationCaller],
    ) -> Vec<(String, bool)> {
        let watches = self.lock();
        watches
            .get(child)
            .into_iter()
            .flatten()
            .filter(|watch| {
                let caller = &watch.report.caller;
                admitted.iter().any(|seen| person(seen) == person(caller))
            })
            .map(|watch| (watch.execution.clone(), watch.restored))
            .collect()
    }

    fn fresh(&self) -> std::sync::MutexGuard<'_, HashSet<String>> {
        self.fresh.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[cfg(all(any(test, feature = "test-support"), unix))]
    pub fn waiting(&self) -> usize {
        self.lock().values().map(Vec::len).sum::<usize>() + self.delivering.load(Ordering::SeqCst)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ThreadTurn {
    Ended(&'static str, Option<String>),
    Unfinished,
    Unreadable,
}

pub struct AwaitedTurn {
    service: ConversationService,
    child: ConversationId,
    execution: String,
    parent: ConversationId,
}
impl Drop for AwaitedTurn {
    fn drop(&mut self) {
        self.service.inner.sending.thread_reports.await_turn(
            &self.child,
            &self.execution,
            &self.parent,
            -1,
        );
        if tokio::runtime::Handle::try_current().is_ok() {
            self.service.turns_ended(&self.child);
        }
    }
}

pub(super) fn refused_for_good(error: &ConversationError) -> bool {
    matches!(
        error,
        ConversationError::NotFound
            | ConversationError::Deleted
            | ConversationError::InvalidInput
            | ConversationError::AgentUnsupported
            | ConversationError::OwnerRequired
    )
}

pub(super) fn cannot_open_in_this_run(error: &ConversationError) -> bool {
    matches!(
        error,
        ConversationError::LeaseRefused(_)
            | ConversationError::LeaseUnreadable
            | ConversationError::PlacementUnreadable
            | ConversationError::AgentNotConfigured
            | ConversationError::AgentUnavailable
            | ConversationError::EnvironmentNotConfigured
            | ConversationError::PlaceRefused(_)
            | ConversationError::ModelUnavailable
            | ConversationError::ModelNotOfferedByProvider
            | ConversationError::ApprovalModeUnavailable
            | ConversationError::ProfileRequired
            | ConversationError::ProfileNotUsable
            | ConversationError::ModelAccountMissing
    )
}

impl ConversationService {
    pub(in crate::application::service) async fn pending_thread_reports(
        &self,
    ) -> Result<Option<Vec<PendingReport>>, ConversationError> {
        match self.inner.sending.thread_reports.store() {
            Some(store) => store.pending().await.map(Some),
            None => Ok(None),
        }
    }

    pub fn bind_thread_reports(&self, store: Arc<dyn ThreadReportStore>) {
        assert!(
            self.inner.sending.thread_reports.store.set(store).is_ok(),
            "thread_reports.store wired once"
        );
    }

    pub async fn report_thread_turn(
        &self,
        child: ConversationId,
        execution: String,
        report: ThreadReport,
    ) -> ReportRegistration {
        if child == report.parent {
            return ReportRegistration::Refused;
        }
        let reports = &self.inner.sending.thread_reports;
        let _registering = reports.registering.lock().await;
        if reports.holds(&child, &report.execution) {
            return ReportRegistration::AlreadyWaiting;
        }
        let newly_fresh = reports.fresh().insert(report.execution.clone());
        let mut restored = false;
        if let Some(store) = reports.store() {
            let pending = PendingReport {
                child: child.clone(),
                execution: execution.clone(),
                report: report.clone(),
            };
            match store.save(&pending).await {
                Ok(true) => {}
                Ok(false) => {
                    if newly_fresh {
                        reports.fresh().remove(&report.execution);
                    }
                    restored = newly_fresh;
                }
                Err(error) => {
                    tracing::warn!(%child, %error, "a thread report could not be saved; none will come");
                    if newly_fresh {
                        reports.fresh().remove(&report.execution);
                    }
                    return ReportRegistration::Refused;
                }
            }
        }
        if reports.insert(child, execution, report, restored) {
            ReportRegistration::Registered
        } else {
            ReportRegistration::AlreadyWaiting
        }
    }

    pub async fn thread_turn_end(
        &self,
        child: &ConversationId,
        caller: &ConversationCaller,
        execution: &str,
    ) -> ThreadTurn {
        let Some(history) = self.settled_history(child, caller).await else {
            return ThreadTurn::Unreadable;
        };
        let found = match invocation(&history, execution) {
            Some(record) => in_record(&history, record, false),
            None => Found::Waiting(None),
        };
        let restored = self.inner.sending.thread_reports.restored(child, execution);
        match found {
            Found::Finished(outcome, reply) => ThreadTurn::Ended(outcome, reply),
            Found::Settling(saved) | Found::Waiting(saved) if restored => {
                let (outcome, reply) = saved.unwrap_or((INTERRUPTED, None));
                ThreadTurn::Ended(outcome, reply)
            }
            Found::Settling(_) | Found::Waiting(_) | Found::Continuing => ThreadTurn::Unfinished,
        }
    }

    pub fn await_thread_turn(
        &self,
        child: &ConversationId,
        execution: &str,
        parent: &ConversationId,
    ) -> AwaitedTurn {
        self.inner
            .sending
            .thread_reports
            .await_turn(child, execution, parent, 1);
        AwaitedTurn {
            service: self.clone(),
            child: child.clone(),
            execution: execution.to_owned(),
            parent: parent.clone(),
        }
    }

    pub async fn claim_thread_report(
        &self,
        child: &ConversationId,
        execution: &str,
        source: &AgentToolSource,
    ) {
        let stopped = match self
            .stopped_report_executions(source.conversation(), &source.caller())
            .await
        {
            Ok(stopped) => stopped,
            Err(error) => {
                tracing::warn!(conversation_id = %source.conversation(), execution = source.execution(), %error, "reply claim retains its report until source Stop receipts can be read");
                return;
            }
        };
        if !stopped.is_empty() {
            let history = self
                .settled_history(source.conversation(), &source.caller())
                .await;
            if !super::thread_report_admission::source_chain_is_unstopped(
                source.execution(),
                history.as_deref(),
                &stopped,
            ) {
                return;
            }
        }
        for report in
            self.inner
                .sending
                .thread_reports
                .claim(child, execution, source.conversation())
        {
            self.settle_saved(child, &report).await;
        }
    }

    pub async fn forget_thread_report(&self, child: &ConversationId, report: &str) {
        self.inner.sending.thread_reports.forget(child, report);
        self.settle_saved(child, report).await;
    }

    pub async fn forget_thread_reports_of(&self, id: &ConversationId) {
        self.inner.sending.thread_reports.forget_conversation(id);
        if let Some(store) = self.inner.sending.thread_reports.store() {
            if let Err(error) = store.forget_conversation(id).await {
                tracing::warn!(conversation_id = %id, %error, "saved thread reports of a deleted conversation were not let go");
            }
        }
    }

    async fn settle_saved(&self, child: &ConversationId, report: &str) {
        if let Some(store) = self.inner.sending.thread_reports.store() {
            if let Err(error) = store.settle(child, report).await {
                tracing::warn!(report, %error, "a settled thread report stays saved; the next start settles it");
                return;
            }
        }
        self.inner.sending.thread_reports.fresh().remove(report);
    }

    pub async fn resume_thread_reports(&self) -> Result<usize, ConversationError> {
        let Some(store) = self.inner.sending.thread_reports.store() else {
            return Ok(0);
        };
        let pending = store.pending().await?;
        let loaded = pending.len();
        let mut children: HashSet<ConversationId> = HashSet::new();
        for saved in pending {
            if self
                .inner
                .sending
                .thread_reports
                .fresh()
                .contains(&saved.report.execution)
            {
                continue;
            }
            children.insert(saved.child.clone());
            self.inner.sending.thread_reports.insert(
                saved.child,
                saved.execution,
                saved.report,
                true,
            );
        }
        let looks = Arc::new(tokio::sync::Semaphore::new(RESUME_LOOKS));
        let mut running = tokio::task::JoinSet::new();
        for child in children {
            if self.inner.retirement.get().is_some() {
                break;
            }
            let Ok(permit) = looks.clone().acquire_owned().await else {
                break;
            };
            let service = self.clone();
            running.spawn(async move {
                service.look_for_reports(child, false).await;
                drop(permit);
            });
        }
        while running.join_next().await.is_some() {}
        Ok(loaded)
    }

    pub async fn settle_failed_thread_report(
        &self,
        child: ConversationId,
        execution: &str,
        report: &str,
        caller: &ConversationCaller,
    ) -> bool {
        let saved = match self.check_view_access(&child, caller).await {
            Ok(()) => match self.settled_history(&child, caller).await {
                Some(history) => invocation(&history, execution).is_some(),
                None => return true,
            },
            Err(ConversationError::NotFound | ConversationError::Deleted) => false,
            Err(_) => return true,
        };
        if !saved {
            self.forget_thread_report(&child, report).await;
            return false;
        }
        if self.look_once(&child, true).await {
            let service = self.clone();
            self.spawn_task(async move { service.look_for_reports(child, true).await });
        }
        true
    }

    pub async fn look_for_reports(&self, child: ConversationId, failure: bool) {
        if !self
            .inner
            .sending
            .thread_reports
            .begin_look(&child, failure)
        {
            return;
        }
        let mut failure = failure;
        loop {
            for look in 0..=SETTLING_LOOKS {
                if look > 0 {
                    clock::sleep(SETTLING_LOOK_DELAY).await;
                }
                if !self.look_once(&child, failure).await {
                    break;
                }
            }
            match self.inner.sending.thread_reports.end_look(&child) {
                Some(again) => failure = again,
                None => return,
            }
        }
    }

    pub fn turns_ended(&self, child: &ConversationId) {
        self.inner.sending.project_notices.turn_ended(child);
        let service = self.clone();
        let conversation = child.clone();
        self.spawn_task(async move { service.drop_unread_changes(&conversation).await });
        if !self.inner.sending.thread_reports.watched(child) {
            return;
        }
        let service = self.clone();
        let child = child.clone();
        self.spawn_task(async move { service.look_for_reports(child, false).await });
    }

    async fn look_once(&self, child: &ConversationId, failure: bool) -> bool {
        let mut admitted: Vec<ConversationCaller> = Vec::new();
        for caller in self.inner.sending.thread_reports.callers(child) {
            match self.check_view_access(child, &caller).await {
                Ok(()) => admitted.push(caller),
                Err(ConversationError::NotFound | ConversationError::Deleted) => {
                    for report in self
                        .inner
                        .sending
                        .thread_reports
                        .drop_person(child, &caller)
                    {
                        self.settle_saved(child, &report).await;
                    }
                }
                Err(_) => {}
            }
        }
        let Some(first) = admitted.first() else {
            return false;
        };
        let Some(history) = self.settled_history(child, first).await else {
            return false;
        };
        let limit = self.inner.limits.max_input_bytes;
        let taken =
            self.inner
                .sending
                .thread_reports
                .take(child, &admitted, |execution, restored| {
                    match watched(child, &history, execution, failure, restored, limit) {
                        Watched::Finished(text) => Some(text),
                        Watched::Settling | Watched::Waiting => None,
                    }
                });
        for taken in taken {
            let service = self.clone();
            self.spawn_task(async move { service.deliver_report(taken).await });
        }
        self.inner
            .sending
            .thread_reports
            .waiting_on(child, &admitted)
            .iter()
            .any(|(execution, restored)| {
                matches!(
                    watched(child, &history, execution, failure, *restored, limit),
                    Watched::Settling
                )
            })
    }

    async fn deliver_report(&self, mut taken: Taken) {
        let report = taken.report.clone();
        let text = taken.text.clone();
        let retain_for_stop = self.inner.ownership.get().is_some()
            && self.inner.sending.thread_reports.store.get().is_some();
        let pending = PendingReport {
            child: taken.child.clone(),
            execution: taken.watched_execution.clone(),
            report: report.clone(),
        };
        let author = match ExecutionId::new(taken.watched_execution.clone())
            .and_then(|execution| AgentSource::new(taken.child.to_string(), execution))
        {
            Ok(author) => author,
            Err(error) => {
                tracing::warn!(%error, "a thread report has invalid author identity");
                self.settle_saved(&taken.child, &report.execution).await;
                return;
            }
        };
        let mut delay = DELIVERY_RETRY_FIRST;
        loop {
            if self.inner.retirement.get().is_some() {
                return;
            }
            let admission = Arc::new(self.thread_admission(&report.parent).await);
            let mut history = self.settled_history(&report.parent, &report.caller).await;
            let people = if history.as_ref().is_some_and(|history| {
                history.iter().any(|record| {
                    record.request.user_message.sender() == &MessageSender::Person
                        && super::thread_report_admission::is_report_record(&pending, record)
                        && record.request.user_message.text_str() == text
                })
            }) {
                match self
                    .person_turns(&report.parent, &report.caller, history.as_ref().unwrap())
                    .await
                {
                    Ok(people) => people,
                    Err(_) => {
                        history = None;
                        Vec::new()
                    }
                }
            } else {
                Vec::new()
            };
            let stopped = self
                .stopped_report_executions(&report.parent, &report.caller)
                .await
                .ok();
            let paused = match &history {
                Some(history) if stopped.is_some() => self
                    .reports_paused(&report.parent, &report.caller, history)
                    .await
                    .unwrap_or(true),
                _ => true,
            };
            let mut delivered = false;
            let mut waiting = false;
            let mut previously_cancelled = false;
            if let Some(history) = &history {
                let ids: HashSet<_> = super::thread_report_admission::report_deliveries(
                    &report.execution,
                    history,
                    |record| {
                        let matches =
                            super::thread_report_admission::is_report_record(&pending, record)
                                && record.request.user_message.text_str() == text;
                        if !matches {
                            previously_cancelled = true;
                        }
                        matches
                    },
                )
                .into_iter()
                .filter(|delivery| {
                    let person = delivery.contains_person_command(&people);
                    previously_cancelled |= person;
                    !person
                })
                .map(|delivery| delivery.current().clone())
                .collect();
                for record in history
                    .iter()
                    .filter(|record| ids.contains(&record.request.execution_id))
                {
                    if stopped
                        .as_ref()
                        .is_some_and(|ids| ids.contains(record.request.execution_id.as_str()))
                    {
                        previously_cancelled = true;
                        continue;
                    }
                    taken.delivering.release();
                    if !retain_for_stop {
                        delivered = true;
                    }
                    match in_record(history, record, false) {
                        Found::Finished("cancelled", _) => previously_cancelled = true,
                        Found::Finished(_, _) => delivered = true,
                        _ => waiting = true,
                    }
                }
            }
            if !paused
                && (delivered
                    || (waiting && self.inner.sending.thread_reports.store.get().is_none()))
            {
                break;
            }
            if taken.delivering.claimed() {
                break;
            }
            let execution = if previously_cancelled {
                match &history {
                    Some(history) => self
                        .next_report_delivery(
                            &report.parent,
                            &report.caller,
                            &report.execution,
                            history,
                        )
                        .await
                        .ok()
                        .flatten(),
                    None => None,
                }
            } else {
                Some(report.execution.clone())
            };
            let submits = execution.is_some()
                && history.is_some()
                && !waiting
                && !paused
                && !self.awaits_continuation(&report.parent).await;
            if let Some(execution) = execution.filter(|_| submits) {
                let answer = self
                    .submit_as(
                        report.parent.clone(),
                        report.caller.clone(),
                        execution,
                        SubmittedMessage {
                            uploads: Vec::new(),
                            text: text.clone(),
                            ..Default::default()
                        },
                        SubmissionMode::Queue,
                        Writer::Relayed {
                            source: author.clone(),
                            _admission: admission.clone(),
                        },
                    )
                    .await;
                match answer.map_err(super::super::SubmitFailure::into_error) {
                    Ok(_) if !retain_for_stop => break,
                    Ok(_) => {
                        taken.delivering.release();
                    }
                    Err(_) if self.inner.retirement.get().is_some() => return,
                    Err(error) if refused_for_good(&error) => {
                        let parent = &report.parent;
                        tracing::warn!(%parent, %error, "a thread report was refused by its parent; it is let go");
                        break;
                    }
                    Err(error) if cannot_open_in_this_run(&error) => {
                        let parent = &report.parent;
                        tracing::warn!(%parent, %error, "a thread report's parent cannot open in this run; it stays saved for the next start");
                        return;
                    }
                    Err(error) => {
                        let parent = &report.parent;
                        tracing::warn!(%parent, %error, "a thread report waits for its parent");
                    }
                }
            }
            drop(admission);
            clock::sleep(delay).await;
            delay = (delay * 2).min(DELIVERY_RETRY_MOST);
        }
        self.settle_saved(&taken.child, &report.execution).await;
    }
}

#[cfg(test)]
#[path = "../../../../tests/conversation/thread_report_registry.rs"]
mod tests;

fn watched(
    child: &ConversationId,
    history: &SettledHistory,
    execution: &str,
    failure: bool,
    restored: bool,
    limit: usize,
) -> Watched {
    let found = match invocation(history, execution) {
        Some(record) => in_record(history, record, failure),
        None => Found::Waiting(None),
    };
    match found {
        Found::Finished(outcome, reply) => {
            Watched::Finished(report_text(child, execution, outcome, reply, limit))
        }
        Found::Settling(saved) | Found::Waiting(saved) if restored => {
            restored_unfinished(child, execution, saved, limit)
        }
        Found::Settling(_) => Watched::Settling,
        Found::Waiting(_) | Found::Continuing => Watched::Waiting,
    }
}

fn restored_unfinished(
    child: &ConversationId,
    execution: &str,
    saved: Option<Ended>,
    limit: usize,
) -> Watched {
    let (outcome, reply) = saved.unwrap_or((INTERRUPTED, None));
    Watched::Finished(report_text(child, execution, outcome, reply, limit))
}

#[cfg(any(test, feature = "test-support"))]
pub fn report_text_for_test(
    child: &ConversationId,
    execution: &str,
    outcome: &str,
    reply: Option<String>,
    limit: usize,
) -> String {
    report_text(child, execution, outcome, reply, limit)
}

#[cfg(any(test, feature = "test-support"))]
pub fn report_outcomes_for_test() -> Vec<&'static str> {
    let every = [
        ExecutionOutcome::Completed,
        ExecutionOutcome::OutputLimit,
        ExecutionOutcome::RequestLimit,
        ExecutionOutcome::Refused,
        ExecutionOutcome::Cancelled,
    ];
    for each in &every {
        match each {
            ExecutionOutcome::Completed
            | ExecutionOutcome::OutputLimit
            | ExecutionOutcome::RequestLimit
            | ExecutionOutcome::Refused
            | ExecutionOutcome::Cancelled => {}
        }
    }
    let mut names: Vec<_> = every
        .into_iter()
        .map(|each| outcome(&Ok::<_, ()>(each)))
        .collect();
    names.push(outcome(&Err::<ExecutionOutcome, ()>(())));
    names.push(INTERRUPTED);
    names
}

const INTERRUPTED: &str = "interrupted";

const CUT: &str = "\n[cut to fit]";

fn report_text(
    child: &ConversationId,
    execution: &str,
    outcome: &str,
    reply: Option<String>,
    limit: usize,
) -> String {
    let mut text = format!(
        "[Thread report] Thread {child} finished the turn you sent it (execution {execution}): {outcome}.\n\n"
    );
    match reply {
        None if outcome == INTERRUPTED => {
            text.push_str("The gateway restarted before the turn finished.");
        }
        None => text.push_str("It gave no reply text."),
        Some(reply) => {
            text.push_str("Its reply:\n");
            text.push_str(&reply);
        }
    }
    if text.len() <= limit {
        return text;
    }
    let marker = if CUT.len() <= limit { CUT } else { "" };
    let mut end = limit - marker.len();
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    text.push_str(marker);
    text
}
