use nessa_enterprise::domain::ShareSubject;
use std::collections::BTreeMap;
use std::sync::RwLock;
use tokio::sync::watch;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OfferEntry {
    pub revision: u64,
    pub live: bool,
    pub mark: u64,
}

impl OfferEntry {
    pub const fn admits(&self, dialed_revision: u64) -> bool {
        self.live && self.mark < dialed_revision && dialed_revision <= self.revision
    }
}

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
            let entry = entries.entry(subject).or_insert(OfferEntry {
                revision: 0,
                live: false,
                mark: 0,
            });
            if !entry.live {
                entry.revision = entry.revision.saturating_add(1);
                entry.live = true;
            }
            *entry
        };
        self.raise_generation();
        entry
    }

    pub fn withdraw(&self, subject: &ShareSubject) -> Option<OfferEntry> {
        let updated = {
            let mut entries = self.entries.write().unwrap_or_else(|e| e.into_inner());
            let entry = entries.get_mut(subject)?;
            if !entry.live {
                return Some(*entry);
            }
            entry.live = false;
            entry.mark = entry.revision;
            *entry
        };
        self.raise_generation();
        Some(updated)
    }

    pub fn rejoin_resend(&self) -> Vec<(ShareSubject, u64)> {
        let resent = {
            let mut entries = self.entries.write().unwrap_or_else(|e| e.into_inner());
            let mut out = Vec::new();
            for (subject, entry) in entries.iter_mut() {
                if entry.live {
                    entry.revision = entry.revision.saturating_add(1);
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
