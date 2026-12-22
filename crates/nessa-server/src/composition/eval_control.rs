pub fn eval_control(serving: bool) -> Result<Option<nessa_eval_control::Running>, String> {
    if !serving {
        return Ok(None);
    }
    let folder = std::env::var_os("NESSA_EVAL_CONTROL")
        .map(std::path::PathBuf::from)
        .ok_or("an eval build serves only in an eval world: NESSA_EVAL_CONTROL is not set")?;
    let process = std::env::var("NESSA_EVAL_PROCESS").unwrap_or_else(|_| "gateway".to_owned());
    nessa_eval_control::start(&folder, &process)
        .map(Some)
        .map_err(|error| error.to_string())
}

pub(super) fn model_choices(catalog: &nessa_catalog::application::CatalogService) {
    let Some(document) = std::env::var_os("NESSA_EVAL_MODEL_CHOICES") else {
        return;
    };
    let parsed: serde_json::Map<String, serde_json::Value> =
        match serde_json::from_str(&document.to_string_lossy()) {
            Ok(parsed) => parsed,
            Err(error) => {
                tracing::error!(%error, "NESSA_EVAL_MODEL_CHOICES is not a JSON object");
                return;
            }
        };
    for (name, session) in parsed {
        let Some(agent) = nessa_types::agents::AgentId::parse(&name) else {
            tracing::error!(agent = name, "NESSA_EVAL_MODEL_CHOICES names no agent");
            continue;
        };
        let choices =
            nessa_sdk::application::model_catalog::ModelChoices::read(agent, &session, true, None);
        if let Err(error) = choices
            .ok_or_else(|| "no model choices".to_owned())
            .and_then(|choices| catalog.replace_choices(agent, Some(choices)))
        {
            tracing::error!(agent = name, %error, "eval model choices were not published");
        }
    }
}

/// This process's one entry in the world's stand-in key store.
struct KeyStoreEntry(std::path::PathBuf);
impl crate::secrets::SecretStore for KeyStoreEntry {
    fn read(
        &self,
    ) -> Result<Option<zeroize::Zeroizing<Vec<u8>>>, crate::secrets::SecretUnavailable> {
        match std::fs::read(&self.0) {
            Ok(bytes) => Ok(Some(zeroize::Zeroizing::new(bytes))),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(crate::secrets::SecretUnavailable::Unavailable),
        }
    }
    fn write(&self, bytes: &[u8]) -> Result<(), crate::secrets::SecretUnavailable> {
        std::fs::write(&self.0, bytes).map_err(|_| crate::secrets::SecretUnavailable::Unavailable)
    }
    fn delete(&self) -> Result<(), crate::secrets::SecretUnavailable> {
        match std::fs::remove_file(&self.0) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                Err(crate::secrets::SecretUnavailable::Unavailable)
            }
            _ => Ok(()),
        }
    }
}

pub(super) fn key_store_entry() -> Option<std::sync::Arc<dyn crate::secrets::SecretStore>> {
    let process = std::env::var("NESSA_EVAL_PROCESS").unwrap_or_else(|_| "gateway".to_owned());
    nessa_eval_control::key_store()
        .map(|store| std::sync::Arc::new(KeyStoreEntry(store.join(process))) as _)
}
