use super::{DeploymentLease, Held, LeaseError, LeaseGrant};
use crate::{Epoch, ReplicaId, SlotId};
use nessa_timer::clock;
use nessa_timer::clock::Instant;
use std::{sync::Arc, time::Duration};
use tokio::{sync::watch, task::JoinHandle};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LeadershipEnd {
    Lost,
    Expired,
    Released,
}

pub struct Leadership {
    lease: Arc<dyn DeploymentLease>,
    replica: ReplicaId,
    retry: Duration,
}

impl Leadership {
    pub async fn join(
        lease: Arc<dyn DeploymentLease>,
        slot: &SlotId,
        retry: Duration,
    ) -> Result<Self, LeaseError> {
        let replica = lease.join(slot).await?;
        Ok(Self {
            lease,
            replica,
            retry,
        })
    }

    pub fn replica(&self) -> &ReplicaId {
        &self.replica
    }

    pub async fn try_lead(&self) -> Result<Option<Term>, LeaseError> {
        let sent = clock::now();
        let Some(grant) = self.lease.acquire(&self.replica).await? else {
            return Ok(None);
        };
        Ok(Some(Term::start(Arc::clone(&self.lease), grant, sent)))
    }

    pub async fn lead(&self) -> Term {
        loop {
            if let Ok(Some(term)) = self.try_lead().await {
                return term;
            }
            clock::sleep(self.retry).await;
        }
    }
}

pub struct Term {
    grant: LeaseGrant,
    lease: Arc<dyn DeploymentLease>,
    ended: watch::Receiver<Option<LeadershipEnd>>,
    end: watch::Sender<Option<LeadershipEnd>>,
    keeper: JoinHandle<()>,
}

impl Term {
    fn start(lease: Arc<dyn DeploymentLease>, grant: LeaseGrant, sent: Instant) -> Self {
        let (end, ended) = watch::channel(None);
        let keeper = tokio::spawn(keep(Arc::clone(&lease), grant.clone(), sent, end.clone()));
        Self {
            grant,
            lease,
            ended,
            end,
            keeper,
        }
    }

    pub fn epoch(&self) -> Epoch {
        self.grant.epoch
    }

    pub fn grant(&self) -> &LeaseGrant {
        &self.grant
    }

    pub fn standing(&self) -> Standing {
        Standing {
            epoch: self.grant.epoch,
            ended: self.ended.clone(),
        }
    }

    pub fn ended(&self) -> impl std::future::Future<Output = LeadershipEnd> + Send + 'static {
        let mut ended = self.ended.clone();
        async move {
            loop {
                if let Some(end) = ended.borrow_and_update().clone() {
                    return end;
                }
                if ended.changed().await.is_err() {
                    return LeadershipEnd::Released;
                }
            }
        }
    }

    pub async fn release(self) -> Result<(), LeaseError> {
        self.stop();
        self.lease.release(&self.grant).await
    }

    fn stop(&self) {
        self.keeper.abort();
        self.end.send_if_modified(|end| {
            let first = end.is_none();
            if first {
                *end = Some(LeadershipEnd::Released);
            }
            first
        });
    }
}

impl Drop for Term {
    fn drop(&mut self) {
        self.stop();
    }
}

#[derive(Clone)]
pub struct Standing {
    epoch: Epoch,
    ended: watch::Receiver<Option<LeadershipEnd>>,
}

impl Standing {
    pub fn leading_at(&self) -> Option<Epoch> {
        self.ended.borrow().is_none().then_some(self.epoch)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Belief {
    ttl: Duration,
    until: Instant,
}

impl Belief {
    pub(crate) fn granted(sent: Instant, ttl: Duration) -> Self {
        Self {
            ttl,
            until: sent + trusted(ttl),
        }
    }

    pub(crate) fn renewed(self, sent: Instant) -> Self {
        Self {
            until: self.until.max(sent + trusted(self.ttl)),
            ..self
        }
    }

    pub(crate) fn holds_at(self, now: Instant) -> bool {
        now < self.until
    }

    pub(crate) fn until(self) -> Instant {
        self.until
    }

    pub(crate) fn next_renewal(self, sent: Instant) -> Instant {
        sent + self.ttl / 4
    }
}

fn trusted(ttl: Duration) -> Duration {
    ttl - ttl / 5
}

async fn keep(
    lease: Arc<dyn DeploymentLease>,
    grant: LeaseGrant,
    sent: Instant,
    end: watch::Sender<Option<LeadershipEnd>>,
) {
    let mut belief = Belief::granted(sent, grant.ttl);
    let mut renew_at = belief.next_renewal(sent);
    loop {
        clock::sleep_until(renew_at.min(belief.until())).await;
        let sent = clock::now();
        if !belief.holds_at(sent) {
            end.send_replace(Some(LeadershipEnd::Expired));
            return;
        }
        let answer = tokio::select! {
            biased;
            answer = lease.keep_alive(&grant) => Some(answer),
            () = clock::sleep_until(belief.until()) => None,
        };
        match answer {
            Some(Ok(Held::Yours)) => {
                belief = belief.renewed(sent);
                renew_at = belief.next_renewal(sent);
            }
            Some(Ok(Held::Lost)) => {
                end.send_replace(Some(LeadershipEnd::Lost));
                return;
            }
            Some(Err(_)) | None => renew_at = sent + grant.ttl / 20,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TTL: Duration = Duration::from_secs(10);

    fn at(base: Instant, seconds: u64) -> Instant {
        base + Duration::from_secs(seconds)
    }

    #[tokio::test]
    async fn belief_ends_before_the_store_deadline_can() {
        let base = clock::now();
        let belief = Belief::granted(base, TTL);
        assert!(belief.holds_at(at(base, 7)));
        assert!(!belief.holds_at(at(base, 8)), "trusted for 8 of 10 seconds");
    }

    #[tokio::test]
    async fn a_late_answer_never_moves_belief_backwards() {
        let base = clock::now();
        let newer = Belief::granted(base, TTL).renewed(at(base, 5));
        let after_stale = newer.renewed(at(base, 2));
        assert_eq!(after_stale, newer);
        assert!(after_stale.holds_at(at(base, 12)));
    }

    #[tokio::test]
    async fn every_order_of_answers_gives_the_newest_send_time() {
        let base = clock::now();
        let sends = [1u64, 3, 6];
        let orders = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        for order in orders {
            let mut belief = Belief::granted(base, TTL);
            for index in order {
                belief = belief.renewed(at(base, sends[index]));
            }
            assert_eq!(belief, Belief::granted(at(base, 6), TTL), "{order:?}");
        }
    }

    #[tokio::test]
    async fn renewals_come_well_inside_the_trusted_window() {
        let base = clock::now();
        let belief = Belief::granted(base, TTL);
        assert!(belief.next_renewal(base) + TTL / 4 * 2 < belief.until());
    }
}
