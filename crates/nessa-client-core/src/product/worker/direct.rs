use super::{
    lock, Cancellation, NativeIdentity, Open, Owner, ProductConnector, ProductPath, Route, Stream,
};
use crate::protected::{DeadlineStream, DIRECT_TLS_MS};
use nessa_auth_pairing::adapters::pairing::{GatewayTrust, NativeTransport};
use std::net::SocketAddr;
use std::sync::Arc;
use std::thread::{Builder, JoinHandle};
use std::time::Duration;

const FIRST_MS: u64 = 5_000;
const MAX_MS: u64 = 60_000;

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
    valid_until: Option<u64>,
    stale: bool,
    checking: Option<JoinHandle<Option<u64>>>,
}

impl Return {
    pub(super) fn new(path: ProductPath, open: &Open, owner: &Arc<Owner>) -> Option<Self> {
        let Route::Native {
            identity,
            pin,
            address: Some(address),
            ..
        } = &open.route
        else {
            return None;
        };
        if path != ProductPath::Remote(*address) {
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
            valid_until: None,
            stale: false,
            checking: None,
        })
    }

    pub(super) fn network_changed(&mut self, now: u64) {
        self.valid_until = None;
        self.stale = self.checking.is_some();
        self.delay = FIRST_MS;
        self.next = now;
    }

    pub(super) fn verified_until(&mut self, now: u64) -> Option<u64> {
        if let Some(check) = &self.checking {
            if !check.is_finished() {
                return None;
            }
            let verified = self
                .checking
                .take()
                .and_then(|handle| handle.join().ok().flatten());
            if std::mem::take(&mut self.stale) {
                return None;
            }
            if verified.is_some() {
                self.delay = FIRST_MS;
                self.next = now.saturating_add(FIRST_MS);
            }
            self.valid_until = verified;
            return verified;
        }
        if now < self.next {
            return self.valid_until.filter(|until| now < *until);
        }
        self.delay = (self.delay * 2).min(MAX_MS);
        self.next = now.saturating_add(self.delay);
        let connector = self.connector.clone();
        let address = self.address;
        let pin = self.pin;
        let owner = self.owner.clone();
        let identity = self.identity.clone();
        let deadline = now.saturating_add(DIRECT_TLS_MS);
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
                let stream = Box::new(Stream { inner, owner: None });
                let clock = owner.clock.clone();
                let stream = DeadlineStream::new(stream, clock, Arc::new(Probe(owner)), deadline);
                NativeTransport::connect(stream, &identity, GatewayTrust::Pinned(pin)).ok()?;
                Some(deadline)
            })
            .ok();
        None
    }
}

impl Drop for Return {
    fn drop(&mut self) {
        if let Some(check) = self.checking.take() {
            let _ = check.join();
        }
    }
}
