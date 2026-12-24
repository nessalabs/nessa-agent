use crate::install::Refusal;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Cause {
    SshFailed,
    NeedsInteractiveAuth,
    ForwardingDisabled,
    Locked,
    Busy,
    HealthFailedRolledBack,
    HealthMismatch,
    WrongGateway,
    AuthRefused,
    UnsupportedPlatform,
    Downgrade,
    NotAdded,
    AlreadyAdded,
    BundleUnavailable,
    LaptopGateway,
    Protocol,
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
            Self::WrongGateway => "wrong_gateway",
            Self::AuthRefused => "authRefused",
            Self::UnsupportedPlatform => "unsupported_platform",
            Self::Downgrade => "downgrade",
            Self::NotAdded => "not_added",
            Self::AlreadyAdded => "already_added",
            Self::BundleUnavailable => "bundle_unavailable",
            Self::LaptopGateway => "laptop_gateway",
            Self::Protocol => "protocol",
            Self::Host(refusal) => refusal.code(),
        }
    }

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
            Self::UnsupportedPlatform => {
                "Nessa hosts run on Linux x86_64 or aarch64 with a glibc at least as new as the bundle names"
            }
            Self::Downgrade => "name the older version with --version to go back to it",
            Self::NotAdded => "add the host first with `nessa host add <name>`",
            Self::AlreadyAdded => "this host is already added under the name in the detail; use that name",
            Self::BundleUnavailable => "check the network, or pass --bundle PATH",
            Self::LaptopGateway => "start Nessa on this computer, then run the command again",
            Self::Protocol | Self::Host(_) => "see the detail",
        }
    }
}
