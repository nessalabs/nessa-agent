#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Locked,
    NamespaceInUse,
    InsufficientSpace,
    LingerDisabled,
    NoSystemd,
    UnsupportedPlatform,
    SharedHome,
    DesktopManaged,
    DesktopGatewayNoSocket,
    DigestMismatch,
    HealthFailedRolledBack,
    AuthRefused,
    WrongGateway,
    Busy,
    NotReserved,
    NeedsRepair,
    HealthFailed,
    NotInstalled,
    BadBundle,
    DataUnknown,
    GatewayNotRunning,
    IoFailed,
}

impl Refusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::Locked => "locked",
            Self::NamespaceInUse => "namespace_in_use",
            Self::InsufficientSpace => "insufficient_space",
            Self::LingerDisabled => "linger_disabled",
            Self::NoSystemd => "no_systemd",
            Self::UnsupportedPlatform => "unsupported_platform",
            Self::SharedHome => "shared_home",
            Self::DesktopManaged => "desktop_managed",
            Self::DesktopGatewayNoSocket => "desktop_gateway_no_socket",
            Self::DigestMismatch => "digest_mismatch",
            Self::HealthFailedRolledBack => "health_failed_rolled_back",
            Self::AuthRefused => "authRefused",
            Self::WrongGateway => "wrongGateway",
            Self::Busy => "busy",
            Self::NotReserved => "not_reserved",
            Self::NeedsRepair => "needs_repair",
            Self::HealthFailed => "health_failed",
            Self::NotInstalled => "not_installed",
            Self::BadBundle => "bad_bundle",
            Self::DataUnknown => "data_unknown",
            Self::GatewayNotRunning => "gateway_not_running",
            Self::IoFailed => "io_failed",
        }
    }
}
