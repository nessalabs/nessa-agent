use super::TokenSource;
use nessa_auth_ports::application::ports::Clock;
use nessa_conversation::application::{
    HeldResource, McpAppAudit, McpAppAuditPhase, McpAppAuditRecord, McpAppInitiator, McpAppRef,
    Redemption, ResourceTicketRedeemer, ResourceTickets, TicketEnd, TicketRefusal,
    MAX_HELD_RESOURCE_BYTES, MAX_HELD_TICKETS, RESOURCE_TICKET_LIFETIME_MS,
};
use nessa_conversation_core::ConversationId;
use nessa_mcp_servers::domain::{resource_ticket, ResourceTicketDigest};
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex, PoisonError, Weak,
    },
    time::Duration,
};
use tokio::sync::{mpsc, oneshot, Notify};

pub const TICKET_EVENT_CHANNEL_CAPACITY: usize = 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TicketEvent {
    pub record: McpAppAuditRecord,
    pub ticket_digest: ResourceTicketDigest,
    pub end: TicketEnd,
    pub by: McpAppInitiator,
}
impl TicketEvent {
    pub fn audit_record(&self) -> McpAppAuditRecord {
        McpAppAuditRecord {
            phase: McpAppAuditPhase::TicketEnded {
                ticket_digest: self.ticket_digest.to_hex(),
                cause: self.end,
            },
            initiator: self.by.clone(),
            ..self.record.clone()
        }
    }
}

pub trait TicketEvents: Send + Sync {
    fn ticket_ended(&self, event: TicketEvent);

    fn has_room_for_new_ticket(&self, _additional_pending: usize) -> bool {
        true
    }
}

struct TicketEventQueue {
    capacity: usize,
    state: Mutex<QueueState>,
    senders: AtomicUsize,
    notify: Notify,
}

#[derive(Default)]
struct QueueState {
    events: VecDeque<TicketEvent>,
    closed: bool,
}

impl TicketEventQueue {
    fn lock(&self) -> std::sync::MutexGuard<'_, QueueState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct BoundedTicketEvents {
    queue: Arc<TicketEventQueue>,
}

impl Clone for BoundedTicketEvents {
    fn clone(&self) -> Self {
        self.queue.senders.fetch_add(1, Ordering::AcqRel);
        Self {
            queue: Arc::clone(&self.queue),
        }
    }
}

impl Drop for BoundedTicketEvents {
    fn drop(&mut self) {
        if self.queue.senders.fetch_sub(1, Ordering::AcqRel) == 1 {
            self.queue.notify.notify_waiters();
        }
    }
}

impl BoundedTicketEvents {
    pub fn pending(&self) -> usize {
        self.queue.lock().events.len()
    }

    pub fn is_backpressured(&self) -> bool {
        self.pending() >= self.queue.capacity
    }
}

pub struct TicketEventReceiver {
    queue: Arc<TicketEventQueue>,
}

impl TicketEventReceiver {
    pub async fn recv(&mut self) -> Option<TicketEvent> {
        loop {
            let notified = self.queue.notify.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            {
                let mut state = self.queue.lock();
                if let Some(event) = state.events.pop_front() {
                    return Some(event);
                }
                if self.queue.senders.load(Ordering::Acquire) == 0 {
                    return None;
                }
            }
            notified.await;
        }
    }

    pub fn try_recv(&mut self) -> Result<TicketEvent, mpsc::error::TryRecvError> {
        let mut state = self.queue.lock();
        if let Some(event) = state.events.pop_front() {
            Ok(event)
        } else if self.queue.senders.load(Ordering::Acquire) == 0 {
            Err(mpsc::error::TryRecvError::Disconnected)
        } else {
            Err(mpsc::error::TryRecvError::Empty)
        }
    }
}

impl Drop for TicketEventReceiver {
    fn drop(&mut self) {
        self.queue.lock().closed = true;
    }
}

pub fn ticket_event_channel(capacity: usize) -> (Arc<BoundedTicketEvents>, TicketEventReceiver) {
    let queue = Arc::new(TicketEventQueue {
        capacity: capacity.max(1),
        state: Mutex::default(),
        senders: AtomicUsize::new(1),
        notify: Notify::new(),
    });
    (
        Arc::new(BoundedTicketEvents {
            queue: Arc::clone(&queue),
        }),
        TicketEventReceiver { queue },
    )
}

impl TicketEvents for BoundedTicketEvents {
    fn ticket_ended(&self, event: TicketEvent) {
        let mut state = self.queue.lock();
        if state.closed {
            tracing::error!(
                ticket_digest = %event.ticket_digest.to_hex(),
                call_id = %event.record.call_id,
                end = ?event.end,
                "an MCP App resource ticket's end could not be audited: nothing receives it"
            );
            return;
        }
        state.events.push_back(event);
        drop(state);
        self.queue.notify.notify_one();
    }

    fn has_room_for_new_ticket(&self, additional_pending: usize) -> bool {
        self.pending().saturating_add(additional_pending) < self.queue.capacity
    }
}

impl TicketEvents for mpsc::Sender<TicketEvent> {
    fn ticket_ended(&self, event: TicketEvent) {
        match self.try_send(event) {
            Ok(()) => {}
            Err(mpsc::error::TrySendError::Full(lost)) => {
                tracing::error!(
                    ticket_digest = %lost.ticket_digest.to_hex(),
                    call_id = %lost.record.call_id,
                    end = ?lost.end,
                    "an MCP App resource ticket's end could not be audited: audit channel is full"
                );
            }
            Err(mpsc::error::TrySendError::Closed(lost)) => {
                tracing::error!(
                    ticket_digest = %lost.ticket_digest.to_hex(),
                    call_id = %lost.record.call_id,
                    end = ?lost.end,
                    "an MCP App resource ticket's end could not be audited: nothing receives it"
                );
            }
        }
    }

    fn has_room_for_new_ticket(&self, additional_pending: usize) -> bool {
        self.capacity() > additional_pending
    }
}

pub async fn audit_ticket_ends(
    mut events: TicketEventReceiver,
    audit: Arc<dyn McpAppAudit>,
    mut stop: oneshot::Receiver<()>,
) {
    loop {
        tokio::select! {
            biased;
            next = events.recv() => match next {
                Some(event) => record_end(audit.as_ref(), event).await,
                None => return,
            },
            _ = &mut stop => {
                while let Ok(event) = events.try_recv() {
                    record_end(audit.as_ref(), event).await;
                }
                return;
            }
        }
    }
}

async fn record_end(audit: &dyn McpAppAudit, event: TicketEvent) {
    if let Err(error) = audit.record(event.audit_record()).await {
        tracing::error!(
            ticket_digest = %event.ticket_digest.to_hex(),
            call_id = %event.record.call_id,
            end = ?event.end,
            ?error,
            "an MCP App resource ticket's end could not be audited"
        );
    }
}

pub struct ResourceTicketStore {
    clock: Arc<dyn Clock>,
    randomness: Arc<dyn TokenSource>,
    events: Arc<dyn TicketEvents>,
    held: Mutex<Held>,
}

struct Ticket {
    resource: HeldResource,
    expires_at: u64,
    seq: u64,
    pending: bool,
}

#[derive(Default)]
struct Held {
    tickets: HashMap<ResourceTicketDigest, Ticket>,
    ended_pending: HashMap<ResourceTicketDigest, (TicketEnd, McpAppInitiator)>,
    deadlines: BTreeMap<(u64, u64), ResourceTicketDigest>,
    next_seq: u64,
    bytes: HashMap<ConversationId, (usize, usize)>,
}

impl Held {
    fn take(&mut self, digest: &ResourceTicketDigest) -> Option<Ticket> {
        let ticket = self.tickets.remove(digest)?;
        self.deadlines.remove(&(ticket.expires_at, ticket.seq));
        let conversation = ticket.resource.conversation_id();
        if let Some((bytes, tickets)) = self.bytes.get_mut(conversation) {
            *bytes -= ticket.resource.bytes.len();
            *tickets -= 1;
            if *tickets == 0 {
                self.bytes.remove(conversation);
            }
        }
        Some(ticket)
    }

    fn sweep(&mut self, now: u64, ended: &mut Vec<TicketEvent>) {
        while let Some((&(deadline, seq), &digest)) = self.deadlines.first_key_value() {
            if deadline > now {
                break;
            }
            self.deadlines.remove(&(deadline, seq));
            self.end(digest, TicketEnd::Expired, &McpAppInitiator::System, ended);
        }
    }

    fn end(
        &mut self,
        digest: ResourceTicketDigest,
        end: TicketEnd,
        by: &McpAppInitiator,
        ended: &mut Vec<TicketEvent>,
    ) {
        let Some(ticket) = self.take(&digest) else {
            return;
        };
        if ticket.pending {
            self.ended_pending.insert(digest, (end, by.clone()));
        } else {
            ended.push(TicketEvent {
                record: ticket.resource.record,
                ticket_digest: digest,
                end,
                by: by.clone(),
            });
        }
    }

    fn release(
        &mut self,
        which: impl Fn(&HeldResource) -> bool,
        end: TicketEnd,
        by: &McpAppInitiator,
        ended: &mut Vec<TicketEvent>,
    ) {
        let digests: Vec<_> = self
            .tickets
            .iter()
            .filter(|(_, ticket)| which(&ticket.resource))
            .map(|(digest, _)| *digest)
            .collect();
        for digest in digests {
            self.end(digest, end, by, ended);
        }
    }
}

impl ResourceTicketStore {
    pub fn new(
        clock: Arc<dyn Clock>,
        randomness: Arc<dyn TokenSource>,
        events: Arc<dyn TicketEvents>,
    ) -> Self {
        Self {
            clock,
            randomness,
            events,
            held: Mutex::default(),
        }
    }

    pub fn redeem(&self, ticket: &[u8]) -> Option<Redemption> {
        let digest = ResourceTicketDigest::of(ticket);
        let now = self.clock.unix_milliseconds();
        let mut ended = Vec::new();
        let redeemed = {
            let mut held = self.lock();
            held.sweep(now, &mut ended);
            match held.tickets.get(&digest) {
                None | Some(Ticket { pending: true, .. }) => None,
                Some(ticket) if ticket.expires_at > now => {
                    held.take(&digest).map(|ticket| Redemption {
                        resource: ticket.resource,
                        ticket_digest: digest,
                    })
                }
                Some(_) => {
                    held.end(
                        digest,
                        TicketEnd::Expired,
                        &McpAppInitiator::System,
                        &mut ended,
                    );
                    None
                }
            }
        };
        self.report(ended);
        redeemed
    }

    pub fn sweep(&self) {
        let now = self.clock.unix_milliseconds();
        let mut ended = Vec::new();
        self.lock().sweep(now, &mut ended);
        self.report(ended);
    }

    pub async fn sweep_periodically(store: Weak<Self>, period: Duration) {
        let mut ticks = nessa_timer::clock::interval(period);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticks.tick().await;
            let Some(store) = store.upgrade() else {
                return;
            };
            store.sweep();
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn report(&self, ended: Vec<TicketEvent>) {
        for event in ended {
            self.events.ticket_ended(event);
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn held_digests(&self) -> Vec<ResourceTicketDigest> {
        self.lock().tickets.keys().copied().collect()
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn held_bytes(&self, conversation: &ConversationId) -> usize {
        self.lock()
            .bytes
            .get(conversation)
            .map_or(0, |(bytes, _)| *bytes)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn deadlines_len(&self) -> usize {
        self.lock().deadlines.len()
    }
}

impl ResourceTicketRedeemer for ResourceTicketStore {
    fn redeem(&self, ticket: &[u8]) -> Option<Redemption> {
        ResourceTicketStore::redeem(self, ticket)
    }
}

impl ResourceTickets for ResourceTicketStore {
    fn issue(&self, resource: HeldResource) -> Result<String, TicketRefusal> {
        let mut bytes = [0; 32];
        if let Err(error) = self.randomness.fill(&mut bytes) {
            tracing::error!(%error, "no MCP App resource ticket could be made");
            return Err(TicketRefusal::Unavailable);
        }
        let ticket = resource_ticket(bytes);
        let digest = ResourceTicketDigest::of(&ticket);
        let now = self.clock.unix_milliseconds();
        let mut ended = Vec::new();
        let issued = {
            let mut held = self.lock();
            held.sweep(now, &mut ended);
            let (holding, tickets) = held
                .bytes
                .get(resource.conversation_id())
                .copied()
                .unwrap_or_default();
            if !self.events.has_room_for_new_ticket(ended.len())
                || holding.saturating_add(resource.bytes.len()) > MAX_HELD_RESOURCE_BYTES
                || tickets >= MAX_HELD_TICKETS
            {
                Err(TicketRefusal::Capacity)
            } else if held.tickets.contains_key(&digest) {
                tracing::error!("an MCP App resource ticket was drawn twice; none is issued");
                Err(TicketRefusal::Unavailable)
            } else {
                let expires_at = now.saturating_add(RESOURCE_TICKET_LIFETIME_MS);
                let seq = held.next_seq;
                held.next_seq = held.next_seq.wrapping_add(1);
                let (bytes, tickets) = held
                    .bytes
                    .entry(resource.conversation_id().clone())
                    .or_default();
                *bytes += resource.bytes.len();
                *tickets += 1;
                held.deadlines.insert((expires_at, seq), digest);
                held.tickets.insert(
                    digest,
                    Ticket {
                        resource,
                        expires_at,
                        seq,
                        pending: true,
                    },
                );
                Ok(ticket)
            }
        };
        self.report(ended);
        issued
    }

    fn activate(&self, ticket: &str) -> Result<(), (TicketEnd, McpAppInitiator)> {
        let digest = ResourceTicketDigest::of(ticket.as_bytes());
        let mut held = self.lock();
        if let Some(ended) = held.ended_pending.remove(&digest) {
            return Err(ended);
        }
        match held.tickets.get_mut(&digest) {
            Some(ticket) => {
                ticket.pending = false;
                Ok(())
            }
            None => Err((TicketEnd::Expired, McpAppInitiator::System)),
        }
    }

    fn discard(&self, ticket: &str) {
        let digest = ResourceTicketDigest::of(ticket.as_bytes());
        let mut held = self.lock();
        held.ended_pending.remove(&digest);
        held.take(&digest);
    }

    fn release_conversation(&self, conversation: &ConversationId, by: &McpAppInitiator) {
        let now = self.clock.unix_milliseconds();
        let mut ended = Vec::new();
        {
            let mut held = self.lock();
            held.sweep(now, &mut ended);
            held.release(
                |resource| resource.conversation_id() == conversation,
                TicketEnd::ConversationEnded,
                by,
                &mut ended,
            );
        }
        self.report(ended);
    }

    fn release_app(&self, conversation: &ConversationId, app: &McpAppRef, by: &McpAppInitiator) {
        let now = self.clock.unix_milliseconds();
        let mut ended = Vec::new();
        {
            let mut held = self.lock();
            held.sweep(now, &mut ended);
            held.release(
                |resource| resource.conversation_id() == conversation && resource.app() == app,
                TicketEnd::AppReleased,
                by,
                &mut ended,
            );
        }
        self.report(ended);
    }
}

impl Drop for ResourceTicketStore {
    fn drop(&mut self) {
        let held = self.held.get_mut().unwrap_or_else(PoisonError::into_inner);
        let mut ended = Vec::new();
        held.release(
            |_| true,
            TicketEnd::ConversationEnded,
            &McpAppInitiator::System,
            &mut ended,
        );
        held.deadlines.clear();
        self.report(ended);
    }
}

#[cfg(test)]
#[path = "../../../tests/mcp_servers/resource_tickets.rs"]
mod tests;
