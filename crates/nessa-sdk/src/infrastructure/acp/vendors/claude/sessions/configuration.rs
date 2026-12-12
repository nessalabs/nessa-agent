use crate::application::agent_execution::agents::AgentError;
use crate::infrastructure::json_rpc::protocol;
use serde_json::Value;
pub(super) fn verify_config(
    result: &Value,
    model: &str,
    alias: Option<&str>,
    expected_mode: Option<&str>,
) -> Result<(), AgentError> {
    let options = result
        .get("configOptions")
        .and_then(Value::as_array)
        .ok_or_else(|| protocol("missing session config options"))?;
    let mut model_option = None;
    let mut mode_option = None;
    for option in options {
        let selected = match option.get("id").and_then(Value::as_str) {
            Some("model") => &mut model_option,
            Some("mode") => &mut mode_option,
            _ => continue,
        };
        if selected.replace(option).is_some() {
            return Err(protocol("duplicate model or mode config option"));
        }
    }
    // Establish an unambiguous selection before interpreting either value. Mode
    // duplicates are invalid even before the host applies its initial default.
    let reported = current(model_option);
    if !(reported == Some(model) || alias.is_some_and(|alias| reported == Some(alias))) {
        return Err(protocol(
            "provider did not select the exact configured model",
        ));
    }
    if expected_mode.is_some_and(|expected| current(mode_option) != Some(expected)) {
        return Err(protocol("provider permission mode did not match selection"));
    }
    Ok(())
}

fn current(option: Option<&Value>) -> Option<&str> {
    option
        .and_then(|option| option.get("currentValue"))
        .and_then(Value::as_str)
}

#[cfg(test)]
#[path = "../../../../../../tests/infrastructure/acp/vendors/claude/sessions/configuration.rs"]
mod tests;
