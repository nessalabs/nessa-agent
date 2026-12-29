use super::session::{ProductCompletion, ProductFailure, Ticket};
use nessa_product_values::{limits::MAX_CONNECTION_CONTROLS, ProductLane};
use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;

const REMEMBERED_LATE_CALLS: usize = 256;

struct Sent {
    ticket: Arc<Ticket>,
    through_bytes: u64,
}

#[derive(Default)]
pub(super) struct Calls {
    queue: VecDeque<Arc<Ticket>>,
    in_flight: Vec<Sent>,
    late: BTreeSet<u64>,
    sent_bytes: u64,
    delivered_bytes: u64,
}
impl Calls {
    pub(super) fn idle(&self) -> bool {
        self.queue.is_empty() && self.in_flight.is_empty()
    }

    pub(super) fn wait(&mut self, ticket: Arc<Ticket>) {
        self.queue.push_back(ticket);
    }

    pub(super) fn take_overdue(&mut self, now: u64) -> Vec<(Arc<Ticket>, ProductCompletion)> {
        let mut overdue = Vec::new();
        self.queue.retain(|ticket| {
            let waits = now < ticket.deadline;
            if !waits {
                let unsent = ProductCompletion::NotDispatched(ProductFailure::TimedOut);
                overdue.push((ticket.clone(), unsent));
            }
            waits
        });
        let late = &mut self.late;
        self.in_flight.retain(|sent| {
            let waits = now < sent.ticket.deadline;
            if !waits {
                late.insert(sent.ticket.id);
                if late.len() > REMEMBERED_LATE_CALLS {
                    late.pop_first();
                }
                let unanswered = ProductCompletion::Uncertain(ProductFailure::TimedOut);
                overdue.push((sent.ticket.clone(), unanswered));
            }
            waits
        });
        overdue
    }

    pub(super) fn send_next(&mut self) -> Option<Arc<Ticket>> {
        let free = |lane: ProductLane| {
            let at_once = match lane {
                ProductLane::Requests => return true,
                ProductLane::Controls => MAX_CONNECTION_CONTROLS,
                _ => 1,
            };
            let sent = self.in_flight.iter();
            sent.filter(|sent| sent.ticket.lane == lane).count() < at_once
        };
        let next = self.queue.iter().position(|ticket| free(ticket.lane))?;
        let ticket = self.queue.remove(next)?;
        let through_bytes = self.count_sent(ticket.text.len());
        self.in_flight.push(Sent {
            ticket: ticket.clone(),
            through_bytes,
        });
        Some(ticket)
    }

    pub(super) fn count_sent(&mut self, bytes: usize) -> u64 {
        self.sent_bytes = self
            .sent_bytes
            .saturating_add(u64::try_from(bytes).unwrap_or(u64::MAX));
        self.sent_bytes
    }

    pub(super) fn count_delivered(&mut self, through_bytes: u64) {
        self.delivered_bytes = self.delivered_bytes.max(through_bytes);
    }

    pub(super) fn undelivered_bytes(&self) -> u64 {
        self.sent_bytes.saturating_sub(self.delivered_bytes)
    }

    pub(super) fn answered(&mut self, id: &str) -> Result<Option<Arc<Ticket>>, ProductFailure> {
        let is_answered = |sent: &Sent| sent.ticket.id.to_string() == id;
        if let Some(index) = self.in_flight.iter().position(is_answered) {
            let sent = self.in_flight.swap_remove(index);
            self.count_delivered(sent.through_bytes);
            return Ok(Some(sent.ticket));
        }
        let late = self
            .late
            .iter()
            .copied()
            .find(|late| late.to_string() == id);
        match late {
            Some(late) => {
                self.late.remove(&late);
                Ok(None)
            }
            None => Err(ProductFailure::Correlation),
        }
    }

    pub(super) fn end(&mut self, cause: ProductFailure) -> Vec<(Arc<Ticket>, ProductCompletion)> {
        let sent = self
            .in_flight
            .drain(..)
            .map(|sent| (sent.ticket, ProductCompletion::Uncertain(cause)));
        let queued = self
            .queue
            .drain(..)
            .map(|ticket| (ticket, ProductCompletion::NotDispatched(cause)));
        sent.chain(queued).collect()
    }
}
