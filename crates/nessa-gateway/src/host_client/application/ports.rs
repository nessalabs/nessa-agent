//! What `nessa host` needs from outside the process, in its own words. Each
//! port has a real adapter in `infrastructure` and a substitute in tests that
//! can fail every way the real one can.
use crate::host_client::domain::{Cause, GatewayId, Platform};
use serde_json::Value;
use std::net::SocketAddr;
use std::path::PathBuf;

/// Why a step on the host did not answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkFailure {
    /// ssh failed: [`Cause::SshFailed`], [`Cause::NeedsInteractiveAuth`] or
    /// [`Cause::ForwardingDisabled`], with what ssh said.
    Ssh(Cause, String),
    /// `nessa service` answered with a typed refusal.
    Refused(Cause, String),
    /// The answer was not a receipt.
    Protocol(String),
}

impl LinkFailure {
    pub fn cause(&self) -> Cause {
        match self {
            Self::Ssh(cause, _) | Self::Refused(cause, _) => *cause,
            Self::Protocol(_) => Cause::Protocol,
        }
    }

    pub fn detail(&self) -> &str {
        match self {
            Self::Ssh(_, detail) | Self::Refused(_, detail) | Self::Protocol(detail) => detail,
        }
    }
}

/// Which `nessa` on the host runs a `nessa service` call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Program {
    /// The installed `current` one.
    Current,
    /// The one staged as this version (repair runs the committed version's).
    Version(String),
    /// The one this run uploaded, in this upload directory.
    Uploaded(String),
}

/// What the probe read: the host's system, and `nessa service status` when
/// a version is installed.
#[derive(Debug, Clone, PartialEq)]
pub struct HostReading {
    pub platform: Platform,
    pub status: Option<Value>,
}

/// One ssh master to one host, held for the life of the command.
pub trait HostLink {
    fn probe(&mut self) -> Result<HostReading, LinkFailure>;
    /// Upload the bundle and its `nessa` into a new private directory under
    /// `~/.nessa/host/uploads`, and name that directory.
    fn upload(&mut self, bundle: &LocalBundle) -> Result<String, LinkFailure>;
    /// Remove an upload directory this run made, once nothing needs it.
    fn discard(&mut self, upload: &str);
    /// One `nessa service` call with a fresh nonce; its receipt's body when
    /// it answered ok.
    fn service(&mut self, program: &Program, args: &[&str]) -> Result<Value, LinkFailure>;
    /// A loopback address, held by this command, joined through the master
    /// to `socket` (the gateway's unix socket on the host), and proven with
    /// a real request through it.
    fn forward(&mut self, socket: &str) -> Result<SocketAddr, LinkFailure>;
    /// Close the forward, so nothing more reaches the host through this
    /// command.
    fn unforward(&mut self);
}

/// The release this run installs, known before anything is downloaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub version: String,
    pub sha256: String,
    /// The oldest glibc the bundle runs on, when its manifest says.
    pub glibc: Option<String>,
}

/// A bundle on this laptop, checked against its sha256.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalBundle {
    pub archive: PathBuf,
    /// The bundle's own `nessa`, which runs `stage` before anything is
    /// installed on the host.
    pub program: PathBuf,
}

pub trait Bundles {
    fn target(&self) -> Result<Target, String>;
    fn fetch(&self, target: &Target) -> Result<LocalBundle, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadyFailure {
    /// The gateway refused the credential.
    Refused,
    /// Nothing answered, or the answer was not a ready reply.
    Unreachable(String),
}

/// Authenticate with `credential` at `address` and read the ready reply:
/// the gateway's id and build.
pub trait GatewayCheck {
    fn ready(
        &self,
        address: SocketAddr,
        credential: &str,
    ) -> Result<(GatewayId, String), ReadyFailure>;
}

/// One registered remote gateway, as the laptop's gateway lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteRow {
    pub id: String,
    pub ssh_alias: String,
    pub gateway_id: String,
    pub build_version: String,
    pub local_port: u16,
    pub added_at: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewRemote {
    pub ssh_alias: String,
    pub gateway_id: String,
    pub build_version: String,
    pub credential: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryFailure {
    /// The alias is registered for another gateway.
    WrongGateway,
    Unavailable(String),
}

/// The laptop's own gateway's `remote.*` methods.
pub trait Registry {
    fn list(&mut self) -> Result<Vec<RemoteRow>, RegistryFailure>;
    fn credential(&mut self, id: &str) -> Result<String, RegistryFailure>;
    fn add(&mut self, remote: NewRemote) -> Result<RemoteRow, RegistryFailure>;
    fn remove(&mut self, id: &str) -> Result<(), RegistryFailure>;
    /// A key naming this laptop to the host, the same on every run.
    fn client_key(&mut self) -> Result<String, RegistryFailure>;
}

/// The bounded wait for a host's flock.
pub trait Waits {
    /// Wait one interval; false once the bound has run out.
    fn wait(&self) -> bool;
}

/// The host names in the person's ssh config, and what each resolves to.
pub trait SshHosts {
    fn names(&self) -> Vec<String>;
    fn resolve(&self, alias: &str) -> Result<String, String>;
}

/// Hand a sign-in link to the person's browser without putting it in a
/// command line.
pub trait BrowserOpener {
    fn open(&self, link: &str) -> Result<(), String>;
}
