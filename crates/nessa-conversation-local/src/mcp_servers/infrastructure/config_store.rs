use super::stored_servers::{block, parse_block, revision};
use nessa_agent_ports::clock::Clock;
use nessa_mcp_servers::application::{
    McpServerStore, StoreError, StoreFuture, StoreLock, StoredServers, Written,
};
use nessa_mcp_servers::domain::{ConfigurationKey, StoredMcpServer};
use serde_json::{Map, Value};
use std::{io, sync::Arc, time::Duration};

pub const LOCK_WAIT: Duration = Duration::from_secs(2);
const LOCK_RETRY: Duration = Duration::from_millis(20);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Published {
    Durable,
    NotDurable,
}

pub trait ConfigFiles: Send + Sync {
    fn read(&self, limit: usize) -> io::Result<Option<Vec<u8>>>;
    fn publish(&self, bytes: &[u8]) -> io::Result<Published>;
    fn try_lock(&self) -> io::Result<Option<StoreLock>>;
}

pub type ConfigParse = Box<dyn Fn(&[u8]) -> bool + Send + Sync>;

pub struct ConfigCheck {
    pub limit: usize,
    pub parses: ConfigParse,
}

pub struct ConfigJson {
    files: Arc<dyn ConfigFiles>,
    check: ConfigCheck,
    clock: Arc<dyn Clock>,
}

impl ConfigJson {
    pub fn new(files: Arc<dyn ConfigFiles>, check: ConfigCheck, clock: Arc<dyn Clock>) -> Self {
        Self {
            files,
            check,
            clock,
        }
    }

    pub async fn lock(&self) -> Result<StoreLock, StoreError> {
        let deadline = self.clock.now() + LOCK_WAIT;
        loop {
            let files = self.files.clone();
            match nessa_telemetry::blocking(move || files.try_lock()).await {
                Ok(Ok(Some(lock))) => return Ok(lock),
                Ok(Ok(None)) if self.clock.now() >= deadline => return Err(StoreError::Busy),
                Ok(Ok(None)) => {
                    let retry = self.clock.now() + LOCK_RETRY;
                    self.clock.sleep_until(retry.min(deadline)).await;
                }
                Ok(Err(_)) | Err(_) => return Err(StoreError::Unavailable),
            }
        }
    }

    pub fn document(&self) -> Result<Map<String, Value>, StoreError> {
        let Some(bytes) = self
            .files
            .read(self.check.limit)
            .map_err(|_| StoreError::Unavailable)?
        else {
            return Ok(Map::new());
        };
        self.checked(&bytes)?;
        match serde_json::from_slice(&bytes) {
            Ok(Value::Object(document)) => Ok(document),
            _ => Err(StoreError::ConfigInvalid),
        }
    }

    pub fn publish(&self, document: Map<String, Value>) -> Result<Published, StoreError> {
        let bytes = self.serialised(&Value::Object(document))?;
        self.checked(&bytes)?;
        self.files
            .publish(&bytes)
            .map_err(|_| StoreError::Unavailable)
    }

    pub fn check(&self, document: &Map<String, Value>) -> Result<(), StoreError> {
        let bytes = self.serialised(&Value::Object(document.clone()))?;
        self.checked(&bytes)
    }

    fn serialised(&self, document: &Value) -> Result<Vec<u8>, StoreError> {
        let mut bytes =
            serde_json::to_vec_pretty(document).map_err(|_| StoreError::ConfigInvalid)?;
        if bytes.len() + 1 > self.check.limit {
            bytes = serde_json::to_vec(document).map_err(|_| StoreError::ConfigInvalid)?;
        }
        bytes.push(b'\n');
        Ok(bytes)
    }

    fn checked(&self, bytes: &[u8]) -> Result<(), StoreError> {
        if bytes.len() > self.check.limit {
            return Err(StoreError::ConfigTooLarge);
        }
        if !(self.check.parses)(bytes) {
            return Err(StoreError::ConfigInvalid);
        }
        Ok(())
    }
}

pub struct ConfigJsonStore {
    config: ConfigJson,
    agents: Map<String, Value>,
    key: ConfigurationKey,
}

impl ConfigJsonStore {
    pub fn new(
        files: Arc<dyn ConfigFiles>,
        check: ConfigCheck,
        agents: Map<String, Value>,
        clock: Arc<dyn Clock>,
        key: ConfigurationKey,
    ) -> Self {
        Self {
            config: ConfigJson::new(files, check, clock),
            agents,
            key,
        }
    }
}

fn stored_block(document: &Map<String, Value>) -> Option<&Value> {
    document.get("agents")?.as_object()?.get("mcpServers")
}

impl McpServerStore for ConfigJsonStore {
    fn lock_wait(&self) -> Duration {
        LOCK_WAIT
    }

    fn lock(&self) -> StoreFuture<'_, StoreLock> {
        Box::pin(self.config.lock())
    }

    fn read(&self) -> Result<StoredServers, StoreError> {
        let document = self.config.document()?;
        let stored = stored_block(&document);
        let servers = match stored {
            Some(block) => parse_block(block).ok_or(StoreError::ConfigInvalid)?,
            None => Vec::new(),
        };
        Ok(StoredServers {
            revision: revision(&self.key, stored),
            servers,
        })
    }

    fn write(&self, expected: &str, servers: &[StoredMcpServer]) -> Result<Written, StoreError> {
        let mut document = self.config.document()?;
        let current = revision(&self.key, stored_block(&document));
        if current != expected {
            return Err(StoreError::RevisionConflict { revision: current });
        }
        let written = block(servers).ok_or(StoreError::ConfigInvalid)?;
        let new_revision = revision(&self.key, Some(&written));
        let agents = document.entry("agents").or_insert(Value::Null);
        if agents.is_null() {
            *agents = Value::Object(self.agents.clone());
        }
        let Value::Object(agents) = agents else {
            return Err(StoreError::ConfigInvalid);
        };
        agents.insert("mcpServers".into(), written);
        let published = self.config.publish(document)?;
        Ok(Written {
            revision: new_revision,
            durable: published == Published::Durable,
        })
    }
}
