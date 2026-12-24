//! File loading belongs to composition; consumers receive typed settings.
use super::agent::AgentsConfig;
use crate::{
    core::RunError,
    limits::ThreadLimits,
    product::{ConfiguredLimits, OperationalLimits, SessionSettings},
};
use nessa_auth::{adapters::local::LocalStoreConfig, domain::pairing::OwnerPhoneRequest};
use nessa_conversation_stores::infrastructure::BoatRuntimeConfig;
use nessa_device_pairing::tunnel::application::{TunnelMode, DEFAULT_TUNNEL_INGRESS};
pub(super) use nessa_protocol::relay::RelayAddress;
use nessa_protocol::tunnel::TunnelAddress;
use serde::{de::IgnoredAny, Deserialize};
use std::{
    io::Read,
    net::{IpAddr, SocketAddr},
    path::Path,
    time::Duration,
};

/// A host a phone can open TCP to. Unspecified, loopback, multicast, the
/// IPv4 this-network block `0.0.0.0/8`, the IPv4 limited broadcast, and an
/// IPv6 link-local address are not that host.
pub(super) fn routable_advertised_host(address: IpAddr) -> bool {
    // Validate the host through Auth's endpoint owner. Port 1 is only a
    // nonzero placeholder: the configured port may intentionally be zero.
    !address.to_canonical().is_loopback()
        && OwnerPhoneRequest::validate_endpoint(SocketAddr::new(address, 1)).is_ok()
}

/// The most bytes `config.json` may have: what startup reads and what a
/// change to the stored MCP servers may write (`mcp_servers::settings`).
pub(super) const MAX_CONFIG_BYTES: usize = 65_536;

#[derive(Default, Debug, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct RuntimeConfig {
    /// Private endpoint/MAC seeds selected by the existing credentials.issue principal.
    pub webhooks: Vec<super::webhooks::WebhookConfig>,
    pub registry: LocalStoreConfig,
    /// Ordinary parent turn Stop policy for this namespace.
    pub subagents: SubagentsConfig,
    pub session: SessionConfig,
    /// Tier-3 admission and the cold-read budget. Absent keeps the defaults.
    pub limits: LimitsConfig,
    pub agents: Option<AgentsConfig>,
    /// Ordinary VM lifetime defaults and channel overrides, never credentials.
    pub boat: BoatRuntimeConfig,
    /// Native device pairing; absent, `null` or `"enabled": false` keeps it
    /// off (design rows S1, S2). Settings › Linked devices writes it
    /// (`native_linking`).
    #[serde(deserialize_with = "native_section")]
    pub native: Option<NativeConfig>,
    /// Which telemetry sinks are on; absent, all off (`telemetry.rs`).
    pub telemetry: super::telemetry::TelemetryConfig,
    /// Retired by ADR 1417: every gateway runs only its own agents, so
    /// `sshHosts`, `defaultEnvironment`, `envServe`, `environmentTools` and
    /// `pool` name nothing this build uses. A file an older build wrote is
    /// still read, and what they say is ignored.
    #[serde(rename = "sshHosts")]
    pub(crate) _ssh_hosts: IgnoredAny,
    #[serde(rename = "defaultEnvironment")]
    pub(crate) _default_environment: IgnoredAny,
    #[serde(rename = "envServe")]
    pub(crate) _env_serve: IgnoredAny,
    #[serde(rename = "environmentTools")]
    pub(crate) _environment_tools: IgnoredAny,
    #[serde(rename = "pool")]
    pub(crate) _pool: IgnoredAny,
}

/// Namespace configuration; absence preserves recursive child Stop.
#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct SubagentsConfig {
    pub stop_children_on_parent_stop: bool,
    /// How many threads one agent may have at work at once before
    /// `create_thread` answers `thread_limit_reached`. 0, the default,
    /// bounds none. Only here: no settings view shows it.
    pub max_live_threads: u64,
    pub max_machines: u64,
    pub machine_idle_seconds: u64,
}
impl Default for SubagentsConfig {
    fn default() -> Self {
        let limits = ThreadLimits::default();
        Self {
            stop_children_on_parent_stop: true,
            max_live_threads: 0,
            max_machines: limits.machines as u64,
            machine_idle_seconds: limits.machine_idle.as_secs(),
        }
    }
}
impl SubagentsConfig {
    /// The bound on one agent's threads at work, `None` for none.
    pub fn live_threads(&self) -> Option<usize> {
        usize::try_from(self.max_live_threads)
            .ok()
            .filter(|limit| *limit > 0)
    }

    pub fn limits(&self) -> ThreadLimits {
        ThreadLimits {
            live: self.live_threads(),
            machines: usize::try_from(self.max_machines).unwrap_or(usize::MAX),
            machine_idle: Duration::from_secs(self.machine_idle_seconds),
        }
    }
}

/// Where the native enrollment listener binds. The address is numeric: serde's
/// standard `SocketAddr` parser, so no hostname is ever looked up.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct NativeConfig {
    pub listen_address: SocketAddr,
    #[serde(default)]
    pub record_carrier: Option<bool>,
    #[serde(default)]
    pub desktop_live_record: bool,
    /// A relay to serve through as well (issue #266): readers that cannot
    /// reach the listen address reach this gateway through it. Absent, the
    /// gateway serves only directly.
    #[serde(default)]
    pub relay: Option<RelayAddress>,
    /// Host a wildcard listen address is published as. The bound port is the
    /// listener's. Absent, a wildcard listener is not disclosed.
    #[serde(default)]
    pub advertised_address: Option<IpAddr>,
    /// The web tunnel (`docs/design/auth/tunnel.md`): absent, `null` or
    /// `"enabled": false` keeps it off. Settings writes it
    /// (`pairings.setTunnel`).
    #[serde(default, deserialize_with = "tunnel_section")]
    #[cfg_attr(not(unix), allow(dead_code))] // served by the Unix composition only
    pub tunnel: Option<TunnelConfig>,
}

/// The web tunnel as `config.json` names it. A named tunnel's token is not
/// here: it is a private file beside the gateway's state
/// (`tunnel::infrastructure::files`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct TunnelConfig {
    /// The loopback address the provider forwards to.
    pub ingress: SocketAddr,
    pub mode: TunnelMode,
    /// A named tunnel's public address; required for one.
    pub hostname: Option<TunnelAddress>,
}

/// `native.tunnel` as written: [`TunnelConfig`]'s fields, the provider
/// (only `cloudflare` so far) and `enabled`. False keeps the rest, so on
/// again finds it; absent is on. Off reads as no section.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TunnelSection {
    #[serde(default = "on")]
    pub enabled: bool,
    /// Only `cloudflare` parses; anything else is refused at startup.
    #[serde(default)]
    #[allow(dead_code)]
    pub provider: TunnelProviderName,
    #[serde(default)]
    pub mode: TunnelModeName,
    #[serde(default)]
    pub hostname: Option<TunnelAddress>,
    #[serde(default)]
    pub ingress: Option<SocketAddr>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum TunnelProviderName {
    #[default]
    Cloudflare,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum TunnelModeName {
    #[default]
    Quick,
    Named,
}

impl From<TunnelModeName> for TunnelMode {
    fn from(mode: TunnelModeName) -> Self {
        match mode {
            TunnelModeName::Quick => TunnelMode::Quick,
            TunnelModeName::Named => TunnelMode::Named,
        }
    }
}

impl TunnelSection {
    /// The setting it names, when on. The ingress must be loopback: it
    /// forwards whatever reaches it into the native listener, so only this
    /// machine's tunnel program may reach it. A named tunnel needs its
    /// hostname.
    pub(super) fn config(self) -> Result<Option<TunnelConfig>, &'static str> {
        let ingress = self.ingress.unwrap_or(DEFAULT_TUNNEL_INGRESS);
        if !ingress.ip().is_loopback() {
            return Err("native.tunnel.ingress must be a loopback address");
        }
        let mode = TunnelMode::from(self.mode);
        if mode == TunnelMode::Named && self.hostname.is_none() {
            return Err("a named native.tunnel needs a hostname");
        }
        Ok(self.enabled.then_some(TunnelConfig {
            ingress,
            mode,
            hostname: self.hostname,
        }))
    }
}

fn on() -> bool {
    true
}

fn tunnel_section<'de, D>(deserializer: D) -> Result<Option<TunnelConfig>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    match Option::<TunnelSection>::deserialize(deserializer)? {
        Some(section) => section.config().map_err(serde::de::Error::custom),
        None => Ok(None),
    }
}

fn record_carrier_override<'de, D>(deserializer: D) -> Result<Option<bool>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    bool::deserialize(deserializer).map(Some)
}

/// `native` as written: [`NativeConfig`]'s fields and `enabled`. False keeps
/// native pairing off while keeping the addresses, so turning it back on from
/// Settings finds them again; absent is on. Off reads as no section.
fn native_section<'de, D>(deserializer: D) -> Result<Option<NativeConfig>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields, rename_all = "camelCase")]
    struct Section {
        #[serde(default = "on")]
        enabled: bool,
        listen_address: SocketAddr,
        #[serde(default, deserialize_with = "record_carrier_override")]
        record_carrier: Option<bool>,
        #[serde(default = "on")]
        desktop_live_record: bool,
        #[serde(default)]
        relay: Option<RelayAddress>,
        #[serde(default)]
        advertised_address: Option<IpAddr>,
        #[serde(default, deserialize_with = "tunnel_section")]
        tunnel: Option<TunnelConfig>,
    }
    Ok(Option::<Section>::deserialize(deserializer)?
        .filter(|section| section.enabled)
        .map(|section| NativeConfig {
            listen_address: section.listen_address,
            record_carrier: section.record_carrier,
            desktop_live_record: section.desktop_live_record,
            relay: section.relay,
            advertised_address: section.advertised_address,
            tunnel: section.tunnel,
        }))
}

/// Where native pairing listens when Settings turns it on and `config.json`
/// names no address yet: every interface, so a phone on the local network
/// can reach it (and find it by its announcement). The listener admits only
/// TLS with a pairing code or a paired key.
#[cfg(unix)]
pub(super) const DEFAULT_NATIVE_LISTEN: SocketAddr =
    SocketAddr::new(IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED), 47650);

/// The address Settings named before it listened on the network. Only this
/// machine could reach it, so turning linking on replaces it with
/// [`DEFAULT_NATIVE_LISTEN`]; any other saved address is the person's own.
#[cfg(unix)]
pub(super) const SUPERSEDED_NATIVE_LISTEN: SocketAddr =
    SocketAddr::new(IpAddr::V4(std::net::Ipv4Addr::LOCALHOST), 47650);

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct SessionConfig {
    handshake_timeout_ms: u64,
    write_timeout_ms: u64,
    current_state_interval_ms: u64,
}
/// Counts and the cold-read budget. Omitted fields stay the value object's defaults.
#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct LimitsConfig {
    requests: u64,
    controls: u64,
    record_reads: u64,
    upload_begins: u64,
    deletions: u64,
    ordinary_slots: u64,
    control_slots: u64,
    app_calls_per_socket: u64,
    live_conversations: u64,
    agent_idle_seconds: u64,
    organization_leases: u64,
    organization_commands: u64,
    read_work_budget_ms: u64,
}

impl Default for LimitsConfig {
    fn default() -> Self {
        let limits = OperationalLimits::default();
        Self {
            requests: limits.requests() as u64,
            controls: limits.controls() as u64,
            record_reads: limits.record_reads() as u64,
            upload_begins: limits.upload_begins() as u64,
            deletions: limits.deletions() as u64,
            ordinary_slots: limits.ordinary_slots() as u64,
            control_slots: limits.control_slots() as u64,
            app_calls_per_socket: limits.app_calls_per_socket() as u64,
            live_conversations: limits.live_conversations() as u64,
            agent_idle_seconds: limits.agent_idle().map_or(0, |idle| idle.as_secs()),
            organization_leases: limits.organization_leases().unwrap_or(0) as u64,
            organization_commands: limits.organization_commands().unwrap_or(0) as u64,
            read_work_budget_ms: u64::try_from(limits.read_work_budget().as_millis())
                .unwrap_or(u64::MAX),
        }
    }
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            handshake_timeout_ms: 10_000,
            write_timeout_ms: 5_000,
            current_state_interval_ms: 1_000,
        }
    }
}
impl RuntimeConfig {
    pub(super) async fn load_for_desktop(auth_directory: &Path) -> Result<Self, RunError> {
        #[cfg(unix)]
        remove_catalog_key(
            auth_directory
                .parent()
                .ok_or_else(|| invalid("invalid data directory"))?,
        )
        .await?;
        Self::load(auth_directory)
    }

    /// Optional config.json beside auth/, scoped to the same stage and instance.
    /// Invalid existing files fail startup; only a missing file selects defaults.
    pub fn load(auth_directory: &Path) -> Result<Self, RunError> {
        let path = config_path(
            auth_directory
                .parent()
                .ok_or_else(|| invalid("invalid data directory"))?,
        );
        match std::fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() => {}
            Ok(_) => return Err(refused("config.json must be a regular file")),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default())
            }
            Err(error) => return Err(invalid(error)),
        }
        let file = nessa_local_storage::open(&path, nessa_local_storage::OpenMode::ReadNonblocking)
            .map_err(invalid)?;
        let mut bytes = Vec::new();
        file.take(MAX_CONFIG_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(invalid)?;
        if bytes.len() > MAX_CONFIG_BYTES {
            return Err(refused("config.json exceeds 64 KiB"));
        }
        Self::parse(&bytes)
    }

    pub(super) fn parse(bytes: &[u8]) -> Result<Self, RunError> {
        let config: Self = serde_json::from_slice(bytes).map_err(|error| {
            if names_catalog_key(bytes) {
                refused("config.json names agents.catalog, which is no longer read: delete the \"catalog\" key from \"agents\"; the gateway's catalog is compiled in and changed through catalog/override.json")
            } else {
                refused(error)
            }
        })?;
        config.registry.validate().map_err(refused)?;
        config.session()?;
        config.limits()?;
        config.advertised_address()?;
        Ok(config)
    }

    /// A wildcard listener publishes `advertisedAddress` on the configured
    /// port. The address is configuration, not a route-table probe: it has to
    /// be a routable host of the listen family, and it applies only to a wildcard.
    fn advertised_address(&self) -> Result<(), RunError> {
        let Some(native) = &self.native else {
            return Ok(());
        };
        let Some(address) = native.advertised_address else {
            return Ok(());
        };
        if native.listen_address.ip().is_unspecified()
            && routable_advertised_host(address)
            && address.is_ipv4() == native.listen_address.is_ipv4()
        {
            return Ok(());
        }
        Err(refused(
            "native.advertisedAddress must be a routable address of the wildcard listen family",
        ))
    }

    pub fn session(&self) -> Result<SessionSettings, RunError> {
        // The settings type owns what a usable deadline is, so a configuration
        // file and an embedding caller are rejected by the same rule.
        SessionSettings::new(
            Duration::from_millis(self.session.handshake_timeout_ms),
            Duration::from_millis(self.session.write_timeout_ms),
            Duration::from_millis(self.session.current_state_interval_ms),
        )
        .map_err(refused)
    }

    pub fn limits(&self) -> Result<OperationalLimits, RunError> {
        // The value object owns what a usable count and budget are, so a
        // configuration file and an embedding caller are rejected by the same rule.
        OperationalLimits::configured(ConfiguredLimits {
            requests: self.limits.requests,
            controls: self.limits.controls,
            record_reads: self.limits.record_reads,
            upload_begins: self.limits.upload_begins,
            deletions: self.limits.deletions,
            ordinary_slots: self.limits.ordinary_slots,
            control_slots: self.limits.control_slots,
            app_calls_per_socket: self.limits.app_calls_per_socket,
            live_conversations: self.limits.live_conversations,
            agent_idle_seconds: self.limits.agent_idle_seconds,
            organization_leases: self.limits.organization_leases,
            organization_commands: self.limits.organization_commands,
            read_work_budget: Duration::from_millis(self.limits.read_work_budget_ms),
        })
        .map_err(refused)
    }
}
/// Where the namespace at `namespace` keeps `config.json`.
pub(super) fn config_path(namespace: &Path) -> std::path::PathBuf {
    namespace.join("config.json")
}

fn names_catalog_key(bytes: &[u8]) -> bool {
    serde_json::from_slice::<serde_json::Value>(bytes)
        .ok()
        .and_then(|document| document.get("agents")?.as_object().cloned())
        .is_some_and(|agents| agents.contains_key("catalog"))
}

#[cfg(unix)]
fn without_catalog_key(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut document: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    if let Some(agents) = document
        .get_mut("agents")
        .and_then(serde_json::Value::as_object_mut)
    {
        agents.remove("catalog");
    }
    serde_json::to_vec(&document).ok()
}

#[cfg(unix)]
pub(super) async fn remove_catalog_key(namespace: &Path) -> Result<(), RunError> {
    use crate::mcp_servers::application::StoreError;
    use crate::mcp_servers::infrastructure::{ConfigCheck, ConfigJson};
    use nessa_conversation_local::mcp_servers::OsConfigFiles;
    let config = ConfigJson::new(
        std::sync::Arc::new(OsConfigFiles::new(config_path(namespace))),
        ConfigCheck {
            limit: MAX_CONFIG_BYTES,
            parses: Box::new(|bytes| {
                without_catalog_key(bytes).is_some_and(|bytes| RuntimeConfig::parse(&bytes).is_ok())
            }),
        },
        std::sync::Arc::new(nessa_sdk::clock::RuntimeClock::new()),
    );
    let failed = |error| invalid(format!("config.json: {error:?}"));
    let _lock = config.lock().await.map_err(failed)?;
    let mut document = match config.document() {
        Ok(document) => document,
        Err(StoreError::ConfigInvalid) => return Ok(()),
        Err(error) => return Err(failed(error)),
    };
    let Some(agents) = document
        .get_mut("agents")
        .and_then(serde_json::Value::as_object_mut)
    else {
        return Ok(());
    };
    if agents.remove("catalog").is_none() {
        return Ok(());
    }
    config.publish(document).map_err(failed)?;
    Ok(())
}

/// `config.json` could not be read: the file system can change before the next
/// start, so this stays a retried setup failure.
fn invalid(error: impl std::fmt::Display) -> RunError {
    RunError::Authentication(format!("invalid runtime config: {error}"))
}
/// `config.json` was read and its contents refused. Reading the same file
/// again refuses it the same way (design row S2).
fn refused(error: impl std::fmt::Display) -> RunError {
    RunError::RuntimeConfig(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::product::InvalidSessionSettings;
    #[test]
    fn config_loading_accepts_only_private_regular_files() {
        use std::io::Write;
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("namespace");
        nessa_local_storage::create_directory(&directory).unwrap();
        let auth = directory.join("auth");
        assert!(RuntimeConfig::load(&auth).is_ok());
        let path = directory.join("config.json");
        nessa_local_storage::open(&path, nessa_local_storage::OpenMode::CreateNew)
            .unwrap()
            .write_all(br#"{"session":{"handshakeTimeoutMs":1000}}"#)
            .unwrap();
        assert_eq!(
            RuntimeConfig::load(&auth)
                .unwrap()
                .session()
                .unwrap()
                .handshake_timeout(),
            Duration::from_secs(1)
        );
        std::fs::hard_link(&path, directory.join("alias.json")).unwrap();
        assert!(RuntimeConfig::load(&auth).is_err());
        std::fs::remove_file(directory.join("alias.json")).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::{symlink, PermissionsExt};
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
            assert!(RuntimeConfig::load(&auth).is_err());
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
            let target = directory.join("target.json");
            std::fs::rename(&path, &target).unwrap();
            symlink(&target, &path).unwrap();
            assert!(RuntimeConfig::load(&auth).is_err());
            std::fs::remove_file(target).unwrap();
            assert!(RuntimeConfig::load(&auth).is_err());
        }
    }

    #[test]
    fn spec_catalog_013_catalog_key_refused() {
        let refused = RuntimeConfig::parse(br#"{"agents":{"catalog":"/m.json","workspace":"/w"}}"#)
            .unwrap_err()
            .to_string();
        assert!(refused.contains("agents.catalog"), "{refused}");
        assert!(refused.contains("delete the \"catalog\" key"), "{refused}");
        RuntimeConfig::parse(br#"{"agents":{"workspace":"/w"}}"#).unwrap();
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn spec_catalog_013_a_desktop_start_refuses_a_bad_config_and_leaves_it_untouched() {
        use std::io::Write;
        let root = tempfile::tempdir().unwrap();
        let namespace = root.path().join("namespace");
        nessa_local_storage::create_directory(&namespace).unwrap();
        let path = config_path(&namespace);
        let bad = br#"{"agents":{"catalog":"/m.json","workspace":5}}"#;
        nessa_local_storage::open(&path, nessa_local_storage::OpenMode::CreateNew)
            .unwrap()
            .write_all(bad)
            .unwrap();
        let refusal = RuntimeConfig::load_for_desktop(&namespace.join("auth"))
            .await
            .unwrap_err();
        assert!(matches!(refusal, RunError::RuntimeConfig(_)), "{refusal:?}");
        assert_eq!(std::fs::read(&path).unwrap(), bad);
        std::fs::remove_file(&path).unwrap();
        nessa_local_storage::open(&path, nessa_local_storage::OpenMode::CreateNew)
            .unwrap()
            .write_all(br#"{"agents":{"catalog":"/m.json","workspace":"/w"}}"#)
            .unwrap();
        RuntimeConfig::load_for_desktop(&namespace.join("auth"))
            .await
            .unwrap();
        let document: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(document, serde_json::json!({"agents": {"workspace": "/w"}}));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn spec_catalog_013_desktop_removes_catalog_key() {
        use std::io::Write;
        let root = tempfile::tempdir().unwrap();
        let namespace = root.path().join("namespace");
        nessa_local_storage::create_directory(&namespace).unwrap();
        remove_catalog_key(&namespace).await.unwrap();
        let path = config_path(&namespace);
        assert!(!path.exists());
        let kept =
            br#"{"session":{"writeTimeoutMs":75},"agents":{"workspace":"/w","mcpServers":[]}}"#;
        nessa_local_storage::open(&path, nessa_local_storage::OpenMode::CreateNew)
            .unwrap()
            .write_all(kept)
            .unwrap();
        remove_catalog_key(&namespace).await.unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), kept);
        std::fs::remove_file(&path).unwrap();
        nessa_local_storage::open(&path, nessa_local_storage::OpenMode::CreateNew)
            .unwrap()
            .write_all(
                br#"{"session":{"writeTimeoutMs":75},"agents":{"catalog":"/m.json","workspace":"/w","mcpServers":[]}}"#,
            )
            .unwrap();
        remove_catalog_key(&namespace).await.unwrap();
        let document: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(
            document,
            serde_json::json!({
                "session": {"writeTimeoutMs": 75},
                "agents": {"workspace": "/w", "mcpServers": []}
            })
        );
        RuntimeConfig::load(&namespace.join("auth")).unwrap();
    }

    #[test]
    fn partial_settings_override_only_their_scope() {
        let a = RuntimeConfig::parse(br#"{"registry":{"maxCredentials":2000,"maxRegistryBytes":16777216},"session":{"writeTimeoutMs":75}}"#).unwrap();
        let b = RuntimeConfig::parse(b"{}").unwrap();
        assert_eq!(a.registry.max_credentials, 2000);
        assert_eq!(a.registry.max_registry_bytes, 16777216);
        assert_eq!(a.registry.max_receipts, 2000);
        assert_eq!(
            a.session().unwrap().write_timeout(),
            Duration::from_millis(75)
        );
        assert_eq!(b.registry.max_credentials, 1000);
        assert_eq!(b.registry.max_registry_bytes, 8388608);
        assert_eq!(b.session().unwrap().write_timeout(), Duration::from_secs(5));
        let narrowed = RuntimeConfig::parse(br#"{"limits":{"requests":2}}"#).unwrap();
        assert_eq!(narrowed.limits().unwrap().requests(), 2);
        assert_eq!(
            narrowed.limits().unwrap().controls(),
            OperationalLimits::default().controls()
        );
    }
    #[test]
    fn the_tunnel_section_is_off_unless_turned_on_and_its_ingress_stays_on_loopback() {
        let native = |tunnel: &str| {
            RuntimeConfig::parse(
                format!(r#"{{"native":{{"listenAddress":"0.0.0.0:47650","tunnel":{tunnel}}}}}"#)
                    .as_bytes(),
            )
            .map(|config| config.native.unwrap().tunnel)
        };
        assert_eq!(native("null").unwrap(), None);
        assert_eq!(native(r#"{"enabled":false,"mode":"quick"}"#).unwrap(), None);
        assert_eq!(
            native("{}").unwrap(),
            Some(TunnelConfig {
                ingress: DEFAULT_TUNNEL_INGRESS,
                mode: TunnelMode::Quick,
                hostname: None
            })
        );
        let named = native(
            r#"{"provider":"cloudflare","mode":"named","hostname":"https://g.example.com","ingress":"127.0.0.1:9"}"#,
        )
        .unwrap()
        .unwrap();
        assert_eq!(named.mode, TunnelMode::Named);
        assert_eq!(named.ingress, "127.0.0.1:9".parse().unwrap());
        for refused in [
            r#"{"ingress":"0.0.0.0:47651"}"#,
            r#"{"mode":"named"}"#,
            r#"{"provider":"ngrok"}"#,
            r#"{"hostname":"http://g.example.com"}"#,
            r#"{"hostname":"https://g.example.com/path"}"#,
            r#"{"token":"never here"}"#,
        ] {
            assert!(native(refused).is_err(), "{refused}");
        }
    }

    /// Design row S2: refused contents are a configuration failure that a
    /// restart cannot fix, whichever section they are in.
    #[test]
    fn refused_runtime_configuration_is_not_worth_restarting_for() {
        for bytes in [
            br#"{"native":{"listenAddress":"localhost:47650"}}"#.as_slice(),
            br#"{"native":{"listenAddress":"127.0.0.1"}}"#,
            br#"{"native":{"listenAddress":"127.0.0.1:1","tls":true}}"#,
            br#"{"session":{"writeTimeoutMs":0}}"#,
            br#"{"limits":{"requests":0}}"#,
            br#"{"limits":{"appCallsPerSocket":1}}"#,
            br#"{"limits":{"readWorkBudgetMs":0}}"#,
            br#"{"limits":{"unknown":1}}"#,
            b"not json",
        ] {
            assert!(matches!(
                RuntimeConfig::parse(bytes),
                Err(RunError::RuntimeConfig(_))
            ));
        }
    }

    #[test]
    fn invalid_settings_are_never_silently_defaulted() {
        for bytes in [
            br#"{"registry":{"maxCredentials":0}}"#.as_slice(),
            br#"{"registry":{"maxRegistryBytes":18446744073709551615}}"#,
            br#"{"session":{"writeTimeoutMs":0}}"#,
            br#"{"session":{"writeTimeoutMs":-1}}"#,
            br#"{"session":{"writeTimoutMs":3}}"#,
            br#"{"unknown":true}"#,
            br#"{"limits":{"requests":0}}"#,
            br#"{"limits":{"appCallsPerSocket":1}}"#,
            b"not json",
        ] {
            assert!(RuntimeConfig::parse(bytes).is_err());
        }
    }
    #[test]
    fn native_record_carrier_defaults_to_desktop_peers_and_can_be_disabled() {
        let omitted = RuntimeConfig::parse(br#"{"native":{"listenAddress":"127.0.0.1:47650"}}"#)
            .unwrap()
            .native
            .unwrap();
        assert_eq!(omitted.record_carrier, None);
        assert!(omitted.desktop_live_record);
        let desktop = RuntimeConfig::parse(
            br#"{"native":{"listenAddress":"127.0.0.1:47650","desktopLiveRecord":true}}"#,
        )
        .unwrap()
        .native
        .unwrap();
        assert!(desktop.desktop_live_record);
        assert_eq!(desktop.record_carrier, None);
        for value in [false, true] {
            let enabled = format!(
                r#"{{"native":{{"listenAddress":"127.0.0.1:47650","recordCarrier":{value},"desktopLiveRecord":{value}}}}}"#
            );
            let config = RuntimeConfig::parse(enabled.as_bytes())
                .unwrap()
                .native
                .unwrap();
            assert_eq!(config.record_carrier, Some(value));
            assert_eq!(config.desktop_live_record, value);
        }
        assert!(RuntimeConfig::parse(
            br#"{"native":{"enabled":false,"listenAddress":"127.0.0.1:47650","recordCarrier":true}}"#
        ).unwrap().native.is_none());
        for value in [r#""true""#, "null"] {
            let config = format!(
                r#"{{"native":{{"listenAddress":"127.0.0.1:47650","recordCarrier":{value}}}}}"#
            );
            assert!(RuntimeConfig::parse(config.as_bytes()).is_err());
        }
    }

    /// A relay is optional, may be named by host or address, and anything
    /// that is not `host:port` within 255 bytes refuses startup.
    #[test]
    fn native_relay_is_host_and_port() {
        let relay = |bytes: &[u8]| {
            RuntimeConfig::parse(bytes).map(|config| {
                config
                    .native
                    .unwrap()
                    .relay
                    .map(|relay| relay.as_str().to_owned())
            })
        };
        assert_eq!(
            relay(br#"{"native":{"listenAddress":"127.0.0.1:1"}}"#).unwrap(),
            None
        );
        assert_eq!(
            relay(br#"{"native":{"listenAddress":"127.0.0.1:1","relay":null}}"#).unwrap(),
            None
        );
        for address in [
            "relay.example:443",
            "203.0.113.7:47651",
            "[2001:db8::1]:47651",
            "localhost:1",
        ] {
            let bytes =
                format!(r#"{{"native":{{"listenAddress":"127.0.0.1:1","relay":"{address}"}}}}"#);
            assert_eq!(relay(bytes.as_bytes()).unwrap().as_deref(), Some(address));
        }
        let long = format!("{}:1", "a".repeat(254));
        for address in [
            "",
            "relay.example",
            "relay.example:",
            ":443",
            "relay.example:0",
            "relay.example:65536",
            "relay example:443",
            "2001:db8::1:443",
            "[relay.example]:443",
            long.as_str(),
        ] {
            let bytes =
                format!(r#"{{"native":{{"listenAddress":"127.0.0.1:1","relay":"{address}"}}}}"#);
            assert!(relay(bytes.as_bytes()).is_err(), "{address:?} is refused");
        }
        assert!(relay(br#"{"native":{"listenAddress":"127.0.0.1:1","relay":443}}"#).is_err());
    }

    #[test]
    fn advertised_address_is_a_routable_host_for_a_wildcard_listen() {
        let address = |bytes: &[u8]| {
            RuntimeConfig::parse(bytes).map(|config| config.native.unwrap().advertised_address)
        };
        assert_eq!(
            address(
                br#"{"native":{"listenAddress":"0.0.0.0:47650","advertisedAddress":"192.0.2.10"}}"#
            )
            .unwrap(),
            Some("192.0.2.10".parse().unwrap())
        );
        assert_eq!(
            address(
                br#"{"native":{"listenAddress":"[::]:47650","advertisedAddress":"2001:db8::1"}}"#
            )
            .unwrap(),
            Some("2001:db8::1".parse().unwrap())
        );
        assert_eq!(
            address(br#"{"native":{"listenAddress":"127.0.0.1:47650"}}"#).unwrap(),
            None
        );
        for bytes in [
            br#"{"native":{"listenAddress":"127.0.0.1:47650","advertisedAddress":"192.0.2.10"}}"#
                .as_slice(),
            br#"{"native":{"listenAddress":"0.0.0.0:47650","advertisedAddress":"127.0.0.1"}}"#,
            br#"{"native":{"listenAddress":"0.0.0.0:47650","advertisedAddress":"0.0.0.0"}}"#,
            br#"{"native":{"listenAddress":"0.0.0.0:47650","advertisedAddress":"224.0.0.1"}}"#,
            br#"{"native":{"listenAddress":"0.0.0.0:47650","advertisedAddress":"2001:db8::1"}}"#,
            br#"{"native":{"listenAddress":"[::]:47650","advertisedAddress":"fe80::1"}}"#,
            br#"{"native":{"listenAddress":"[::]:47650","advertisedAddress":"::ffff:127.0.0.1"}}"#,
            br#"{"native":{"listenAddress":"0.0.0.0:47650","advertisedAddress":"0.0.0.1"}}"#,
            br#"{"native":{"listenAddress":"0.0.0.0:47650","advertisedAddress":"255.255.255.255"}}"#,
            br#"{"native":{"listenAddress":"0.0.0.0:47650","advertisedAddress":"not-an-address"}}"#,
        ] {
            assert!(
                address(bytes).is_err(),
                "{}",
                String::from_utf8_lossy(bytes)
            );
        }
    }
    /// Design rows S1 and S2: native pairing is off unless named, and a
    /// malformed native section refuses startup before anything is opened.
    #[test]
    fn native_config_refuses_before_effect() {
        assert!(RuntimeConfig::parse(b"{}").unwrap().native.is_none());
        assert!(RuntimeConfig::parse(br#"{"native":null}"#)
            .unwrap()
            .native
            .is_none());
        // Off keeps its addresses in the file, and is no section to startup.
        assert!(RuntimeConfig::parse(
            br#"{"native":{"enabled":false,"listenAddress":"127.0.0.1:47650"}}"#
        )
        .unwrap()
        .native
        .is_none());
        assert!(RuntimeConfig::parse(
            br#"{"native":{"enabled":true,"listenAddress":"127.0.0.1:47650"}}"#
        )
        .unwrap()
        .native
        .is_some());
        for (bytes, address) in [
            (
                br#"{"native":{"listenAddress":"127.0.0.1:47650"}}"#.as_slice(),
                "127.0.0.1:47650",
            ),
            (br#"{"native":{"listenAddress":"[::1]:0"}}"#, "[::1]:0"),
            (
                br#"{"native":{"listenAddress":"0.0.0.0:47650"}}"#,
                "0.0.0.0:47650",
            ),
        ] {
            assert_eq!(
                RuntimeConfig::parse(bytes)
                    .unwrap()
                    .native
                    .unwrap()
                    .listen_address,
                address.parse::<SocketAddr>().unwrap()
            );
        }
        for bytes in [
            br#"{"native":{"listenAddress":"localhost:47650"}}"#.as_slice(),
            br#"{"native":{"listenAddress":"127.0.0.1"}}"#,
            br#"{"native":{"listenAddress":""}}"#,
            br#"{"native":{"listenAddress":47650}}"#,
            br#"{"native":{}}"#,
            br#"{"native":{"listenAddress":"127.0.0.1:1","tls":true}}"#,
            br#"{"native":"127.0.0.1:47650"}"#,
            // An off section still has to parse: turning it on must not
            // surface one that never did.
            br#"{"native":{"enabled":false}}"#,
            br#"{"native":{"enabled":false,"listenAddress":"localhost:1"}}"#,
            br#"{"native":{"enabled":"no","listenAddress":"127.0.0.1:1"}}"#,
        ] {
            assert!(
                RuntimeConfig::parse(bytes).is_err(),
                "{}",
                String::from_utf8_lossy(bytes)
            );
        }
    }

    #[test]
    fn a_zero_polling_interval_is_rejected_by_both_entry_paths() {
        // The file path and a caller constructing settings directly now fail on
        // the same rule, rather than one of them reaching `tokio::time::interval`.
        assert!(RuntimeConfig::parse(br#"{"session":{"currentStateIntervalMs":0}}"#).is_err());
        assert_eq!(
            SessionSettings::new(
                Duration::from_secs(10),
                Duration::from_secs(5),
                Duration::ZERO,
            )
            .unwrap_err(),
            InvalidSessionSettings::CurrentStateInterval
        );
        assert_eq!(
            RuntimeConfig::parse(br#"{"session":{"currentStateIntervalMs":250}}"#)
                .unwrap()
                .session()
                .unwrap()
                .current_state_interval(),
            Duration::from_millis(250)
        );
    }
}

#[cfg(test)]
#[path = "../../tests/composition/runtime_config.rs"]
mod runtime_config_tests;
