use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Refusal {
    #[serde(rename = "locked")]
    Locked,
    #[serde(rename = "namespace_in_use")]
    NamespaceInUse,
    #[serde(rename = "insufficient_space")]
    InsufficientSpace,
    #[serde(rename = "linger_disabled")]
    LingerDisabled,
    #[serde(rename = "no_systemd")]
    NoSystemd,
    #[serde(rename = "unsupported_platform")]
    UnsupportedPlatform,
    #[serde(rename = "shared_home")]
    SharedHome,
    #[serde(rename = "desktop_managed")]
    DesktopManaged,
    #[serde(rename = "desktop_gateway_no_socket")]
    DesktopGatewayNoSocket,
    #[serde(rename = "digest_mismatch")]
    DigestMismatch,
    #[serde(rename = "health_failed_rolled_back")]
    HealthFailedRolledBack,
    #[serde(rename = "authRefused")]
    AuthRefused,
    #[serde(rename = "wrongGateway")]
    WrongGateway,
    #[serde(rename = "busy")]
    Busy,
    #[serde(rename = "not_reserved")]
    NotReserved,
    #[serde(rename = "needs_repair")]
    NeedsRepair,
    #[serde(rename = "health_failed")]
    HealthFailed,
    #[serde(rename = "not_installed")]
    NotInstalled,
    #[serde(rename = "bad_bundle")]
    BadBundle,
    #[serde(rename = "data_unknown")]
    DataUnknown,
    #[serde(rename = "gateway_not_running")]
    GatewayNotRunning,
    #[serde(rename = "io_failed")]
    IoFailed,
}
