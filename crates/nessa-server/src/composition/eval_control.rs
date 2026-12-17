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
