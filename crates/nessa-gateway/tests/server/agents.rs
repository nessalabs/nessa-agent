use super::*;
use async_trait::async_trait;
use axum::body::to_bytes;
use axum::http::HeaderValue;
use nessa_contract_machines::shapes::{AgentsListDetailsResult, AgentsListResult};
use nessa_types::agents::AgentId;
use serde_json::{json, Value};

use crate::product::shown_agents::{stand_in::ListedAgents, AgentChanges, NotListed};

struct Answers(Result<Vec<AgentReading>, NoReadings>);

#[async_trait]
impl ShownAgents for Answers {
    fn knows(&self, _: AgentId) -> bool {
        true
    }

    fn listed(&self) -> Result<AgentsListResult, NotListed> {
        Err(NotListed::NoneConfigured)
    }

    fn described(&self) -> AgentsListDetailsResult {
        ListedAgents::default().described()
    }

    async fn readings(&self) -> Result<Vec<AgentReading>, NoReadings> {
        self.0.clone()
    }

    fn changes(&self) -> Box<dyn AgentChanges> {
        ListedAgents::default().changes()
    }
}

fn from(origin: Option<&str>) -> HeaderMap {
    let mut headers = HeaderMap::new();
    if let Some(value) = origin {
        headers.insert(header::ORIGIN, HeaderValue::from_str(value).unwrap());
    }
    headers
}

fn ready() -> Result<Vec<AgentReading>, NoReadings> {
    Ok(vec![AgentReading {
        agent: AgentId::CLAUDE,
        readiness: "ready",
    }])
}

async fn asked(answers: Result<Vec<AgentReading>, NoReadings>, origin: Option<&str>) -> Response {
    let agents = State(Arc::new(Answers(answers)) as Arc<dyn ShownAgents>);
    handle_http_agents(agents, State(ServedOrigin::Loopback), from(origin)).await
}

async fn described(origin: Option<&str>) -> Response {
    let agents = State(Arc::new(Answers(ready())) as Arc<dyn ShownAgents>);
    handle_http_described(agents, State(ServedOrigin::Loopback), from(origin)).await
}

fn readable_by_origin(response: &Response) -> Option<&str> {
    let headers = response.headers();
    let allowed = headers.get(header::ACCESS_CONTROL_ALLOW_ORIGIN)?;
    allowed.to_str().ok()
}

#[tokio::test]
async fn says_each_agent_and_what_it_still_needs() {
    let response = asked(ready(), None).await;
    assert_eq!(response.status(), 200);
    let body = to_bytes(response.into_body(), 4096).await.unwrap();
    let told: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        told,
        json!({"agents": [{"id": "claude", "readiness": "ready"}]})
    );
}

#[tokio::test]
async fn only_the_apps_own_page_may_read_either_answer() {
    const APP: &str = "tauri://localhost";
    const OTHER: &str = "https://evil.example";
    for response in [asked(ready(), Some(APP)).await, described(Some(APP)).await] {
        assert_eq!(response.status(), 200);
        assert_eq!(readable_by_origin(&response), Some(APP));
    }
    for response in [asked(ready(), None).await, described(None).await] {
        assert_eq!(response.status(), 200);
        assert_eq!(readable_by_origin(&response), None);
    }
    for response in [
        asked(ready(), Some(OTHER)).await,
        described(Some(OTHER)).await,
    ] {
        assert_eq!(response.status(), 403);
    }
}

#[tokio::test]
async fn no_answer_is_told_apart_from_an_agent_that_is_missing() {
    const APP: &str = "tauri://localhost";
    for (failure, status) in [(NoReadings::Undetermined, 503), (NoReadings::Lost, 500)] {
        let response = asked(Err(failure), Some(APP)).await;
        assert_eq!(response.status(), status);
        assert_eq!(readable_by_origin(&response), Some(APP));
    }
}

#[test]
fn the_setup_screen_asks_the_same_path() {
    let adapter = include_str!("../../../../src/onboarding/adapters/agents.ts");
    assert!(adapter.contains("/onboarding/agents"));
}
