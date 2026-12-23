use nessa_host_core::client::{Cause, GatewayId, Platform};
use serde_json::Value;
use std::net::SocketAddr;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkFailure {
    Ssh(Cause, String),
    Refused(Cause, String),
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Program {
    Current,
    Version(String),
    Uploaded(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct HostReading {
    pub platform: Platform,
    pub status: Option<Value>,
}

pub trait HostLink {
    fn platform(&mut self) -> Result<Platform, LinkFailure>;
    fn probe(&mut self) -> Result<HostReading, LinkFailure>;
    fn upload(&mut self, bundle: &LocalBundle) -> Result<String, LinkFailure>;
    fn discard(&mut self, upload: &str);
    fn service(&mut self, program: &Program, args: &[&str]) -> Result<Value, LinkFailure>;
    fn forward(&mut self, socket: &str) -> Result<SocketAddr, LinkFailure>;
    fn unforward(&mut self);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub bundle: String,
    pub version: String,
    pub sha256: String,
    pub glibc: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalBundle {
    pub archive: PathBuf,
    pub program: PathBuf,
}

pub trait Bundles {
    fn target(&self, platform: &Platform) -> Result<Target, String>;
    fn fetch(&self, target: &Target) -> Result<LocalBundle, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadyFailure {
    Refused,
    Unreachable(String),
}

pub trait GatewayCheck {
    fn ready(
        &self,
        address: SocketAddr,
        credential: &str,
    ) -> Result<(GatewayId, String), ReadyFailure>;
}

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
    WrongGateway,
    Unavailable(String),
}

pub trait Registry {
    fn list(&mut self) -> Result<Vec<RemoteRow>, RegistryFailure>;
    fn credential(&mut self, id: &str) -> Result<String, RegistryFailure>;
    fn add(&mut self, remote: NewRemote) -> Result<RemoteRow, RegistryFailure>;
    fn remove(&mut self, id: &str) -> Result<(), RegistryFailure>;
    fn client_key(&mut self) -> Result<String, RegistryFailure>;
}

pub trait Claims {
    fn hold(&self, gateway_id: &GatewayId) -> Result<Box<dyn std::any::Any>, String>;
}

pub trait Waits {
    fn wait(&self) -> bool;
}

pub trait SshHosts {
    fn names(&self) -> Vec<String>;
    fn resolve(&self, alias: &str) -> Result<String, String>;
}

pub trait BrowserOpener {
    fn open(&self, link: &str) -> Result<(), String>;
}
