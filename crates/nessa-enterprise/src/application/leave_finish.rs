use crate::application::{
    Authority, EnterpriseIdSource, EnterpriseStore, StoreAnswer, StoreUnavailable,
};
use crate::domain::{Actor, Change, EnterpriseId, Milliseconds, OrgState, Refusal};
use nessa_auth::application::ports::Clock;
use nessa_auth::domain::OrganizationId;
use nessa_timer::clock::Instant;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

const INITIAL_RETRY_BACKOFF_MS: u64 = 50;
const MAX_RETRY_BACKOFF_MS: u64 = 5_000;
const REDISCOVERY_INTERVAL: Duration = Duration::from_secs(30);

#[derive(Clone)]
pub struct LeaveWake {
    tx: mpsc::UnboundedSender<(EnterpriseId, OrganizationId)>,
}

impl LeaveWake {
    pub fn arm(&self, enterprise: EnterpriseId, organization: OrganizationId) {
        let _ = self.tx.send((enterprise, organization));
    }
}

pub struct LeaveFinisher {
    authority: Arc<Authority>,
    store: Arc<dyn EnterpriseStore>,
    ids: Arc<dyn EnterpriseIdSource>,
    clock: Arc<dyn Clock>,
    wake_rx: mpsc::UnboundedReceiver<(EnterpriseId, OrganizationId)>,
}

struct PendingEntry {
    due_at_ms: Milliseconds,
    retry_at: Option<Instant>,
    backoff_ms: u64,
}

impl LeaveFinisher {
    pub fn new(
        authority: Arc<Authority>,
        store: Arc<dyn EnterpriseStore>,
        ids: Arc<dyn EnterpriseIdSource>,
        clock: Arc<dyn Clock>,
    ) -> (Self, LeaveWake) {
        let (tx, wake_rx) = mpsc::unbounded_channel();
        (
            Self {
                authority,
                store,
                ids,
                clock,
                wake_rx,
            },
            LeaveWake { tx },
        )
    }

    pub async fn run(mut self) {
        let mut pending: BTreeMap<(EnterpriseId, OrganizationId), PendingEntry> = BTreeMap::new();
        let mut rebuild_at: Option<Instant> = Some(nessa_timer::clock::now());
        let mut rebuild_backoff_ms = INITIAL_RETRY_BACKOFF_MS;
        let mut rebuild_retrying = false;
        let mut wake_closed = false;

        loop {
            let now_ms = self.clock.unix_milliseconds();
            let now_mono = nessa_timer::clock::now();

            if let Some(target) = rebuild_at {
                if now_mono >= target {
                    match self.store.leaving().await {
                        Ok(rows) => {
                            for (enterprise, organization, due_at_ms) in rows {
                                pending
                                    .entry((enterprise, organization))
                                    .and_modify(|entry| entry.due_at_ms = due_at_ms)
                                    .or_insert(PendingEntry {
                                        due_at_ms,
                                        retry_at: None,
                                        backoff_ms: INITIAL_RETRY_BACKOFF_MS,
                                    });
                            }
                            rebuild_retrying = false;
                            rebuild_backoff_ms = INITIAL_RETRY_BACKOFF_MS;
                            rebuild_at = if wake_closed {
                                None
                            } else {
                                Some(nessa_timer::clock::now() + REDISCOVERY_INTERVAL)
                            };
                        }
                        Err(StoreUnavailable) => {
                            rebuild_retrying = true;
                            rebuild_at = Some(
                                nessa_timer::clock::now()
                                    + Duration::from_millis(rebuild_backoff_ms),
                            );
                            rebuild_backoff_ms = rebuild_backoff_ms
                                .saturating_mul(2)
                                .min(MAX_RETRY_BACKOFF_MS);
                        }
                    }
                    continue;
                }
            }

            if let Some((key, due_at_ms)) = next_ready(&pending, now_ms, now_mono) {
                let checked_now_ms = self.clock.unix_milliseconds();
                if checked_now_ms <= due_at_ms.get() {
                    if let Some(entry) = pending.get_mut(&key) {
                        entry.retry_at = None;
                    }
                } else {
                    self.try_finish(&mut pending, key).await;
                }
                continue;
            }

            let wait = next_wait(
                &pending,
                rebuild_at,
                self.clock.unix_milliseconds(),
                nessa_timer::clock::now(),
            );

            match wait {
                Some(duration) if duration.is_zero() => continue,
                Some(duration) => {
                    tokio::select! {
                        item = self.wake_rx.recv(), if !wake_closed => {
                            match item {
                                Some((enterprise, organization)) => {
                                    self.handle_wake(
                                        &mut pending,
                                        &mut rebuild_at,
                                        &mut rebuild_backoff_ms,
                                        &mut rebuild_retrying,
                                        enterprise,
                                        organization,
                                    ).await;
                                }
                                None => {
                                    wake_closed = true;
                                    if !rebuild_retrying {
                                        rebuild_at = None;
                                    }
                                }
                            }
                        }
                        () = nessa_timer::clock::sleep(duration) => {}
                    }
                }
                None => {
                    if wake_closed {
                        break;
                    }
                    match self.wake_rx.recv().await {
                        Some((enterprise, organization)) => {
                            self.handle_wake(
                                &mut pending,
                                &mut rebuild_at,
                                &mut rebuild_backoff_ms,
                                &mut rebuild_retrying,
                                enterprise,
                                organization,
                            )
                            .await;
                        }
                        None => break,
                    }
                }
            }
        }
    }

    async fn handle_wake(
        &self,
        pending: &mut BTreeMap<(EnterpriseId, OrganizationId), PendingEntry>,
        rebuild_at: &mut Option<Instant>,
        rebuild_backoff_ms: &mut u64,
        rebuild_retrying: &mut bool,
        enterprise: EnterpriseId,
        organization: OrganizationId,
    ) {
        match self.store.read(&enterprise).await {
            Ok(Some(record)) => {
                if let Some(row) = record.org(&organization) {
                    if row.state() == OrgState::Leaving {
                        if let Some(due_at_ms) = row.leave_due_at_ms() {
                            pending.insert(
                                (enterprise, organization),
                                PendingEntry {
                                    due_at_ms,
                                    retry_at: None,
                                    backoff_ms: INITIAL_RETRY_BACKOFF_MS,
                                },
                            );
                            return;
                        }
                    }
                }
                pending.remove(&(enterprise, organization));
            }
            Ok(None) => {
                pending.remove(&(enterprise, organization));
            }
            Err(StoreUnavailable) => {
                if !*rebuild_retrying {
                    *rebuild_retrying = true;
                    *rebuild_at = Some(
                        nessa_timer::clock::now() + Duration::from_millis(*rebuild_backoff_ms),
                    );
                    *rebuild_backoff_ms = (*rebuild_backoff_ms)
                        .saturating_mul(2)
                        .min(MAX_RETRY_BACKOFF_MS);
                }
            }
        }
    }

    async fn try_finish(
        &self,
        pending: &mut BTreeMap<(EnterpriseId, OrganizationId), PendingEntry>,
        key: (EnterpriseId, OrganizationId),
    ) {
        let change = Change::FinishLeave {
            organization: key.1.clone(),
            next_of_one: self.ids.enterprise_id(),
        };
        match self
            .authority
            .apply_current(&key.0, &Actor::Authority, &change)
            .await
        {
            StoreAnswer::Committed(_)
            | StoreAnswer::Unchanged
            | StoreAnswer::UnknownEnterprise
            | StoreAnswer::Refused(Refusal::NotLeaving) => {
                pending.remove(&key);
            }
            StoreAnswer::Refused(Refusal::LeaveNotDue) => {
                let prev_backoff = pending
                    .get(&key)
                    .map_or(INITIAL_RETRY_BACKOFF_MS, |entry| entry.backoff_ms);
                match self.store.read(&key.0).await {
                    Ok(Some(record)) => {
                        if let Some(row) = record.org(&key.1) {
                            if row.state() == OrgState::Leaving {
                                if let Some(due_at_ms) = row.leave_due_at_ms() {
                                    let entry =
                                        pending.entry(key.clone()).or_insert(PendingEntry {
                                            due_at_ms,
                                            retry_at: None,
                                            backoff_ms: prev_backoff,
                                        });
                                    entry.due_at_ms = due_at_ms;
                                    if self.clock.unix_milliseconds() > due_at_ms.get() {
                                        schedule_retry(pending, &key);
                                    } else {
                                        entry.retry_at = None;
                                        entry.backoff_ms = INITIAL_RETRY_BACKOFF_MS;
                                    }
                                    return;
                                }
                            }
                        }
                        pending.remove(&key);
                    }
                    Ok(None) => {
                        pending.remove(&key);
                    }
                    Err(StoreUnavailable) => {
                        schedule_retry(pending, &key);
                    }
                }
            }
            StoreAnswer::Unavailable
            | StoreAnswer::Conflict
            | StoreAnswer::Refused(Refusal::EnterpriseIdTaken) => {
                schedule_retry(pending, &key);
            }
            StoreAnswer::Refused(_) => {
                pending.remove(&key);
            }
        }
    }
}

fn schedule_retry(
    pending: &mut BTreeMap<(EnterpriseId, OrganizationId), PendingEntry>,
    key: &(EnterpriseId, OrganizationId),
) {
    if let Some(entry) = pending.get_mut(key) {
        entry.retry_at = Some(nessa_timer::clock::now() + Duration::from_millis(entry.backoff_ms));
        entry.backoff_ms = entry.backoff_ms.saturating_mul(2).min(MAX_RETRY_BACKOFF_MS);
    }
}

fn entry_wait(entry: &PendingEntry, now_ms: u64, now_mono: Instant) -> Duration {
    let wall_wait = Duration::from_millis(
        entry
            .due_at_ms
            .get()
            .saturating_add(1)
            .saturating_sub(now_ms),
    );
    let retry_wait = entry
        .retry_at
        .map_or(Duration::ZERO, |at| at.saturating_duration_since(now_mono));
    wall_wait.max(retry_wait)
}

fn next_ready(
    pending: &BTreeMap<(EnterpriseId, OrganizationId), PendingEntry>,
    now_ms: u64,
    now_mono: Instant,
) -> Option<((EnterpriseId, OrganizationId), Milliseconds)> {
    pending
        .iter()
        .find(|(_, entry)| entry_wait(entry, now_ms, now_mono).is_zero())
        .map(|(key, entry)| (key.clone(), entry.due_at_ms))
}

fn next_wait(
    pending: &BTreeMap<(EnterpriseId, OrganizationId), PendingEntry>,
    rebuild_at: Option<Instant>,
    now_ms: u64,
    now_mono: Instant,
) -> Option<Duration> {
    let rebuild_wait = rebuild_at.map(|at| at.saturating_duration_since(now_mono));
    pending
        .values()
        .map(|entry| entry_wait(entry, now_ms, now_mono))
        .chain(rebuild_wait)
        .min()
}
