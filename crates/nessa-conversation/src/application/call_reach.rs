use crate::domain::{
    one_name, own_server, runs_on_its_own, server_and_tool, CallFacts, CallKind, CallReach, Site,
};
use nessa_agent_domain::agent_execution::permissions::{RealPlaces, ReviewedCall, RuleSubject};
use serde_json::{Map, Value};
use std::path::Path;

const COMMAND_KEYS: [&str; 4] = ["command", "cmd", "argv", "script"];
const FOLDER_KEYS: [&str; 3] = ["cwd", "workdir", "working_directory"];
const KEYS_THAT_KEEP_THE_MEANING: [&str; 10] = [
    "description",
    "justification",
    "reason",
    "timeout",
    "timeout_ms",
    "timeoutSeconds",
    "yield_time_ms",
    "max_output_tokens",
    "run_in_background",
    "_meta",
];

pub fn asked_about(about: RuleSubject<'_>, workspace: &str) -> Option<CallReach> {
    let reach = match about {
        RuleSubject::Call(call) => call_reach(call, workspace),
        RuleSubject::Site { tool, site } => CallReach::on_site(tool, &Site::parse(site)?),
    };
    (!reach.tool().is_empty()).then_some(reach)
}

pub fn call_reach(call: &ReviewedCall, workspace: &str) -> CallReach {
    let name = name_of(call);
    let arguments = given(call, &name);
    let kind = kind_of(&name, call, &arguments);
    let places = call.places.as_ref();
    let mut facts = CallFacts {
        kind,
        names_a_tool: call.names_a_tool || call.mcp.is_some(),
        command: None,
        plain: false,
        places: None,
        site: None,
    };
    match kind {
        CallKind::Command => {
            facts.command = command_of(&arguments);
            facts.plain = runs_on_its_own(&name) && plain(&arguments, workspace, places);
        }
        CallKind::Read | CallKind::Change => facts.places = places.cloned(),
        CallKind::Search => facts.places = places.cloned().map(|places| searched(call, places)),
        CallKind::Page => facts.site = site_of(&arguments),
        CallKind::Tool => {}
    }
    CallReach::of(name, facts)
}

fn name_of(call: &ReviewedCall) -> String {
    match &call.mcp {
        Some(mcp) => one_name(Some(mcp.server()), mcp.tool()),
        None => {
            let (server, tool) = server_and_tool(&call.name);
            one_name(server, tool)
        }
    }
}

fn searched(call: &ReviewedCall, mut places: RealPlaces) -> RealPlaces {
    if call.files.is_empty() {
        places.files.push(places.project.clone());
    }
    places
}

fn given(call: &ReviewedCall, name: &str) -> Map<String, Value> {
    let said = serde_json::from_str::<Map<String, Value>>(&call.arguments_json).unwrap_or_default();
    let text = |key: &str| said.get(key).and_then(Value::as_str);
    let wrapped = (text("server"), text("tool"), said.get("arguments"));
    if let (3, (Some(server), Some(tool), Some(Value::Object(given)))) = (said.len(), wrapped) {
        if one_name(Some(server), tool) == name {
            return given.clone();
        }
    }
    said
}

fn kind_of(name: &str, call: &ReviewedCall, arguments: &Map<String, Value>) -> CallKind {
    let named = CallKind::of_tool(name);
    let (server, _) = server_and_tool(name);
    if named != CallKind::Tool || server.is_some_and(|server| !own_server(server)) {
        return named;
    }
    let has = |keys: &[&str]| keys.iter().any(|key| arguments.contains_key(*key));
    if has(&COMMAND_KEYS) {
        CallKind::Command
    } else if server.is_some() {
        CallKind::Tool
    } else if !call.files.is_empty() {
        CallKind::Change
    } else if has(&["url"]) {
        CallKind::Page
    } else {
        CallKind::Tool
    }
}

fn words_of(value: &Value) -> Option<String> {
    match value {
        Value::String(line) => Some(line.clone()),
        Value::Array(parts) if parts.iter().all(Value::is_string) => {
            serde_json::to_string(parts).ok()
        }
        _ => None,
    }
}

fn command_of(arguments: &Map<String, Value>) -> Option<String> {
    let said = arguments
        .iter()
        .filter(|(key, _)| COMMAND_KEYS.contains(&key.as_str()));
    let mut commands = said.map(|(_, value)| words_of(value));
    let command = commands.next()??;
    commands.next().is_none().then_some(command)
}

fn plain(arguments: &Map<String, Value>, workspace: &str, places: Option<&RealPlaces>) -> bool {
    let project = places.map(|places| places.project.as_path());
    let here = |value: &Value| {
        let named = value.as_str().map(Path::new);
        value.is_null()
            || named == Some(Path::new(workspace))
            || named.is_some() && named == project
    };
    arguments.iter().all(|(key, value)| {
        let key = key.as_str();
        COMMAND_KEYS.contains(&key)
            || KEYS_THAT_KEEP_THE_MEANING.contains(&key)
            || FOLDER_KEYS.contains(&key) && here(value)
    })
}

fn site_of(arguments: &Map<String, Value>) -> Option<Site> {
    let address = url::Url::parse(arguments.get("url")?.as_str()?).ok()?;
    if !matches!(address.scheme(), "http" | "https")
        || address.port().is_some()
        || !address.username().is_empty()
        || address.password().is_some()
    {
        return None;
    }
    Site::parse(address.host_str()?)
}

#[cfg(test)]
#[path = "../../tests/conversation/rule_reach.rs"]
mod tests;
