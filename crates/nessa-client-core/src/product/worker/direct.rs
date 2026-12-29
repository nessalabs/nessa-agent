use super::{lock, Cancellation, NativeIdentity, Open, Owner, ProductConnector, Route, Stream};
use crate::protected::DeadlineStream;
use nessa_auth_pairing::adapters::pairing::{GatewayTrust, NativeTransport};
use std::net::SocketAddr;
use std::sync::Arc;
use std::thread::{Builder, JoinHandle};
use std::time::Duration;

const FIRST_MS: u64 = 5_000;
const MAX_MS: u64 = 60_000;
const BUDGET_MS: u64 = 1_000;

struct Probe(Arc<Owner>);
impl Cancellation for Probe {
    fn cancelled(&self) -> bool {
        lock(&self.0.state).closing
    }
}

pub(super) struct Return {
    address: SocketAddr,
    identity: Arc<NativeIdentity>,
    pin: [u8; 44],
    owner: Arc<Owner>,
    next: u64,
    delay: u64,
    connector: Arc<dyn ProductConnector>,
    checking: Option<JoinHandle<Option<u64>>>,
}

impl Return {
    pub(super) fn new(
        candidate: Option<SocketAddr>,
        open: &Open,
        owner: &Arc<Owner>,
    ) -> Option<Self> {
        let Route::Native {
            identity,
            pin,
            address: Some(address),
            ..
        } = &open.route
        else {
            return None;
        };
        if candidate? != *address {
            return None;
        }
        Some(Self {
            address: *address,
            identity: identity.clone(),
            pin: *pin,
            owner: owner.clone(),
            next: owner.clock.elapsed_ms().saturating_add(FIRST_MS),
            delay: FIRST_MS,
            connector: open.connector.clone(),
            checking: None,
        })
    }

    pub(super) fn available(&mut self, now: u64) -> bool {
        if let Some(check) = &self.checking {
            if !check.is_finished() {
                return false;
            }
            let verified = self
                .checking
                .take()
                .and_then(|handle| handle.join().ok().flatten())
                .is_some_and(|deadline| fresh(now, deadline));
            if verified {
                self.delay = FIRST_MS;
                self.next = now.saturating_add(FIRST_MS);
            }
            return verified;
        }
        if now < self.next {
            return false;
        }
        self.delay = (self.delay * 2).min(MAX_MS);
        self.next = now.saturating_add(self.delay);
        let connector = self.connector.clone();
        let address = self.address;
        let pin = self.pin;
        let owner = self.owner.clone();
        let identity = self.identity.clone();
        let deadline = now.saturating_add(BUDGET_MS);
        self.checking = Builder::new()
            .name("nessa-direct".into())
            .spawn(move || {
                let left = deadline.saturating_sub(owner.clock.elapsed_ms());
                if left == 0 || lock(&owner.state).closing {
                    return None;
                }
                let inner = connector
                    .probe_direct(address, Duration::from_millis(left))
                    .ok()?;
                let stream = Box::new(Stream {
                    inner,
                    owner: owner.clone(),
                });
                let clock = owner.clock.clone();
                let stream = DeadlineStream::new(stream, clock, Arc::new(Probe(owner)), deadline);
                NativeTransport::connect(stream, &identity, GatewayTrust::Pinned(pin)).ok()?;
                Some(deadline)
            })
            .ok();
        false
    }
}

impl Drop for Return {
    fn drop(&mut self) {
        if let Some(check) = self.checking.take() {
            let _ = check.join();
        }
    }
}

fn fresh(now: u64, deadline: u64) -> bool {
    now < deadline
}

#[cfg(test)]
mod tests {
    #[test]
    fn direct_probe_expires_before_a_suspended_worker_can_switch() {
        assert!(super::fresh(999, 1_000));
        assert!(!super::fresh(1_000, 1_000));
        assert!(!super::fresh(61_000, 1_000));
    }
}
