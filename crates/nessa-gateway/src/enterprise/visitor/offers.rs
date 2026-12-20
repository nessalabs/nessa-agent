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

impl OfferLedger {
    pub fn new() -> Self {
        let (generation, _) = watch::channel(0u64);
        Self {
            entries: RwLock::new(BTreeMap::new()),
            generation,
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
