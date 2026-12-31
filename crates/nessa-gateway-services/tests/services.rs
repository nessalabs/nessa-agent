#![cfg(unix)]

use std::{
    ffi::OsString,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::search_path::LaunchSearchPath;
use nessa_contract_services::methods::{
    ServicesGetLog, ServicesList, ServicesRemove, ServicesStart, ServicesStop,
};
use nessa_conversation_core::ConversationId;
use nessa_gateway_frame::testing::{ask, owner, person, Happened, Said};
use nessa_gateway_frame::Caller;
use nessa_gateway_services::{MayNot, MayOpenTerminals, ServicesArea};
use nessa_product_values::Method;
use nessa_services::application::{Places, Services, StartRequest, Started};
use nessa_services::domain::{Actor, ServiceCommand, ServiceName, State};
use nessa_services_host::{LogFiles, LoopbackPorts, ShepherdKeeper, SqlServices};
use serde_json::{json, Value};

const HERS: &str = "00000000-0000-4000-8000-000000000001";
const ANOTHER_OF_HERS: &str = "00000000-0000-4000-8000-000000000002";
const HIS: &str = "00000000-0000-4000-8000-000000000003";
const NO_SERVICE: &str = "00000000-0000-4000-8000-00000000000f";

struct HerChats;

#[async_trait]
impl MayOpenTerminals for HerChats {
    async fn in_chat(&self, caller: &Caller, _: &str, chat: &ConversationId) -> Result<(), MayNot> {
        let hers = [HERS, ANOTHER_OF_HERS].contains(&chat.to_string().as_str());
        match caller.principal().as_str() == "ada" && hers {
            true => Ok(()),
            false => Err(MayNot::NoSuchChat),
        }
    }
}

struct OneIsAway(AtomicBool);

#[async_trait]
impl Places for OneIsAway {
    async fn works_here(&self, chat: &ConversationId) -> Option<bool> {
        Some(!self.0.load(Ordering::SeqCst) || chat.to_string() != ANOTHER_OF_HERS)
    }
}

struct ThisPath;

#[async_trait]
impl LaunchSearchPath for ThisPath {
    async fn search_path(&self) -> Option<OsString> {
        std::env::var_os("PATH")
    }
}

struct Desk {
    folder: tempfile::TempDir,
    services: Services,
    away: Arc<OneIsAway>,
    area: Arc<ServicesArea>,
}

async fn desk() -> Desk {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("private");
    nessa_local_storage::create_directory(&root).unwrap();
    let logs = LogFiles::new(root.join("logs"));
    let path = Arc::new(ThisPath);
    let keeper = ShepherdKeeper::new(root.join("kept"), logs.clone(), Vec::new(), path);
    let store = SqlServices::open(
        &root.join("services.sqlite3"),
        std::time::Duration::from_secs(10),
    )
    .await
    .unwrap();
    let services = Services::open(
        Arc::new(keeper.unwrap()),
        Arc::new(store),
        Arc::new(LoopbackPorts),
        Arc::new(logs),
    )
    .await
    .unwrap();
    let away = Arc::new(OneIsAway(AtomicBool::new(false)));
    services.attach(away.clone());
    Desk {
        away,
        area: ServicesArea::new(Some(services.clone()), Arc::new(HerChats)),
        folder,
        services,
    }
}

fn refusal(said: Result<Value, Said>) -> (Happened, &'static str) {
    let (happened, code, _) = said.unwrap_err();
    (happened, code)
}

impl Desk {
    async fn runs(&self, chat: &str, command: &str) -> String {
        let asked = StartRequest {
            chat: ConversationId::new(chat).unwrap(),
            name: ServiceName::new("web").unwrap(),
            command: ServiceCommand::new(command).unwrap(),
            folder: self.folder.path().to_owned(),
            port: None,
        };
        let turn = Actor::Agent {
            turn: "turn-1".into(),
        };
        let Ok(Started::Now(service)) = self.services.start(asked, turn).await else {
            panic!("it starts");
        };
        let mut changes = self.services.changes();
        let running = async {
            while self.services.find(&service.id).unwrap().run.state() != State::Running {
                changes.changed().await.unwrap();
            }
        };
        let running = tokio::time::timeout(Duration::from_secs(20), running).await;
        running.expect("it runs");
        service.id.as_str().to_owned()
    }

    async fn ask<M: Method>(&self, who: &str, params: Value) -> Result<Value, Said>
    where
        ServicesArea: nessa_gateway_frame::Handle<M>,
    {
        ask::<M>(&*self.area, &owner(person(who, "acme")), params).await
    }

    async fn end(&self) {
        for chat in [HERS, ANOTHER_OF_HERS, HIS] {
            let chat = ConversationId::new(chat).unwrap();
            self.services.chat_goes(&chat).await.unwrap();
        }
    }
}

fn one(chat: &str, service: &str) -> Value {
    json!({"requestId": "ask-1", "sessionId": chat, "serviceId": service})
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_services_005_person_in_a_project() {
    let desk = desk().await;
    let web = desk.runs(HERS, "echo up; exec sleep 60").await;
    let list = desk
        .ask::<ServicesList>("ada", json!({ "sessionId": HERS }))
        .await;
    let list = list.unwrap();
    let began = &list["items"][0]["startedAtMs"];
    assert!(began.as_u64().unwrap() > 0);
    let shown = json!({
        "serviceId": web, "name": "web", "command": "echo up; exec sleep 60",
        "run": 1, "state": "running", "leftOver": false, "startedAtMs": began,
    });
    assert_eq!(list, json!({ "items": [shown] }));
    let running = desk.ask::<ServicesRemove>("ada", one(HERS, &web)).await;
    assert_eq!(refusal(running).1, "service_still_runs");
    let stopped = desk.ask::<ServicesStop>("ada", one(HERS, &web)).await;
    assert_eq!(stopped.unwrap()["service"]["state"], "stopped");
    let log = json!({"sessionId": HERS, "serviceId": web});
    let log = desk.ask::<ServicesGetLog>("ada", log).await;
    assert_eq!(
        log.unwrap(),
        json!({"run": 1, "text": "up\n", "cut": false})
    );
    let started = desk.ask::<ServicesStart>("ada", one(HERS, &web)).await;
    assert_eq!(started.unwrap()["service"]["run"], 2);
    desk.ask::<ServicesStop>("ada", one(HERS, &web))
        .await
        .unwrap();
    let removed = desk.ask::<ServicesRemove>("ada", one(HERS, &web)).await;
    assert_eq!(removed.unwrap(), json!({}));
    let gone = desk.ask::<ServicesStart>("ada", one(HERS, &web)).await;
    assert_eq!(refusal(gone).1, "service_not_found");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_services_005_visitor_refused() {
    let desk = desk().await;
    let web = desk.runs(HERS, "exec sleep 60").await;
    let refused = |said| {
        let (happened, code) = refusal(said);
        assert_eq!(code, "session_not_found");
        assert_eq!(happened, Happened::Nothing);
    };
    let list = json!({ "sessionId": HERS });
    refused(desk.ask::<ServicesList>("ben", list).await);
    refused(desk.ask::<ServicesStart>("ben", one(HERS, &web)).await);
    refused(desk.ask::<ServicesStop>("ben", one(HERS, &web)).await);
    refused(desk.ask::<ServicesRemove>("ben", one(HERS, &web)).await);
    let log = json!({"sessionId": HERS, "serviceId": web});
    refused(desk.ask::<ServicesGetLog>("ben", log).await);
    let id = nessa_services::domain::ServiceId::read(&web).unwrap();
    assert_eq!(desk.services.find(&id).unwrap().run.state(), State::Running);
    desk.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_service_is_reached_only_through_its_own_chat() {
    let desk = desk().await;
    let his = desk.runs(HIS, "exec sleep 60").await;
    for service in [his.as_str(), NO_SERVICE] {
        let stop = one(ANOTHER_OF_HERS, service);
        let stop = desk.ask::<ServicesStop>("ada", stop).await;
        assert_eq!(refusal(stop).1, "service_not_found");
    }
    let unreadable = desk.ask::<ServicesStop>("ada", one(HERS, "web")).await;
    assert_eq!(refusal(unreadable).1, "invalid_request");
    desk.end().await;
}

#[test]
fn spec_services_005_plugin_refused() {
    let list: Value = serde_json::from_str(include_str!(
        "../../../protocol/product/areas/services/names.json"
    ))
    .unwrap();
    let methods = list["methods"].as_object().unwrap();
    let ours: Vec<_> = methods
        .iter()
        .filter(|(name, _)| name.starts_with("services."))
        .collect();
    assert_eq!(ours.len(), 5);
    for (name, method) in ours {
        assert_eq!(method["right"], Value::Null, "{name}");
        assert_eq!(method["permission"], "terminals.manage", "{name}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_services_012_none_starts_again_for_a_chat_that_left() {
    let desk = desk().await;
    let web = desk.runs(ANOTHER_OF_HERS, "exec sleep 60").await;
    let ask = || one(ANOTHER_OF_HERS, &web);
    let stopped = desk.ask::<ServicesStop>("ada", ask()).await;
    assert_eq!(stopped.unwrap()["service"]["state"], "stopped");
    desk.away.0.store(true, Ordering::SeqCst);
    let again = desk.ask::<ServicesStart>("ada", ask()).await;
    assert_eq!(refusal(again).1, "service_cannot_run_here");
    desk.ask::<ServicesRemove>("ada", ask()).await.unwrap();
}
