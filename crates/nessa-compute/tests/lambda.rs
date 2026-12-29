#![cfg(unix)]

use std::{
    collections::VecDeque,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use async_trait::async_trait;
use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, Method, StatusCode, Uri},
    Json, Router,
};
use nessa_compute::{
    application::ComputeProvider,
    domain::{
        AskMark, Command, ComputeError, GroupName, Machine, MachineId, MachineSpec, MachineState,
        Refusal, Regions,
    },
    infrastructure::{
        lambda::LambdaConfig, LambdaAccount, LambdaKeys, LambdaProvider, SystemPrograms,
    },
};
use nessa_lambda_client::Pace;
use serde_json::{json, Value};
use tempfile::TempDir;
use zeroize::Zeroizing;

const MARK: &str = "0123456789abcdef";

#[derive(Default)]
struct Cloud {
    instances: Vec<Value>,
    asked: Vec<(String, Value, Instant)>,
    keys: Vec<String>,
    refusals: VecDeque<(u16, Value)>,
}

const GOES_ON: u16 = 0;

type Shared = Arc<Mutex<Cloud>>;

fn instance(id: &str, status: &str, tags: &Value) -> Value {
    json!({
        "id": id,
        "status": status,
        "ip": "203.0.113.7",
        "private_ip": "10.1.2.3",
        "region": {"name": "us-west-1", "description": "California"},
        "instance_type": {"name": "gpu_1x_a10"},
        "ssh_key_names": ["nessa-1"],
        "tags": tags,
    })
}

fn tags(group: &str, index: u16) -> Value {
    json!([
        {"key": "nessa-group", "value": group},
        {"key": "nessa-index", "value": index.to_string()},
        {"key": "nessa-until", "value": "1600"},
        {"key": "nessa-ask", "value": MARK},
    ])
}

async fn serve(
    State(cloud): State<Shared>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> (StatusCode, Json<Value>) {
    let mut cloud = cloud.lock().unwrap();
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let call = format!("{method} {}", uri.path());
    cloud
        .asked
        .push((call.clone(), body.clone(), Instant::now()));
    cloud
        .keys
        .push(headers["authorization"].to_str().unwrap().to_owned());
    if let Some((status, refusal)) = cloud.refusals.pop_front().filter(|held| held.0 != GOES_ON) {
        return (StatusCode::from_u16(status).unwrap(), Json(refusal));
    }
    let data = match call.as_str() {
        "GET /api/v1/instances" => json!(cloud.instances),
        "GET /api/v1/instance-types" => json!({
            "gpu_1x_a10": {
                "instance_type": {
                    "name": "gpu_1x_a10",
                    "description": "1x A10",
                    "gpu_description": "A10 (24 GB PCIe)",
                    "price_cents_per_hour": 75,
                    "specs": {"vcpus": 30, "memory_gib": 200, "storage_gib": 1400, "gpus": 1}
                },
                "regions_with_capacity_available": [{"name": "us-west-1", "description": "x"}]
            }
        }),
        "POST /api/v1/instance-operations/launch" => {
            let id = format!("i{}", cloud.instances.len() + 1);
            let made = instance(&id, "booting", &body["tags"]);
            cloud.instances.push(made);
            json!({"instance_ids": [id]})
        }
        "POST /api/v1/instance-operations/terminate" => {
            let ids = body["instance_ids"].as_array().unwrap().clone();
            if ids
                .iter()
                .any(|id| !cloud.instances.iter().any(|held| held["id"] == *id))
            {
                return (
                    StatusCode::NOT_FOUND,
                    Json(refusal("global/object-does-not-exist")),
                );
            }
            cloud.instances.retain(|held| !ids.contains(&held["id"]));
            json!({"terminated_instances": []})
        }
        "POST /api/v1/ssh-keys" => json!({
            "id": "k1", "name": body["name"], "public_key": "ssh-ed25519 A", "private_key": "PRIVATE"
        }),
        _ => return (StatusCode::NOT_FOUND, Json(json!({}))),
    };
    (StatusCode::OK, Json(json!({ "data": data })))
}

fn refusal(code: &str) -> Value {
    json!({"error": {"code": code, "message": "why", "suggestion": ""}})
}

struct Keys;

#[async_trait]
impl LambdaKeys for Keys {
    async fn account(&self) -> Result<LambdaAccount, ComputeError> {
        Ok(LambdaAccount {
            api_key: Zeroizing::new("secret-key".to_owned()),
            ssh_key_name: "nessa-1".to_owned(),
            ssh_private_key: Zeroizing::new("PRIVATE".to_owned()),
        })
    }
}

struct World {
    cloud: Shared,
    folder: TempDir,
    provider: LambdaProvider,
}

const STAND_IN_SSH: &str = r#"#!/bin/sh
printf '%s\n' "$@" >"$SEEN/args"
while [ "$1" != "-i" ]; do shift; done
cat "$2" >"$SEEN/key"
stat -c %a "$2" >"$SEEN/mode" 2>/dev/null || stat -f %Lp "$2" >"$SEEN/mode"
if [ -e "$SEEN/refuse" ]; then echo "Permission denied (publickey)." >&2; exit 255; fi
while [ "$1" != "--" ]; do shift; done
shift 2
echo "a banner" >&2
sh -c "$*"
code=$?
if [ -e "$SEEN/cut" ]; then exit 255; fi
exit "$code"
"#;

async fn world(pace: Pace) -> World {
    let cloud = Shared::default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let api = format!("http://{}/api/v1", listener.local_addr().unwrap());
    let router = Router::new().fallback(serve).with_state(cloud.clone());
    tokio::spawn(async move { axum::serve(listener, router).await });
    let folder = tempfile::tempdir().unwrap();
    let ssh = folder.path().join("ssh");
    std::fs::write(&ssh, STAND_IN_SSH).unwrap();
    std::fs::set_permissions(&ssh, std::fs::Permissions::from_mode(0o755)).unwrap();
    let env = vec![
        ("SEEN".into(), folder.path().into()),
        ("PATH".into(), "/usr/local/bin:/usr/bin:/bin".into()),
    ];
    let provider = LambdaProvider::new(
        LambdaConfig {
            api,
            ssh,
            env: Arc::new(move || Box::pin(std::future::ready(env.clone()))),
            folder: folder.path().join("a folder"),
            pace,
        },
        Arc::new(Keys),
        Arc::new(SystemPrograms),
    )
    .unwrap();
    World {
        cloud,
        folder,
        provider,
    }
}

const NO_PACE: Pace = Pace {
    call: Duration::ZERO,
    launch: Duration::ZERO,
};

impl World {
    fn seen(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.seen(name)).unwrap()
    }

    fn hold(&self, instances: Vec<Value>) {
        self.cloud.lock().unwrap().instances = instances;
    }

    fn refuse(&self, status: u16, refusal: Value) {
        self.cloud
            .lock()
            .unwrap()
            .refusals
            .push_back((status, refusal));
    }
}

fn spec(index: u16) -> MachineSpec {
    MachineSpec {
        group: GroupName::parse("sweep").unwrap(),
        index,
        shape: "gpu_1x_a10".to_owned(),
        region: Some("us-west-1".to_owned()),
        image: Some("lambda-stack-24-04".to_owned()),
        ask: AskMark::parse(MARK).unwrap(),
        time: Duration::from_secs(600),
        until: 1_600,
        reachable_by_group: false,
    }
}

fn command(script: &str, input: &[u8]) -> Command {
    Command::new(script, input.to_vec(), Duration::from_secs(20)).unwrap()
}

async fn active(world: &World) -> Machine {
    world.hold(vec![instance("i1", "active", &tags("sweep", 0))]);
    world.provider.list(None).await.unwrap().remove(0)
}

#[tokio::test]
async fn spec_compute_010_a_launch_carries_what_a_listing_reads_back() {
    let world = world(NO_PACE).await;
    let started = world.provider.start(&spec(3)).await.unwrap();
    {
        let cloud = world.cloud.lock().unwrap();
        assert_eq!(cloud.keys, ["Bearer secret-key"]);
        let mut asked = cloud.asked[0].1.clone();
        asked["tags"] = Value::Null;
        assert_eq!(
            asked,
            json!({
                "region_name": "us-west-1",
                "instance_type_name": "gpu_1x_a10",
                "ssh_key_names": ["nessa-1"],
                "name": "nessa-sweep-3",
                "image": {"family": "lambda-stack-24-04"},
                "tags": null,
            })
        );
    }
    assert_eq!(world.provider.list(None).await.unwrap(), [started]);
}

#[tokio::test]
async fn spec_compute_010_only_live_machines_of_nessas_are_listed() {
    let world = world(NO_PACE).await;
    world.hold(vec![
        instance("i1", "booting", &tags("a", 0)),
        instance("i2", "active", &tags("a", 1)),
        instance("i3", "unhealthy", &tags("a", 2)),
        instance("i4", "terminating", &tags("a", 3)),
        instance("i5", "terminated", &tags("a", 4)),
        instance("i6", "preempted", &tags("a", 5)),
        instance("i7", "active", &json!([])),
        instance("i8", "active", &tags("b", 0)),
    ]);
    let a = GroupName::parse("a").unwrap();
    let states: Vec<MachineState> = world
        .provider
        .list(Some(&a))
        .await
        .unwrap()
        .iter()
        .map(|machine| machine.state)
        .collect();
    assert_eq!(
        states,
        [
            MachineState::Starting,
            MachineState::Ready,
            MachineState::Broken,
            MachineState::Stopping
        ]
    );
    assert_eq!(world.provider.list(None).await.unwrap().len(), 5);
    let odd = |key: &str, value: &str| json!([{"key": key, "value": value}]);
    world.hold(vec![
        instance("i1", "active", &odd("nessa-group", "a")),
        instance("i2", "active", &odd("nessa-group", "Not A Name")),
        instance("i3", "active", &odd("nessa-index", "1")),
    ]);
    let found = world.provider.list(None).await.unwrap();
    let seen: Vec<_> = found
        .iter()
        .map(|machine| (machine.group.as_str(), machine.state, machine.until))
        .collect();
    assert_eq!(
        seen,
        [
            ("a", MachineState::Broken, 0),
            ("unreadable", MachineState::Broken, 0)
        ]
    );
    world.hold(vec![instance("", "active", &tags("a", 0))]);
    assert!(world.provider.list(None).await.is_err());
}

#[tokio::test]
async fn spec_compute_010_offers_say_price_and_where_there_is_room() {
    let world = world(NO_PACE).await;
    let offers = world.provider.offers().await.unwrap();
    assert_eq!(offers.len(), 1);
    assert_eq!(offers[0].cents_per_hour, Some(75));
    assert_eq!(offers[0].gpus, 1);
    assert_eq!(
        offers[0].regions,
        Regions::WithRoom(vec!["us-west-1".to_owned()])
    );
}

#[tokio::test]
async fn spec_compute_011_every_refusal_reads_as_what_a_retry_may_assume() {
    let world = world(NO_PACE).await;
    let launch = "instance-operations/launch/insufficient-capacity";
    for (status, code, expected) in [
        (401, "global/invalid-api-key", Refusal::KeyRefused),
        (
            403,
            "global/account-inactive",
            Refusal::Account("why".to_owned()),
        ),
        (400, launch, Refusal::NoRoom),
        (400, "global/quota-exceeded", Refusal::Quota),
        (
            400,
            "global/invalid-parameters",
            Refusal::Rejected("400 global/invalid-parameters why".to_owned()),
        ),
        (
            404,
            "global/object-does-not-exist",
            Refusal::Rejected("404 global/object-does-not-exist why".to_owned()),
        ),
    ] {
        world.refuse(status, refusal(code));
        assert_eq!(
            world.provider.start(&spec(0)).await,
            Err(expected.into()),
            "{code}"
        );
    }
    world.refuse(429, json!({}));
    let slowed = world.provider.start(&spec(0)).await;
    assert!(matches!(slowed, Err(ComputeError::Unavailable(_))));
    world.refuse(502, json!({}));
    let changed = world.provider.start(&spec(0)).await;
    assert!(matches!(changed, Err(ComputeError::Uncertain(_))));
    world.refuse(502, json!({}));
    let read = world.provider.list(None).await;
    assert!(matches!(read, Err(ComputeError::Unavailable(_))));
    world.refuse(200, json!({"data": {"instance_ids": []}}));
    let odd = world.provider.start(&spec(0)).await;
    assert!(matches!(odd, Err(ComputeError::Uncertain(_))));
}

#[tokio::test]
async fn spec_compute_011_a_stop_ends_the_rest_when_one_is_already_gone() {
    let world = world(NO_PACE).await;
    world.hold(vec![instance("i2", "active", &tags("a", 0))]);
    let ids = ["i1", "i2"].map(|id| MachineId::parse(id).unwrap());
    world.provider.stop(&ids).await.unwrap();
    assert!(world.cloud.lock().unwrap().instances.is_empty());
    world.provider.stop(&ids).await.unwrap();
}

#[tokio::test]
async fn spec_compute_011_a_machine_that_goes_during_the_stop_is_not_found() {
    let world = world(NO_PACE).await;
    let machine = active(&world).await;
    let gone = refusal("global/object-does-not-exist");
    world.refuse(404, gone.clone());
    world.refuse(GOES_ON, Value::Null);
    world.refuse(404, gone);
    assert_eq!(
        world.provider.stop(&[machine.id]).await,
        Err(ComputeError::NotFound)
    );
}

#[tokio::test]
async fn spec_compute_011_calls_keep_lambdas_pace() {
    let pace = Pace {
        call: Duration::from_millis(60),
        launch: Duration::from_millis(300),
    };
    let world = world(pace).await;
    let (one, two) = (spec(0), spec(1));
    let (a, b, c) = tokio::join!(
        world.provider.start(&one),
        world.provider.start(&two),
        world.provider.list(None)
    );
    assert!(a.is_ok() && b.is_ok() && c.is_ok());
    let cloud = world.cloud.lock().unwrap();
    let launches: Vec<Instant> = cloud
        .asked
        .iter()
        .filter(|(call, ..)| call.ends_with("launch"))
        .map(|(.., at)| *at)
        .collect();
    assert!(launches[1] - launches[0] >= Duration::from_millis(290));
    for pair in cloud.asked.windows(2) {
        assert!(pair[1].2 - pair[0].2 >= Duration::from_millis(50));
    }
    assert!(
        cloud.asked.last().unwrap().0.ends_with("launch"),
        "a waiting launch held up another call"
    );
}

#[tokio::test]
async fn spec_compute_012_a_command_runs_over_ssh_with_the_key_only_in_a_private_file() {
    let world = world(NO_PACE).await;
    let machine = active(&world).await;
    let ran = world
        .provider
        .run(
            &machine,
            &command("cat; echo \"it's $((1 + 1))\"; echo no >&2; exit 4", b"in "),
        )
        .await
        .unwrap();
    assert_eq!(ran.code, 4);
    assert_eq!(ran.stdout.bytes, b"in it's 2\n");
    assert_eq!(ran.stderr.bytes, b"no\n");
    assert_eq!(
        (world.read("key"), world.read("mode")),
        ("PRIVATE".to_owned(), "600\n".to_owned())
    );
    let args = world.read("args");
    assert!(!args.contains("PRIVATE") && !args.contains("secret-key"));
    assert!(args.contains("ubuntu@203.0.113.7\n"));
    assert!(args.contains("StrictHostKeyChecking=accept-new\n"));
    assert!(args.contains("BatchMode=yes\n") && args.contains("IdentitiesOnly=yes\n"));
    assert!(args.contains("a folder/i1.host\"\n"), "{args}");
    let left = std::fs::read_dir(world.seen("a folder")).unwrap().count();
    assert_eq!(left, 0, "the key file was left behind");
}

#[tokio::test]
async fn spec_compute_012_a_command_that_never_ran_is_told_from_one_that_may_have() {
    let world = world(NO_PACE).await;
    let machine = active(&world).await;
    let run = |script: &'static str| {
        let (world, machine) = (&world, &machine);
        async move { world.provider.run(machine, &command(script, b"")).await }
    };
    std::fs::write(world.seen("refuse"), "").unwrap();
    let refused = run("true").await;
    assert!(matches!(refused, Err(ComputeError::Unavailable(said)) if said.contains("denied")));
    std::fs::remove_file(world.seen("refuse")).unwrap();
    std::fs::write(world.seen("cut"), "").unwrap();
    assert!(matches!(run("true").await, Err(ComputeError::Uncertain(_))));
    std::fs::remove_file(world.seen("cut")).unwrap();
    let slow = Command::new("sleep 5", Vec::new(), Duration::from_millis(200)).unwrap();
    assert!(matches!(
        world.provider.run(&machine, &slow).await,
        Err(ComputeError::Uncertain(_))
    ));
    world.hold(vec![instance("i1", "booting", &tags("sweep", 0))]);
    assert!(matches!(
        run("true").await,
        Err(ComputeError::Unavailable(_))
    ));
    world.hold(vec![]);
    assert_eq!(run("true").await, Err(ComputeError::NotFound));
}

#[tokio::test]
async fn spec_compute_012_machines_tell_their_private_address() {
    let world = world(NO_PACE).await;
    let machine = active(&world).await;
    let address = world.provider.private_address(&machine).await.unwrap();
    assert_eq!(address, Some("10.1.2.3".parse().unwrap()));
}

#[tokio::test]
async fn spec_compute_013_connecting_makes_a_key_of_nessas_own() {
    let world = world(NO_PACE).await;
    let account = world
        .provider
        .connect(Zeroizing::new("typed".to_owned()), "nessa-ab12")
        .await
        .unwrap();
    assert_eq!(account.ssh_key_name, "nessa-ab12");
    assert_eq!(account.ssh_private_key.as_str(), "PRIVATE");
    let cloud = world.cloud.lock().unwrap();
    assert_eq!(cloud.keys, ["Bearer typed"]);
    assert_eq!(cloud.asked[0].1, json!({"name": "nessa-ab12"}));
}

#[test]
fn spec_compute_013_a_key_is_never_sent_in_the_clear() {
    let config = |api: &str| LambdaConfig {
        api: api.to_owned(),
        ssh: "ssh".into(),
        env: Arc::new(|| Box::pin(std::future::ready(Vec::new()))),
        folder: "x".into(),
        pace: NO_PACE,
    };
    let made = |api| LambdaProvider::new(config(api), Arc::new(Keys), Arc::new(SystemPrograms));
    let clear = made("http://cloud.lambda.ai/api/v1").err();
    assert!(matches!(
        clear,
        Some(ComputeError::Refused(Refusal::Rejected(_)))
    ));
    assert!(made("https://cloud.lambda.ai/api/v1").is_ok());
}
