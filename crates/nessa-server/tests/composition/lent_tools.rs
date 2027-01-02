use super::super::agent::{review_deadlines, AgentsConfig};
use super::super::mcp_servers::{compose, GatewayServers, ServerBase};
use super::*;
use crate::mcp_servers::application::LentToolsFailure;
use nessa_conversation_local::mcp_servers::{lent_tools::ShellPass, relay_socket::listen};
use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
};

#[tokio::test]
async fn spec_lent_005_an_agent_is_opened_with_a_pass_the_gateways_socket_takes() {
    let namespace = tempfile::tempdir().unwrap();
    let mut agents = AgentsConfig {
        team: false,
        workspace: std::env::temp_dir(),
        mcp_servers: Vec::new(),
        stand_ins: Default::default(),
        mcp_stand_ins: Default::default(),
        channel_instructions: None,
        reply_style: None,
        role_job: None,
        saved: None,
        who_does_what: None,
        effort: None,
        account: None,
        review_deadlines: review_deadlines(),
        selected: None,
        runtimes: HashMap::new(),
    };
    let composed = compose(
        &mut agents,
        &namespace.path().join("relay").join("relay.sock"),
        Path::new("/nessa"),
        ServerBase {
            environment: BTreeMap::new(),
            search_path: crate::composition::startup_capture::StartupSearchPath::of(
                Arc::new(crate::agents::application::UncapturedEnvironment::default()),
                None,
            ),
            hosted: false,
        },
        false,
        GatewayServers {
            offered: Vec::new(),
            lent_tools: Some(LentToolsServer::new()),
        },
        Default::default(),
    )
    .await
    .unwrap()
    .expect("composed");
    assert!(agents.mcp_stand_ins.opened().current().is_empty());
    let chat = SessionId::new("6f0c1c8e-7c0b-4c58-9b3a-1f0e6f1b2c3d").unwrap();
    let (opened, grant) = agents.stand_ins.opened(Some(&chat));
    let environment = opened.agent_environment().to_vec();
    let listening = tokio::spawn(listen(composed.relay, Arc::new(composed.listener)));
    let shell = ShellPass::read(|name| {
        let found = environment.iter().find(|(given, _)| given == name);
        found.map(|(_, value)| value.clone())
    })
    .expect("a pass");
    let early = shell.ask(LIST_LENT_TOOLS, json!({})).await.unwrap_err();
    assert_eq!(early.to_string(), "unavailable: Nessa could not do it now");
    drop(grant);
    let ended = shell.ask(LIST_LENT_TOOLS, json!({})).await.unwrap_err();
    assert_eq!(ended, LentToolsFailure::PassEnded);
    listening.abort();
    assert!(ShellPass::read(|_| None).is_none());
}
