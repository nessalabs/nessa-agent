use crate::host_install::domain::{Data, HostState, VersionName};
use crate::server::listen_record::ListenRecord;
use serde_json::Value;
use std::path::Path;

#[derive(Debug)]
pub struct HostFailure(pub String);

impl<E: std::fmt::Display> From<E> for HostFailure {
    fn from(error: E) -> Self {
        Self(error.to_string())
    }
}

#[derive(Debug)]
pub enum StageFailure {
    DigestMismatch,
    BadBundle(String),
    Io(HostFailure),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockRefusal {
    Held,
    Missing,
    Failed,
}

pub trait Held {}

pub trait HostDisk {
    fn state(&self) -> Result<Option<HostState>, HostFailure>;
    fn write_state(&self, state: &HostState) -> Result<(), HostFailure>;
    fn link(&self) -> Result<Option<VersionName>, HostFailure>;
    fn set_link(&self, target: Option<&VersionName>) -> Result<(), HostFailure>;
    fn is_staged(&self, version: &VersionName) -> Result<bool, HostFailure>;
    fn stage(
        &self,
        archive: &Path,
        sha256: &str,
        version: &VersionName,
    ) -> Result<(), StageFailure>;
    fn versions(&self) -> Result<Vec<VersionName>, HostFailure>;
    fn remove_version(&self, version: &VersionName) -> Result<(), HostFailure>;
    fn remove_leftovers(&self) -> Result<(), HostFailure>;
    fn live(&self) -> Result<Data, HostFailure>;
    fn copy(&self) -> Result<Data, HostFailure>;
    fn create_live(&self) -> Result<(), HostFailure>;
    fn mark_live(&self, version: &VersionName) -> Result<(), HostFailure>;
    fn room_for_copy(&self) -> Result<bool, HostFailure>;
    fn copy_live(&self) -> Result<(), HostFailure>;
    fn set_live_aside(&self, failed: &str) -> Result<(), HostFailure>;
    fn copy_in(&self) -> Result<(), HostFailure>;
    fn remove_install(&self) -> Result<(), HostFailure>;
    fn lock_host(&self) -> Result<Box<dyn Held>, LockRefusal>;
    /// Whether a call holds `host.lock` now, read without taking it, so
    /// `status` stays read-only and never makes a concurrent call answer
    /// `locked`.
    fn host_locked(&self) -> Result<bool, HostFailure>;
    fn lock_namespace(&self, create: bool) -> Result<Box<dyn Held>, LockRefusal>;
    fn machine_id(&self) -> Result<String, HostFailure>;
    fn desktop_unit_present(&self) -> Result<bool, HostFailure>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitReadiness {
    Ready,
    NoSystemd,
    LingerDisabled,
}

pub trait GatewayUnit {
    fn readiness(&self) -> Result<UnitReadiness, HostFailure>;
    fn install(&self) -> Result<(), HostFailure>;
    fn start(&self) -> Result<(), HostFailure>;
    fn stop(&self) -> Result<(), HostFailure>;
    fn is_active(&self) -> Result<bool, HostFailure>;
    fn uninstall(&self) -> Result<(), HostFailure>;
}

pub struct IssuedCredential {
    pub credential_id: String,
    pub secret: String,
}

/// What a revoke found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Revoked {
    Revoked,
    /// No credential has that id: a browser login code that was never
    /// claimed issued nothing.
    NeverIssued,
}

pub trait RunningGateway {
    fn listening(&self) -> Result<Option<ListenRecord>, HostFailure>;
    fn serves(&self, record: &ListenRecord, version: &VersionName) -> bool;
    fn drain(&self, record: &ListenRecord) -> Result<bool, HostFailure>;
    fn reopen(&self, record: &ListenRecord) -> Result<(), HostFailure>;
    fn issue_credential(
        &self,
        record: &ListenRecord,
        client: &str,
    ) -> Result<IssuedCredential, HostFailure>;
    fn revoke_credential(
        &self,
        record: &ListenRecord,
        credential_id: &str,
    ) -> Result<Revoked, HostFailure>;
    fn client_credentials(
        &self,
        record: &ListenRecord,
        client: &str,
    ) -> Result<Vec<String>, HostFailure>;
    fn login_code(&self, record: &ListenRecord) -> Result<Value, HostFailure>;
}

pub trait Pause {
    fn health_attempts(&self) -> u32;
    fn pause(&self);
}
