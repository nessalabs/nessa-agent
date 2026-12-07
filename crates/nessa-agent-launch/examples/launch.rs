use nessa_agent_launch::spec::{
    codex_config_file, launch_spec, process_environment, resolve, LaunchAgent, Placeholder,
    SessionSettings, CODEX_CONFIG_FILE,
};
use serde_json::{json, Map, Value};

fn main() {
    let mut arguments = std::env::args().skip(1);
    let named = arguments.next();
    let agent = match named.as_deref().and_then(LaunchAgent::named) {
        Some(agent) => agent,
        None => {
            let other = named;
            eprintln!("usage: launch claude|codex PLACEHOLDERS_JSON NATIVE_HOME, not {other:?}");
            std::process::exit(2);
        }
    };
    let values: Map<String, Value> = arguments
        .next()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| {
            eprintln!("the second argument is a JSON object of placeholder values");
            std::process::exit(2);
        });
    let native_home = arguments.next().unwrap_or_else(|| {
        eprintln!("the third argument is the agent's native home");
        std::process::exit(2);
    });
    let at = |slot: Placeholder| {
        let name = serde_json::to_value(slot).unwrap_or_default();
        name.as_str()
            .and_then(|name| values.get(name))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let spec = launch_spec(agent);
    let env = process_environment(&spec, std::env::vars(), &native_home, &at);
    let api_key_helper = match &spec.session {
        SessionSettings::Claude { api_key_helper } => Some(resolve(api_key_helper, &at)),
        SessionSettings::Codex { .. } => None,
    };
    let answer = json!({
        "spec": spec,
        "environment": env,
        "arguments": spec.arguments.iter().map(|value| resolve(value, &at)).collect::<Vec<_>>(),
        "apiKeyHelper": api_key_helper,
        "configFile": codex_config_file(&spec, &at)
            .map(|text| json!({"name": CODEX_CONFIG_FILE, "text": text})),
    });
    println!("{answer}");
}
