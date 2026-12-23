//! Durable file-backed receipt store, durable audit log, and provider adapters
//! for persistent cloud gateway VMs (`<namespace>/cloud-boxes/<uuid>.json`),
//! using atomic temp-file replacement inside a private directory
//! (`nessa_local_storage::PrivateDirectory`).

use super::box_release::{BoxRelease, BoxReleases};
use crate::workspaces::{
    application::{
        BoxFuture, BoxGateway, CloudBoxAudit, CloudBoxAuditEvent, CloudBoxProvider, CloudBoxStore,
        GatewayProbe, Provider, ProvisionedCloudBox, RecoveryAudit, RecoveryEvent, RestCause,
        WorkspaceRuntime,
    },
    domain::{
        Admitted, BoxRest, Cloud, CloudBoxEndpoint, CloudBoxError, CloudBoxId, CloudBoxName,
        CloudBoxRecord, CloudBoxState, CloudBoxUrl, CloudConnection, EnvironmentIdentity, Failure,
        RefusalDisposition, TemplateRelease,
    },
};
use nessa_conversation::domain::VmLifetime;
use nessa_local_storage::{create_directory, OpenMode, PrivateDirectory};
use nessa_timer::clock;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    ffi::OsStr,
    fs,
    io::{Read, Seek, SeekFrom, Write},
    path::PathBuf,
    sync::{Arc, Mutex},
    time::UNIX_EPOCH,
};
use zeroize::Zeroizing;

/// Maximum size of one cloud box receipt history file (64 KiB).
const MAX_HISTORY_BYTES: u64 = 64 * 1024;

/// Where a box keeps what its gateway runs (`NESSA_BOX_DIR`'s default in the
/// helper): put there by the gateway that makes it, from this build.
const BOX_DIR: &str = "\"$HOME/.nessa-box\"";
/// Bootstrap command: starts headless `nessa-server` and prints `{url,
/// credential}`, the address the server's own `server.reach` reports and a
/// fresh credential the server issues. Run again on an admitted box, it
/// issues another credential.
const BOOTSTRAP_CREATE_CMD: &str = "\"$HOME/.nessa-box/bin/nessa-gateway-bootstrap\" create";
/// Status command: starts `nessa-server` after a wake and prints `{url}`, as
/// the server's `server.reach` reports it.
const BOOTSTRAP_STATUS_CMD: &str = "\"$HOME/.nessa-box/bin/nessa-gateway-bootstrap\" status";
/// Drain: closes the box's gateway to new work only if nothing runs on it,
/// and prints `{drained}`; anything it cannot read is not drained.
const BOOTSTRAP_DRAIN_CMD: &str = "\"$HOME/.nessa-box/bin/nessa-gateway-bootstrap\" drain";
/// Reopen: admits work again after a drain whose stop did not happen.
const BOOTSTRAP_REOPEN_CMD: &str = "\"$HOME/.nessa-box/bin/nessa-gateway-bootstrap\" reopen";
/// What a box's helper reads as `~/.nessa-box/gateway.env`: the one place
/// the box's gateway port is set.
const BOX_GATEWAY_ENV: &str =
    include_str!("../../../../../docs/guides/headless-gateway/gateway.env");
/// The helper every box runs its gateway through.
const BOX_HELPER: &str =
    include_str!("../../../../../docs/guides/headless-gateway/nessa-gateway-bootstrap");
/// The installer a new box runs once, with this build's release.
const BOX_INSTALLER: &str =
    include_str!("../../../../../docs/guides/headless-gateway/install-cloud-box");

/// The loopback port a box's gateway listens on: `NESSA_PORT` in the
/// box's `gateway.env`. A cloud that serves a VM's port at an address of its
/// own is asked for this one.
pub(crate) fn box_gateway_port() -> Option<u16> {
    BOX_GATEWAY_ENV
        .lines()
        .find_map(|line| line.trim().strip_prefix("NESSA_PORT="))
        .and_then(|port| port.trim().parse().ok())
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredState {
    Provisioning,
    Running,
    Stopping,
    Sleeping,
    Refused,
    Deleted,
}

impl From<CloudBoxState> for StoredState {
    fn from(value: CloudBoxState) -> Self {
        match value {
            CloudBoxState::Provisioning => Self::Provisioning,
            CloudBoxState::Running => Self::Running,
            CloudBoxState::Stopping => Self::Stopping,
            CloudBoxState::Sleeping => Self::Sleeping,
            CloudBoxState::Refused => Self::Refused,
            CloudBoxState::Deleted => Self::Deleted,
        }
    }
}

impl From<StoredState> for CloudBoxState {
    fn from(value: StoredState) -> Self {
        match value {
            StoredState::Provisioning => Self::Provisioning,
            StoredState::Running => Self::Running,
            StoredState::Stopping => Self::Stopping,
            StoredState::Sleeping => Self::Sleeping,
            StoredState::Refused => Self::Refused,
            StoredState::Deleted => Self::Deleted,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredBoatAdmitted {
    id: String,
    name: String,
    version_id: String,
    version: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredAgent37Admitted {
    template: String,
    revision: Option<u64>,
    digest: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum StoredAdmitted {
    Boat(StoredBoatAdmitted),
    Agent37(StoredAgent37Admitted),
}

impl From<&Admitted> for StoredAdmitted {
    fn from(value: &Admitted) -> Self {
        match value {
            Admitted::Boat(v) => Self::Boat(StoredBoatAdmitted {
                id: v.id().into(),
                name: v.name().into(),
                version_id: v.version_id().into(),
                version: v.version(),
            }),
            Admitted::Agent37(v) => Self::Agent37(StoredAgent37Admitted {
                template: v.template().into(),
                revision: v.revision(),
                digest: v.digest().map(str::to_owned),
            }),
        }
    }
}

impl TryFrom<StoredAdmitted> for Admitted {
    type Error = CloudBoxError;
    fn try_from(value: StoredAdmitted) -> Result<Self, Self::Error> {
        match value {
            StoredAdmitted::Boat(b) => {
                EnvironmentIdentity::new(b.id, b.name, b.version_id, b.version).map(Admitted::Boat)
            }
            StoredAdmitted::Agent37(a) => {
                TemplateRelease::new(a.template, a.revision, a.digest).map(Admitted::Agent37)
            }
        }
        .map_err(|_| CloudBoxError::ReceiptUnavailable("invalid admission identity".into()))
    }
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum StoredCloudBoxRecord {
    Provisioning {
        box_id: String,
        name: String,
        cloud: String,
        created_at_ms: u64,
    },
    Active {
        box_id: String,
        name: String,
        cloud: String,
        vm: String,
        image: String,
        admission: StoredAdmitted,
        url: String,
        state: StoredState,
        created_at_ms: u64,
        updated_at_ms: u64,
    },
    Refused {
        box_id: String,
        name: String,
        cloud: String,
        reason: String,
        updated_at_ms: u64,
    },
    Deleted {
        box_id: String,
        vm: Option<String>,
        updated_at_ms: u64,
    },
}

impl From<&CloudBoxRecord> for StoredCloudBoxRecord {
    fn from(record: &CloudBoxRecord) -> Self {
        match record {
            CloudBoxRecord::Provisioning {
                box_id,
                name,
                cloud,
                created_at_ms,
            } => Self::Provisioning {
                box_id: box_id.as_str().to_owned(),
                name: name.as_str().to_owned(),
                cloud: cloud.as_str().to_owned(),
                created_at_ms: *created_at_ms,
            },
            CloudBoxRecord::Active {
                box_id,
                name,
                cloud,
                vm,
                image,
                admission,
                url,
                state,
                created_at_ms,
                updated_at_ms,
            } => Self::Active {
                box_id: box_id.as_str().to_owned(),
                name: name.as_str().to_owned(),
                cloud: cloud.as_str().to_owned(),
                vm: vm.clone(),
                image: image.clone(),
                admission: StoredAdmitted::from(admission),
                url: url.as_str().to_owned(),
                state: StoredState::from(*state),
                created_at_ms: *created_at_ms,
                updated_at_ms: *updated_at_ms,
            },
            CloudBoxRecord::Refused {
                box_id,
                name,
                cloud,
                reason,
                updated_at_ms,
            } => Self::Refused {
                box_id: box_id.as_str().to_owned(),
                name: name.as_str().to_owned(),
                cloud: cloud.as_str().to_owned(),
                reason: reason.clone(),
                updated_at_ms: *updated_at_ms,
            },
            CloudBoxRecord::Deleted {
                box_id,
                vm,
                updated_at_ms,
            } => Self::Deleted {
                box_id: box_id.as_str().to_owned(),
                vm: vm.clone(),
                updated_at_ms: *updated_at_ms,
            },
        }
    }
}

impl TryFrom<StoredCloudBoxRecord> for CloudBoxRecord {
    type Error = CloudBoxError;
    fn try_from(stored: StoredCloudBoxRecord) -> Result<Self, Self::Error> {
        let parse_cloud = |word: &str| {
            Cloud::parse(word).ok_or_else(|| {
                CloudBoxError::ReceiptUnavailable(format!("unknown cloud provider `{word}`"))
            })
        };
        match stored {
            StoredCloudBoxRecord::Provisioning {
                box_id,
                name,
                cloud,
                created_at_ms,
            } => Ok(Self::Provisioning {
                box_id: CloudBoxId::parse(box_id)?,
                name: CloudBoxName::new(name)?,
                cloud: parse_cloud(&cloud)?,
                created_at_ms,
            }),
            StoredCloudBoxRecord::Active {
                box_id,
                name,
                cloud,
                vm,
                image,
                admission,
                url,
                state,
                created_at_ms,
                updated_at_ms,
            } => Ok(Self::Active {
                box_id: CloudBoxId::parse(box_id)?,
                name: CloudBoxName::new(name)?,
                cloud: parse_cloud(&cloud)?,
                vm,
                image,
                admission: Admitted::try_from(admission)?,
                url: CloudBoxUrl::new(url)?,
                state: CloudBoxState::from(state),
                created_at_ms,
                updated_at_ms,
            }),
            StoredCloudBoxRecord::Refused {
                box_id,
                name,
                cloud,
                reason,
                updated_at_ms,
            } => Ok(Self::Refused {
                box_id: CloudBoxId::parse(box_id)?,
                name: CloudBoxName::new(name)?,
                cloud: parse_cloud(&cloud)?,
                reason,
                updated_at_ms,
            }),
            StoredCloudBoxRecord::Deleted {
                box_id,
                vm,
                updated_at_ms,
            } => Ok(Self::Deleted {
                box_id: CloudBoxId::parse(box_id)?,
                vm,
                updated_at_ms,
            }),
        }
    }
}

fn decode_history(
    bytes: &[u8],
    expected_id: &CloudBoxId,
) -> Result<Vec<CloudBoxRecord>, CloudBoxError> {
    let stored: Vec<StoredCloudBoxRecord> = serde_json::from_slice(bytes)
        .map_err(|error| CloudBoxError::ReceiptUnavailable(error.to_string()))?;
    let history: Vec<CloudBoxRecord> = stored
        .into_iter()
        .map(CloudBoxRecord::try_from)
        .collect::<Result<_, _>>()?;
    CloudBoxRecord::validate_history(&history)?;
    if history.first().map(CloudBoxRecord::box_id) != Some(expected_id) {
        return Err(CloudBoxError::ReceiptUnavailable(
            "receipt file box_id does not match filename".into(),
        ));
    }
    Ok(history)
}

fn encode_history(history: &[CloudBoxRecord]) -> Result<Vec<u8>, CloudBoxError> {
    let stored: Vec<StoredCloudBoxRecord> =
        history.iter().map(StoredCloudBoxRecord::from).collect();
    serde_json::to_vec_pretty(&stored)
        .map_err(|error| CloudBoxError::ReceiptUnavailable(error.to_string()))
}

/// File-backed [`CloudBoxStore`] storing one validated JSON history per box.
pub struct FileCloudBoxStore {
    root: PathBuf,
}

impl FileCloudBoxStore {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn file_name(box_id: &CloudBoxId) -> String {
        format!("{}.json", box_id.as_str())
    }
}

impl CloudBoxStore for FileCloudBoxStore {
    fn list(&self) -> Result<Vec<Vec<CloudBoxRecord>>, CloudBoxError> {
        let dir = match PrivateDirectory::open_root(&self.root) {
            Ok(dir) => dir,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(CloudBoxError::ReceiptUnavailable(error.to_string())),
        };
        let entries = fs::read_dir(&self.root)
            .map_err(|error| CloudBoxError::ReceiptUnavailable(error.to_string()))?;
        let mut histories = Vec::new();
        for entry in entries {
            let entry =
                entry.map_err(|error| CloudBoxError::ReceiptUnavailable(error.to_string()))?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Some(name) = path.file_name() else {
                continue;
            };
            let stem = path.file_stem().and_then(|s| s.to_str()).ok_or_else(|| {
                CloudBoxError::ReceiptUnavailable("invalid receipt filename".into())
            })?;
            let expected_id = CloudBoxId::parse(stem).map_err(|_| {
                CloudBoxError::ReceiptUnavailable("receipt filename is not a UUID".into())
            })?;
            let file = dir
                .open_file(name, OpenMode::ReadNonblocking)
                .map_err(|error| CloudBoxError::ReceiptUnavailable(error.to_string()))?;
            let mut bytes = Vec::new();
            file.take(MAX_HISTORY_BYTES + 1)
                .read_to_end(&mut bytes)
                .map_err(|error| CloudBoxError::ReceiptUnavailable(error.to_string()))?;
            if bytes.len() as u64 > MAX_HISTORY_BYTES {
                return Err(CloudBoxError::ReceiptUnavailable(format!(
                    "receipt file `{}` exceeded maximum size",
                    path.display()
                )));
            }
            histories.push(decode_history(&bytes, &expected_id)?);
        }
        Ok(histories)
    }

    fn read(&self, box_id: &CloudBoxId) -> Result<Vec<CloudBoxRecord>, CloudBoxError> {
        if !self.root.exists() {
            return Ok(Vec::new());
        }
        let dir = PrivateDirectory::open_root(&self.root)
            .map_err(|error| CloudBoxError::ReceiptUnavailable(error.to_string()))?;
        let name = Self::file_name(box_id);
        let file = match dir.open_file(OsStr::new(&name), OpenMode::ReadNonblocking) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(CloudBoxError::ReceiptUnavailable(error.to_string())),
        };
        let mut bytes = Vec::new();
        file.take(MAX_HISTORY_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| CloudBoxError::ReceiptUnavailable(error.to_string()))?;
        if bytes.len() as u64 > MAX_HISTORY_BYTES {
            return Err(CloudBoxError::ReceiptUnavailable(
                "cloud box receipt history exceeded maximum size".into(),
            ));
        }
        decode_history(&bytes, box_id)
    }

    fn append(&self, box_id: &CloudBoxId, record: CloudBoxRecord) -> Result<(), CloudBoxError> {
        let mut history = self.read(box_id)?;
        history.push(record);
        CloudBoxRecord::validate_history(&history)?;

        let mut bytes = encode_history(&history)?;
        if bytes.len() as u64 > MAX_HISTORY_BYTES {
            history = compact_history(&history);
            CloudBoxRecord::validate_history(&history)?;
            bytes = encode_history(&history)?;
            if bytes.len() as u64 > MAX_HISTORY_BYTES {
                return Err(CloudBoxError::ReceiptUnavailable(
                    "cloud box receipt history exceeded maximum size".into(),
                ));
            }
        }

        create_directory(&self.root)
            .map_err(|error| CloudBoxError::ReceiptUnavailable(error.to_string()))?;
        let dir = PrivateDirectory::open_root(&self.root)
            .map_err(|error| CloudBoxError::ReceiptUnavailable(error.to_string()))?;
        let temp = dir
            .reserve_temp()
            .map_err(|error| CloudBoxError::ReceiptUnavailable(error.to_string()))?;
        temp.as_file()
            .write_all(&bytes)
            .map_err(|error| CloudBoxError::ReceiptUnavailable(error.to_string()))?;
        temp.as_file()
            .sync_all()
            .map_err(|error| CloudBoxError::ReceiptUnavailable(error.to_string()))?;
        let name = Self::file_name(box_id);
        temp.replace(OsStr::new(&name))
            .map_err(|error| CloudBoxError::ReceiptUnavailable(error.to_string()))?;
        Ok(())
    }
}

/// Compact a validated receipt history so repeated wake/sleep/rename/URL
/// updates never exhaust `MAX_HISTORY_BYTES`, while preserving the full
/// ADR 1160 provenance chain:
/// 1. The initial `Provisioning` intent record (index 0).
/// 2. The first `Active` record that established `(cloud, vm, admission)`.
/// 3. The latest record (current `Active` state or terminal `Refused`/`Deleted`).
fn compact_history(history: &[CloudBoxRecord]) -> Vec<CloudBoxRecord> {
    if history.len() <= 3 {
        return history.to_vec();
    }
    let last_idx = history.len() - 1;
    let first_active_idx = history
        .iter()
        .position(|record| matches!(record, CloudBoxRecord::Active { .. }));
    let mut keep = vec![0usize];
    if let Some(active_idx) = first_active_idx {
        if active_idx != 0 && active_idx != last_idx {
            keep.push(active_idx);
        }
    }
    if last_idx != 0 {
        keep.push(last_idx);
    }
    keep.into_iter().map(|idx| history[idx].clone()).collect()
}

fn deserialize_zeroizing<'de, D>(deserializer: D) -> Result<Zeroizing<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    String::deserialize(deserializer).map(Zeroizing::new)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BootstrapCreateOutput {
    url: String,
    #[serde(deserialize_with = "deserialize_zeroizing")]
    credential: Zeroizing<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BootstrapStatusOutput {
    url: String,
}

#[derive(Deserialize)]
struct BootstrapDrainOutput {
    drained: bool,
}

fn last_json_line(output: &str) -> Result<&str, CloudBoxError> {
    output
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .ok_or_else(|| {
            CloudBoxError::BootstrapFailed("gateway bootstrap produced empty output".into())
        })
}

fn map_provider_failure(failure: Failure) -> CloudBoxError {
    match failure {
        Failure::Locked => CloudBoxError::VaultLocked,
        Failure::NotConfigured => CloudBoxError::AccountDisconnected,
        Failure::AdmissionRejected(rejection) => {
            CloudBoxError::AdmissionRefused(format!("{rejection:?}"))
        }
        other => CloudBoxError::ProviderFailed(format!("{other:?}")),
    }
}

/// Provider-agnostic [`CloudBoxProvider`] adapter backed by an existing
/// workspace [`Provider`]: it makes a VM from the cloud's workspace image,
/// installs this build's release in it (cloud-box-install.md) and runs
/// headless `nessa-server` there over the VM's authenticated connection.
pub struct WorkspaceCloudBoxProvider {
    provider: Arc<dyn Provider>,
    image: Option<&'static str>,
    releases: Arc<dyn BoxReleases>,
    probe: Option<Arc<dyn GatewayProbe>>,
}

impl WorkspaceCloudBoxProvider {
    pub fn new(
        provider: Arc<dyn Provider>,
        image: Option<&'static str>,
        releases: Arc<dyn BoxReleases>,
    ) -> Self {
        Self {
            provider,
            image,
            releases,
            probe: None,
        }
    }

    /// Give each box the cloud's own address for its gateway where the
    /// cloud has one (Boat's `<subdomain>-<port>.on.boat.dev`), once `probe`
    /// opens the gateway's socket there. That address stays the same across
    /// sleeps and wakes, where the helper's quick tunnel gets a new one each
    /// time it starts.
    pub fn with_stable_address(mut self, probe: Arc<dyn GatewayProbe>) -> Self {
        self.probe = Some(probe);
        self
    }

    /// The address a client is given for a box whose helper just answered
    /// `tunnel` (its quick tunnel's): the cloud's own address for the box's
    /// gateway when the cloud has one and the gateway's socket opens there,
    /// the tunnel's otherwise. Asked on every create and wake, as the cloud
    /// may route the address only while the VM runs; the cloud answers the
    /// same address each time.
    async fn settled(
        &self,
        connection: &CloudConnection,
        vm: &str,
        tunnel: CloudBoxEndpoint,
    ) -> CloudBoxEndpoint {
        let Some(probe) = &self.probe else {
            return tunnel;
        };
        let Some(port) = box_gateway_port() else {
            tracing::error!("the image's gateway.env names no NESSA_PORT; using the box's tunnel");
            return tunnel;
        };
        let published = match self.provider.publish(&connection.account(), vm, port).await {
            Ok(Some(published)) => published,
            Ok(None) => return tunnel,
            Err(failure) => {
                tracing::warn!(
                    vm,
                    ?failure,
                    "the cloud did not serve the box's gateway; using its tunnel"
                );
                return tunnel;
            }
        };
        let Ok(url) = CloudBoxUrl::new(published.websocket_url()) else {
            tracing::warn!(vm, "the cloud served the box's gateway at an address no client can open; using its tunnel");
            return tunnel;
        };
        if probe.opens(&url).await {
            CloudBoxEndpoint { url }
        } else {
            tracing::warn!(vm, %url, "the box's gateway did not open at the cloud's address; using its tunnel");
            tunnel
        }
    }

    async fn rollback_or_uncertain(
        &self,
        account: &crate::workspaces::domain::CloudAccount,
        vm: &str,
        admission: &Admitted,
        primary: CloudBoxError,
    ) -> CloudBoxError {
        match self.provider.remove(account, vm, admission).await {
            Ok(()) => primary,
            Err(cleanup_error) => CloudBoxError::CleanupUncertain(format!(
                "vm={vm}; cause={primary}; cleanup={cleanup_error:?}"
            )),
        }
    }
}

impl WorkspaceCloudBoxProvider {
    /// Connect to an admitted box's VM (which wakes it) and run one bootstrap
    /// command there.
    async fn run_in_box(
        &self,
        connection: &CloudConnection,
        vm: &str,
        admission: &Admitted,
        key: &str,
        command: &str,
    ) -> Result<String, CloudBoxError> {
        let account = connection.account();
        let spec = connection.new_vm(self.image, VmLifetime::Unlimited);
        let runtime = self
            .provider
            .connect(&account, &spec, key, vm, admission)
            .await
            .map_err(map_provider_failure)?;
        runtime
            .run(command.to_owned(), None)
            .await
            .map_err(|error| CloudBoxError::BootstrapFailed(error.to_string()))
    }
}

/// Write `contents` to `name` under the box's directory, beside it first
/// and then renamed into place, so a box never runs a half-written file.
async fn put_in_box(
    runtime: &dyn WorkspaceRuntime,
    name: &str,
    mode: &str,
    contents: &str,
) -> Result<(), CloudBoxError> {
    let failed = |error: std::io::Error| CloudBoxError::BootstrapFailed(error.to_string());
    let mut file = tempfile::tempfile().map_err(failed)?;
    file.write_all(contents.as_bytes()).map_err(failed)?;
    file.seek(SeekFrom::Start(0)).map_err(failed)?;
    let path = format!("{BOX_DIR}/{name}");
    let command = format!(
        "mkdir -p {BOX_DIR}/bin && cat > {path}.new && chmod {mode} {path}.new && mv -f {path}.new {path}"
    );
    runtime.run(command, Some(file)).await.map_err(failed)?;
    Ok(())
}

/// Put this build's helper, `gateway.env` and installer in a new box and
/// install `release` there: the box then runs the same version as the
/// gateway that made it.
async fn install_in_box(
    runtime: &dyn WorkspaceRuntime,
    release: &BoxRelease,
) -> Result<(), CloudBoxError> {
    put_in_box(runtime, "bin/nessa-gateway-bootstrap", "0755", BOX_HELPER).await?;
    put_in_box(runtime, "gateway.env", "0644", BOX_GATEWAY_ENV).await?;
    put_in_box(runtime, "install-cloud-box", "0755", BOX_INSTALLER).await?;
    let command = release.install_command(&format!("{BOX_DIR}/install-cloud-box"))?;
    runtime
        .run(command, None)
        .await
        .map_err(|error| CloudBoxError::BootstrapFailed(error.to_string()))?;
    Ok(())
}

/// The endpoint and credential a bootstrap `create` printed, refused when
/// either is missing or the address is not a `wss://` one.
fn enrollment_of(
    parsed: BootstrapCreateOutput,
) -> Result<(CloudBoxEndpoint, Zeroizing<String>), CloudBoxError> {
    let credential = Zeroizing::new(parsed.credential.trim().to_owned());
    match CloudBoxUrl::new(parsed.url) {
        Ok(url) if !credential.is_empty() => Ok((CloudBoxEndpoint { url }, credential)),
        _ => Err(CloudBoxError::BootstrapFailed(
            "gateway bootstrap returned incomplete enrollment metadata".into(),
        )),
    }
}

impl CloudBoxProvider for WorkspaceCloudBoxProvider {
    fn create_box<'a>(
        &'a self,
        connection: &'a CloudConnection,
        box_id: &'a CloudBoxId,
    ) -> BoxFuture<'a, Result<ProvisionedCloudBox, CloudBoxError>> {
        Box::pin(async move {
            // Read and checked before any VM is made: a build with no
            // published release costs nothing.
            let release = self.releases.release().await?;
            let account = connection.account();
            let spec = connection.new_vm(self.image, VmLifetime::Unlimited);
            let key = format!("box-{}", box_id.as_str());
            let receipt = self
                .provider
                .create(&account, &spec, &key)
                .await
                .map_err(map_provider_failure)?;

            if let Some(rejection) = receipt.refusal {
                let primary = CloudBoxError::AdmissionRefused(format!("{rejection:?}"));
                if receipt.disposition == RefusalDisposition::RollbackNewVm {
                    return Err(self
                        .rollback_or_uncertain(&account, &receipt.vm, &receipt.admission, primary)
                        .await);
                }
                return Err(primary);
            }

            let runtime = match self
                .provider
                .connect(&account, &spec, &key, &receipt.vm, &receipt.admission)
                .await
            {
                Ok(runtime) => runtime,
                Err(error) => {
                    return Err(self
                        .rollback_or_uncertain(
                            &account,
                            &receipt.vm,
                            &receipt.admission,
                            map_provider_failure(error),
                        )
                        .await);
                }
            };

            if let Err(error) = install_in_box(runtime.as_ref(), &release).await {
                return Err(self
                    .rollback_or_uncertain(&account, &receipt.vm, &receipt.admission, error)
                    .await);
            }

            let raw = match runtime.run(BOOTSTRAP_CREATE_CMD.to_owned(), None).await {
                Ok(raw) => Zeroizing::new(raw),
                Err(error) => {
                    return Err(self
                        .rollback_or_uncertain(
                            &account,
                            &receipt.vm,
                            &receipt.admission,
                            CloudBoxError::BootstrapFailed(error.to_string()),
                        )
                        .await);
                }
            };

            let parsed: BootstrapCreateOutput = match last_json_line(&raw).and_then(|line| {
                serde_json::from_str(line)
                    .map_err(|error| CloudBoxError::BootstrapFailed(error.to_string()))
            }) {
                Ok(parsed) => parsed,
                Err(error) => {
                    return Err(self
                        .rollback_or_uncertain(&account, &receipt.vm, &receipt.admission, error)
                        .await);
                }
            };

            let (endpoint, credential) = match enrollment_of(parsed) {
                Ok(enrolled) => enrolled,
                Err(error) => {
                    return Err(self
                        .rollback_or_uncertain(&account, &receipt.vm, &receipt.admission, error)
                        .await);
                }
            };

            let endpoint = self.settled(connection, &receipt.vm, endpoint).await;
            Ok(ProvisionedCloudBox {
                vm: receipt.vm,
                image: spec.image,
                admission: receipt.admission,
                endpoint,
                credential,
            })
        })
    }

    fn wake_box<'a>(
        &'a self,
        connection: &'a CloudConnection,
        vm: &'a str,
        admission: &'a Admitted,
    ) -> BoxFuture<'a, Result<CloudBoxEndpoint, CloudBoxError>> {
        Box::pin(async move {
            let raw = self
                .run_in_box(connection, vm, admission, "box-wake", BOOTSTRAP_STATUS_CMD)
                .await?;
            let line = last_json_line(&raw)?;
            let parsed: BootstrapStatusOutput = serde_json::from_str(line)
                .map_err(|error| CloudBoxError::BootstrapFailed(error.to_string()))?;
            let tunnel = CloudBoxEndpoint {
                url: CloudBoxUrl::new(parsed.url)?,
            };
            Ok(self.settled(connection, vm, tunnel).await)
        })
    }

    fn enroll_box<'a>(
        &'a self,
        connection: &'a CloudConnection,
        vm: &'a str,
        admission: &'a Admitted,
    ) -> BoxFuture<'a, Result<(CloudBoxEndpoint, Zeroizing<String>), CloudBoxError>> {
        Box::pin(async move {
            let raw = Zeroizing::new(
                self.run_in_box(
                    connection,
                    vm,
                    admission,
                    "box-enroll",
                    BOOTSTRAP_CREATE_CMD,
                )
                .await?,
            );
            let parsed: BootstrapCreateOutput = serde_json::from_str(last_json_line(&raw)?)
                .map_err(|error| CloudBoxError::BootstrapFailed(error.to_string()))?;
            let (tunnel, credential) = enrollment_of(parsed)?;
            Ok((self.settled(connection, vm, tunnel).await, credential))
        })
    }

    fn stop_box<'a>(
        &'a self,
        connection: &'a CloudConnection,
        vm: &'a str,
    ) -> BoxFuture<'a, Result<(), CloudBoxError>> {
        Box::pin(async move {
            self.provider
                .stop(&connection.account(), vm, RestCause::Idle)
                .await
                .map_err(map_provider_failure)
        })
    }

    fn rest_box<'a>(
        &'a self,
        connection: &'a CloudConnection,
        vm: &'a str,
    ) -> BoxFuture<'a, Result<BoxRest, CloudBoxError>> {
        Box::pin(async move {
            self.provider
                .rest(&connection.account(), vm)
                .await
                .map_err(map_provider_failure)
        })
    }

    fn delete_box<'a>(
        &'a self,
        connection: &'a CloudConnection,
        vm: &'a str,
        admission: &'a Admitted,
    ) -> BoxFuture<'a, Result<(), CloudBoxError>> {
        Box::pin(async move {
            self.provider
                .remove(&connection.account(), vm, admission)
                .await
                .map_err(map_provider_failure)
        })
    }
}

/// Durable file-backed [`CloudBoxAudit`] appending synced JSONL records inside
/// a private directory (`<namespace>/cloud-boxes-audit/events.jsonl`).
pub struct FileCloudBoxAudit {
    root: PathBuf,
    write_lock: Mutex<()>,
}

impl FileCloudBoxAudit {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            write_lock: Mutex::new(()),
        }
    }
}

#[derive(Serialize)]
struct StoredAuditLine<'a> {
    at_ms: u64,
    box_id: &'a str,
    cloud: Option<&'a str>,
    before: Option<StoredState>,
    after: Option<StoredState>,
    action: &'a str,
    cause: &'a str,
    initiator: &'a str,
}

impl FileCloudBoxAudit {
    /// Append `line` to `events.jsonl`, synced, one writer at a time.
    fn append(&self, line: &impl Serialize) -> Result<(), String> {
        let _guard = self
            .write_lock
            .lock()
            .map_err(|_| "audit lock poisoned".to_owned())?;
        create_directory(&self.root).map_err(|error| error.to_string())?;
        let dir = PrivateDirectory::open_root(&self.root).map_err(|error| error.to_string())?;
        let mut encoded = serde_json::to_vec(line).map_err(|error| error.to_string())?;
        encoded.push(b'\n');
        let mut file = dir
            .open_file(OsStr::new("events.jsonl"), OpenMode::OpenOrCreate)
            .map_err(|error| error.to_string())?;
        file.seek(SeekFrom::End(0))
            .map_err(|error| error.to_string())?;
        file.write_all(&encoded)
            .map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())
    }
}

fn now_ms() -> u64 {
    clock::wall_now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| u64::try_from(d.as_millis()).ok())
        .unwrap_or(0)
}

impl CloudBoxAudit for FileCloudBoxAudit {
    fn record(&self, event: CloudBoxAuditEvent) -> Result<(), CloudBoxError> {
        let line = StoredAuditLine {
            at_ms: now_ms(),
            box_id: event.box_id.as_str(),
            cloud: event.cloud.map(Cloud::as_str),
            before: event.before.map(StoredState::from),
            after: event.after.map(StoredState::from),
            action: event.action,
            cause: &event.cause,
            initiator: &event.initiator,
        };
        self.append(&line)
            .map_err(CloudBoxError::ReceiptUnavailable)
    }
}

/// A change of the cloud new boxes go to, as kept beside the boxes' own
/// events.
#[derive(Serialize)]
struct StoredChoiceLine<'a> {
    at_ms: u64,
    action: &'static str,
    before: &'a str,
    after: &'a str,
    cause: &'a str,
    initiator: &'a str,
}

impl RecoveryAudit for FileCloudBoxAudit {
    fn record(&self, event: &RecoveryEvent) -> Result<(), Failure> {
        let RecoveryEvent::CloudChosen {
            before,
            after,
            cause,
            by,
        } = event;
        self.append(&StoredChoiceLine {
            at_ms: now_ms(),
            action: "cloud_chosen",
            before: before.as_str(),
            after: after.as_str(),
            cause: cause.as_str(),
            initiator: by,
        })
        .map_err(|_| Failure::Storage)
    }
}

/// Real [`BoxGateway`]: the box's own helper, run over its authenticated
/// runtime connection, drains and reopens the gateway inside it. A drain
/// it cannot read is not drained (G5).
pub struct ProviderBoxGateway {
    providers: HashMap<Cloud, (Arc<dyn Provider>, Option<&'static str>)>,
}

impl ProviderBoxGateway {
    pub fn new(entries: Vec<(Cloud, Arc<dyn Provider>, Option<&'static str>)>) -> Self {
        let providers = entries
            .into_iter()
            .map(|(cloud, provider, pinned)| (cloud, (provider, pinned)))
            .collect();
        Self { providers }
    }

    async fn run(
        &self,
        cloud: Cloud,
        connection: &CloudConnection,
        vm: &str,
        admission: &Admitted,
        key: &str,
        command: &str,
    ) -> Result<String, CloudBoxError> {
        let Some((provider, pinned)) = self.providers.get(&cloud) else {
            return Err(CloudBoxError::AccountDisconnected);
        };
        let spec = connection.new_vm(*pinned, VmLifetime::Unlimited);
        let runtime = provider
            .connect(&connection.account(), &spec, key, vm, admission)
            .await
            .map_err(map_provider_failure)?;
        runtime
            .run(command.to_owned(), None)
            .await
            .map_err(|error| CloudBoxError::BootstrapFailed(error.to_string()))
    }
}

impl BoxGateway for ProviderBoxGateway {
    fn drain<'a>(
        &'a self,
        cloud: Cloud,
        connection: &'a CloudConnection,
        vm: &'a str,
        admission: &'a Admitted,
    ) -> BoxFuture<'a, Result<bool, CloudBoxError>> {
        Box::pin(async move {
            let raw = self
                .run(
                    cloud,
                    connection,
                    vm,
                    admission,
                    "box-drain",
                    BOOTSTRAP_DRAIN_CMD,
                )
                .await?;
            let parsed: BootstrapDrainOutput = serde_json::from_str(last_json_line(&raw)?)
                .map_err(|error| CloudBoxError::BootstrapFailed(error.to_string()))?;
            Ok(parsed.drained)
        })
    }

    fn reopen<'a>(
        &'a self,
        cloud: Cloud,
        connection: &'a CloudConnection,
        vm: &'a str,
        admission: &'a Admitted,
    ) -> BoxFuture<'a, Result<(), CloudBoxError>> {
        Box::pin(async move {
            self.run(
                cloud,
                connection,
                vm,
                admission,
                "box-reopen",
                BOOTSTRAP_REOPEN_CMD,
            )
            .await
            .map(|_| ())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspaces::{
        application::{WorkspaceReceipt, WorkspaceRuntime},
        domain::{
            AdmissionRefusal, AdmissionRejection, BoatConnection, Cloud, CloudAccount,
            CloudBoxName, CloudBoxState, PublicOrigin, TemplateRelease, VmSpec,
        },
    };
    use async_trait::async_trait;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct FakeRuntime {
        output: String,
        commands: Arc<Mutex<Vec<String>>>,
        fail_matching: Option<String>,
    }

    #[async_trait]
    impl WorkspaceRuntime for FakeRuntime {
        async fn run(
            &self,
            command: String,
            _input: Option<std::fs::File>,
        ) -> std::io::Result<String> {
            let fails = self
                .fail_matching
                .as_deref()
                .is_some_and(|part| command.contains(part));
            self.commands.lock().unwrap().push(command);
            if fails {
                return Err(std::io::Error::other("command ended with exit status: 1"));
            }
            Ok(self.output.clone())
        }
    }

    /// A release whose checks already passed, or a refusal.
    struct FakeReleases(Option<BoxRelease>);
    impl BoxReleases for FakeReleases {
        fn release(&self) -> BoxFuture<'_, Result<BoxRelease, CloudBoxError>> {
            Box::pin(async move {
                self.0
                    .clone()
                    .ok_or_else(|| CloudBoxError::BootstrapFailed("no release".into()))
            })
        }
    }

    fn released() -> Arc<dyn BoxReleases> {
        Arc::new(FakeReleases(Some(BoxRelease {
            version: "9.9.9".into(),
            bundle_url: "https://example.com/nessa-host.tar.zst".into(),
            bundle_sha256: "a".repeat(64),
            cloudflared_url: "https://example.com/cloudflared".into(),
            cloudflared_sha256: "b".repeat(64),
        })))
    }

    struct FakeWorkspaceProvider {
        runtime_output: Mutex<String>,
        refusal: Mutex<Option<AdmissionRejection>>,
        removed: Mutex<Vec<String>>,
        fail_remove: AtomicBool,
        /// What `publish` answers, and the (vm, port) pairs it was asked.
        published: Mutex<Result<Option<PublicOrigin>, Failure>>,
        publish_asks: Mutex<Vec<(String, u16)>>,
        commands: Arc<Mutex<Vec<String>>>,
        fail_matching: Mutex<Option<String>>,
    }

    fn fake_provider(output: &str) -> Arc<FakeWorkspaceProvider> {
        Arc::new(FakeWorkspaceProvider {
            runtime_output: Mutex::new(output.into()),
            refusal: Mutex::new(None),
            removed: Mutex::new(Vec::new()),
            fail_remove: AtomicBool::new(false),
            published: Mutex::new(Ok(None)),
            publish_asks: Mutex::new(Vec::new()),
            commands: Arc::default(),
            fail_matching: Mutex::new(None),
        })
    }

    /// Opens the gateway's socket only at the addresses it holds.
    struct FakeProbe {
        opens: Mutex<Vec<String>>,
        asked: Mutex<Vec<String>>,
    }
    impl GatewayProbe for FakeProbe {
        fn opens<'a>(&'a self, url: &'a CloudBoxUrl) -> BoxFuture<'a, bool> {
            Box::pin(async move {
                self.asked.lock().unwrap().push(url.as_str().to_owned());
                self.opens
                    .lock()
                    .unwrap()
                    .iter()
                    .any(|open| open == url.as_str())
            })
        }
    }

    #[async_trait]
    impl Provider for FakeWorkspaceProvider {
        async fn validate(&self, _account: &CloudAccount, _spec: &VmSpec) -> Result<(), Failure> {
            Ok(())
        }
        async fn create(
            &self,
            _account: &CloudAccount,
            _spec: &VmSpec,
            _thread: &str,
        ) -> Result<WorkspaceReceipt, Failure> {
            Ok(WorkspaceReceipt {
                vm: "vm-99".into(),
                admission: Admitted::Agent37(
                    TemplateRelease::new("v1".into(), Some(1), None).unwrap(),
                ),
                refusal: self.refusal.lock().unwrap().clone(),
                disposition: RefusalDisposition::RollbackNewVm,
            })
        }
        async fn connect(
            &self,
            _account: &CloudAccount,
            _spec: &VmSpec,
            _thread: &str,
            _vm: &str,
            _admission: &Admitted,
        ) -> Result<Arc<dyn WorkspaceRuntime>, Failure> {
            Ok(Arc::new(FakeRuntime {
                output: self.runtime_output.lock().unwrap().clone(),
                commands: self.commands.clone(),
                fail_matching: self.fail_matching.lock().unwrap().clone(),
            }))
        }
        async fn stop(
            &self,
            _account: &CloudAccount,
            _vm: &str,
            _cause: RestCause,
        ) -> Result<(), Failure> {
            Ok(())
        }
        async fn rest(
            &self,
            _account: &CloudAccount,
            _vm: &str,
        ) -> Result<crate::workspaces::domain::BoxRest, Failure> {
            Ok(crate::workspaces::domain::BoxRest::Resting)
        }
        async fn publish(
            &self,
            _account: &CloudAccount,
            vm: &str,
            port: u16,
        ) -> Result<Option<PublicOrigin>, Failure> {
            self.publish_asks
                .lock()
                .unwrap()
                .push((vm.to_owned(), port));
            self.published.lock().unwrap().clone()
        }
        async fn remove(
            &self,
            _account: &CloudAccount,
            vm: &str,
            _admission: &Admitted,
        ) -> Result<(), Failure> {
            self.removed.lock().unwrap().push(vm.to_owned());
            if self.fail_remove.load(Ordering::SeqCst) {
                Err(Failure::Provider)
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn an_unreadable_receipt_directory_does_not_list_as_empty() {
        let dir = tempfile::tempdir().unwrap();
        let parent = dir.path().join("not-a-directory");
        fs::write(&parent, b"file").unwrap();
        let store = FileCloudBoxStore::new(parent.join("cloud-boxes"));
        assert!(matches!(
            store.list(),
            Err(CloudBoxError::ReceiptUnavailable(_))
        ));
    }

    #[test]
    fn round_trips_validated_history_atomically_and_persists_audit_lines() {
        let dir = tempfile::tempdir().unwrap();
        let store = FileCloudBoxStore::new(dir.path().join("cloud-boxes"));
        let audit = FileCloudBoxAudit::new(dir.path().join("cloud-boxes-audit"));
        let id = CloudBoxId::parse("11111111-2222-3333-4444-555555555555").unwrap();
        let name = CloudBoxName::new("Cloud Box").unwrap();

        assert!(store.list().unwrap().is_empty());
        store
            .append(
                &id,
                CloudBoxRecord::Provisioning {
                    box_id: id.clone(),
                    name: name.clone(),
                    cloud: Cloud::Agent37,
                    created_at_ms: 100,
                },
            )
            .unwrap();
        store
            .append(
                &id,
                CloudBoxRecord::Active {
                    box_id: id.clone(),
                    name,
                    cloud: Cloud::Agent37,
                    vm: "vm-1".into(),
                    image: "img-1".into(),
                    admission: Admitted::Agent37(
                        TemplateRelease::new("v1".into(), Some(1), None).unwrap(),
                    ),
                    url: CloudBoxUrl::new("wss://box.example.com").unwrap(),
                    state: CloudBoxState::Running,
                    created_at_ms: 100,
                    updated_at_ms: 200,
                },
            )
            .unwrap();

        let listed = store.list().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].len(), 2);
        assert_eq!(listed[0].last().unwrap().as_summary().unwrap().vm, "vm-1");

        CloudBoxAudit::record(
            &audit,
            CloudBoxAuditEvent {
                box_id: id,
                cloud: Some(Cloud::Agent37),
                before: Some(CloudBoxState::Provisioning),
                after: Some(CloudBoxState::Running),
                action: "create_admitted",
                cause: "provisioned".into(),
                initiator: "owner".into(),
            },
        )
        .unwrap();
        let logged = fs::read_to_string(dir.path().join("cloud-boxes-audit/events.jsonl")).unwrap();
        assert!(logged.contains("\"action\":\"create_admitted\""));
    }

    #[tokio::test]
    async fn a_new_box_installs_this_builds_release_before_its_gateway_starts() {
        let connection = CloudConnection::Boat(
            BoatConnection::new("tok".into(), "env".into(), "img".into()).unwrap(),
        );
        let id = CloudBoxId::parse("11111111-2222-3333-4444-555555555555").unwrap();
        let inner = fake_provider(r#"{"url":"wss://gw99.example.com","credential":"tok-99"}"#);
        let adapter = WorkspaceCloudBoxProvider::new(inner.clone(), None, released());
        adapter.create_box(&connection, &id).await.unwrap();
        let commands = inner.commands.lock().unwrap().clone();
        assert_eq!(commands.len(), 5, "{commands:?}");
        assert!(commands[0].contains("bin/nessa-gateway-bootstrap.new"));
        assert!(commands[1].contains("gateway.env.new"));
        assert!(commands[2].contains("install-cloud-box.new"));
        assert_eq!(
            commands[3],
            format!(
                "bash {BOX_DIR}/install-cloud-box https://example.com/nessa-host.tar.zst {} 9.9.9 https://example.com/cloudflared {}",
                "a".repeat(64),
                "b".repeat(64)
            )
        );
        assert_eq!(commands[4], BOOTSTRAP_CREATE_CMD);

        // A failed install removes the VM and never starts its gateway.
        inner.commands.lock().unwrap().clear();
        *inner.fail_matching.lock().unwrap() = Some("bash ".into());
        assert!(matches!(
            adapter.create_box(&connection, &id).await.unwrap_err(),
            CloudBoxError::BootstrapFailed(_)
        ));
        assert_eq!(inner.removed.lock().unwrap().as_slice(), ["vm-99"]);
        assert!(!inner
            .commands
            .lock()
            .unwrap()
            .contains(&BOOTSTRAP_CREATE_CMD.to_owned()));

        // No checked release: no VM is made at all.
        inner.commands.lock().unwrap().clear();
        let unreleased =
            WorkspaceCloudBoxProvider::new(inner.clone(), None, Arc::new(FakeReleases(None)));
        assert!(unreleased.create_box(&connection, &id).await.is_err());
        assert!(inner.commands.lock().unwrap().is_empty());
        assert_eq!(inner.removed.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn workspace_cloud_box_provider_bootstraps_rolls_back_and_surfaces_cleanup_uncertain() {
        let connection = CloudConnection::Boat(
            BoatConnection::new("tok".into(), "env".into(), "img".into()).unwrap(),
        );
        let id = CloudBoxId::parse("11111111-2222-3333-4444-555555555555").unwrap();
        let inner = fake_provider(r#"{"url":"wss://gw99.example.com","credential":"tok-99"}"#);
        let adapter = WorkspaceCloudBoxProvider::new(inner.clone(), None, released());
        let provisioned = adapter.create_box(&connection, &id).await.unwrap();
        assert_eq!(provisioned.vm, "vm-99");
        assert_eq!(provisioned.endpoint.url.as_str(), "wss://gw99.example.com/");
        assert_eq!(provisioned.credential.as_str(), "tok-99");

        // Wake returns refreshed endpoint.
        *inner.runtime_output.lock().unwrap() = r#"{"url":"wss://gw99-new.example.com"}"#.into();
        let woken = adapter
            .wake_box(&connection, "vm-99", &provisioned.admission)
            .await
            .unwrap();
        assert_eq!(woken.url.as_str(), "wss://gw99-new.example.com/");

        // Enrolling an admitted box again returns the fresh credential its
        // gateway issued; output that still names a gateway id (the old
        // contract) or lacks a credential is refused.
        *inner.runtime_output.lock().unwrap() =
            r#"{"url":"wss://gw99-new.example.com","credential":"tok-100"}"#.into();
        let (endpoint, credential) = adapter
            .enroll_box(&connection, "vm-99", &provisioned.admission)
            .await
            .unwrap();
        assert_eq!(endpoint.url.as_str(), "wss://gw99-new.example.com/");
        assert_eq!(credential.as_str(), "tok-100");
        for bad in [
            r#"{"gateway_id":"gw-99","url":"wss://gw99.example.com","credential":"tok"}"#,
            r#"{"url":"wss://gw99.example.com","credential":"  "}"#,
            r#"{"url":"ws://gw99.example.com","credential":"tok"}"#,
        ] {
            *inner.runtime_output.lock().unwrap() = bad.into();
            assert!(matches!(
                adapter
                    .enroll_box(&connection, "vm-99", &provisioned.admission)
                    .await
                    .unwrap_err(),
                CloudBoxError::BootstrapFailed(_) | CloudBoxError::InvalidUrl
            ));
        }

        // The box gateway reads the drain's JSON.
        let gateway = ProviderBoxGateway::new(vec![(Cloud::Boat, inner.clone(), None)]);
        *inner.runtime_output.lock().unwrap() = r#"{"drained":false}"#.into();
        assert!(!gateway
            .drain(Cloud::Boat, &connection, "vm-99", &provisioned.admission)
            .await
            .unwrap());
        *inner.runtime_output.lock().unwrap() = r#"{"drained":true}"#.into();
        assert!(gateway
            .drain(Cloud::Boat, &connection, "vm-99", &provisioned.admission)
            .await
            .unwrap());

        // Refusal triggers rollback.
        *inner.refusal.lock().unwrap() = Some(AdmissionRejection::new(
            AdmissionRefusal::WrongVersion,
            None,
        ));
        assert!(matches!(
            adapter.create_box(&connection, &id).await.unwrap_err(),
            CloudBoxError::AdmissionRefused(_)
        ));
        assert_eq!(inner.removed.lock().unwrap().as_slice(), ["vm-99"]);

        // Failed rollback surfaces CleanupUncertain (M1).
        inner.fail_remove.store(true, Ordering::SeqCst);
        assert!(matches!(
            adapter.create_box(&connection, &id).await.unwrap_err(),
            CloudBoxError::CleanupUncertain(_)
        ));
    }

    #[tokio::test]
    async fn a_box_gets_the_clouds_own_address_only_once_its_gateway_opens_there() {
        let connection = CloudConnection::Boat(
            BoatConnection::new("tok".into(), "env".into(), "img".into()).unwrap(),
        );
        let id = CloudBoxId::parse("11111111-2222-3333-4444-555555555555").unwrap();
        let inner = fake_provider(r#"{"url":"wss://quick-1.example.com","credential":"tok-1"}"#);
        *inner.published.lock().unwrap() =
            Ok(Some(PublicOrigin::secure("box-7420.on.boat.dev").unwrap()));
        let probe = Arc::new(FakeProbe {
            opens: Mutex::new(vec!["wss://box-7420.on.boat.dev/".into()]),
            asked: Mutex::new(Vec::new()),
        });
        let adapter = WorkspaceCloudBoxProvider::new(inner.clone(), None, released())
            .with_stable_address(probe.clone());

        // Created and woken, the box is at the cloud's address both times,
        // though its quick tunnel moved.
        let provisioned = adapter.create_box(&connection, &id).await.unwrap();
        assert_eq!(
            provisioned.endpoint.url.as_str(),
            "wss://box-7420.on.boat.dev/"
        );
        *inner.runtime_output.lock().unwrap() = r#"{"url":"wss://quick-2.example.com"}"#.into();
        let woken = adapter
            .wake_box(&connection, "vm-99", &provisioned.admission)
            .await
            .unwrap();
        assert_eq!(woken.url.as_str(), "wss://box-7420.on.boat.dev/");
        // Enrolled again, it is there too.
        *inner.runtime_output.lock().unwrap() =
            r#"{"url":"wss://quick-3.example.com","credential":"tok-2"}"#.into();
        let (enrolled, _) = adapter
            .enroll_box(&connection, "vm-99", &provisioned.admission)
            .await
            .unwrap();
        assert_eq!(enrolled.url.as_str(), "wss://box-7420.on.boat.dev/");
        // Asked on every create and wake, for the gateway's port in the image.
        assert_eq!(
            *inner.publish_asks.lock().unwrap(),
            vec![("vm-99".to_owned(), box_gateway_port().unwrap()); 3]
        );

        // The socket does not open there (a route that drops the upgrade):
        // the tunnel's address is used.
        probe.opens.lock().unwrap().clear();
        *inner.runtime_output.lock().unwrap() = r#"{"url":"wss://quick-4.example.com"}"#.into();
        let woken = adapter
            .wake_box(&connection, "vm-99", &provisioned.admission)
            .await
            .unwrap();
        assert_eq!(woken.url.as_str(), "wss://quick-4.example.com/");

        // The cloud failed or has no address: the tunnel's, and nothing is
        // probed.
        for published in [Err(Failure::Provider), Ok(None)] {
            *inner.published.lock().unwrap() = published;
            probe.asked.lock().unwrap().clear();
            let woken = adapter
                .wake_box(&connection, "vm-99", &provisioned.admission)
                .await
                .unwrap();
            assert_eq!(woken.url.as_str(), "wss://quick-4.example.com/");
            assert!(probe.asked.lock().unwrap().is_empty());
        }

        // Without a probe, the cloud is never asked.
        let plain = WorkspaceCloudBoxProvider::new(inner.clone(), None, released());
        inner.publish_asks.lock().unwrap().clear();
        plain
            .wake_box(&connection, "vm-99", &provisioned.admission)
            .await
            .unwrap();
        assert!(inner.publish_asks.lock().unwrap().is_empty());
    }

    /// The port asked for is read from the image's own gateway.env.
    #[test]
    fn the_published_port_is_read_from_the_images_gateway_env() {
        assert_eq!(box_gateway_port(), Some(7420));
    }

    #[test]
    fn file_store_compacts_repeated_active_transitions_without_exhausting_budget() {
        let dir = tempfile::tempdir().unwrap();
        let store = FileCloudBoxStore::new(dir.path().join("cloud-boxes"));
        let id = CloudBoxId::parse("22222222-3333-4444-5555-666666666666").unwrap();
        let admission =
            Admitted::Agent37(TemplateRelease::new("v2026.1".into(), None, None).unwrap());

        store
            .append(
                &id,
                CloudBoxRecord::Provisioning {
                    box_id: id.clone(),
                    name: CloudBoxName::new("Long Lived Box").unwrap(),
                    cloud: Cloud::Agent37,
                    created_at_ms: 100,
                },
            )
            .unwrap();

        // Simulate 300 wake/sleep/rename cycles (~90+ KiB uncompacted, well above 64 KiB).
        for step in 0..300u64 {
            let state = if step % 2 == 0 {
                CloudBoxState::Running
            } else {
                CloudBoxState::Sleeping
            };
            store
                .append(
                    &id,
                    CloudBoxRecord::Active {
                        box_id: id.clone(),
                        name: CloudBoxName::new(format!("Box #{step}")).unwrap(),
                        cloud: Cloud::Agent37,
                        vm: "vm-persistent".into(),
                        admission: admission.clone(),
                        url: CloudBoxUrl::new(format!("wss://box-{step}.example.com")).unwrap(),
                        state,
                        image: "nessa-gateway:v1".into(),
                        created_at_ms: 100,
                        updated_at_ms: 200 + step,
                    },
                )
                .unwrap();
        }

        let history = store.read(&id).unwrap();
        assert!(
            history.len() <= 301 && history.len() >= 3,
            "compacted history should retain provenance chain"
        );
        assert!(matches!(history[0], CloudBoxRecord::Provisioning { .. }));
        assert!(matches!(history[1], CloudBoxRecord::Active { .. }));
        let latest = history.last().unwrap().as_summary().unwrap();
        assert_eq!(latest.name.as_str(), "Box #299");
        assert_eq!(latest.state, CloudBoxState::Sleeping);
        assert_eq!(latest.vm, "vm-persistent");
        CloudBoxRecord::validate_history(&history).unwrap();

        let file_len = fs::metadata(
            dir.path()
                .join("cloud-boxes")
                .join(FileCloudBoxStore::file_name(&id)),
        )
        .unwrap()
        .len();
        assert!(file_len <= MAX_HISTORY_BYTES);
    }
}
