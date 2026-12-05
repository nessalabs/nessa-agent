use std::collections::BTreeMap;

use nessa_agent_launch::spec::{
    environment, process_environment, proxy_environment, resolve, AgentLaunchSpec, Placeholder,
};

pub const PATH: &str =
    "/opt/nessa/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";
pub const EMPTY_HOOKS: &str = "/var/empty";
pub const ROOT_VARIABLE: &str = "NESSA_RUNNER_ROOT";
pub const GIT_SYSTEM_CONFIG: &str = "/etc/nessa-runner/gitconfig";
pub const GIT_SYSTEM_CONFIG_TEXT: &str = "[safe]\n\tdirectory = *\n";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Places {
    pub model_base_url: String,
    pub egress_proxy: String,
    pub token_helper: String,
    pub git_credential_helper: String,
    pub workspace: String,
    pub runner_root: Option<String>,
    pub git_system_config: Option<String>,
}

impl Places {
    pub fn at(&self, turn_home: &str) -> impl Fn(Placeholder) -> String + '_ {
        let turn_home = turn_home.to_owned();
        move |slot| match slot {
            Placeholder::ModelBaseUrl => self.model_base_url.clone(),
            Placeholder::TokenHelper => self.token_helper.clone(),
            Placeholder::Workspace => self.workspace.clone(),
            Placeholder::TurnHome => turn_home.clone(),
            Placeholder::EgressProxy => self.egress_proxy.clone(),
        }
    }
}

fn base(home: &str, places: &Places) -> Vec<(String, String)> {
    let mut base = vec![
        ("PATH".to_owned(), PATH.to_owned()),
        ("LANG".to_owned(), "C.UTF-8".to_owned()),
        ("HOME".to_owned(), home.to_owned()),
        ("TMPDIR".to_owned(), format!("{home}/tmp")),
    ];
    if let Some(root) = &places.runner_root {
        base.push((ROOT_VARIABLE.to_owned(), root.clone()));
    }
    if let Some(config) = &places.git_system_config {
        base.push(("GIT_CONFIG_SYSTEM".to_owned(), config.clone()));
    }
    base
}

pub fn with_sandbox_git_config(
    mut env: BTreeMap<String, String>,
    places: &Places,
) -> BTreeMap<String, String> {
    let count: usize = env
        .get("GIT_CONFIG_COUNT")
        .and_then(|count| count.parse().ok())
        .unwrap_or(0);
    let added = [
        ("core.hooksPath", EMPTY_HOOKS.to_owned()),
        ("credential.helper", places.git_credential_helper.clone()),
    ];
    for (offset, (key, value)) in added.into_iter().enumerate() {
        env.insert(format!("GIT_CONFIG_KEY_{}", count + offset), key.to_owned());
        env.insert(format!("GIT_CONFIG_VALUE_{}", count + offset), value);
    }
    env.insert("GIT_CONFIG_COUNT".to_owned(), (count + 2).to_string());
    env
}

pub fn turn_environment(
    spec: &AgentLaunchSpec,
    binding: &BTreeMap<String, String>,
    native_home: &str,
    home: &str,
    places: &Places,
) -> BTreeMap<String, String> {
    let at = places.at(home);
    let mut env = process_environment(spec, base(home, places), native_home, &at);
    for (name, value) in binding {
        env.entry(name.clone()).or_insert_with(|| value.clone());
    }
    with_sandbox_git_config(env, places)
}

pub fn turn_arguments(spec: &AgentLaunchSpec, places: &Places, home: &str) -> Vec<String> {
    let at = places.at(home);
    spec.arguments
        .iter()
        .map(|value| resolve(value, &at))
        .collect()
}

pub fn task_environment(home: &str, places: &Places) -> BTreeMap<String, String> {
    let at = places.at(home);
    let mut env: BTreeMap<String, String> = base(home, places).into_iter().collect();
    env.extend(environment(&proxy_environment(), &at));
    with_sandbox_git_config(env, places)
}
