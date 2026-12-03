use crate::host_install::domain::Refusal;

/// Why a `nessa host` command stopped, as its receipt names it. The host's
/// own refusals keep the code `nessa service` gave them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// The ssh connection could not be made or dropped. Run again.
    SshFailed,
    /// ssh would have asked for a password, passphrase, code or host key.
    /// Sign in once with `ssh <name>` in a terminal, then run again.
    NeedsInteractiveAuth,
    /// The host's sshd refuses forwarding to a unix socket.
    ForwardingDisabled,
    /// A call still held the host's flock when the wait ran out. Run again.
    Locked,
    /// Work was running on the gateway; nothing changed.
    Busy,
    /// The new version did not answer; the old one runs as before.
    HealthFailedRolledBack,
    /// The host runs another version than this run put there.
    HealthMismatch,
    /// The host's gateway is not the one this laptop registered.
    WrongGateway,
    /// The host's gateway refused this laptop's credential.
    AuthRefused,
    /// The host is not a system the bundle runs on.
    UnsupportedPlatform,
    /// The host runs a newer version, and no version was named.
    Downgrade,
    /// `update`, `status`, `remove` or `open` named a host never added.
    NotAdded,
    /// The bundle could not be read, downloaded or verified.
    BundleUnavailable,
    /// The laptop's own gateway could not be reached or refused.
    LaptopGateway,
    /// A host answer did not have the shape `nessa service` gives.
    Protocol,
    /// `nessa service` refused for its own reason.
    Host(Refusal),
}

impl Cause {
    pub fn code(self) -> &'static str {
        match self {
            Self::SshFailed => "ssh_failed",
            Self::NeedsInteractiveAuth => "needs_interactive_auth",
            Self::ForwardingDisabled => "forwarding_disabled",
            Self::Locked => "locked",
            Self::Busy => "busy",
            Self::HealthFailedRolledBack => "health_failed_rolled_back",
            Self::HealthMismatch => "health_mismatch",
            Self::WrongGateway => "wrongGateway",
            Self::AuthRefused => "authRefused",
            Self::UnsupportedPlatform => "unsupported_platform",
            Self::Downgrade => "downgrade",
            Self::NotAdded => "not_added",
            Self::BundleUnavailable => "bundle_unavailable",
            Self::LaptopGateway => "laptop_gateway",
            Self::Protocol => "protocol",
            Self::Host(refusal) => refusal.code(),
        }
    }

    /// The host's refusal for a code `nessa service` printed. The ones the
    /// client names itself map to its own cause, so a receipt says `locked`
    /// once, whoever noticed.
    pub fn from_host(code: &str) -> Self {
        match Refusal::from_code(code) {
            Some(Refusal::Locked) => Self::Locked,
            Some(Refusal::Busy) => Self::Busy,
            Some(Refusal::HealthFailedRolledBack) => Self::HealthFailedRolledBack,
            Some(Refusal::WrongGateway) => Self::WrongGateway,
            Some(Refusal::AuthRefused) => Self::AuthRefused,
            Some(Refusal::UnsupportedPlatform) => Self::UnsupportedPlatform,
            Some(refusal) => Self::Host(refusal),
            None => Self::Protocol,
        }
    }

    /// What the person does next.
    pub fn advice(self) -> &'static str {
        match self {
            Self::SshFailed | Self::Locked => "run the command again",
            Self::NeedsInteractiveAuth => {
                "sign in once with `ssh <name>` in a terminal, then run the command again"
            }
            Self::ForwardingDisabled => {
                "allow socket forwarding on the host (AllowStreamLocalForwarding yes in sshd_config)"
            }
            Self::Busy => "wait for the work on the gateway to finish, then run the command again",
            Self::HealthFailedRolledBack => "the old version runs as before; nothing else to do",
            Self::HealthMismatch => "another client changed the host meanwhile; run the command again",
            Self::WrongGateway | Self::AuthRefused => {
                "the host was reinstalled: `nessa host remove <name>`, then `nessa host add <name>`"
            }
            Self::UnsupportedPlatform => "Nessa hosts run on Linux x86_64 with glibc 2.28 or newer",
            Self::Downgrade => "name the older version with --version to go back to it",
            Self::NotAdded => "add the host first with `nessa host add <name>`",
            Self::BundleUnavailable => "check the network, or pass --bundle PATH",
            Self::LaptopGateway => "start Nessa on this computer, then run the command again",
            Self::Protocol | Self::Host(_) => "see the detail",
        }
    }
}
