use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use nessa_contract_desk::methods::{
    GatewayDrain, GatewayGetActivity, GatewayGetHealth, GatewayGetReach, GatewayReopen,
};
use nessa_contract_desk::shapes::WebhookStatus;
use nessa_gateway_desk::terminal::{
    EngineCommand, EngineEvents, GridSize, OpenRequest, RunningTerminal, StartSpec, TerminalEngine,
    TerminalError, TerminalHub, TerminalKind, TerminalOwner,
};
use nessa_gateway_desk::{AboutThisGateway, ChatWork, GatewayArea, RunningChats};
use nessa_gateway_frame::testing::{
    connected, owner, person, KeptEnds, StandInGate, StandInWire, Told,
};
use nessa_gateway_frame::{Handle, Happened, LaneSizes, Lanes, NotAdmitted, WayIn};
use nessa_product_values::{Method, NoParams};
use nessa_timer::SystemWallClock;
use serde_json::{json, Value};
use tokio::sync::Notify;

#[derive(Default)]
struct About {
    tunnel: Option<String>,
    relay: Option<String>,
    up_for_ms: u64,
}

impl AboutThisGateway for About {
    fn up_for_ms(&self) -> u64 {
        self.up_for_ms
    }

    fn webhooks(&self) -> Option<WebhookStatus> {
        None
    }

    fn tunnel(&self) -> Option<String> {
        self.tunnel.clone()
    }

    fn relay(&self) -> Option<String> {
        self.relay.clone()
    }
}

#[derive(Default)]
struct Chats {
    work: Mutex<ChatWork>,
    closed: AtomicBool,
    told: Mutex<Vec<&'static str>>,
    holds_the_close: Mutex<Option<Arc<Notify>>>,
}

#[async_trait]
impl RunningChats for Chats {
    async fn work(&self) -> ChatWork {
        *self.work.lock().unwrap()
    }

    async fn close_if_idle(&self, _: Duration) -> bool {
        self.told.lock().unwrap().push("close");
        let held = self.holds_the_close.lock().unwrap().take();
        if let Some(held) = held {
            held.notified().await;
        }
        let idle = *self.work.lock().unwrap() == ChatWork::default();
        self.closed.store(idle, Ordering::SeqCst);
        idle
    }

    fn reopen(&self) {
        self.told.lock().unwrap().push("reopen");
        self.closed.store(false, Ordering::SeqCst);
    }
}

struct Starts;

struct Runs;

impl RunningTerminal for Runs {
    fn send(&self, _: EngineCommand) -> Result<(), TerminalError> {
        Ok(())
    }
}

impl TerminalEngine for Starts {
    fn start(
        &self,
        _: &str,
        _: &StartSpec,
        _: Arc<dyn EngineEvents>,
    ) -> Result<Box<dyn RunningTerminal>, TerminalError> {
        Ok(Box::new(Runs))
    }
}

struct Setup {
    area: Arc<GatewayArea>,
    chats: Arc<Chats>,
    hub: Arc<TerminalHub>,
}

fn setup() -> Setup {
    about(About::default())
}

fn about(about: About) -> Setup {
    let chats = Arc::new(Chats::default());
    let hub = TerminalHub::new(Some(Arc::new(Starts)), Arc::new(SystemWallClock));
    Setup {
        area: GatewayArea::new(Arc::new(about), chats.clone(), hub.clone()),
        chats,
        hub,
    }
}

impl Setup {
    async fn ask<M>(&self) -> Value
    where
        M: Method<Params = NoParams>,
        GatewayArea: Handle<M>,
    {
        let caller = owner(person("ada", "acme"));
        let answer = Handle::<M>::handle(self.area.as_ref(), &caller, NoParams {}).await;
        let Ok(answer) = answer else {
            panic!("{} was refused", M::NAME);
        };
        serde_json::to_value(answer).unwrap()
    }

    fn open_a_terminal(&self) -> Result<(), TerminalError> {
        let request = OpenRequest {
            owner: TerminalOwner {
                organization: "acme".into(),
                principal: "ada".into(),
            },
            request_id: "r".into(),
            channel_id: None,
            conversation_id: None,
            folder: "/work".into(),
            runs_on: "here".into(),
            kind: TerminalKind::Shell,
            size: GridSize { cols: 80, rows: 24 },
            reopen: None,
        };
        self.hub.open(request, "/bin/sh".into()).map(|_| ())
    }
}

fn activity(work: ChatWork, terminals: u64) -> Value {
    json!({
        "busy": work != ChatWork::default() || terminals > 0,
        "runningSessions": work.running,
        "backgroundCommands": work.commands,
        "appCalls": work.app_calls,
        "openTerminals": terminals,
    })
}

#[tokio::test]
async fn health_says_how_long_the_gateway_is_up() {
    let setup = about(About {
        up_for_ms: 42,
        ..About::default()
    });
    let health = setup.ask::<GatewayGetHealth>().await;
    assert_eq!(health["ok"], true);
    assert_eq!(health["uptimeMs"], 42);
    assert!(health.get("webhook").is_none_or(Value::is_null));
}

#[tokio::test]
async fn reach_names_the_tunnel_and_the_relay_it_has() {
    let nowhere = setup().ask::<GatewayGetReach>().await;
    assert_eq!(nowhere, json!({ "tunnel": null }));
    let both = about(About {
        tunnel: Some("https://a-b.trycloudflare.com".into()),
        relay: Some("relay.example:7444".into()),
        ..About::default()
    });
    assert_eq!(
        both.ask::<GatewayGetReach>().await,
        json!({ "tunnel": "https://a-b.trycloudflare.com", "relay": "relay.example:7444" })
    );
}

#[tokio::test]
async fn activity_counts_chats_and_terminals() {
    let setup = setup();
    assert_eq!(
        setup.ask::<GatewayGetActivity>().await,
        activity(ChatWork::default(), 0)
    );
    for work in [
        ChatWork {
            running: 1,
            ..ChatWork::default()
        },
        ChatWork {
            commands: 2,
            ..ChatWork::default()
        },
        ChatWork {
            app_calls: 3,
            ..ChatWork::default()
        },
    ] {
        *setup.chats.work.lock().unwrap() = work;
        assert_eq!(setup.ask::<GatewayGetActivity>().await, activity(work, 0));
    }
    *setup.chats.work.lock().unwrap() = ChatWork::default();
    setup.open_a_terminal().unwrap();
    assert_eq!(
        setup.ask::<GatewayGetActivity>().await,
        activity(ChatWork::default(), 1)
    );
}

#[tokio::test]
async fn an_idle_gateway_closes_to_new_work_until_it_is_opened_again() {
    let setup = setup();
    let closed = json!({ "drained": true, "activity": activity(ChatWork::default(), 0) });
    for _ in 0..2 {
        assert_eq!(setup.ask::<GatewayDrain>().await, closed);
    }
    assert!(setup.chats.closed.load(Ordering::SeqCst));
    assert!(setup.open_a_terminal().is_err());

    assert_eq!(setup.ask::<GatewayReopen>().await, json!({}));
    assert!(!setup.chats.closed.load(Ordering::SeqCst));
    setup.open_a_terminal().unwrap();
}

#[tokio::test]
async fn a_busy_gateway_stays_open() {
    let chats_run = setup();
    let running = ChatWork {
        running: 1,
        ..ChatWork::default()
    };
    *chats_run.chats.work.lock().unwrap() = running;
    assert_eq!(
        chats_run.ask::<GatewayDrain>().await,
        json!({ "drained": false, "activity": activity(running, 0) })
    );
    chats_run.open_a_terminal().unwrap();

    let terminal_runs = setup();
    terminal_runs.open_a_terminal().unwrap();
    assert_eq!(
        terminal_runs.ask::<GatewayDrain>().await,
        json!({ "drained": false, "activity": activity(ChatWork::default(), 1) })
    );
    assert_eq!(
        *terminal_runs.chats.told.lock().unwrap(),
        ["close", "reopen"]
    );
    assert!(!terminal_runs.chats.closed.load(Ordering::SeqCst));
}

#[tokio::test]
async fn opening_again_waits_for_a_close_under_way() {
    let setup = Arc::new(setup());
    let held = Arc::new(Notify::new());
    *setup.chats.holds_the_close.lock().unwrap() = Some(held.clone());
    let closing = {
        let setup = setup.clone();
        tokio::spawn(async move { setup.ask::<GatewayDrain>().await })
    };
    while setup.chats.told.lock().unwrap().is_empty() {
        tokio::task::yield_now().await;
    }
    let opening = {
        let setup = setup.clone();
        tokio::spawn(async move { setup.ask::<GatewayReopen>().await })
    };
    for _ in 0..8 {
        tokio::task::yield_now().await;
    }
    assert_eq!(*setup.chats.told.lock().unwrap(), ["close"]);
    held.notify_one();
    assert_eq!(closing.await.unwrap()["drained"], true);
    opening.await.unwrap();
    assert_eq!(*setup.chats.told.lock().unwrap(), ["close", "reopen"]);
    setup.open_a_terminal().unwrap();
}

#[tokio::test]
async fn a_caller_cedar_refuses_or_with_params_changes_nothing() {
    let setup = setup();
    let way_in = WayIn::new(setup.area.routes(), StandInWire::default());
    let lanes = Lanes::new(LaneSizes {
        requests: 1,
        controls: 1,
        record_reads: 1,
        upload_begins: 1,
        artifact_reads: 1,
        change_reads: 1,
        deletions: 1,
    });
    let mut refusing = StandInGate::default();
    refusing.refuses = Some(NotAdmitted {
        code: "not_allowed",
    });
    let admitting = StandInGate::default();
    for method in ["getHealth", "getReach", "getActivity", "drain", "reopen"] {
        for (gate, params, code) in [
            (&refusing, json!({}), "not_allowed"),
            (&admitting, json!({ "all": true }), "invalid_request"),
        ] {
            let request = way_in
                .request(
                    &format!("gateway.{method}"),
                    "frame".into(),
                    params,
                    connected(person("ada", "acme")),
                    Arc::new(KeptEnds::default()),
                )
                .expect("the area answers the method");
            let Ok(admitted) = way_in.admit(&lanes, request) else {
                panic!("a place is free");
            };
            let Told::Refusal(refusal) = way_in.answer(admitted, gate).await else {
                panic!("{method} was let in");
            };
            assert_eq!((refusal.code, refusal.happened), (code, Happened::No));
        }
    }
    assert!(setup.chats.told.lock().unwrap().is_empty());
}
