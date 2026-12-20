use nessa_enterprise::domain::{OfferState, ShareSubject};
use std::collections::BTreeMap;
use std::sync::RwLock;
use tokio::sync::watch;

pub type OfferEntry = OfferState;

struct OfferLedgerState {
    entries: BTreeMap<ShareSubject, OfferEntry>,
    pending_publish: BTreeMap<ShareSubject, u64>,
    pending_withdraw: BTreeMap<ShareSubject, u64>,
    last_joined: Option<bool>,
}

pub struct OfferLedger {
    state: RwLock<OfferLedgerState>,
    generation: watch::Sender<u64>,
}

impl Default for OfferLedger {
    fn default() -> Self {
        Self::new()
    }
}

pub struct StartupOfferReconcile {
    pub to_publish: Vec<(ShareSubject, u64)>,
    pub to_withdraw: Vec<(ShareSubject, u64)>,
}

impl OfferLedger {
    pub fn new() -> Self {
        let (generation, _) = watch::channel(0u64);
        Self {
            state: RwLock::new(OfferLedgerState {
                entries: BTreeMap::new(),
                pending_publish: BTreeMap::new(),
                pending_withdraw: BTreeMap::new(),
                last_joined: None,
            }),
            generation,
        }
    }

    pub fn restore_from_view_and_shares(
        &self,
        org_joined: bool,
        view_offers: impl IntoIterator<Item = (ShareSubject, u64)>,
        live_shares: &BTreeMap<ShareSubject, u64>,
        withdrawn_floors: &BTreeMap<ShareSubject, u64>,
    ) -> StartupOfferReconcile {
        let mut to_publish = Vec::new();
        let mut to_withdraw = Vec::new();
        let mut changed = false;
        {
            let mut guard = self.state.write().unwrap_or_else(|e| e.into_inner());
            let state = &mut *guard;
            let rejoined = state.last_joined == Some(false) && org_joined;
            state.last_joined = Some(org_joined);
            if !org_joined {
                return StartupOfferReconcile {
                    to_publish,
                    to_withdraw,
                };
            }

            let mut view_offer_revs: BTreeMap<ShareSubject, u64> = BTreeMap::new();
            for (subject, view_rev) in view_offers {
                view_offer_revs
                    .entry(subject.clone())
                    .and_modify(|existing| *existing = (*existing).max(view_rev))
                    .or_insert(view_rev);
                let prev = state.entries.get(&subject).copied();
                if let Some(next) = OfferState::seed_from_view(prev, view_rev) {
                    if Some(next) != prev {
                        state.entries.insert(subject, next);
                        changed = true;
                    }
                }
            }

            if rejoined && !Self::apply_rejoin_resend_locked(state).is_empty() {
                changed = true;
            }

            for (subject, &floor) in live_shares {
                let prev = state.entries.get(subject).copied();
                let (next, should_publish) = OfferState::restore_live(prev, floor);
                if Some(next) != prev {
                    state.entries.insert(subject.clone(), next);
                    changed = true;
                }
                state.pending_withdraw.remove(subject);
                let view_confirmed = view_offer_revs
                    .get(subject)
                    .copied()
                    .is_some_and(|rev| rev >= next.revision);
                if view_confirmed
                    && state
                        .pending_publish
                        .get(subject)
                        .copied()
                        .is_some_and(|pending_rev| pending_rev <= next.revision)
                {
                    state.pending_publish.remove(subject);
                }
                if should_publish || state.pending_publish.contains_key(subject) {
                    state.pending_publish.insert(subject.clone(), next.revision);
                    to_publish.push((subject.clone(), next.revision));
                }
            }

            for (subject, entry) in state.entries.iter_mut() {
                if !live_shares.contains_key(subject) {
                    if entry.live {
                        if let Some(next) = OfferState::apply_withdraw(Some(*entry)) {
                            *entry = next;
                            state.pending_publish.remove(subject);
                            state
                                .pending_withdraw
                                .insert(subject.clone(), next.revision);
                            to_withdraw.push((subject.clone(), next.revision));
                            changed = true;
                        }
                    } else if state.pending_withdraw.contains_key(subject) {
                        state
                            .pending_withdraw
                            .insert(subject.clone(), entry.revision);
                        to_withdraw.push((subject.clone(), entry.revision));
                    }
                }
            }

            for (subject, &floor) in withdrawn_floors {
                let prev = state.entries.get(subject).copied();
                if let Some(next) = OfferState::seed_withdrawn_floor(prev, floor) {
                    if Some(next) != prev {
                        state.entries.insert(subject.clone(), next);
                        changed = true;
                    }
                    if prev.is_none() {
                        state.pending_publish.remove(subject);
                        state
                            .pending_withdraw
                            .insert(subject.clone(), next.revision);
                        to_withdraw.push((subject.clone(), next.revision));
                    }
                }
            }
        }
        if changed {
            self.raise_generation();
        }
        StartupOfferReconcile {
            to_publish,
            to_withdraw,
        }
    }

    pub fn offer(&self, subject: ShareSubject) -> OfferEntry {
        let entry = {
            let mut state = self.state.write().unwrap_or_else(|e| e.into_inner());
            let next = OfferState::apply_offer(state.entries.get(&subject).copied());
            state.entries.insert(subject.clone(), next);
            state.pending_publish.insert(subject.clone(), next.revision);
            state.pending_withdraw.remove(&subject);
            next
        };
        self.raise_generation();
        entry
    }

    pub fn withdraw(&self, subject: &ShareSubject) -> Option<OfferEntry> {
        let (updated, changed) = {
            let mut state = self.state.write().unwrap_or_else(|e| e.into_inner());
            let prev = state.entries.get(subject).copied()?;
            let next = OfferState::apply_withdraw(Some(prev))?;
            let changed = next != prev;
            if changed {
                state.entries.insert(subject.clone(), next);
            }
            state
                .pending_withdraw
                .insert(subject.clone(), next.revision);
            state.pending_publish.remove(subject);
            (next, changed)
        };
        if changed {
            self.raise_generation();
        }
        Some(updated)
    }

    pub fn confirm_publish(&self, subject: &ShareSubject, revision: u64) {
        let mut state = self.state.write().unwrap_or_else(|e| e.into_inner());
        if state
            .pending_publish
            .get(subject)
            .copied()
            .is_some_and(|pending_rev| pending_rev <= revision)
        {
            state.pending_publish.remove(subject);
        }
    }

    pub fn confirm_withdraw(&self, subject: &ShareSubject, revision: u64) {
        let mut state = self.state.write().unwrap_or_else(|e| e.into_inner());
        if state
            .pending_withdraw
            .get(subject)
            .copied()
            .is_some_and(|pending_rev| pending_rev <= revision)
        {
            state.pending_withdraw.remove(subject);
        }
    }

    pub fn rejoin_resend(&self) -> Vec<(ShareSubject, u64)> {
        let resent = {
            let mut guard = self.state.write().unwrap_or_else(|e| e.into_inner());
            Self::apply_rejoin_resend_locked(&mut guard)
        };
        if !resent.is_empty() {
            self.raise_generation();
        }
        resent
    }

    fn apply_rejoin_resend_locked(state: &mut OfferLedgerState) -> Vec<(ShareSubject, u64)> {
        let mut out = Vec::new();
        for (subject, entry) in state.entries.iter_mut() {
            let next = entry.apply_rejoin_resend();
            if next.live && next.revision != entry.revision {
                *entry = next;
                state
                    .pending_publish
                    .insert(subject.clone(), entry.revision);
                state.pending_withdraw.remove(subject);
                out.push((subject.clone(), entry.revision));
            }
        }
        out
    }

    pub fn get(&self, subject: &ShareSubject) -> Option<OfferEntry> {
        let state = self.state.read().unwrap_or_else(|e| e.into_inner());
        state.entries.get(subject).copied()
    }

    pub fn live_offers(&self) -> Vec<(ShareSubject, OfferEntry)> {
        let state = self.state.read().unwrap_or_else(|e| e.into_inner());
        state
            .entries
            .iter()
            .filter(|(_, entry)| entry.live)
            .map(|(subject, entry)| (subject.clone(), *entry))
            .collect()
    }

    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.generation.subscribe()
    }

    pub fn generation(&self) -> u64 {
        *self.generation.borrow()
    }

    fn raise_generation(&self) {
        self.generation
            .send_modify(|gen| *gen = gen.saturating_add(1));
    }
}
