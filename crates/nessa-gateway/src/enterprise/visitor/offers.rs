use nessa_enterprise::domain::{OfferState, ShareSubject};
use std::collections::BTreeMap;
use std::sync::RwLock;
use tokio::sync::watch;

pub type OfferEntry = OfferState;

pub struct OfferLedger {
    entries: RwLock<BTreeMap<ShareSubject, OfferEntry>>,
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
            entries: RwLock::new(BTreeMap::new()),
            generation,
        }
    }

    pub fn restore_from_view_and_shares(
        &self,
        view_offers: impl IntoIterator<Item = (ShareSubject, u64)>,
        live_shares: &BTreeMap<ShareSubject, u64>,
        withdrawn_floors: &BTreeMap<ShareSubject, u64>,
    ) -> StartupOfferReconcile {
        let mut to_publish = Vec::new();
        let mut to_withdraw = Vec::new();
        let mut changed = false;
        {
            let mut entries = self.entries.write().unwrap_or_else(|e| e.into_inner());
            let mut view_offer_revs: BTreeMap<ShareSubject, u64> = BTreeMap::new();
            for (subject, view_rev) in view_offers {
                view_offer_revs
                    .entry(subject.clone())
                    .and_modify(|existing| *existing = (*existing).max(view_rev))
                    .or_insert(view_rev);
                let prev = entries.get(&subject).copied();
                if let Some(next) = OfferState::seed_from_view(prev, view_rev) {
                    if Some(next) != prev {
                        entries.insert(subject, next);
                        changed = true;
                    }
                }
            }

            for (subject, &floor) in live_shares {
                let prev = entries.get(subject).copied();
                let (next, should_publish) = OfferState::restore_live(prev, floor);
                if Some(next) != prev {
                    entries.insert(subject.clone(), next);
                    changed = true;
                }
                let authority_confirmed = view_offer_revs
                    .get(subject)
                    .copied()
                    .is_some_and(|rev| rev >= next.revision);
                if should_publish || !authority_confirmed {
                    to_publish.push((subject.clone(), next.revision));
                }
            }

            for (subject, entry) in entries.iter_mut() {
                if !live_shares.contains_key(subject) {
                    if entry.live {
                        if let Some(next) = OfferState::apply_withdraw(Some(*entry)) {
                            *entry = next;
                            to_withdraw.push((subject.clone(), next.revision));
                            changed = true;
                        }
                    } else if view_offer_revs
                        .get(subject)
                        .copied()
                        .is_some_and(|view_rev| view_rev <= entry.revision)
                    {
                        to_withdraw.push((subject.clone(), entry.revision));
                    }
                }
            }

            for (subject, &floor) in withdrawn_floors {
                let prev = entries.get(subject).copied();
                if let Some(next) = OfferState::seed_withdrawn_floor(prev, floor) {
                    if Some(next) != prev {
                        entries.insert(subject.clone(), next);
                        changed = true;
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
            let mut entries = self.entries.write().unwrap_or_else(|e| e.into_inner());
            let next = OfferState::apply_offer(entries.get(&subject).copied());
            entries.insert(subject, next);
            next
        };
        self.raise_generation();
        entry
    }

    pub fn withdraw(&self, subject: &ShareSubject) -> Option<OfferEntry> {
        let (updated, changed) = {
            let mut entries = self.entries.write().unwrap_or_else(|e| e.into_inner());
            let prev = entries.get(subject).copied()?;
            let next = OfferState::apply_withdraw(Some(prev))?;
            let changed = next != prev;
            if changed {
                entries.insert(subject.clone(), next);
            }
            (next, changed)
        };
        if changed {
            self.raise_generation();
        }
        Some(updated)
    }

    pub fn rejoin_resend(&self) -> Vec<(ShareSubject, u64)> {
        let resent = {
            let mut entries = self.entries.write().unwrap_or_else(|e| e.into_inner());
            let mut out = Vec::new();
            for (subject, entry) in entries.iter_mut() {
                let next = entry.apply_rejoin_resend();
                if next.live && next.revision != entry.revision {
                    *entry = next;
                    out.push((subject.clone(), entry.revision));
                }
            }
            out
        };
        if !resent.is_empty() {
            self.raise_generation();
        }
        resent
    }

    pub fn get(&self, subject: &ShareSubject) -> Option<OfferEntry> {
        let entries = self.entries.read().unwrap_or_else(|e| e.into_inner());
        entries.get(subject).copied()
    }

    pub fn live_offers(&self) -> Vec<(ShareSubject, OfferEntry)> {
        let entries = self.entries.read().unwrap_or_else(|e| e.into_inner());
        entries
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
