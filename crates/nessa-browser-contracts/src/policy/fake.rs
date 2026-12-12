//! An in-memory policy provider.
//!
//! `allows` is exact equality on the concrete hosts `publish` was given.
//! A suffix of a host is not allowed.

use std::collections::BTreeSet;

use super::{AgentAccessMode, BrowserPolicyProvider, ManagedBy, PolicySnapshot};
use crate::identity::PolicyRevision;
use crate::page::ConcreteHost;

/// In-memory policy read.
#[derive(Debug)]
pub struct FakePolicyProvider {
    snapshot: PolicySnapshot,
    generation: u64,
    allowed: BTreeSet<ConcreteHost>,
}

impl Default for FakePolicyProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl FakePolicyProvider {
    /// Revision zero, access off, no proxy, no extra CA, local, nothing allowed.
    pub fn new() -> Self {
        Self {
            snapshot: PolicySnapshot::new(
                PolicyRevision::new(0),
                AgentAccessMode::Off,
                false,
                false,
                ManagedBy::Local,
            ),
            generation: 0,
            allowed: BTreeSet::new(),
        }
    }

    /// Replace the snapshot and the hosts `allows` answers, and move the generation.
    pub fn publish(
        &mut self,
        snapshot: PolicySnapshot,
        allowed: impl IntoIterator<Item = ConcreteHost>,
    ) {
        self.snapshot = snapshot;
        self.allowed = allowed.into_iter().collect();
        self.generation += 1;
    }
}

impl BrowserPolicyProvider for FakePolicyProvider {
    fn snapshot(&self) -> PolicySnapshot {
        self.snapshot.clone()
    }

    fn generation(&self) -> u64 {
        self.generation
    }

    fn allows(&self, host: &ConcreteHost) -> bool {
        self.allowed.contains(host)
    }
}
