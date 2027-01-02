use super::{offered, BuiltInServer};
use crate::composition::background_tools::BackgroundTools;
use nessa_agent_tools::conversation_tools::ConversationTools;
use nessa_sdk::sessions::SessionId;
use nessa_types::agents::AgentRegistry;
use serde_json::json;
use std::sync::Arc;

fn servers(thread_machine: bool) -> Vec<Arc<dyn BuiltInServer>> {
    let conversation = ConversationTools::new(Arc::new(AgentRegistry::compiled()));
    offered(thread_machine, conversation, BackgroundTools::new())
}

fn tools(servers: &[Arc<dyn BuiltInServer>]) -> Vec<String> {
    let named = servers.iter().flat_map(|server| {
        let tools = server.tools().into_iter();
        tools.map(|tool| format!("{}/{}", server.name(), tool["name"].as_str().unwrap()))
    });
    named.collect()
}

#[tokio::test]
async fn spec_away_017_a_threads_own_machine_offers_nothing_that_goes_on_after_a_turn() {
    let goes_on = ["nessa-background/start", "nessa-agents/create_thread"];
    let (here, there) = (servers(false), servers(true));
    for tool in goes_on.map(String::from) {
        assert!(tools(&here).contains(&tool), "{tool}");
        assert!(!tools(&there).contains(&tool), "{tool}");
    }
    assert!(tools(&there).contains(&"nessa-agents/publish_file".into()));
    assert_ne!(here[0].configuration(), there[0].configuration());

    let session = SessionId::new("a").unwrap();
    let offered = there[0].offered(&session).await;
    assert!(offered.iter().all(|tool| tool["name"] != "create_thread"));
    assert_eq!(offered, there[0].tools());

    let (_stop, stopped) = tokio::sync::watch::channel(false);
    let asked = there[0].call(
        &session,
        "call".into(),
        "create_thread".into(),
        json!({}),
        stopped,
    );
    let answer = asked.await.result;
    assert_eq!(answer["isError"], true);
    let said = answer["content"][0]["text"].as_str().unwrap();
    assert!(said.starts_with("nobody_goes_on_here"), "{said}");
}
