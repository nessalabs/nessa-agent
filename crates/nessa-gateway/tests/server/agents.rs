use super::*;
use axum::body::to_bytes;
use axum::http::HeaderValue;
use nessa_gateway_machines::agents::application::AgentProbeEvidence;
use nessa_gateway_machines::agents::application::{AgentProbe, ProbeFailure};
use nessa_gateway_machines::agents_test_support::{StubAgentProbe, WaitingAgentProbe};
use serde_json::Value;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

const TEST_DEADLINE: Duration = Duration::from_secs(5);

fn from(origin: Option<&str>) -> HeaderMap {
    let mut headers = HeaderMap::new();
    if let Some(value) = origin {
        headers.insert(header::ORIGIN, HeaderValue::from_str(value).unwrap());
    }
    headers
}

fn reading(probe: Arc<dyn AgentProbe>, deadline: Duration) -> State<Arc<AgentReadinessCache>> {
    State(Arc::new(AgentReadinessCache::with_deadline(
        probe, deadline,
    )))
}

fn host(probe: StubAgentProbe) -> State<Arc<AgentReadinessCache>> {
    let state = reading(Arc::new(probe), TEST_DEADLINE);
    state.0.refresh();
    state
}

#[derive(Default)]
struct CountingProbe {
    asked: AtomicUsize,
}

impl AgentProbe for CountingProbe {
    fn evidence(&self, _agent: AgentId) -> Option<AgentProbeEvidence> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        Some(AgentProbeEvidence {
            installed: Ok(true),
            authenticated: Some(Ok(true)),
        })
    }
}

async fn readiness_of(probe: StubAgentProbe) -> String {
    let response = handle_http_agents(
        host(probe),
        State(nessa_gateway_machines::agents::application::GatewayCatalog::default()),
        State(ServedOrigin::Loopback),
        from(None),
    )
    .await;
    assert_eq!(response.status(), 200);
    let body = to_bytes(response.into_body(), 4096).await.unwrap();
    let text = String::from_utf8(body.to_vec()).unwrap();
    let value: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["agents"][0]["id"], "claude");
    value["agents"][0]["readiness"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn names_are_what_the_wire_and_the_interface_use() {
    assert_eq!(
        readiness_of(StubAgentProbe::answering(true, true)).await,
        "ready"
    );
    assert_eq!(
        readiness_of(StubAgentProbe::answering(true, false)).await,
        "needs-authentication"
    );
    assert_eq!(
        readiness_of(StubAgentProbe::answering(false, false)).await,
        "not-installed"
    );
    assert_eq!(
        readiness_of(StubAgentProbe {
            installed: Err(ProbeFailure::Unusable),
            authenticated: Err(ProbeFailure::Unusable),
        })
        .await,
        "unverified"
    );
}

#[tokio::test]
async fn a_sign_in_the_machine_would_not_confirm_is_offered_as_one_to_make() {
    // The wire has three names. Asking is better advice than saying nothing,
    // and it is the action that settles the question either way.
    let readiness = readiness_of(StubAgentProbe {
        installed: Ok(true),
        authenticated: Err(ProbeFailure::Unanswered),
    })
    .await;
    assert_eq!(readiness, "needs-authentication");
}

#[tokio::test]
async fn lets_the_app_read_the_answer() {
    // The app's webview is on tauri://localhost, so every request it makes
    // is cross-origin and needs the header to be released to the page.
    let response = handle_http_agents(
        host(StubAgentProbe::answering(true, true)),
        State(nessa_gateway_machines::agents::application::GatewayCatalog::default()),
        State(ServedOrigin::Loopback),
        from(Some("tauri://localhost")),
    )
    .await;
    assert_eq!(response.status(), 200);
    assert_eq!(
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .and_then(|value| value.to_str().ok()),
        Some("tauri://localhost")
    );
}

#[tokio::test]
async fn refuses_a_page_on_any_other_origin() {
    // Unauthenticated is not the same as open to every site you visit.
    let response = handle_http_agents(
        host(StubAgentProbe::answering(true, true)),
        State(nessa_gateway_machines::agents::application::GatewayCatalog::default()),
        State(ServedOrigin::Loopback),
        from(Some("https://evil.example")),
    )
    .await;
    assert_eq!(response.status(), 403);
}

#[tokio::test]
async fn spec_hostrt_009_the_route_never_asks_the_machine_itself() {
    let counted = Arc::new(CountingProbe::default());
    let machine = reading(counted.clone(), Duration::from_millis(100));
    for origin in [
        None,
        Some("tauri://localhost"),
        Some("https://evil.example"),
    ] {
        let response = handle_http_agents(
            machine.clone(),
            State(nessa_gateway_machines::agents::application::GatewayCatalog::default()),
            State(ServedOrigin::Loopback),
            from(origin),
        )
        .await;
        assert_ne!(response.status(), 200);
    }
    let callers: Vec<_> = (0..8)
        .map(|_| {
            let machine = machine.clone();
            tokio::spawn(async move {
                handle_http_agents(
                    machine,
                    State(nessa_gateway_machines::agents::application::GatewayCatalog::default()),
                    State(ServedOrigin::Loopback),
                    from(None),
                )
                .await
            })
        })
        .collect();
    for caller in callers {
        assert_eq!(caller.await.unwrap().status(), 503);
    }
    assert_eq!(counted.asked.load(Ordering::SeqCst), 0);

    machine.0.refresh();
    let asked_once = {
        let response = handle_http_agents(
            machine.clone(),
            State(nessa_gateway_machines::agents::application::GatewayCatalog::default()),
            State(ServedOrigin::Loopback),
            from(None),
        )
        .await;
        assert_eq!(response.status(), 200);
        counted.asked.load(Ordering::SeqCst)
    };
    for _ in 0..4 {
        let response = handle_http_agents(
            machine.clone(),
            State(nessa_gateway_machines::agents::application::GatewayCatalog::default()),
            State(ServedOrigin::Loopback),
            from(None),
        )
        .await;
        assert_eq!(response.status(), 200);
    }
    assert_eq!(counted.asked.load(Ordering::SeqCst), asked_once);
}

#[tokio::test]
async fn spec_hostrt_009_a_route_caller_waits_for_a_probe_already_running_without_starting_another()
{
    let probe = Arc::new(WaitingAgentProbe::default());
    let machine = reading(probe.clone(), TEST_DEADLINE);
    machine.0.refresh();
    probe.started().await;
    let callers: Vec<_> = (0..8)
        .map(|_| {
            let machine = machine.clone();
            tokio::spawn(async move {
                handle_http_agents(
                    machine,
                    State(nessa_gateway_machines::agents::application::GatewayCatalog::default()),
                    State(ServedOrigin::Loopback),
                    from(None),
                )
                .await
            })
        })
        .collect();
    tokio::task::yield_now().await;
    assert!(callers.iter().all(|caller| !caller.is_finished()));
    probe.release();
    for caller in callers {
        assert_eq!(caller.await.unwrap().status(), 200);
    }
    assert_eq!(probe.most_at_once(), 1);
    assert_eq!(probe.runs(), nessa_types::agents::vendors::ids().count());
}

struct PanickingProbe;

impl AgentProbe for PanickingProbe {
    fn evidence(&self, _agent: AgentId) -> Option<AgentProbeEvidence> {
        panic!("this machine came apart while being asked");
    }
}

#[tokio::test]
async fn a_probe_that_came_apart_is_reported_as_this_server_failing() {
    let machine = reading(Arc::new(PanickingProbe), TEST_DEADLINE);
    machine.0.refresh();
    let response = handle_http_agents(
        machine,
        State(nessa_gateway_machines::agents::application::GatewayCatalog::default()),
        State(ServedOrigin::Loopback),
        from(None),
    )
    .await;
    assert_eq!(response.status(), 500);
}

#[tokio::test]
async fn a_machine_that_will_not_answer_is_reported_as_no_answer_rather_than_as_no_agent() {
    let probe = Arc::new(WaitingAgentProbe::default());
    let machine = reading(probe.clone(), Duration::from_millis(50));
    machine.0.refresh();
    let response = handle_http_agents(
        machine,
        State(nessa_gateway_machines::agents::application::GatewayCatalog::default()),
        State(ServedOrigin::Loopback),
        from(Some("tauri://localhost")),
    )
    .await;
    assert_eq!(response.status(), 503);
    assert_eq!(
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .and_then(|value| value.to_str().ok()),
        Some("tauri://localhost")
    );
    probe.release();
}

#[tokio::test]
async fn answers_a_caller_that_is_not_a_page_at_all() {
    let response = handle_http_agents(
        host(StubAgentProbe::answering(true, true)),
        State(nessa_gateway_machines::agents::application::GatewayCatalog::default()),
        State(ServedOrigin::Loopback),
        from(None),
    )
    .await;
    assert_eq!(response.status(), 200);
    assert!(!response
        .headers()
        .contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN));
}

/// Every readiness this route can name, as a list the compiler keeps complete.
///
/// The match is the point of it: a new [`Readiness`] state fails to compile here
/// rather than quietly escaping the seam guard below, which is exactly what
/// happened when the list of names was written out by hand.
const EVERY_READINESS: [Readiness; 6] = [
    Readiness::Ready,
    Readiness::NeedsAuthentication,
    Readiness::AuthenticationUnknown,
    Readiness::NotInstalled,
    Readiness::NotConfigured,
    Readiness::Unverified,
];
fn _every_readiness_is_listed(readiness: Readiness) -> usize {
    match readiness {
        Readiness::Ready => 0,
        Readiness::NeedsAuthentication => 1,
        Readiness::AuthenticationUnknown => 2,
        Readiness::NotInstalled => 3,
        Readiness::NotConfigured => 4,
        Readiness::Unverified => 5,
    }
}

/// The other side of this route is `src/onboarding/adapters/agents.ts`, which
/// hardcodes the same path and every readiness name this route can send, because
/// they cross a language boundary nothing else checks. This is the same shape of
/// guard as `host.rs`'s seam test: a rename on either side fails here instead
/// of at runtime.
#[test]
fn the_frontend_adapter_reads_the_same_path_and_names() {
    let adapter = include_str!("../../../../src/onboarding/adapters/agents.ts");
    assert!(
        adapter.contains("/onboarding/agents"),
        "src/onboarding/adapters/agents.ts does not request /onboarding/agents"
    );
    for readiness in EVERY_READINESS {
        let name = readiness_name(readiness);
        assert!(
            adapter.contains(&format!("\"{name}\"")),
            "src/onboarding/adapters/agents.ts does not recognize {name:?}"
        );
    }
}
