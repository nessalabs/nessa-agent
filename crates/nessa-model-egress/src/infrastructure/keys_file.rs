use std::collections::BTreeMap;
use std::path::PathBuf;

use async_trait::async_trait;
use nessa_agent_launch::spec::EgressProvider;
use zeroize::Zeroizing;

use crate::application::{EgressStoreError, ModelKeys, ProviderKey};

pub struct FileModelKeys {
    path: PathBuf,
}

impl FileModelKeys {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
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
            let text = match std::fs::read(&path) {
                Ok(text) => Zeroizing::new(text),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                Err(error) => return Err(EgressStoreError::Unavailable(error.to_string())),
            };
            let keys: BTreeMap<String, String> = serde_json::from_slice(&text)
                .map_err(|_| EgressStoreError::Corrupt("the model key file".into()))?;
            Ok(keys.get(&wanted).cloned().map(ProviderKey::new))
        })
        .await
        .map_err(|error| EgressStoreError::Unavailable(error.to_string()))?
    }
}
