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
    ModalProvider::new(
        ModalConfig {
            node: node.to_owned(),
            env: vec![
                ("SEEN".into(), folder.into()),
                ("PATH".into(), "/usr/local/bin:/usr/bin:/bin".into()),
                ("MODAL_SERVER_URL".into(), "http://127.0.0.1:1".into()),
            ],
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
        serde_json::from_str(&self.read("asked")).unwrap()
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
    json!({
        "id": "sb-1", "state": state, "group": "sweep", "index": "1", "shape": "H100x2",
        "region": "us-east-1", "ask": MARK, "until": "1600"
    })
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
    assert_eq!(
        world.asked(),
        json!({
            "token": {"id": "ak-1", "secret": "as-secret"},
            "op": "start", "name": "nessa-sweep-1", "group": "sweep", "index": 1,
            "shape": "H100x2", "gpu": "H100:2", "region": "us-east-1", "image": "python:3.12",
            "ask": MARK, "until": 1600, "timeMs": 600_000, "privateNetwork": true
        })
    );
    assert!(!world.read("args").contains("as-secret"));
    assert!(!world.read("env").contains("as-secret"));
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
    assert_eq!(world.asked()["group"], "sweep");
}

#[tokio::test]
async fn spec_compute_014_a_command_keeps_its_bytes() {
    let world = world();
    let machine = machine(&world).await;
    world.answer(&json!({"ok": {
        "code": 3,
        "stdout": {"bytes": "AP8=", "cut": true},
        "stderr": {"bytes": "", "cut": false}
    }}));
    let command = Command::new("true", vec![0, 255], Duration::from_secs(5)).unwrap();
    let ran = world.provider.run(&machine, &command).await.unwrap();
    assert_eq!((ran.code, ran.stdout.bytes), (3, vec![0, 255]));
    assert!(ran.stdout.cut && !ran.stderr.cut);
    assert_eq!(world.asked()["input"], "AP8=");
}

#[tokio::test]
async fn spec_compute_015_every_failure_reads_as_what_a_retry_may_assume() {
    let world = world();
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
    }
    world.answer(&told("lost"));
    assert_eq!(
        world.provider.list(None).await,
        Err(ComputeError::Unavailable("why".to_owned()))
    );
    std::fs::write(world.folder.path().join("answer"), "Killed").unwrap();
    let one = [MachineId::parse("sb-1").unwrap()];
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
