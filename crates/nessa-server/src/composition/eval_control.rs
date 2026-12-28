struct DataEvalHooks;

impl nessa_data::EvalHooks for DataEvalHooks {
    fn store_fence_off(&self) -> bool {
        nessa_eval_control::flag(nessa_eval_control::Flag::StoreFenceOff)
    }

    fn before_statement(&self) {
        nessa_eval_control::before_statement();
    }
}

pub(crate) fn data_eval_hooks() -> std::sync::Arc<dyn nessa_data::EvalHooks> {
    std::sync::Arc::new(DataEvalHooks)
}

pub fn eval_control(serving: bool) -> Result<Option<nessa_eval_control::Running>, String> {
    if !serving {
        return Ok(None);
    }
    let folder = std::env::var_os("NESSA_EVAL_CONTROL")
        .map(std::path::PathBuf::from)
        .ok_or("an eval build serves only in an eval world: NESSA_EVAL_CONTROL is not set")?;
    nessa_eval_control::start(&folder, &process())
        .map(Some)
        .map_err(|error| error.to_string())
}

fn process() -> String {
    std::env::var("NESSA_EVAL_PROCESS").unwrap_or_else(|_| "gateway".to_owned())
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
        let choices = nessa_sdk::acp::vendors::discovery::read_model_choices(
            agent,
            &session,
            true,
            session.get("native"),
        );
        if let Err(error) = choices
            .ok_or_else(|| "no model choices".to_owned())
            .and_then(|choices| catalog.replace_choices(agent, Some(choices)))
        {
            tracing::error!(agent = name, %error, "eval model choices were not published");
        }
    }
}

struct KeyStoreEntry(std::path::PathBuf);
impl nessa_vault::application::SecretStore for KeyStoreEntry {
    fn read(
        &self,
    ) -> Result<Option<zeroize::Zeroizing<Vec<u8>>>, nessa_vault::application::SecretUnavailable>
    {
        match std::fs::read(&self.0) {
            Ok(bytes) => Ok(Some(zeroize::Zeroizing::new(bytes))),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(nessa_vault::application::SecretUnavailable::Unavailable),
        }
    }
    fn write(&self, bytes: &[u8]) -> Result<(), nessa_vault::application::SecretUnavailable> {
        std::fs::write(&self.0, bytes)
            .map_err(|_| nessa_vault::application::SecretUnavailable::Unavailable)
    }
    fn delete(&self) -> Result<(), nessa_vault::application::SecretUnavailable> {
        match std::fs::remove_file(&self.0) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                Err(nessa_vault::application::SecretUnavailable::Unavailable)
            }
            _ => Ok(()),
        }
    }
}

pub(super) fn key_store_entry() -> Option<std::sync::Arc<dyn nessa_vault::application::SecretStore>>
{
    nessa_eval_control::key_store()
        .map(|store| std::sync::Arc::new(KeyStoreEntry(store.join(process()))) as _)
}
