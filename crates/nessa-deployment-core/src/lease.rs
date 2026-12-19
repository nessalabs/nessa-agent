use crate::{Epoch, IdentityError};

/// Fraction of a lease TTL (4/5) that a leader trusts locally before stepping down.
pub const fn trusted_ttl(ttl: u64) -> u64 {
    ttl - ttl / 5
}

/// Pure timestamp-parameterized leadership belief window (`u64` monotonic ticks).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LeaseBelief {
    ttl: u64,
    trusted: u64,
    until: u64,
}

impl LeaseBelief {
    pub fn granted(sent: u64, ttl: u64) -> Self {
        let trusted = trusted_ttl(ttl);
        Self {
            ttl,
            trusted,
            until: sent.saturating_add(trusted),
        }
    }

    pub fn renewed(self, sent: u64) -> Self {
        Self {
            until: self.until.max(sent.saturating_add(self.trusted)),
            ..self
        }
    }

    pub fn holds_at(self, now: u64) -> bool {
        now < self.until
    }

    pub fn until(self) -> u64 {
        self.until
    }

    pub fn ttl(self) -> u64 {
        self.ttl
    }

    pub fn next_renewal(self, sent: u64) -> u64 {
        sent.saturating_add(self.ttl / 4)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LeaseHolderCore<R> {
    pub replica: R,
    pub deadline: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LeaseKeepAlive<R> {
    Yours,
    Expired { overdue: u64 },
    Lost { holder: Option<R> },
}

/// Pure single-leader-per-term lease state machine parameterized by replica ID and `u64` ticks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LeaseStateCore<R> {
    epoch: u64,
    holder: Option<LeaseHolderCore<R>>,
}

impl<R> Default for LeaseStateCore<R> {
    fn default() -> Self {
        Self::new()
    }
}

impl<R> LeaseStateCore<R> {
    pub fn new() -> Self {
        Self {
            epoch: 0,
            holder: None,
        }
    }

    pub fn from_parts(epoch: u64, holder: Option<LeaseHolderCore<R>>) -> Self {
        Self { epoch, holder }
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    pub fn current_epoch(&self) -> Option<Epoch> {
        Epoch::new(self.epoch).ok()
    }

    pub fn active_holder(&self, now: u64) -> Option<&R> {
        self.holder
            .as_ref()
            .filter(|holder| holder.deadline > now)
            .map(|holder| &holder.replica)
    }

    pub fn holds(&self, replica: &R, epoch: Epoch, now: u64) -> bool
    where
        R: PartialEq,
    {
        self.epoch == epoch.get()
            && self
                .holder
                .as_ref()
                .is_some_and(|holder| holder.replica == *replica && holder.deadline > now)
    }

    pub fn acquire(
        &mut self,
        replica: R,
        now: u64,
        ttl: u64,
    ) -> Result<Option<Epoch>, IdentityError> {
        if self.active_holder(now).is_some() {
            return Ok(None);
        }
        let next_raw = self
            .epoch
            .checked_add(1)
            .ok_or(IdentityError::Exhausted { field: "epoch" })?;
        let epoch = Epoch::new(next_raw)?;
        self.epoch = next_raw;
        self.holder = Some(LeaseHolderCore {
            replica,
            deadline: now.saturating_add(ttl),
        });
        Ok(Some(epoch))
    }

    pub fn keep_alive(
        &mut self,
        replica: &R,
        epoch: Epoch,
        now: u64,
        ttl: u64,
    ) -> LeaseKeepAlive<R>
    where
        R: Clone + PartialEq,
    {
        match self.holder.as_mut() {
            Some(holder) if self.epoch == epoch.get() && holder.replica == *replica => {
                if holder.deadline > now {
                    holder.deadline = now.saturating_add(ttl);
                    LeaseKeepAlive::Yours
                } else {
                    LeaseKeepAlive::Expired {
                        overdue: now.saturating_sub(holder.deadline),
                    }
                }
            }
            Some(holder) if holder.deadline > now => LeaseKeepAlive::Lost {
                holder: Some(holder.replica.clone()),
            },
            _ => LeaseKeepAlive::Lost { holder: None },
        }
    }

    pub fn release(&mut self, replica: &R, epoch: Epoch) -> bool
    where
        R: PartialEq,
    {
        if self.epoch == epoch.get()
            && self
                .holder
                .as_ref()
                .is_some_and(|holder| holder.replica == *replica)
        {
            self.holder = None;
            true
        } else {
            false
        }
    }

    pub fn renew_if_held(&mut self, replica: &R, epoch: Epoch, now: u64, ttl: u64) -> bool
    where
        R: PartialEq,
    {
        if !self.holds(replica, epoch, now) {
            return false;
        }
        if let Some(holder) = self.holder.as_mut() {
            holder.deadline = now.saturating_add(ttl);
        }
        true
    }

    pub fn clear_holder(&mut self) {
        self.holder = None;
    }

    pub fn recreate_if_free(
        &mut self,
        floor: u64,
        now: u64,
    ) -> Result<Option<(Option<Epoch>, Epoch)>, IdentityError> {
        if self.active_holder(now).is_some() {
            return Ok(None);
        }
        let before = self.current_epoch();
        let next_raw = self
            .epoch
            .max(floor)
            .checked_add(1)
            .ok_or(IdentityError::Exhausted { field: "epoch" })?;
        let next = Epoch::new(next_raw)?;
        self.epoch = next_raw;
        self.holder = None;
        Ok(Some((before, next)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acquire_and_recreate_reject_epoch_overflow_instead_of_panicking() {
        let mut lease = LeaseStateCore::<u8>::from_parts(u64::MAX, None);
        assert_eq!(
            lease.acquire(1, 0, 10),
            Err(IdentityError::Exhausted { field: "epoch" })
        );
        assert_eq!(lease.epoch(), u64::MAX);
        assert_eq!(lease.active_holder(0), None);

        let mut fresh = LeaseStateCore::<u8>::new();
        assert_eq!(
            fresh.recreate_if_free(u64::MAX, 0),
            Err(IdentityError::Exhausted { field: "epoch" })
        );
        assert_eq!(fresh.epoch(), 0);
    }

    #[test]
    fn single_leader_holds_lease_until_expiry_or_release() {
        let mut lease = LeaseStateCore::<u8>::new();
        let e1 = lease.acquire(1, 100, 50).unwrap().unwrap();
        assert_eq!(e1.get(), 1);
        assert_eq!(lease.acquire(2, 120, 50).unwrap(), None);
        assert!(lease.holds(&1, e1, 149));
        assert!(!lease.holds(&1, e1, 150));

        // Stale release by another replica is ignored.
        assert!(!lease.release(&2, e1));
        assert!(lease.holds(&1, e1, 149));

        // After expiry, replica 2 can acquire a strictly higher epoch.
        let e2 = lease.acquire(2, 150, 50).unwrap().unwrap();
        assert_eq!(e2.get(), 2);
        assert_eq!(
            lease.keep_alive(&1, e1, 160, 50),
            LeaseKeepAlive::Lost { holder: Some(2) }
        );
    }
}
