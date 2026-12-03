//! The `remote.*` commands: read the vault's list, change it, keep the
//! change's evidence, and only then answer.
use crate::remote_gateways::domain::{
    NewRemote, RemoteChange, RemoteGateway, RemoteList, RemoteRefusal,
};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreFailure {
    /// The vault is locked.
    Locked,
    Unavailable,
}

/// Where the list is kept: one vault entry.
pub trait RemoteStore: Send + Sync {
    fn load(&self) -> Result<RemoteList, StoreFailure>;
    fn save(&self, list: &RemoteList) -> Result<(), StoreFailure>;
}

/// A free loopback port for a new remote's listener, avoiding the ones
/// already kept.
pub trait RemotePorts: Send + Sync {
    fn free(&self, taken: &[u16]) -> Option<u16>;
}

/// Who asked, as the session authenticated them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteCaller {
    pub organization_id: String,
    pub principal_id: String,
    pub credential_id: String,
}

/// One change's evidence: the entry before and after, never a credential.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteRecord {
    pub operation_id: String,
    pub caller: RemoteCaller,
    pub change: RemoteChange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuditUnavailable;

pub trait RemoteAudit: Send + Sync {
    fn record(&self, record: &RemoteRecord) -> Result<(), AuditUnavailable>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteFailure {
    Refused(RemoteRefusal),
    VaultLocked,
    Unavailable,
    NoFreePort,
    /// The change was undone because its evidence could not be kept.
    AuditUnavailable,
}

impl RemoteFailure {
    pub fn code(self) -> &'static str {
        match self {
            Self::Refused(refusal) => refusal.code(),
            Self::VaultLocked => "vault_locked",
            Self::Unavailable => "temporarily_unavailable",
            Self::NoFreePort => "remote_no_port",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

fn stored(failure: StoreFailure) -> RemoteFailure {
    match failure {
        StoreFailure::Locked => RemoteFailure::VaultLocked,
        StoreFailure::Unavailable => RemoteFailure::Unavailable,
    }
}

pub struct RemoteGateways {
    store: Arc<dyn RemoteStore>,
    ports: Arc<dyn RemotePorts>,
    audit: Arc<dyn RemoteAudit>,
    now: Arc<dyn Fn() -> u64 + Send + Sync>,
    ids: Arc<dyn Fn() -> String + Send + Sync>,
    /// One change at a time: each reads the list, changes it and writes it.
    changing: Mutex<()>,
}

impl RemoteGateways {
    pub fn new(
        store: Arc<dyn RemoteStore>,
        ports: Arc<dyn RemotePorts>,
        audit: Arc<dyn RemoteAudit>,
        now: Arc<dyn Fn() -> u64 + Send + Sync>,
        ids: Arc<dyn Fn() -> String + Send + Sync>,
    ) -> Self {
        Self {
            store,
            ports,
            audit,
            now,
            ids,
            changing: Mutex::new(()),
        }
    }

    pub fn list(&self) -> Result<Vec<RemoteGateway>, RemoteFailure> {
        Ok(self.store.load().map_err(stored)?.entries().to_vec())
    }

    pub fn credential(&self, id: &str) -> Result<String, RemoteFailure> {
        self.store
            .load()
            .map_err(stored)?
            .find(id)
            .map(|entry| entry.credential.clone())
            .ok_or(RemoteFailure::Refused(RemoteRefusal::NotFound))
    }

    fn commit(
        &self,
        before: &RemoteList,
        after: &RemoteList,
        change: RemoteChange,
        caller: RemoteCaller,
    ) -> Result<RemoteGateway, RemoteFailure> {
        self.store.save(after).map_err(stored)?;
        let record = RemoteRecord {
            operation_id: (self.ids)(),
            caller,
            change,
        };
        if self.audit.record(&record).is_err() {
            return match self.store.save(before) {
                Ok(()) => Err(RemoteFailure::AuditUnavailable),
                Err(failure) => Err(stored(failure)),
            };
        }
        Ok(record.change.entry().clone())
    }

    pub fn add(
        &self,
        remote: NewRemote,
        caller: RemoteCaller,
    ) -> Result<RemoteGateway, RemoteFailure> {
        let _changing = self
            .changing
            .lock()
            .map_err(|_| RemoteFailure::Unavailable)?;
        let before = self.store.load().map_err(stored)?;
        let fresh = !before
            .entries()
            .iter()
            .any(|entry| entry.ssh_alias == remote.ssh_alias);
        let port = if fresh {
            self.ports
                .free(&before.ports())
                .ok_or(RemoteFailure::NoFreePort)?
        } else {
            0
        };
        let added = before
            .add(remote, (self.ids)(), port, (self.now)())
            .map_err(RemoteFailure::Refused)?;
        self.commit(&before, &added.list, added.change, caller)
    }

    pub fn remove(&self, id: &str, caller: RemoteCaller) -> Result<RemoteGateway, RemoteFailure> {
        let _changing = self
            .changing
            .lock()
            .map_err(|_| RemoteFailure::Unavailable)?;
        let before = self.store.load().map_err(stored)?;
        let removed = before.remove(id).map_err(RemoteFailure::Refused)?;
        self.commit(&before, &removed.list, removed.change, caller)
    }
}

#[cfg(test)]
#[path = "../../../tests/remote_gateways/service.rs"]
mod tests;
