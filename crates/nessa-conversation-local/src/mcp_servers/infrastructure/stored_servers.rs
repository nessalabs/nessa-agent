use nessa_agent_ports::agent_execution::mcp_servers::MAX_MCP_SERVER_NAME_BYTES;
use nessa_mcp_servers::domain::{
    stored_revision, ConfigurationKey, ConfiguredMcpServer, RemoteConfigured, StdioServer,
    StoredMcpServer,
};
use serde::{
    de::{MapAccess, Visitor},
    Deserialize, Deserializer, Serialize,
};
use serde_json::Value;
use std::{collections::BTreeMap, fmt, path::PathBuf};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredFileServer {
    name: String,
    command: PathBuf,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default = "enabled")]
    enabled: bool,
    #[serde(default)]
    env: Entries,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WrittenMcpServer<'a> {
    name: &'a str,
    command: &'a std::path::Path,
    args: &'a [String],
    enabled: bool,
    env: &'a BTreeMap<String, String>,
}

#[derive(Default)]
struct Entries(Vec<(String, String)>);
impl<'de> Deserialize<'de> for Entries {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Each;
        impl<'de> Visitor<'de> for Each {
            type Value = Entries;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object of variable names and string values")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Entries, A::Error> {
                let mut entries = Vec::new();
                while let Some(entry) = map.next_entry::<String, String>()? {
                    entries.push(entry);
                }
                Ok(Entries(entries))
            }
        }
        deserializer.deserialize_map(Each)
    }
}

fn enabled() -> bool {
    true
}

impl StoredFileServer {
    fn configured(self, index: usize) -> Result<ConfiguredMcpServer, String> {
        check_name(&self.name, index)?;
        let name = self.name.clone();
        ConfiguredMcpServer::new(
            StdioServer::new(self.name, self.command, self.args),
            self.enabled,
            self.env.0,
        )
        .map_err(|repeated| {
            format!(
                "MCP server {name:?} names the variable {:?} twice",
                repeated.name
            )
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredRemote {
    kind: String,
    id: String,
    name: String,
    url: String,
    #[serde(default = "enabled")]
    enabled: bool,
}

pub fn stored_servers<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<StoredMcpServer>, D::Error> {
    let values = Vec::<Box<serde_json::value::RawValue>>::deserialize(deserializer)?;
    values
        .into_iter()
        .enumerate()
        .map(|(index, value)| parse_entry(value.get(), index))
        .collect::<Result<_, _>>()
        .map_err(serde::de::Error::custom)
}

#[derive(Deserialize)]
struct KindProbe {
    kind: Option<String>,
}

fn parse_entry(raw: &str, index: usize) -> Result<StoredMcpServer, String> {
    let kind = serde_json::from_str::<KindProbe>(raw)
        .map_err(|error| error.to_string())?
        .kind;
    match kind.as_deref() {
        Some("remote") => {
            let stored: StoredRemote =
                serde_json::from_str(raw).map_err(|error| error.to_string())?;
            if stored.kind != "remote" {
                return Err(format!("agents.mcpServers entry {index} is not remote"));
            }
            check_name(&stored.name, index)?;
            let id = uuid::Uuid::parse_str(&stored.id).map_err(|_| {
                format!("agents.mcpServers entry {index} has an id that is not a UUID")
            })?;
            Ok(StoredMcpServer::Remote(RemoteConfigured::new(
                id,
                stored.name,
                stored.url,
                stored.enabled,
            )))
        }
        Some(_) => Err(format!(
            "agents.mcpServers entry {index} has an unknown kind"
        )),
        None => {
            let stored: StoredFileServer =
                serde_json::from_str(raw).map_err(|error| error.to_string())?;
            stored.configured(index).map(StoredMcpServer::Stdio)
        }
    }
}

fn check_name(name: &str, index: usize) -> Result<(), String> {
    let bytes = name.len();
    if bytes > MAX_MCP_SERVER_NAME_BYTES {
        tracing::warn!(
            index,
            bytes,
            max = MAX_MCP_SERVER_NAME_BYTES,
            "agents.mcpServers entry's name is past the bound; the configuration is refused"
        );
        return Err(format!(
            "the MCP server name of agents.mcpServers entry {index} is {bytes} bytes, \
             past the {MAX_MCP_SERVER_NAME_BYTES} allowed"
        ));
    }
    Ok(())
}

pub fn parse_block(block: &Value) -> Option<Vec<StoredMcpServer>> {
    stored_servers(block).ok()
}

pub fn block(servers: &[StoredMcpServer]) -> Option<Value> {
    let mut stored = Vec::with_capacity(servers.len());
    for server in servers {
        let value = match server {
            StoredMcpServer::Stdio(configured) => serde_json::to_value(WrittenMcpServer {
                name: configured.server().name(),
                command: configured.server().command(),
                args: configured.server().args(),
                enabled: configured.enabled(),
                env: configured.env(),
            })
            .ok()?,
            StoredMcpServer::Remote(remote) => serde_json::json!({
                "kind": "remote",
                "id": remote.id().to_string(),
                "name": remote.name(),
                "url": remote.url(),
                "enabled": remote.enabled(),
            }),
        };
        stored.push(value);
    }
    Some(Value::Array(stored))
}

pub fn revision(key: &ConfigurationKey, block: Option<&Value>) -> String {
    let empty = Value::Array(Vec::new());
    let bytes = serde_json::to_vec(block.unwrap_or(&empty)).unwrap_or_default();
    stored_revision(key, &bytes)
}
