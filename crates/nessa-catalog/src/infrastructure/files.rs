use super::MAX_OVERRIDE_BYTES;
use crate::application::{
    AcceptedOverrideStore, CatalogAudit, CatalogAuditFailed, CatalogAuditRecord,
    CatalogChangeCause, CatalogOutcome, EnablementStore, OverrideFile, OverrideRead,
};
use nessa_local_storage::{create_private_directory_tree_beneath, sync_directory, PrivateTempFile};
use nessa_telemetry::{Fact, Run};
use nessa_types::agents::standard::{ENABLED_CONTEXT_TOKENS, ENABLED_OUTPUT_TOKENS};
use nessa_types::agents::{AgentId, EnabledLaunch};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const CATALOG: &str = "catalog";
const OVERRIDE: &str = "override.json";
const ACCEPTED: &str = "accepted-override.json";

pub struct FileOverride {
    path: PathBuf,
}

impl FileOverride {
    pub fn in_namespace(namespace: &Path) -> Self {
        Self {
            path: namespace.join(CATALOG).join(OVERRIDE),
        }
    }

    pub fn at(path: PathBuf) -> Self {
        Self { path }
    }
}

#[derive(PartialEq, Eq)]
struct Identity {
    device: u64,
    inode: u64,
    size: u64,
    modified: Option<std::time::SystemTime>,
}

fn identity(metadata: &std::fs::Metadata) -> Identity {
    #[cfg(unix)]
    let (device, inode) = {
        use std::os::unix::fs::MetadataExt;
        (metadata.dev(), metadata.ino())
    };
    #[cfg(not(unix))]
    let (device, inode) = (0, 0);
    Identity {
        device,
        inode,
        size: metadata.len(),
        modified: metadata.modified().ok(),
    }
}

impl OverrideFile for FileOverride {
    fn read(&self) -> OverrideRead {
        let file = match std::fs::File::open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => return OverrideRead::Missing,
            Err(error) => return OverrideRead::Unreadable(error.to_string()),
        };
        let opened = match file.metadata() {
            Ok(metadata) if metadata.is_file() => identity(&metadata),
            Ok(_) => return OverrideRead::Unreadable("it is not a file".into()),
            Err(error) => return OverrideRead::Unreadable(error.to_string()),
        };
        let mut bytes = Vec::new();
        if let Err(error) = (&file)
            .take(MAX_OVERRIDE_BYTES.max(super::MAX_LAYER_BYTES) as u64 + 1)
            .read_to_end(&mut bytes)
        {
            return OverrideRead::Unreadable(error.to_string());
        }
        let settled = file.metadata().map(|metadata| identity(&metadata)).ok();
        let named = std::fs::metadata(&self.path)
            .map(|metadata| identity(&metadata))
            .ok();
        if settled.as_ref() != Some(&opened) || named.as_ref() != Some(&opened) {
            return OverrideRead::Changing;
        }
        OverrideRead::Present(bytes)
    }
}

pub struct FileAcceptedOverride {
    namespace: PathBuf,
}

impl FileAcceptedOverride {
    pub fn in_namespace(namespace: &Path) -> Self {
        Self {
            namespace: namespace.to_path_buf(),
        }
    }

    fn path(&self) -> PathBuf {
        self.namespace.join(CATALOG).join(ACCEPTED)
    }
}

impl AcceptedOverrideStore for FileAcceptedOverride {
    fn load(&self) -> Result<Option<Vec<u8>>, String> {
        match std::fs::read(self.path()) {
            Ok(bytes) if bytes.len() <= MAX_OVERRIDE_BYTES => Ok(Some(bytes)),
            Ok(_) => Err("it is larger than an override may be".into()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }

    fn save(&self, bytes: Option<&[u8]>) -> Result<(), String> {
        let directory = Path::new(CATALOG);
        create_private_directory_tree_beneath(&self.namespace, directory)
            .map_err(|error| error.to_string())?;
        match bytes {
            Some(bytes) => {
                let mut file = PrivateTempFile::new_beneath(&self.namespace, directory)
                    .map_err(|error| error.to_string())?;
                file.as_file_mut()
                    .write_all(bytes)
                    .and_then(|()| file.as_file().sync_all())
                    .map_err(|error| error.to_string())?;
                file.persist_beneath(&directory.join(ACCEPTED))
                    .map_err(|error| error.to_string())?;
            }
            None => match std::fs::remove_file(self.path()) {
                Ok(()) => {}
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => return Err(error.to_string()),
            },
        }
        sync_directory(&self.namespace.join(CATALOG)).map_err(|error| error.to_string())
    }
}

pub struct DurableCatalogAudit {
    namespace: PathBuf,
}

impl DurableCatalogAudit {
    pub fn in_namespace(namespace: &Path) -> Self {
        Self {
            namespace: namespace.to_path_buf(),
        }
    }
}

impl CatalogAudit for DurableCatalogAudit {
    fn record(&self, record: &CatalogAuditRecord) -> Result<(), CatalogAuditFailed> {
        let directory = Path::new("audit").join(CATALOG);
        create_private_directory_tree_beneath(&self.namespace, &directory)
            .map_err(|_| CatalogAuditFailed)?;
        let observed_at_ms = nessa_timer::clock::wall_now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_millis() as u64);
        let (target, initiator) = match record.cause {
            CatalogChangeCause::GatewayStart | CatalogChangeCause::OverrideFileChanged => {
                ("override.json", "operator_file")
            }
            CatalogChangeCause::ModelDiscovery(_) => ("model choices", "local_adapter"),
            CatalogChangeCause::AgentLayerChanged => ("agent layer", "catalog_source"),
            CatalogChangeCause::AgentEnablement => ("agent enablement", "enablement_command"),
        };
        let body = json!({
            "kind": "catalog_change",
            "target": { "catalog": target, "agent": record.agent.as_ref().map(AgentId::name) },
            "transition": {
                "before": record.before_sha256,
                "requested": record.override_sha256,
                "outcome": record.outcome.name(),
                "snapshotBefore": record.snapshot_before.map(|id| id.get()),
                "snapshotAfter": record.snapshot_after.map(|id| id.get()),
            },
            "cause": record.cause.name(),
            "initiator": { "kind": initiator },
            "problem": record.problem,
            "correlationId": record.correlation,
            "observedAtMs": observed_at_ms,
        });
        let bytes = serde_json::to_vec(&body).map_err(|_| CatalogAuditFailed)?;
        let name = format!(
            "catalog-{observed_at_ms:013}-{:x}.json",
            Sha256::digest(&bytes)
        );
        let mut file = PrivateTempFile::new_beneath(&self.namespace, &directory)
            .map_err(|_| CatalogAuditFailed)?;
        file.as_file_mut()
            .write_all(&bytes)
            .and_then(|()| file.as_file().sync_all())
            .map_err(|_| CatalogAuditFailed)?;
        file.publish_new_beneath(&directory.join(name))
            .map_err(|_| CatalogAuditFailed)?;
        sync_directory(&self.namespace.join(directory)).map_err(|_| CatalogAuditFailed)?;
        if let Some(fact) = fact(record) {
            Run::here().raise(fact);
        }
        Ok(())
    }
}

fn fact(record: &CatalogAuditRecord) -> Option<Fact> {
    if record.cause == CatalogChangeCause::AgentEnablement {
        return None;
    }
    let fact = Fact::new(match record.outcome {
        CatalogOutcome::Applied => "catalog.change_accepted",
        CatalogOutcome::Cleared => "catalog.override_removal_accepted",
        CatalogOutcome::Refused => "catalog.change_refused",
    })
    .word("cause", record.cause.name());
    Some(match record.agent {
        Some(agent) => fact.id("agent", agent.name()),
        None => fact,
    })
}

const ENABLEMENT: &str = "enablement.json";
const AGENTS: &str = "agents";
const MAX_ENABLEMENT_BYTES: u64 = 64 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct EnabledRow {
    agent: String,
    launch_digest: String,
    model: String,
    context_tokens: u32,
    output_tokens: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct EnablementFile {
    agents: Vec<EnabledRow>,
}

pub struct FileEnablements {
    namespace: PathBuf,
}

impl FileEnablements {
    pub fn in_namespace(namespace: &Path) -> Self {
        Self {
            namespace: namespace.to_path_buf(),
        }
    }
}

impl EnablementStore for FileEnablements {
    fn load(&self) -> Result<BTreeMap<AgentId, EnabledLaunch>, String> {
        let path = self.namespace.join(AGENTS).join(ENABLEMENT);
        let file = match std::fs::File::open(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(BTreeMap::new()),
            Err(error) => return Err(error.to_string()),
        };
        let mut bytes = Vec::new();
        file.take(MAX_ENABLEMENT_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| error.to_string())?;
        if bytes.len() as u64 > MAX_ENABLEMENT_BYTES {
            return Err("enablement.json is too large".into());
        }
        let file: EnablementFile =
            serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
        let mut enablements = BTreeMap::new();
        for row in file.agents {
            let agent = AgentId::parse(&row.agent)
                .ok_or_else(|| format!("enablement.json names {}, not an agent", row.agent))?;
            if row.context_tokens > ENABLED_CONTEXT_TOKENS
                || row.output_tokens > ENABLED_OUTPUT_TOKENS
            {
                return Err(format!("enablement.json gives {agent} limits over the cap"));
            }
            let earlier = enablements.insert(
                agent,
                EnabledLaunch {
                    launch_digest: row.launch_digest,
                    model: row.model,
                    context_tokens: row.context_tokens,
                    output_tokens: row.output_tokens,
                },
            );
            if earlier.is_some() {
                return Err(format!("enablement.json names {agent} twice"));
            }
        }
        Ok(enablements)
    }

    fn save(&self, enablements: &BTreeMap<AgentId, EnabledLaunch>) -> Result<(), String> {
        let file = EnablementFile {
            agents: enablements
                .iter()
                .map(|(agent, enabled)| EnabledRow {
                    agent: agent.name().to_owned(),
                    launch_digest: enabled.launch_digest.clone(),
                    model: enabled.model.clone(),
                    context_tokens: enabled.context_tokens,
                    output_tokens: enabled.output_tokens,
                })
                .collect(),
        };
        let bytes = serde_json::to_vec(&file).map_err(|error| error.to_string())?;
        let directory = Path::new(AGENTS);
        create_private_directory_tree_beneath(&self.namespace, directory)
            .map_err(|error| error.to_string())?;
        let mut temporary = PrivateTempFile::new_beneath(&self.namespace, directory)
            .map_err(|error| error.to_string())?;
        temporary
            .as_file_mut()
            .write_all(&bytes)
            .and_then(|()| temporary.as_file().sync_all())
            .map_err(|error| error.to_string())?;
        temporary
            .persist_beneath(&directory.join(ENABLEMENT))
            .map_err(|error| error.to_string())?;
        sync_directory(&self.namespace.join(AGENTS)).map_err(|error| error.to_string())
    }
}
