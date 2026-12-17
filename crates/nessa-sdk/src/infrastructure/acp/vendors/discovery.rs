//! Model discovery for local launches. Adapter profiles supply selection
//! semantics and binding ceilings. The gateway owns refresh and publication.
#![deny(missing_docs)]
use super::vendor;
use crate::application::agent_execution::agents::AgentError;
use crate::application::agent_execution::providers::ExecutableUseSnapshot;
use crate::application::dto::{KnowledgeCutoffDto, ModalitiesDto, ModelMetadataDto};
use crate::application::model_catalog::ModelChoices;
use crate::infrastructure::acp::sessions::AcpConfig;
use crate::infrastructure::json_rpc::{encode, request, Reader, RpcId};
use crate::infrastructure::process::{probe_process, ProcessScope};
use nessa_types::agents::{
    launch::{LaunchIdentity, OpeningGate, OpeningPurpose},
    AgentId,
};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    path::Path,
    time::Duration,
};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

const FRAME: usize = 512 * 1024;

pub(super) struct NativeList {
    pub args: &'static [&'static str],
    pub method: &'static str,
    pub modalities: fn(&Value, &str) -> Option<bool>,
}
pub(super) struct Profile {
    pub validate: fn(&Value) -> Result<(), AgentError>,
    pub documentation: &'static str,
    pub options: fn(&AcpConfig) -> Value,
    pub forwarded: fn(&AcpConfig) -> BTreeMap<OsString, OsString>,
    pub environment: &'static [(&'static str, &'static str)],
    pub selectable: fn(&str) -> bool,
    pub whole_list: bool,
    pub native: Option<NativeList>,
}

/// Whether the installed adapter supplies model choices for the local gateway.
pub fn supported(agent: AgentId) -> bool {
    vendor(agent).is_some_and(|v| v.discovery.is_some())
}

impl ModelChoices {
    /// Read an ACP session response and optional native evidence for the same launch.
    /// Ambiguous option groups are refused. No process is started.
    pub fn read(
        agent: AgentId,
        session: &Value,
        images: bool,
        native: Option<&Value>,
    ) -> Option<Self> {
        let vendor = vendor(agent)?;
        let profile = vendor.discovery.as_ref()?;
        let mut groups = session["configOptions"]
            .as_array()?
            .iter()
            .filter(|o| o["id"] == "model" || o["category"] == "model");
        let group = groups.next()?;
        if groups.next().is_some() || group["id"] != "model" || group["type"] != "select" {
            return None;
        }
        let rows = group["options"].as_array()?;
        if rows.len() > 256 {
            return None;
        }
        let mut seen = BTreeSet::new();
        let mut duplicates = BTreeSet::new();
        for id in rows.iter().filter_map(|r| r["value"].as_str()) {
            if !seen.insert(id) {
                duplicates.insert(id);
            }
        }
        let limits = super::binding_limits();
        let text = ModalitiesDto {
            text: true,
            image: false,
            audio: false,
        };
        let mut text_only = BTreeSet::new();
        let models: Vec<_> = rows
            .iter()
            .filter_map(|row| {
                let id = row["value"].as_str()?;
                let label = row["name"].as_str()?;
                if duplicates.contains(id)
                    || !(profile.selectable)(id)
                    || id.is_empty()
                    || id.len() > 256
                    || id.chars().any(|c| c.is_control() || c.is_whitespace())
                    || label.trim().is_empty()
                    || label.len() > 256
                    || label.chars().any(char::is_control)
                {
                    return None;
                }
                let evidence = profile
                    .native
                    .as_ref()
                    .and_then(|n| (n.modalities)(native?, id));
                if evidence == Some(false) {
                    text_only.insert(id.to_owned());
                }
                let image = images && evidence == Some(true);
                Some(ModelMetadataDto {
                    provider: vendor.descriptor.catalog_provider.into(),
                    model_id: id.into(),
                    display_name: label.into(),
                    input: ModalitiesDto { image, ..text },
                    output: text,
                    image_input: None,
                    tool_use: true,
                    reasoning: None,
                    fast_mode: false,
                    max_context_window_tokens: limits.max_context_window(),
                    max_output_tokens: limits.max_output(),
                    documentation_url: profile.documentation.into(),
                    knowledge_cutoff: KnowledgeCutoffDto::Unreported,
                    provider_ids: Vec::new(),
                })
            })
            .collect();
        let whole_list = profile.whole_list && models.len() == rows.len();
        let current = group["currentValue"]
            .as_str()
            .filter(|value| models.iter().any(|m| m.model_id.as_str() == *value))
            .map(str::to_owned);
        Some(Self {
            agent,
            models,
            text_only,
            whole_list,
            current,
        })
    }
}

/// Inputs of a single default-account probe. Both executables are admitted at spawn.
pub struct LocalDiscovery<'a> {
    /// Adapter being probed under the gateway default account.
    pub agent: AgentId,
    /// Launch configuration. The probe substitutes a private directory and omits MCP servers.
    pub config: AcpConfig,
    /// Same installed CLI the adapter uses, for optional native metadata.
    pub cli: &'a ExecutableUseSnapshot,
    /// Admits each process as a status probe and tracks its lifetime.
    pub gate: &'a dyn OpeningGate,
}

impl LocalDiscovery<'_> {
    fn start(
        &self,
        program: &ExecutableUseSnapshot,
        args: &[String],
        cwd: &Path,
    ) -> Option<ProcessScope> {
        let lease = self
            .gate
            .admit(
                &LaunchIdentity::default_of(self.agent),
                OpeningPurpose::StatusProbe,
            )
            .ok()?;
        let mut guard = program.admit().ok()?;
        let mut environment = self.config.environment.clone();
        environment.extend(self.config.runtime_environment.clone());
        environment.extend(self.config.credential_environment.clone());
        let process = probe_process(program.executable(), args, &environment, cwd, lease).ok()?;
        guard.spawned();
        guard.release().ok()?;
        Some(process)
    }

    /// Probe in a private empty directory, without sending a prompt. Each exchange
    /// has a deadline and owns its process group. Cancellation drops the scope.
    /// Unavailable adapters return no choices. Native failure leaves images unknown.
    pub async fn probe(mut self) -> Option<ModelChoices> {
        let profile = vendor(self.agent)?.discovery.as_ref()?;
        self.config
            .environment
            .extend((profile.forwarded)(&self.config));
        for &(key, value) in profile.environment {
            self.config
                .runtime_environment
                .insert(key.into(), value.into());
        }
        let directory = tempfile::tempdir().ok()?;
        let cwd = directory.path().canonicalize().ok()?;
        let args = self
            .config
            .command_arguments()
            .map(|a| a.to_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()?;
        let mut adapter = self.start(&self.config.executable, &args, &cwd)?;
        let result = nessa_timer::clock::timeout(
            Duration::from_secs(15),
            session(&mut adapter, &cwd, profile, &self.config),
        )
        .await;
        adapter
            .cleanup(Duration::from_millis(200), Duration::from_secs(2))
            .await
            .ok()?;
        let (session, images) = result.ok()??;
        let native = match &profile.native {
            Some(list) if images => self.native(&cwd, list).await,
            _ => None,
        };
        ModelChoices::read(self.agent, &session, images, native.as_ref())
    }

    async fn native(&self, cwd: &Path, list: &NativeList) -> Option<Value> {
        let args = list.args.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mut process = self.start(self.cli, &args, cwd)?;
        let result = nessa_timer::clock::timeout(
            Duration::from_secs(8),
            native_list(&mut process, list.method),
        )
        .await;
        process
            .cleanup(Duration::from_millis(200), Duration::from_secs(2))
            .await
            .ok()?;
        result.ok()?
    }
}

async fn session(
    process: &mut ProcessScope,
    cwd: &Path,
    profile: &Profile,
    config: &AcpConfig,
) -> Option<(Value, bool)> {
    let mut reader = Reader::new(process.stdout.take()?, FRAME);
    let input = process.stdin.as_mut()?;
    let mut images = false;
    for (id, method, params) in [
        (
            1,
            "initialize",
            json!({"protocolVersion":1,"clientCapabilities":{},"clientInfo":{"name":"nessa","version":env!("CARGO_PKG_VERSION")}}),
        ),
        (
            2,
            "session/new",
            json!({"cwd":cwd,"mcpServers":[],"_meta":(profile.options)(config)}),
        ),
    ] {
        input
            .write_all(&encode(request(id, method, params), FRAME).ok()?)
            .await
            .ok()?;
        loop {
            let message = reader.next().await.ok()?;
            if message.id.is_none() {
                continue;
            }
            if message.id != Some(RpcId::Number(id)) || message.method.is_some() {
                return None;
            }
            let result = message.result?;
            if id == 2 {
                return Some((result, images));
            }
            (profile.validate)(&result).ok()?;
            images = result.pointer("/agentCapabilities/promptCapabilities/image")
                == Some(&Value::Bool(true));
            break;
        }
    }
    None
}

async fn native_list(process: &mut ProcessScope, method: &str) -> Option<Value> {
    let mut lines = BufReader::new(process.stdout.take()?.take(FRAME as u64)).lines();
    let input = process.stdin.as_mut()?;
    for (id, method, params) in [
        (
            1,
            "initialize",
            json!({"clientInfo":{"name":"nessa","version":env!("CARGO_PKG_VERSION")}}),
        ),
        (2, method, json!({})),
    ] {
        let message = json!({"id":id,"method":method,"params":params});
        input.write_all(&encode(message, FRAME).ok()?).await.ok()?;
        loop {
            let line = lines.next_line().await.ok()??;
            let answer: Value = serde_json::from_str(&line).ok()?;
            if answer.get("id").is_none() {
                continue;
            }
            if answer["id"] != id || answer.get("error").is_some() || answer.get("method").is_some()
            {
                return None;
            }
            let result = answer.get("result")?;
            if id == 2 {
                return Some(result.clone());
            }
            break;
        }
    }
    None
}
