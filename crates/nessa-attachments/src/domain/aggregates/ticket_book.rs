use crate::domain::{TicketFingerprint, UploadTicket};
use nessa_auth_ports::domain::OrganizationId;
use nessa_conversation_core::ConversationId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TicketLimits {
    pub total: usize,
    pub per_organization: usize,
    pub per_conversation: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookFull {
    Total,
    Organization,
    Conversation,
}

#[derive(Debug, PartialEq, Eq)]
#[must_use = "a redeemed or expired ticket has left the book; its evidence must be carried on"]
pub enum Redemption {
    Usable(UploadTicket),
    Expired(UploadTicket),
    Unknown,
}

#[derive(Debug, PartialEq, Eq)]
#[must_use = "a replaced ticket has left the book; its replacement must be recorded"]
pub struct Issued {
    pub replaced: Option<UploadTicket>,
}

#[derive(Debug)]
pub struct TicketBook {
    limits: TicketLimits,
    outstanding: Vec<(TicketFingerprint, UploadTicket)>,
}
impl TicketBook {
    pub fn new(limits: TicketLimits) -> Self {
        Self {
            limits,
            outstanding: Vec::new(),
        }
    }
    pub fn outstanding(&self) -> usize {
        self.outstanding.len()
    }
    #[must_use = "expired tickets have left the book; their expiry must be recorded"]
    pub fn expire(&mut self, now_ms: u64) -> Vec<UploadTicket> {
        let (kept, expired) = std::mem::take(&mut self.outstanding)
            .into_iter()
            .partition(|(_, ticket)| ticket.lifetime().is_usable_at(now_ms));
        self.outstanding = kept;
        expired.into_iter().map(|(_, ticket)| ticket).collect()
    }
    #[must_use = "withdrawn tickets have left the book; why they left must be recorded"]
    pub fn withdraw(
        &mut self,
        organization_id: &OrganizationId,
        conversation_id: &ConversationId,
    ) -> Vec<UploadTicket> {
        let (withdrawn, kept) =
            std::mem::take(&mut self.outstanding)
                .into_iter()
                .partition(|(_, ticket)| {
                    ticket.organization_id() == organization_id
                        && ticket.conversation_id() == conversation_id
                });
        self.outstanding = kept;
        withdrawn.into_iter().map(|(_, ticket)| ticket).collect()
    }
    pub fn issue(
        &mut self,
        fingerprint: TicketFingerprint,
        ticket: UploadTicket,
    ) -> Result<Issued, BookFull> {
        let repeated = self
            .outstanding
            .iter()
            .position(|(_, known)| known.repeats(&ticket));
        let others = |matches: &dyn Fn(&UploadTicket) -> bool| {
            self.outstanding
                .iter()
                .enumerate()
                .filter(|(index, (_, known))| Some(*index) != repeated && matches(known))
                .count()
        };
        if others(&|_| true) >= self.limits.total {
            return Err(BookFull::Total);
        }
        if others(&|known| known.organization_id() == ticket.organization_id())
            >= self.limits.per_organization
        {
            return Err(BookFull::Organization);
        }
        if others(&|known| {
            known.organization_id() == ticket.organization_id()
                && known.conversation_id() == ticket.conversation_id()
        }) >= self.limits.per_conversation
        {
            return Err(BookFull::Conversation);
        }
        let replaced = repeated.map(|index| self.outstanding.remove(index).1);
        self.outstanding.push((fingerprint, ticket));
        Ok(Issued { replaced })
    }
    pub fn peek(&self, presented: &TicketFingerprint) -> Option<&UploadTicket> {
        let mut found = None;
        for (fingerprint, ticket) in &self.outstanding {
            if fingerprint.matches(presented) {
                found = Some(ticket);
            }
        }
        found
    }
    pub fn redeem(&mut self, presented: &TicketFingerprint, now_ms: u64) -> Redemption {
        let mut found = None;
        for (index, (fingerprint, _)) in self.outstanding.iter().enumerate() {
            if fingerprint.matches(presented) {
                found = Some(index);
            }
        }
        let Some(index) = found else {
            return Redemption::Unknown;
        };
        let (_, ticket) = self.outstanding.remove(index);
        if ticket.lifetime().is_usable_at(now_ms) {
            Redemption::Usable(ticket)
        } else {
            Redemption::Expired(ticket)
        }
    }
    pub fn withdraw_unissued(&mut self, fingerprint: &TicketFingerprint) {
        self.outstanding
            .retain(|(known, _)| !known.matches(fingerprint));
    }
}
