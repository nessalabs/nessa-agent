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
    ReceiptNotKept,
}

impl Refusal {
    pub const ALL: [Self; 23] = [
        Self::Locked,
        Self::NamespaceInUse,
        Self::InsufficientSpace,
        Self::LingerDisabled,
        Self::NoSystemd,
        Self::UnsupportedPlatform,
        Self::SharedHome,
        Self::DesktopManaged,
        Self::DesktopGatewayNoSocket,
        Self::DigestMismatch,
        Self::HealthFailedRolledBack,
        Self::AuthRefused,
        Self::WrongGateway,
        Self::Busy,
        Self::NotReserved,
        Self::NeedsRepair,
        Self::HealthFailed,
        Self::NotInstalled,
        Self::BadBundle,
        Self::DataUnknown,
        Self::GatewayNotRunning,
        Self::IoFailed,
        Self::ReceiptNotKept,
    ];

    /// The refusal a receipt names, read back on the laptop.
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|refusal| refusal.code() == code)
    }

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
            Self::ReceiptNotKept => "receipt_not_kept",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_reads_back_as_its_refusal() {
        for refusal in Refusal::ALL {
            assert_eq!(Refusal::from_code(refusal.code()), Some(refusal));
        }
        assert_eq!(Refusal::from_code("nothing"), None);
        let codes: std::collections::BTreeSet<_> = Refusal::ALL.iter().map(|r| r.code()).collect();
        assert_eq!(codes.len(), Refusal::ALL.len());
    }
}
