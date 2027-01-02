use nessa_protocol::relay::wire::{next_frame, read_frame, write_frame};
use nessa_protocol::relay::{
    key_id, Credential, GatewayKey, JoinToken, PublishedOrigin, RelayFrame, JOIN_DEADLINE,
    MISSED_PINGS, PING_INTERVAL, PREAMBLE_DEADLINE,
};
use nessa_timer::{within, Entropy, Moment, Timer};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};
use tokio::{
    io::{split, AsyncRead, AsyncWrite},
    sync::{mpsc, oneshot, OwnedSemaphorePermit, Semaphore},
};

pub trait RelayProofs: Send + Sync {
    fn verify(&self, key: &GatewayKey, challenge: &[u8; 32], signature: &[u8; 64]) -> bool;
}

pub trait OrgAdmission: Send + Sync {
    fn registration(&self, key: &GatewayKey, credential: &Credential) -> bool;
    fn guest(
        &self,
        key: &GatewayKey,
        credential: &Credential,
        challenge: &[u8; 32],
        signature: &[u8; 64],
    ) -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelayLimits {
    pub connections: usize,
    pub registrations: usize,
    pub waiting_per_gateway: usize,
    pub joined: usize,
    pub guests_per_gateway: usize,
}

impl Default for RelayLimits {
    fn default() -> Self {
        Self {
            connections: 1024,
            registrations: 256,
            waiting_per_gateway: 8,
            joined: 384,
            guests_per_gateway: 8,
        }
    }
}

enum ToGateway {
    Incoming(JoinToken),
    Admit {
        token: JoinToken,
        nonce: [u8; 32],
        mac: [u8; 32],
    },
}

struct Registration {
    id: u64,
    incoming: mpsc::Sender<ToGateway>,
    replaced: oneshot::Sender<()>,
    origin: PublishedOrigin,
}

struct LookupWait {
    key: GatewayKey,
    registration: u64,
    answer: oneshot::Sender<bool>,
}

struct Waiting<S> {
    key: GatewayKey,
    deliver: oneshot::Sender<(S, OwnedSemaphorePermit)>,
}

struct Table<S> {
    registrations: HashMap<GatewayKey, Registration>,
    waiting: HashMap<JoinToken, Waiting<S>>,
    lookups: HashMap<JoinToken, LookupWait>,
    guests: HashMap<GatewayKey, usize>,
    next: u64,
}

pub struct Relay<S> {
    table: Mutex<Table<S>>,
    timer: Arc<dyn Timer>,
    entropy: Arc<dyn Entropy>,
    proofs: Arc<dyn RelayProofs>,
    org: Option<Arc<dyn OrgAdmission>>,
    limits: RelayLimits,
    connections: Arc<Semaphore>,
    joined: Arc<Semaphore>,
}

impl<S> Relay<S>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    pub fn new(
        timer: Arc<dyn Timer>,
        entropy: Arc<dyn Entropy>,
        proofs: Arc<dyn RelayProofs>,
        limits: RelayLimits,
    ) -> Arc<Self> {
        Self::build(timer, entropy, proofs, None, limits)
    }

    pub fn for_org(
        timer: Arc<dyn Timer>,
        entropy: Arc<dyn Entropy>,
        proofs: Arc<dyn RelayProofs>,
        org: Arc<dyn OrgAdmission>,
        limits: RelayLimits,
    ) -> Arc<Self> {
        Self::build(timer, entropy, proofs, Some(org), limits)
    }

    fn build(
        timer: Arc<dyn Timer>,
        entropy: Arc<dyn Entropy>,
        proofs: Arc<dyn RelayProofs>,
        org: Option<Arc<dyn OrgAdmission>>,
        limits: RelayLimits,
    ) -> Arc<Self> {
        Arc::new(Self {
            table: Mutex::new(Table {
                registrations: HashMap::new(),
                waiting: HashMap::new(),
                lookups: HashMap::new(),
                guests: HashMap::new(),
                next: 0,
            }),
            timer,
            entropy,
            proofs,
            org,
            limits,
            connections: Arc::new(Semaphore::new(limits.connections)),
            joined: Arc::new(Semaphore::new(limits.joined)),
        })
    }

    pub fn admit(&self) -> Option<OwnedSemaphorePermit> {
        self.connections.clone().try_acquire_owned().ok()
    }

    pub async fn handle(self: Arc<Self>, mut stream: S, permit: OwnedSemaphorePermit) {
        let deadline = self.timer.now() + PREAMBLE_DEADLINE;
        let Ok(Ok(first)) = within(&*self.timer, deadline, read_frame(&mut stream)).await else {
            return;
        };
        match first {
            RelayFrame::Serve { key } => self.serve(stream, key, deadline).await,
            RelayFrame::Connect { key } => self.connect(stream, key, deadline).await,
            RelayFrame::Lookup { key } => self.lookup(stream, key).await,
            RelayFrame::Accept { key, token } => return self.accept(stream, key, token, permit),
            other => tracing::debug!(frame = ?other, "relay connection opened with another frame"),
        }
        drop(permit);
    }

    async fn serve(&self, mut stream: S, key: GatewayKey, deadline: Moment) {
        let mut nonce = [0; 32];
        self.entropy
            .fill(&mut nonce)
            .expect("entropy source failed");
        if !self
            .send_by(&mut stream, RelayFrame::Challenge { nonce }, deadline)
            .await
        {
            return;
        }
        let Some((credential, signature)) = self.proof(&mut stream, deadline).await else {
            return;
        };
        if !self.proofs.verify(&key, &nonce, &signature) {
            tracing::debug!(key = %key_id(&key), "relay proof refused");
            return;
        }
        if let Some(org) = &self.org {
            if !credential.is_some_and(|credential| org.registration(&key, &credential)) {
                tracing::debug!(key = %key_id(&key), "relay registration refused");
                return;
            }
        }
        let (incoming, mut tokens) =
            mpsc::channel(self.limits.waiting_per_gateway.saturating_mul(2).max(1));
        let (replaced, mut replacing) = oneshot::channel();
        let id = {
            let mut table = self.lock();
            if !table.registrations.contains_key(&key)
                && table.registrations.len() >= self.limits.registrations
            {
                return;
            }
            table.next += 1;
            let id = table.next;
            let earlier = table.registrations.insert(
                key,
                Registration {
                    id,
                    incoming,
                    replaced,
                    origin: PublishedOrigin::clear(),
                },
            );
            if let Some(earlier) = earlier {
                let _ = earlier.replaced.send(());
            }
            id
        };
        let (reader, mut writer) = split(stream);
        let _entered = Registered {
            relay: self,
            key,
            id,
        };
        let mut next_ping = self.timer.now() + PING_INTERVAL;
        if self.send(&mut writer, RelayFrame::Registered).await {
            let mut unanswered = 0;
            let mut reading = Box::pin(next_frame(reader));
            loop {
                tokio::select! {
                    biased;
                    _ = &mut replacing => break,
                    (reader, frame) = &mut reading => match frame {
                        Ok(RelayFrame::Pong) => {
                            unanswered = 0;
                            reading = Box::pin(next_frame(reader));
                        }
                        Ok(RelayFrame::Publish { origin }) => {
                            self.set_origin(key, id, *origin);
                            reading = Box::pin(next_frame(reader));
                        }
                        Ok(RelayFrame::Allow { token }) => {
                            self.answer_lookup(key, id, token, true);
                            reading = Box::pin(next_frame(reader));
                        }
                        Ok(RelayFrame::Deny { token }) => {
                            self.answer_lookup(key, id, token, false);
                            reading = Box::pin(next_frame(reader));
                        }
                        _ => break,
                    },
                    note = tokens.recv() => {
                        let Some(note) = note else { break };
                        let frame = match note {
                            ToGateway::Incoming(token) => RelayFrame::Incoming { token },
                            ToGateway::Admit { token, nonce, mac } => {
                                RelayFrame::Admit { token, nonce, mac }
                            }
                        };
                        if !self.send(&mut writer, frame).await {
                            break;
                        }
                    }
                    () = self.timer.sleep_until(next_ping) => {
                        if unanswered == MISSED_PINGS {
                            tracing::debug!("relay registration missed its pings");
                            break;
                        }
                        if !self.send(&mut writer, RelayFrame::Ping).await {
                            break;
                        }
                        unanswered += 1;
                        next_ping = next_ping + PING_INTERVAL;
                    }
                }
            }
        }
    }

    async fn proof(
        &self,
        stream: &mut S,
        deadline: Moment,
    ) -> Option<(Option<Credential>, [u8; 64])> {
        let mut credential = None;
        loop {
            match within(&*self.timer, deadline, read_frame(stream)).await {
                Ok(Ok(RelayFrame::Credential { bytes })) if credential.is_none() => {
                    credential = Some(bytes);
                }
                Ok(Ok(RelayFrame::Proof { signature })) => return Some((credential, signature)),
                _ => return None,
            }
        }
    }

    async fn guest_admitted(
        &self,
        stream: &mut S,
        key: GatewayKey,
        deadline: Moment,
    ) -> Option<GuestSlot<'_, S>> {
        let org = self.org.as_ref()?;
        let mut nonce = [0; 32];
        self.entropy
            .fill(&mut nonce)
            .expect("entropy source failed");
        if !self
            .send_by(stream, RelayFrame::Challenge { nonce }, deadline)
            .await
        {
            return None;
        }
        let (Some(credential), signature) = self.proof(stream, deadline).await? else {
            return None;
        };
        if !org.guest(&key, &credential, &nonce, &signature) {
            tracing::debug!(key = %key_id(&key), "relay guest refused");
            return None;
        }
        let mut table = self.lock();
        let held = table.guests.entry(key).or_insert(0);
        if *held >= self.limits.guests_per_gateway {
            return None;
        }
        *held += 1;
        Some(GuestSlot { relay: self, key })
    }

    async fn lookup(&self, mut stream: S, key: GatewayKey) {
        enum Prepared<I> {
            Offline,
            Full,
            Ready {
                registration_id: u64,
                token: JoinToken,
                nonce: [u8; 32],
                waiting: oneshot::Receiver<bool>,
                incoming: I,
            },
        }
        let prepared = {
            let mut table = self.lock();
            let registration = table
                .registrations
                .get(&key)
                .map(|registration| (registration.id, registration.incoming.clone()));
            if let Some((registration, incoming)) = registration {
                let waiting = table
                    .lookups
                    .values()
                    .filter(|lookup| lookup.key == key)
                    .count();
                if waiting >= self.limits.waiting_per_gateway {
                    Prepared::Full
                } else {
                    let mut nonce = [0; 32];
                    self.entropy
                        .fill(&mut nonce)
                        .expect("entropy source failed");
                    let token = loop {
                        let mut token = [0; 16];
                        self.entropy
                            .fill(&mut token)
                            .expect("entropy source failed");
                        if !table.lookups.contains_key(&token) {
                            break token;
                        }
                    };
                    let (answer, waiting) = oneshot::channel();
                    table.lookups.insert(
                        token,
                        LookupWait {
                            key,
                            registration,
                            answer,
                        },
                    );
                    Prepared::Ready {
                        registration_id: registration,
                        token,
                        nonce,
                        waiting,
                        incoming,
                    }
                }
            } else {
                Prepared::Offline
            }
        };
        let (lookup_registration, token, nonce, waiting, incoming) = match prepared {
            Prepared::Offline => {
                self.send(&mut stream, RelayFrame::Offline).await;
                return;
            }
            Prepared::Full => {
                self.send(&mut stream, RelayFrame::Unlisted).await;
                return;
            }
            Prepared::Ready {
                registration_id,
                token,
                nonce,
                waiting,
                incoming,
            } => (registration_id, token, nonce, waiting, incoming),
        };
        let guard = LookupGuard { relay: self, token };
        if !self
            .send(&mut stream, RelayFrame::Challenge { nonce })
            .await
        {
            return;
        }
        let deadline = self.timer.now() + PREAMBLE_DEADLINE;
        let seal = within(&*self.timer, deadline, read_frame(&mut stream)).await;
        let Ok(Ok(RelayFrame::Seal { mac })) = seal else {
            self.send(&mut stream, RelayFrame::Unlisted).await;
            return;
        };
        if incoming
            .try_send(ToGateway::Admit { token, nonce, mac })
            .is_err()
        {
            self.send(&mut stream, RelayFrame::Unlisted).await;
            return;
        }
        let deadline = self.timer.now() + PREAMBLE_DEADLINE;
        let allowed = within(&*self.timer, deadline, waiting).await;
        if !matches!(allowed, Ok(Ok(true))) {
            self.send(&mut stream, RelayFrame::Unlisted).await;
            return;
        }
        let origin = self
            .lock()
            .registrations
            .get(&key)
            .filter(|registration| registration.id == lookup_registration)
            .map(|registration| registration.origin);
        let Some(origin) = origin else {
            self.send(&mut stream, RelayFrame::Unlisted).await;
            return;
        };
        self.send(
            &mut stream,
            RelayFrame::Located {
                origin: Box::new(origin),
            },
        )
        .await;
        drop(guard);
    }

    fn set_origin(&self, key: GatewayKey, id: u64, origin: PublishedOrigin) {
        let mut table = self.lock();
        if let Some(registration) = table.registrations.get_mut(&key) {
            if registration.id == id {
                registration.origin = origin;
            }
        }
    }

    fn answer_lookup(&self, key: GatewayKey, id: u64, token: JoinToken, allow: bool) {
        let mut table = self.lock();
        if !table
            .lookups
            .get(&token)
            .is_some_and(|waiting| waiting.key == key && waiting.registration == id)
        {
            return;
        }
        if let Some(waiting) = table.lookups.remove(&token) {
            let _ = waiting.answer.send(allow);
        }
    }

    async fn connect(&self, mut stream: S, key: GatewayKey, deadline: Moment) {
        let guest = if self.org.is_some() {
            let Some(guest) = self.guest_admitted(&mut stream, key, deadline).await else {
                self.send(&mut stream, RelayFrame::NoAnswer).await;
                return;
            };
            Some(guest)
        } else {
            None
        };
        let (token, joining, slot) = match self.wait_for(key) {
            Ok(waiting) => waiting,
            Err(answer) => {
                self.send(&mut stream, answer).await;
                return;
            }
        };
        let _entered = Waited { relay: self, token };
        let deadline = self.timer.now() + JOIN_DEADLINE;
        let gateway = within(&*self.timer, deadline, joining).await;
        let Ok(Ok((mut gateway, _gateway_permit))) = gateway else {
            self.send(&mut stream, RelayFrame::NoAnswer).await;
            return;
        };
        if !self.send(&mut stream, RelayFrame::Joined).await
            || !self.send(&mut gateway, RelayFrame::Joined).await
        {
            return;
        }
        join(stream, gateway).await;
        drop(slot);
        drop(guest);
    }

    #[allow(clippy::type_complexity)]
    fn wait_for(
        &self,
        key: GatewayKey,
    ) -> Result<
        (
            JoinToken,
            oneshot::Receiver<(S, OwnedSemaphorePermit)>,
            OwnedSemaphorePermit,
        ),
        RelayFrame,
    > {
        let slot = self.joined.clone().try_acquire_owned().ok();
        let mut table = self.lock();
        let incoming = table
            .registrations
            .get(&key)
            .ok_or(RelayFrame::Offline)?
            .incoming
            .clone();
        let slot = slot.ok_or(RelayFrame::NoAnswer)?;
        let waiting = table.waiting.values().filter(|w| w.key == key).count();
        if waiting >= self.limits.waiting_per_gateway {
            return Err(RelayFrame::NoAnswer);
        }
        let token = loop {
            let mut token = [0; 16];
            self.entropy
                .fill(&mut token)
                .expect("entropy source failed");
            if !table.waiting.contains_key(&token) {
                break token;
            }
        };
        let (deliver, joining) = oneshot::channel();
        incoming
            .try_send(ToGateway::Incoming(token))
            .map_err(|_| RelayFrame::NoAnswer)?;
        table.waiting.insert(token, Waiting { key, deliver });
        Ok((token, joining, slot))
    }

    fn accept(&self, stream: S, key: GatewayKey, token: JoinToken, permit: OwnedSemaphorePermit) {
        let mut table = self.lock();
        if !table.waiting.get(&token).is_some_and(|w| w.key == key) {
            tracing::debug!("relay accept for no waiting reader");
            return;
        }
        if let Some(waiting) = table.waiting.remove(&token) {
            let _ = waiting.deliver.send((stream, permit));
        }
    }

    async fn send(&self, stream: &mut (impl AsyncWrite + Unpin), frame: RelayFrame) -> bool {
        let deadline = self.timer.now() + PING_INTERVAL;
        self.send_by(stream, frame, deadline).await
    }

    async fn send_by(
        &self,
        stream: &mut (impl AsyncWrite + Unpin),
        frame: RelayFrame,
        deadline: Moment,
    ) -> bool {
        matches!(
            within(&*self.timer, deadline, write_frame(stream, frame)).await,
            Ok(Ok(()))
        )
    }
}

impl<S> Relay<S> {
    fn lock(&self) -> MutexGuard<'_, Table<S>> {
        self.table.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

struct Registered<'a, S> {
    relay: &'a Relay<S>,
    key: GatewayKey,
    id: u64,
}

impl<S> Drop for Registered<'_, S> {
    fn drop(&mut self) {
        let mut table = self.relay.lock();
        if table
            .registrations
            .get(&self.key)
            .is_some_and(|registration| registration.id == self.id)
        {
            table.registrations.remove(&self.key);
        }
        table
            .lookups
            .retain(|_, lookup| lookup.registration != self.id);
    }
}

struct GuestSlot<'a, S> {
    relay: &'a Relay<S>,
    key: GatewayKey,
}

impl<S> Drop for GuestSlot<'_, S> {
    fn drop(&mut self) {
        let mut table = self.relay.lock();
        if let Some(held) = table.guests.get_mut(&self.key) {
            *held = held.saturating_sub(1);
            if *held == 0 {
                table.guests.remove(&self.key);
            }
        }
    }
}

struct LookupGuard<'a, S> {
    relay: &'a Relay<S>,
    token: JoinToken,
}

impl<S> Drop for LookupGuard<'_, S> {
    fn drop(&mut self) {
        self.relay.lock().lookups.remove(&self.token);
    }
}

struct Waited<'a, S> {
    relay: &'a Relay<S>,
    token: JoinToken,
}

impl<S> Drop for Waited<'_, S> {
    fn drop(&mut self) {
        self.relay.lock().waiting.remove(&self.token);
    }
}

async fn join<S>(reader: S, gateway: S)
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    let (mut reader_in, mut reader_out) = split(reader);
    let (mut gateway_in, mut gateway_out) = split(gateway);
    tokio::select! {
        _ = tokio::io::copy(&mut reader_in, &mut gateway_out) => {}
        _ = tokio::io::copy(&mut gateway_in, &mut reader_out) => {}
    }
}

#[cfg(test)]
#[path = "../../tests/relay/relay.rs"]
mod tests;
