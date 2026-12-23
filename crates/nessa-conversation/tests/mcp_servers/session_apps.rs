//! [`SessionApps`] gives the SDK the protocol's budgets (`x-mcpAppCallTiming`):
//! an app's call waits `MCP_APP_CALL_TIMEOUT_MS` and its read `MCP_APP_READ_TIMEOUT_MS`, over
//! a real server's session, measured on a clock that records every wait.
use super::SessionApps;
use crate::application::{McpAppFailure, McpApps};
use nessa_acp::sessions::StdioMcpServer;
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_domain::mcp_apps::UiResourceUri;
use nessa_agent_ports::agent_execution::mcp_servers::{
    fake::{FakeAnswer, FakeMcpServer, FakeMcpServers},
    McpOpener, McpOwner, McpServerLaunch, McpServerSet,
};
use nessa_agent_ports::clock::{
    manual::ManualClock, Clock, ClockInstant, ClockSleep, RuntimeClock,
};
use nessa_mcp_client::McpServers;
use nessa_protocol::product_contract::generated::{
    MCP_APP_CALL_TIMEOUT_MS, MCP_APP_READ_TIMEOUT_MS,
};
use serde_json::json;
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

/// The runtime's clock, noting how long each wait it is asked for is.
#[derive(Default)]
struct WaitRecorder {
    clock: RuntimeClock,
    waits: Mutex<Vec<Duration>>,
}
impl WaitRecorder {
    fn take(&self) -> Vec<Duration> {
        std::mem::take(&mut self.waits.lock().unwrap())
    }
}
impl Clock for WaitRecorder {
    fn now(&self) -> ClockInstant {
        self.clock.now()
    }
    fn unix_ms_at(&self, at: ClockInstant) -> u64 {
        self.clock.unix_ms_at(at)
    }
    fn sleep_until(&self, deadline: ClockInstant) -> ClockSleep {
        let wait = deadline.saturating_duration_since(self.clock.now());
        self.waits.lock().unwrap().push(wait);
        self.clock.sleep_until(deadline)
    }
}

/// Whether one of `waits` is `budget`, less the moment between reading the
/// clock for the deadline and for the wait.
fn waited(waits: &[Duration], budget: u64) -> bool {
    let budget = Duration::from_millis(budget);
    waits
        .iter()
        .any(|wait| *wait <= budget && budget - *wait < Duration::from_secs(1))
}

#[tokio::test]
async fn an_apps_call_and_read_wait_the_protocols_budgets() {
    let clock = Arc::new(WaitRecorder::default());
    let fixture = StdioMcpServer {
        name: "fixture".into(),
        command: PathBuf::from("/usr/bin/python3"),
        args: vec![format!(
            "{}/../nessa-mcp-client/tests/mcp/fixtures/server.py",
            env!("CARGO_MANIFEST_DIR")
        )],
    };
    let launch = McpServerLaunch {
        server: fixture,
        working_directory: std::env::temp_dir(),
        environment: BTreeMap::new(),
    };
    let servers = McpServers::new(vec![launch], clock.clone()).unwrap();
    let conversation = SessionId::new("conversation").unwrap();
    let session = servers
        .open("fixture", McpOwner::new(conversation.clone()))
        .await
        .unwrap();
    session.list_tools().await.unwrap();
    let apps = SessionApps(Arc::new(servers));

    clock.take();
    apps.call_tool(&conversation, "fixture", "remember", None)
        .await
        .unwrap();
    let waits = clock.take();
    assert!(waited(&waits, MCP_APP_CALL_TIMEOUT_MS), "{waits:?}");

    let chart = UiResourceUri::new("ui://fixture/chart.html").unwrap();
    apps.read_resource(&conversation, "fixture", &chart)
        .await
        .unwrap();
    let waits = clock.take();
    assert!(waited(&waits, MCP_APP_READ_TIMEOUT_MS), "{waits:?}");
}

#[tokio::test]
async fn an_apps_calls_need_only_the_port() {
    let clock = Arc::new(ManualClock::at_unix_ms(0));
    let fake = FakeMcpServers::new(
        [(
            "fixture".to_owned(),
            FakeMcpServer {
                answers: [
                    ("echo".to_owned(), FakeAnswer::Echoes),
                    ("slow".to_owned(), FakeAnswer::Never),
                ]
                .into(),
                ..FakeMcpServer::default()
            },
        )],
        clock.clone(),
    );
    let launch = McpServerLaunch {
        server: StdioMcpServer {
            name: "fixture".into(),
            command: PathBuf::from("/usr/bin/true"),
            args: Vec::new(),
        },
        working_directory: std::env::temp_dir(),
        environment: BTreeMap::new(),
    };
    fake.replace_all(vec![launch.clone()], Vec::new()).unwrap();
    let conversation = SessionId::new("conversation").unwrap();
    let apps = SessionApps(Arc::new(fake.clone()));
    let nobodys = apps.call_tool(&conversation, "fixture", "echo", None).await;
    assert_eq!(nobodys, Err(McpAppFailure::NoSession));

    let owner = McpOwner::new(conversation.clone());
    let _session = fake.open_as(&launch, owner.clone()).await.unwrap();
    let said = apps
        .call_tool(&conversation, "fixture", "echo", Some(json!({"n": 1})))
        .await
        .unwrap();
    assert_eq!(said["structuredContent"], json!({"n": 1}));

    let (slow, ()) = tokio::join!(
        apps.call_tool(&conversation, "fixture", "slow", None),
        async {
            tokio::task::yield_now().await;
            assert_eq!(fake.waiting(), 1);
            clock.advance(Duration::from_millis(MCP_APP_CALL_TIMEOUT_MS));
        }
    );
    assert_eq!(slow, Err(McpAppFailure::TimedOut));
    assert_eq!(
        (fake.waiting(), fake.cancelled()),
        (0, vec!["slow".to_owned()])
    );

    owner.revoke();
    let after = apps.call_tool(&conversation, "fixture", "echo", None).await;
    assert_eq!(after, Err(McpAppFailure::NoSession));
}
