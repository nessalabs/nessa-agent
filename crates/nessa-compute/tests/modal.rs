#![cfg(unix)]

use std::{path::Path, sync::Arc, time::Duration};

use async_trait::async_trait;
use nessa_compute::{
    application::ComputeProvider,
    domain::{
        AskMark, Command, ComputeError, GroupName, Machine, MachineId, MachineSpec, MachineState,
        Refusal,
    },
    infrastructure::{modal::ModalConfig, ModalKeys, ModalProvider, ModalToken, SystemPrograms},
};
use serde_json::{json, Value};
use tempfile::TempDir;
use zeroize::Zeroizing;

const MARK: &str = "0123456789abcdef";
const AGREED: &str = include_str!("fixtures/modal-calls.json");

fn agreed(part: &str, name: &str) -> Value {
    serde_json::from_str::<Value>(AGREED).unwrap()[part][name].take()
}

struct Keys;

#[async_trait]
impl ModalKeys for Keys {
    async fn token(&self) -> Result<ModalToken, ComputeError> {
        Ok(ModalToken {
            id: Zeroizing::new("ak-1".to_owned()),
            secret: Zeroizing::new("as-secret".to_owned()),
        })
    }
}

struct World {
    folder: TempDir,
    provider: ModalProvider,
}

const STAND_IN_NODE: &str = r#"#!/bin/sh
printf '%s\n' "$@" >"$SEEN/args"
env >"$SEEN/env"
cat >"$SEEN/asked"
cat "$SEEN/answer"
"#;

fn world() -> World {
    let folder = tempfile::tempdir().unwrap();
    let node = folder.path().join("node");
    std::fs::write(&node, STAND_IN_NODE).unwrap();
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    std::fs::set_permissions(&node, mode).unwrap();
    let provider = provider(&node, folder.path());
    World { folder, provider }
}

fn provider(node: &Path, folder: &Path) -> ModalProvider {
    let env = vec![
        ("SEEN".into(), folder.into()),
        ("PATH".into(), "/usr/local/bin:/usr/bin:/bin".into()),
        ("MODAL_SERVER_URL".into(), "http://127.0.0.1:1".into()),
    ];
    ModalProvider::new(
        ModalConfig {
            node: node.to_owned(),
            env: Arc::new(move || Box::pin(std::future::ready(env.clone()))),
            folder: folder.join("compute"),
        },
        Arc::new(Keys),
        Arc::new(SystemPrograms),
    )
}

impl World {
    fn answer(&self, answer: &Value) {
        std::fs::write(self.folder.path().join("answer"), answer.to_string()).unwrap();
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.folder.path().join(name)).unwrap()
    }

    fn asked(&self) -> Value {
        let mut asked: Value = serde_json::from_str(&self.read("asked")).unwrap();
        let token = asked.as_object_mut().unwrap().remove("token").unwrap();
        assert_eq!(token, json!({"id": "ak-1", "secret": "as-secret"}));
        asked
    }
}

fn spec() -> MachineSpec {
    MachineSpec {
        group: GroupName::parse("sweep").unwrap(),
        index: 1,
        shape: "H100x2".to_owned(),
        region: Some("us-east-1".to_owned()),
        image: None,
        ask: AskMark::parse(MARK).unwrap(),
        time: Duration::from_secs(600),
        until: 1_600,
        reachable_by_group: true,
    }
}

fn sandbox(state: &str) -> Value {
    let mut sandbox = agreed("answers", "start");
    sandbox["state"] = json!(state);
    sandbox
}

async fn machine(world: &World) -> Machine {
    world.answer(&json!({"ok": [sandbox("ready")]}));
    world.provider.list(None).await.unwrap().remove(0)
}

#[tokio::test]
async fn spec_compute_014_a_machine_is_asked_for_through_modals_client() {
    let world = world();
    world.answer(&json!({"ok": sandbox("created")}));
    let made = world.provider.start(&spec()).await.unwrap();
    assert_eq!(made.state, MachineState::Starting);
    assert_eq!((made.index, made.until), (1, 1_600));
    assert_eq!(world.asked(), agreed("asks", "start"));
    assert!(!world.read("args").contains("as-secret"));
    assert!(!world.read("env").contains("as-secret"));
    assert!(world.read("env").contains("/no-modal-config"));
    world.answer(&json!({"ok": {
        "id": "sb-2", "state": "ready", "group": "other", "index": "1", "shape": "H100x2",
        "region": null, "ask": MARK, "until": "1600"
    }}));
    let other = world.provider.start(&spec()).await;
    assert!(matches!(other, Err(ComputeError::Uncertain(_))));
}

#[tokio::test]
async fn spec_compute_014_only_live_machines_of_nessas_are_listed() {
    let world = world();
    let states = ["starting", "ready", "terminating", "terminated", "unknown"];
    let mut listed: Vec<Value> = states.map(sandbox).into();
    let mut foreign = sandbox("ready");
    foreign["group"] = json!("");
    listed.push(foreign);
    world.answer(&json!({ "ok": listed }));
    let group = GroupName::parse("sweep").unwrap();
    let found = world.provider.list(Some(&group)).await.unwrap();
    let states: Vec<MachineState> = found.iter().map(|machine| machine.state).collect();
    assert_eq!(
        states,
        [
            MachineState::Starting,
            MachineState::Ready,
            MachineState::Stopping,
            MachineState::Starting
        ]
    );
    assert_eq!(world.asked(), agreed("asks", "list"));
    let mut odd = sandbox("ready");
    odd["until"] = json!("");
    world.answer(&json!({ "ok": [odd] }));
    let found = world.provider.list(None).await.unwrap().remove(0);
    assert_eq!((found.state, found.until), (MachineState::Broken, 0));
}

#[tokio::test]
async fn spec_compute_014_a_command_keeps_its_bytes() {
    let world = world();
    let machine = machine(&world).await;
    world.answer(&json!({ "ok": agreed("answers", "run") }));
    let command = Command::new("true", vec![0, 255], Duration::from_millis(4_200)).unwrap();
    let ran = world.provider.run(&machine, &command).await.unwrap();
    assert_eq!((ran.code, ran.stdout.bytes), (3, vec![0, 255, 1]));
    assert!(!ran.stdout.cut && !ran.stderr.cut);
    assert_eq!(world.asked(), agreed("asks", "run"));
}

#[tokio::test]
async fn spec_compute_015_every_failure_reads_as_what_a_retry_may_assume() {
    let world = world();
    let kinds = serde_json::from_str::<Value>(AGREED).unwrap()["refusals"].take();
    let mut expected_kinds = Vec::new();
    let told = |kind: &str| json!({"error": {"kind": kind, "detail": "why"}});
    for (kind, expected) in [
        ("keyRefused", ComputeError::from(Refusal::KeyRefused)),
        ("quota", Refusal::Quota.into()),
        ("noRoom", Refusal::NoRoom.into()),
        ("notFound", ComputeError::NotFound),
        ("rejected", Refusal::Rejected("why".to_owned()).into()),
        ("lost", ComputeError::Uncertain("why".to_owned())),
    ] {
        world.answer(&told(kind));
        assert_eq!(world.provider.start(&spec()).await, Err(expected), "{kind}");
        expected_kinds.push(kind);
    }
    assert_eq!(kinds, json!(expected_kinds));
    let one = [MachineId::parse("sb-aaaaaaaaaaaaaaaaaaaaaa").unwrap()];
    world.answer(&json!({ "ok": agreed("answers", "stop") }));
    world.provider.stop(&one).await.unwrap();
    assert_eq!(world.asked(), agreed("asks", "stop"));
    world.answer(&told("lost"));
    assert_eq!(
        world.provider.list(None).await,
        Err(ComputeError::Unavailable("why".to_owned()))
    );
    std::fs::write(world.folder.path().join("answer"), "Killed").unwrap();
    assert!(matches!(
        world.provider.stop(&one).await,
        Err(ComputeError::Uncertain(_))
    ));
    let missing = provider(Path::new("/no/such/node"), world.folder.path());
    let unsent = missing.start(&spec()).await;
    assert!(matches!(unsent, Err(ComputeError::Unavailable(_))));
}

#[tokio::test]
async fn spec_compute_015_the_shipped_client_runs_in_node_and_answers() {
    let folder = tempfile::tempdir().unwrap();
    let path = std::env::var_os("PATH").unwrap();
    let node = std::env::split_paths(&path)
        .map(|part| part.join("node"))
        .find(|node| node.exists())
        .expect("node is on the path");
    let provider = provider(&node, folder.path());
    let machines = [MachineId::parse("not-a-sandbox").unwrap()];
    let stopped = tokio::time::timeout(Duration::from_secs(60), provider.stop(&machines)).await;
    assert!(
        matches!(&stopped, Ok(Err(ComputeError::Uncertain(said))) if !said.contains("no answer")),
        "{stopped:?}"
    );
}
