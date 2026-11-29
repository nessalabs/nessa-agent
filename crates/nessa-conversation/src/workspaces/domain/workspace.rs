//! Validated connection values and durable allocation facts. No IO or clocks.
use super::{AdmissionRejection, Admitted, Agent37Account, Agent37Connection};
use nessa_vault::domain::Secret;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    Locked,
    NotConfigured,
    InvalidInput,
    Storage,
    Provider,
    EnvironmentUnavailable,
    AdmissionRejected(AdmissionRejection),
    RefusedWorkspace {
        vm: String,
        rejection: AdmissionRejection,
        disposition: RefusalDisposition,
    },
    UnverifiedWorkspace {
        vm: String,
    },
    AdmissionRecovery {
        vm: String,
        rejection: AdmissionRejection,
        receipt_failed: bool,
        audit_failed: bool,
        cleanup: CleanupOutcome,
        cleanup_audit_failed: bool,
    },
    WorkerUnavailable,
    ProvisioningUncertain,
    Missing,
    CleanupUncertain,
    ReceiptRecovery {
        vm: String,
        receipt_audit_failed: bool,
        cleanup: CleanupOutcome,
        cleanup_audit_failed: bool,
    },
    /// An opening failed with the failure inside, and the record of why
    /// could not be saved.
    OpeningUnrecorded(Box<Failure>),
}

/// Who Nessa is on Boat: the user's infrastructure token. Transient,
/// redacted and zeroizing. It says nothing about any VM.
#[derive(Clone)]
pub struct BoatAccount {
    pub token: Secret,
}

/// What one VM is made from and how long Boat lets it run unattended. A new
/// VM takes it from the saved connection ([`BoatConnection::new_vm`]); an
/// existing VM takes it from its receipt ([`VmSpec::of_receipt`]). The two
/// are never mixed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VmSpec {
    pub image: String,
    pub environment: String,
    pub auto_stop: crate::domain::VmLifetime,
}
impl VmSpec {
    /// The spec of a VM already made: the image and environment it was
    /// admitted with, whatever the saved connection says now.
    pub fn of_receipt(
        image: String,
        admission: &Admitted,
        auto_stop: crate::domain::VmLifetime,
    ) -> Self {
        Self {
            image,
            environment: admission.environment().into(),
            auto_stop,
        }
    }
}

pub use crate::domain::Cloud;

/// Who Nessa is on the cloud a connection names.
#[derive(Clone)]
pub enum CloudAccount {
    Boat(BoatAccount),
    Agent37(Agent37Account),
}

/// A saved cloud connection: its account, and what new VMs are made from.
#[derive(Clone)]
pub enum CloudConnection {
    Boat(BoatConnection),
    Agent37(Agent37Connection),
}
impl CloudConnection {
    pub fn cloud(&self) -> Cloud {
        match self {
            Self::Boat(_) => Cloud::Boat,
            Self::Agent37(_) => Cloud::Agent37,
        }
    }
    pub fn account(&self) -> CloudAccount {
        match self {
            Self::Boat(connection) => CloudAccount::Boat(connection.account.clone()),
            Self::Agent37(connection) => CloudAccount::Agent37(connection.account.clone()),
        }
    }
    /// The spec a new VM is made with. On Boat, `pinned` (the image this
    /// build pins) or else the saved image, in the saved environment; on
    /// Agent37, the saved template release, which is its own pin.
    pub fn new_vm(&self, pinned: Option<&str>, auto_stop: crate::domain::VmLifetime) -> VmSpec {
        match self {
            Self::Boat(connection) => connection.new_vm(pinned, auto_stop),
            Self::Agent37(connection) => VmSpec {
                image: connection.template.clone(),
                environment: connection.template.clone(),
                auto_stop,
            },
        }
    }
}

/// The saved Boat connection: the account, and the environment and image
/// chosen when it was connected.
#[derive(Clone)]
pub struct BoatConnection {
    pub account: BoatAccount,
    pub environment: String,
    pub image: String,
    /// Present when the account came from Sign in with Boat: what renews
    /// `account`'s token, which then lasts only until `expires_at_ms`.
    /// Absent for a pasted API token, which does not expire.
    pub grant: Option<BoatGrant>,
}

/// What Sign in with Boat left: the refresh token that renews the access
/// token, when that access token stops working, and whose account it is.
/// Boat rotates the refresh token on every renewal, so only the newest one
/// ever works.
#[derive(Clone)]
pub struct BoatGrant {
    pub refresh: Secret,
    /// Wall-clock milliseconds since the Unix epoch.
    pub expires_at_ms: u64,
    /// The Boat login the person signed in as, shown in Settings.
    pub login: String,
}
impl BoatGrant {
    pub fn new(refresh: String, expires_at_ms: u64, login: String) -> Result<Self, Failure> {
        if !token_shaped(&refresh)
            || login.is_empty()
            || login.len() > 256
            || login.chars().any(char::is_control)
        {
            return Err(Failure::InvalidInput);
        }
        Ok(Self {
            refresh: Secret::new(refresh.into_bytes()),
            expires_at_ms,
            login,
        })
    }
    /// Whether the access token is past, or within `margin_ms` of, its end.
    pub fn due(&self, now_ms: u64, margin_ms: u64) -> bool {
        now_ms.saturating_add(margin_ms) >= self.expires_at_ms
    }
}

/// A token Boat could have issued: 1 to 4096 characters, no whitespace.
fn token_shaped(token: &str) -> bool {
    !token.is_empty() && token.chars().count() <= 4096 && !token.chars().any(char::is_whitespace)
}
impl BoatConnection {
    pub fn new(token: String, environment: String, image: String) -> Result<Self, Failure> {
        let name = |value: &str| {
            !value.is_empty()
                && value.len() <= 128
                && value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        };
        if !token_shaped(&token) || !name(&environment) || !name(&image) {
            return Err(Failure::InvalidInput);
        }
        Ok(Self {
            account: BoatAccount {
                token: Secret::new(token.into_bytes()),
            },
            environment,
            image,
            grant: None,
        })
    }
    /// The same connection, renewed by `grant`: its token is an access
    /// token Sign in with Boat issued.
    pub fn with_grant(mut self, grant: BoatGrant) -> Self {
        self.grant = Some(grant);
        self
    }
    /// The spec a new VM is made with: this connection's environment, and
    /// `pinned` (the image this build pins) or else the image saved here.
    pub fn new_vm(&self, pinned: Option<&str>, auto_stop: crate::domain::VmLifetime) -> VmSpec {
        VmSpec {
            image: pinned.unwrap_or(&self.image).to_owned(),
            environment: self.environment.clone(),
            auto_stop,
        }
    }
}

/// The owner's long-lived Claude sign-in for Boat VMs, as `claude setup-token`
/// mints it. Boat gives a VM made from an image none of the owner's own
/// logins, so this is what Claude in one runs with. It reaches a VM as one
/// line of a serve's standard input, so it holds only the token alphabet:
/// nothing that could end that line or be read as anything else.
#[derive(Clone)]
pub struct ClaudeSignIn(Secret);
impl ClaudeSignIn {
    const PREFIX: &'static str = "sk-ant-oat";
    const MAX_LEN: usize = 512;
    pub fn new(token: String) -> Result<Self, Failure> {
        if !token.starts_with(Self::PREFIX)
            || token.len() > Self::MAX_LEN
            || !token
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            return Err(Failure::InvalidInput);
        }
        Ok(Self(Secret::new(token.into_bytes())))
    }
    pub fn as_bytes(&self) -> &[u8] {
        self.0.as_slice()
    }
}
impl std::fmt::Debug for ClaudeSignIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ClaudeSignIn(<redacted>)")
    }
}

/// A saved fact, never a guess reconstructed from a missing provider resource.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Assignment {
    /// Intent is durable before create; a restart with only intent cannot create again.
    Provisioning { thread: String },
    Assigned {
        thread: String,
        vm: String,
        image: String,
        admission: Admitted,
    },
    /// No authority may ever be granted after a recorded admission refusal.
    Refused {
        thread: String,
        vm: String,
        image: String,
        admission: Admitted,
        rejection: AdmissionRejection,
        disposition: RefusalDisposition,
    },
    /// Reader-only old receipt; never upgraded or executed.
    Unverified {
        thread: String,
        vm: String,
        image: String,
        environment: String,
    },
}
/// What a caller can do about a failed opening: the few cases a failure
/// comes down to. Each [`Failure`] is exactly one of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenFailure {
    /// No Boat connection is saved, it was not valid, or its environment
    /// cannot run Nessa's agents: connect Boat again.
    NotConnected,
    /// The vault is locked: unlock it.
    Locked,
    /// Boat, or the gateway's own storage, failed: try again.
    ProviderFailed,
    /// The VM was refused by admission, or is gone, and never will be used:
    /// start the thread again.
    Refused,
    /// A VM may or may not exist or be cleaned up; nothing is created again
    /// on its own.
    Uncertain,
}
impl OpenFailure {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotConnected => "not_connected",
            Self::Locked => "locked",
            Self::ProviderFailed => "provider_failed",
            Self::Refused => "refused",
            Self::Uncertain => "uncertain",
        }
    }
}

impl Failure {
    /// Which of the few cases a caller acts on this failure is.
    pub fn cause(&self) -> OpenFailure {
        match self {
            Self::Locked => OpenFailure::Locked,
            Self::NotConfigured
            | Self::InvalidInput
            | Self::WorkerUnavailable
            | Self::EnvironmentUnavailable => OpenFailure::NotConnected,
            Self::Storage | Self::Provider => OpenFailure::ProviderFailed,
            // A thread with no VM to reopen, or one Boat no longer has, is
            // never fixed by trying again.
            Self::Missing
            | Self::AdmissionRejected(_)
            | Self::RefusedWorkspace { .. }
            | Self::UnverifiedWorkspace { .. } => OpenFailure::Refused,
            // A refusal is only settled once it is saved, recorded, and its
            // VM kept or confirmed gone.
            Self::AdmissionRecovery {
                receipt_failed: false,
                audit_failed: false,
                cleanup: CleanupOutcome::Retained | CleanupOutcome::Confirmed,
                cleanup_audit_failed: false,
                ..
            } => OpenFailure::Refused,
            Self::AdmissionRecovery { .. }
            | Self::ProvisioningUncertain
            | Self::CleanupUncertain
            | Self::ReceiptRecovery { .. } => OpenFailure::Uncertain,
            // What the caller can do is still what the opening's own
            // failure says.
            Self::OpeningUnrecorded(failure) => failure.cause(),
        }
    }
    /// Its kind in a record: never what it carries.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Locked => "locked",
            Self::NotConfigured => "not_configured",
            Self::InvalidInput => "invalid_input",
            Self::Storage => "storage",
            Self::Provider => "provider",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::AdmissionRejected(_) => "admission_rejected",
            Self::RefusedWorkspace { .. } => "refused_workspace",
            Self::UnverifiedWorkspace { .. } => "unverified_workspace",
            Self::AdmissionRecovery { .. } => "admission_recovery",
            Self::WorkerUnavailable => "worker_unavailable",
            Self::ProvisioningUncertain => "provisioning_uncertain",
            Self::Missing => "missing",
            Self::CleanupUncertain => "cleanup_uncertain",
            Self::ReceiptRecovery { .. } => "receipt_recovery",
            Self::OpeningUnrecorded(_) => "opening_unrecorded",
        }
    }
}

impl Assignment {
    pub fn thread(&self) -> &str {
        match self {
            Self::Provisioning { thread }
            | Self::Assigned { thread, .. }
            | Self::Refused { thread, .. }
            | Self::Unverified { thread, .. } => thread,
        }
    }
}

impl Assignment {
    /// Receipt histories never change target or reopen a durably refused VM.
    pub fn validate_history(thread: &str, transitions: &[&Self]) -> Result<(), Failure> {
        let legal = match transitions {
            [Self::Provisioning { .. }] => true,
            [Self::Provisioning { .. }, Self::Assigned { .. } | Self::Refused { .. } | Self::Unverified { .. }] => {
                true
            }
            [Self::Provisioning { .. }, Self::Assigned {
                vm,
                image,
                admission,
                ..
            }, Self::Refused {
                vm: refused_vm,
                image: refused_image,
                admission: refused_admission,
                ..
            }] => vm == refused_vm && image == refused_image && admission == refused_admission,
            _ => false,
        };
        if !legal || transitions.iter().any(|a| a.thread() != thread) {
            return Err(Failure::Storage);
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../../tests/workspaces/assignment_history.rs"]
mod tests;

/// Failed creation owns rollback; an existing workspace's data is retained.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefusalDisposition {
    RollbackNewVm,
    RetainTarget,
}
impl RefusalDisposition {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RollbackNewVm => "rollback_new_vm",
            Self::RetainTarget => "retain_target",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanupOutcome {
    Retained,
    Unconfirmed,
    Confirmed,
}

/// Where a cloud serves one port of a VM at an address of its own, as a
/// client opens a WebSocket there: an `https` host (Boat's
/// `<subdomain>-<port>.on.boat.dev`), or, for a stand-in cloud on this
/// machine, a loopback port. It holds a host and nothing else, so it can
/// never carry a token or a path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicOrigin(Origin);

/// Private, so an origin is only ever made by a checking constructor.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Origin {
    /// Served over TLS at this host (and port, when not 443).
    Secure(String),
    /// Served in the clear on this machine's loopback, at this port.
    Loopback(u16),
}
impl PublicOrigin {
    /// A TLS origin at `authority` (`host` or `host:port`).
    pub fn secure(authority: &str) -> Result<Self, Failure> {
        let plain = !authority.is_empty()
            && authority.len() <= 253 + 6
            && authority
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':'));
        if plain {
            Ok(Self(Origin::Secure(authority.to_owned())))
        } else {
            Err(Failure::InvalidInput)
        }
    }

    /// A stand-in cloud's origin on this machine's loopback, at `port`.
    pub fn loopback(port: u16) -> Result<Self, Failure> {
        if port == 0 {
            return Err(Failure::InvalidInput);
        }
        Ok(Self(Origin::Loopback(port)))
    }

    /// The WebSocket URL a client opens there.
    pub fn websocket_url(&self) -> String {
        match &self.0 {
            Origin::Secure(authority) => format!("wss://{authority}"),
            Origin::Loopback(port) => format!("ws://127.0.0.1:{port}"),
        }
    }
}
