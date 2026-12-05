use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_agent_launch::spec::EgressProvider;
use zeroize::Zeroizing;

use crate::application::{EgressStoreError, ModelKeyWriter, ModelKeys, ProviderKey};

pub struct FileModelKeys {
    path: PathBuf,
    writing: Arc<Mutex<()>>,
}

impl FileModelKeys {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            writing: Arc::new(Mutex::new(())),
        }
    }

    async fn change(
        &self,
        name: String,
        key: Option<Zeroizing<String>>,
    ) -> Result<Option<ProviderKey>, EgressStoreError> {
        let path = self.path.clone();
        let writing = Arc::clone(&self.writing);
        tokio::task::spawn_blocking(move || {
            let _held = writing
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let unavailable =
                |error: std::io::Error| EgressStoreError::Unavailable(error.to_string());
            let mut keys = read_all(&path)?;
            let previous = match key {
                Some(key) => keys.insert(name, key.to_string()),
                None => match keys.remove(&name) {
                    Some(previous) => Some(previous),
                    None => return Ok(None),
                },
            };
            let parent = path.parent().ok_or_else(|| {
                EgressStoreError::Unavailable("the model key file has no folder".into())
            })?;
            nessa_local_storage::create_directory(parent).map_err(unavailable)?;
            let text = Zeroizing::new(
                serde_json::to_vec(&keys)
                    .map_err(|_| EgressStoreError::Corrupt("the model key file".into()))?,
            );
            let mut file =
                nessa_local_storage::PrivateTempFile::new_in(parent).map_err(unavailable)?;
            file.as_file_mut().write_all(&text).map_err(unavailable)?;
            file.as_file_mut().sync_all().map_err(unavailable)?;
            file.persist(&path).map_err(unavailable)?;
            #[cfg(unix)]
            std::fs::File::open(parent)
                .and_then(|folder| folder.sync_all())
                .map_err(unavailable)?;
            Ok(previous.map(ProviderKey::new))
        })
        .await
        .map_err(|error| EgressStoreError::Unavailable(error.to_string()))?
    }

    pub fn subject(group: &str, provider: EgressProvider) -> String {
        let provider = match provider {
            EgressProvider::Anthropic => "anthropic",
            EgressProvider::Openai => "openai",
        };
        format!("model-key:{group}:{provider}")
    }
}

#[async_trait]
impl ModelKeys for FileModelKeys {
    async fn key(
        &self,
        org: &str,
        group: &str,
        provider: EgressProvider,
    ) -> Result<Option<ProviderKey>, EgressStoreError> {
        let path = self.path.clone();
        let wanted = format!("{org}/{}", Self::subject(group, provider));
        tokio::task::spawn_blocking(move || {
            Ok(read_all(&path)?.get(&wanted).cloned().map(ProviderKey::new))
        })
        .await
        .map_err(|error| EgressStoreError::Unavailable(error.to_string()))?
    }
}

#[async_trait]
impl ModelKeyWriter for FileModelKeys {
    async fn set(
        &self,
        org: &str,
        group: &str,
        provider: EgressProvider,
        key: &ProviderKey,
    ) -> Result<Option<ProviderKey>, EgressStoreError> {
        let name = format!("{org}/{}", Self::subject(group, provider));
        self.change(name, Some(Zeroizing::new(key.expose().to_owned())))
            .await
    }

    async fn clear(
        &self,
        org: &str,
        group: &str,
        provider: EgressProvider,
    ) -> Result<Option<ProviderKey>, EgressStoreError> {
        let name = format!("{org}/{}", Self::subject(group, provider));
        self.change(name, None).await
    }
}

fn read_all(path: &Path) -> Result<BTreeMap<String, String>, EgressStoreError> {
    let text = match std::fs::read(path) {
        Ok(text) => Zeroizing::new(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(error) => return Err(EgressStoreError::Unavailable(error.to_string())),
    };
    serde_json::from_slice(&text)
        .map_err(|_| EgressStoreError::Corrupt("the model key file".into()))
}
