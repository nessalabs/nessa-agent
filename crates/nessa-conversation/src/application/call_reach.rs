use crate::domain::{
    one_name, own_server, runs_on_its_own, said_by_one_name, server_and_tool, CallFacts, CallKind,
    CallReach, Site, WEB_SEARCH,
};
use nessa_agent_domain::agent_execution::permissions::{CallPlaces, ReviewedCall, RuleSubject};
use nessa_agent_domain::agent_execution::tools::ToolKind;
use serde_json::{Map, Value};
use std::path::Path;

const COMMAND_KEYS: [&str; 4] = ["command", "cmd", "argv", "script"];
pub(super) const FOLDER_KEYS: [&str; 3] = ["cwd", "workdir", "working_directory"];
const PAGE_KEYS: [&str; 4] = ["url", "prompt", "format", "timeout"];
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
    let (server, tool) = marked_tool(call);
    let name = one_name(server, tool);
    let arguments = given(call, &name);
    let kind = kind_of(&name, call, &arguments);
    let places = call.places.as_ref();
    let mut facts = CallFacts {
        kind,
        command: None,
        plain: false,
        places: None,
        site: None,
        host: None,
    };
    match kind {
        CallKind::Command => {
            facts.command = command_of(&arguments);
            facts.plain = runs_on_its_own(&name) && plain(&arguments, workspace, places);
        }
        CallKind::Read | CallKind::Change | CallKind::Search | CallKind::Files => {
            facts.places = places.cloned();
        }
        CallKind::Page => (facts.site, facts.host) = site_of(&arguments),
        CallKind::Tool => {
            let named = call.names_a_tool || call.mcp.is_some();
            facts.plain = named
                && said_by_one_name(server, tool)
                && (name != WEB_SEARCH || only_searches(&arguments));
        }
    }
    CallReach::of(name, facts)
}

fn only_searches(arguments: &Map<String, Value>) -> bool {
    let words = |value: &Value| {
        value
            .as_array()
            .is_some_and(|all| all.iter().all(Value::is_string))
    };
    arguments.contains_key("query")
        && arguments.iter().all(|(key, value)| match key.as_str() {
            "query" => value.is_string(),
            "allowed_domains" | "blocked_domains" => words(value),
            _ => false,
        })
}

fn marked_tool(call: &ReviewedCall) -> (Option<&str>, &str) {
    match &call.mcp {
        Some(mcp) => (Some(mcp.server()), mcp.tool()),
        None => server_and_tool(&call.name),
    }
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
    } else if call
        .places
        .as_ref()
        .is_some_and(|places| !places.any().is_empty())
    {
        match call.kind {
            Some(ToolKind::Read) => CallKind::Read,
            Some(ToolKind::Search) => CallKind::Search,
            Some(ToolKind::Edit | ToolKind::Delete | ToolKind::Move) => CallKind::Change,
            _ => CallKind::Files,
        }
    } else if has(&["url"]) {
        CallKind::Page
    } else {
        CallKind::Tool
    }
}

fn reads_as_words(line: &str) -> bool {
    serde_json::from_str::<Vec<String>>(line).is_ok()
}

fn words_of(value: &Value) -> Option<String> {
    match value {
        Value::String(line) => (!reads_as_words(line)).then(|| line.clone()),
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

fn plain(arguments: &Map<String, Value>, workspace: &str, places: Option<&CallPlaces>) -> bool {
    let project = places.map(CallPlaces::project);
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

fn site_of(arguments: &Map<String, Value>) -> (Option<Site>, Option<Site>) {
    let address = arguments.get("url").and_then(Value::as_str);
    let Some(address) = address.and_then(|address| url::Url::parse(address).ok()) else {
        return (None, None);
    };
    let host = address.host_str().map(|host| host.trim_end_matches('.'));
    let host = host.and_then(Site::parse);
    let understood = arguments.iter().all(|(key, value)| {
        PAGE_KEYS.contains(&key.as_str()) && !value.is_object() && !value.is_array()
    });
    let ordinary = understood
        && matches!(address.scheme(), "http" | "https")
        && address.port().is_none()
        && address.username().is_empty()
        && address.password().is_none()
        && address.host_str() == host.as_ref().map(Site::as_str);
    (host.clone().filter(|_| ordinary), host)
}

#[cfg(test)]
#[path = "../../tests/conversation/rule_reach.rs"]
mod tests;
