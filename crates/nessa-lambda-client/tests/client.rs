use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    body::Bytes,
    extract::State,
    http::{Method, StatusCode, Uri},
    Json, Router,
};
use nessa_lambda_client::{
    FilesystemMount, ImageChoice, InstanceStatus, LambdaClient, LambdaError, Launch, Pace, Reason,
};
use serde_json::{json, Value};

#[derive(Default)]
struct Cloud {
    asked: Vec<(String, Value)>,
    answers: VecDeque<(u16, Value)>,
}

type Shared = Arc<Mutex<Cloud>>;

async fn serve(
    State(cloud): State<Shared>,
    method: Method,
    uri: Uri,
    body: Bytes,
) -> (StatusCode, Json<Value>) {
    let mut cloud = cloud.lock().unwrap();
    let body = serde_json::from_slice(&body).unwrap_or(Value::Null);
    cloud.asked.push((format!("{method} {uri}"), body));
    let (status, answer) = cloud.answers.pop_front().unwrap();
    (StatusCode::from_u16(status).unwrap(), Json(answer))
}

async fn world() -> (Shared, LambdaClient) {
    let cloud = Shared::default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/api/v1", listener.local_addr().unwrap());
    let router = Router::new().fallback(serve).with_state(cloud.clone());
    tokio::spawn(async move { axum::serve(listener, router).await });
    let pace = Pace {
        call: Duration::ZERO,
        launch: Duration::ZERO,
    };
    (cloud, LambdaClient::new(&base, pace).unwrap())
}

fn region() -> Value {
    json!({"name": "us-west-1", "description": "California, USA"})
}

fn instance_type() -> Value {
    json!({
        "name": "gpu_1x_a10", "description": "1x A10", "gpu_description": "A10 (24 GB PCIe)",
        "price_cents_per_hour": 75,
        "specs": {"vcpus": 30, "memory_gib": 200, "storage_gib": 1400, "gpus": 1}
    })
}

fn instance(status: &str) -> Value {
    json!({
        "id": "i1", "status": status, "ssh_key_names": ["k"], "file_system_names": ["data"],
        "file_system_mounts": [{"mount_point": "/data", "file_system_id": "f1"}],
        "region": region(), "instance_type": instance_type(), "ip": "203.0.113.7",
        "actions": {}, "jupyter_token": "secret"
    })
}

#[tokio::test]
async fn spec_compute_016_every_call_is_the_one_lambda_documents() {
    let (cloud, lambda) = world().await;
    let answer = |data: Value| {
        cloud
            .lock()
            .unwrap()
            .answers
            .push_back((200, json!({ "data": data })));
    };
    let asked = |call: &str, body: Value| {
        let made = cloud.lock().unwrap().asked.pop().unwrap();
        assert_eq!(made, (call.replace(' ', " /api/v1"), body));
    };
    let nothing = Value::Null;

    answer(json!({"gpu_1x_a10": {
        "instance_type": instance_type(), "regions_with_capacity_available": [region()]
    }}));
    let types = lambda.instance_types("key").await.unwrap();
    let offered = &types["gpu_1x_a10"];
    assert_eq!(offered.instance_type.price_cents_per_hour, Some(75));
    assert_eq!(offered.instance_type.specs.memory_gib, 200);
    assert_eq!(offered.regions_with_capacity_available[0].name, "us-west-1");
    asked("GET /instance-types", nothing.clone());

    answer(json!([{
        "id": "im1", "name": "Lambda Stack", "family": "lambda-stack-24-04", "version": "1",
        "description": "", "architecture": "x86_64", "region": region(),
        "created_time": "2026-01-01T00:00:00Z", "updated_time": "2026-01-01T00:00:00Z"
    }]));
    assert_eq!(
        lambda.images("key").await.unwrap()[0].family,
        "lambda-stack-24-04"
    );
    asked("GET /images", nothing.clone());

    answer(json!([instance("active"), instance("something-new")]));
    let listed = lambda.instances("key").await.unwrap();
    assert_eq!(listed[0].status, InstanceStatus::Active);
    assert_eq!(listed[1].status, InstanceStatus::Other);
    assert_eq!(listed[0].file_system_mounts[0].mount_point, "/data");
    assert!(!format!("{listed:?}").contains("secret"));
    asked("GET /instances", nothing.clone());

    answer(instance("preempted"));
    assert!(lambda.instance("key", "i1").await.unwrap().status.is_over());
    asked("GET /instances/i1", nothing.clone());

    let mut launch = Launch::new("us-west-1", "gpu_1x_a10", "k");
    let least = json!({
        "region_name": "us-west-1", "instance_type_name": "gpu_1x_a10", "ssh_key_names": ["k"]
    });
    answer(json!({"instance_ids": ["i1"]}));
    assert_eq!(lambda.launch("key", &launch).await.unwrap(), "i1");
    asked("POST /instance-operations/launch", least.clone());
    launch.image = Some(ImageChoice::Id("im1".to_owned()));
    launch.user_data = Some("#cloud-config".to_owned());
    launch.file_system_mounts = vec![FilesystemMount {
        mount_point: "/data".to_owned(),
        file_system_id: "f1".to_owned(),
    }];
    let mut most = least;
    most["image"] = json!({"id": "im1"});
    most["user_data"] = json!("#cloud-config");
    most["file_system_mounts"] = json!([{"mount_point": "/data", "file_system_id": "f1"}]);
    answer(json!({"instance_ids": []}));
    assert!(matches!(
        lambda.launch("key", &launch).await,
        Err(LambdaError::MaybeDone(_))
    ));
    asked("POST /instance-operations/launch", most);

    answer(json!({"restarted_instances": [instance("booting")]}));
    lambda.restart("key", &["i1"]).await.unwrap();
    asked(
        "POST /instance-operations/restart",
        json!({"instance_ids": ["i1"]}),
    );
    answer(json!({"terminated_instances": [instance("terminating")]}));
    lambda.terminate("key", &["i1", "i2"]).await.unwrap();
    asked(
        "POST /instance-operations/terminate",
        json!({"instance_ids": ["i1", "i2"]}),
    );

    let ssh_key = json!({"id": "k1", "name": "k", "public_key": "ssh-ed25519 A"});
    answer(json!([ssh_key]));
    assert_eq!(lambda.ssh_keys("key").await.unwrap()[0].id, "k1");
    asked("GET /ssh-keys", nothing.clone());
    answer(ssh_key.clone());
    lambda
        .add_ssh_key("key", "k", "ssh-ed25519 A")
        .await
        .unwrap();
    asked(
        "POST /ssh-keys",
        json!({"name": "k", "public_key": "ssh-ed25519 A"}),
    );
    let mut pair = ssh_key;
    pair["private_key"] = json!("PRIVATE");
    answer(pair);
    let made = lambda.make_ssh_key("key", "k").await.unwrap();
    assert_eq!(made.private_key.as_str(), "PRIVATE");
    asked("POST /ssh-keys", json!({"name": "k"}));
    answer(json!({}));
    lambda.delete_ssh_key("key", "k1").await.unwrap();
    asked("DELETE /ssh-keys/k1", nothing.clone());

    let filesystem = json!({
        "id": "f1", "name": "data", "mount_point": "/lambda/nfs/data", "region": region(),
        "created": "2026-01-01T00:00:00Z", "created_by": {}, "is_in_use": true, "bytes_used": 7
    });
    answer(json!([filesystem]));
    let held = lambda.filesystems("key").await.unwrap().remove(0);
    assert_eq!((held.is_in_use, held.bytes_used), (Some(true), Some(7)));
    asked("GET /filesystems", nothing.clone());
    answer(filesystem);
    lambda
        .create_filesystem("key", "data", "us-west-1")
        .await
        .unwrap();
    asked(
        "POST /filesystems",
        json!({"name": "data", "region": "us-west-1"}),
    );
    answer(json!({"deleted_ids": ["f1"]}));
    lambda.delete_filesystem("key", "f1").await.unwrap();
    asked("DELETE /filesystems/f1", nothing);
}

#[tokio::test]
async fn spec_compute_016_every_refusal_has_its_reason() {
    let (cloud, lambda) = world().await;
    for (status, code, reason) in [
        (401, "global/invalid-api-key", Reason::KeyRefused),
        (401, "", Reason::KeyRefused),
        (403, "global/account-inactive", Reason::AccountInactive),
        (403, "global/invalid-address", Reason::BillingAddress),
        (400, "global/quota-exceeded", Reason::Quota),
        (
            400,
            "instance-operations/launch/insufficient-capacity",
            Reason::NoRoom,
        ),
        (
            400,
            "instance-operations/launch/file-system-in-wrong-region",
            Reason::FilesystemElsewhere,
        ),
        (
            400,
            "filesystems/filesystem-in-use",
            Reason::FilesystemInUse,
        ),
        (400, "global/duplicate", Reason::Duplicate),
        (400, "global/invalid-parameters", Reason::Invalid),
        (400, "global/object-does-not-exist", Reason::NotFound),
        (404, "global/not-found", Reason::NotFound),
        (418, "new/thing", Reason::Other),
    ] {
        let refusal = json!({"error": {"code": code, "message": "a".repeat(500)}});
        cloud.lock().unwrap().answers.push_back((status, refusal));
        match lambda.delete_filesystem("key", "f1").await {
            Err(LambdaError::Refused(refused)) => {
                assert_eq!(refused.reason(), reason, "{status} {code}");
                assert_eq!((refused.status, refused.code.as_str()), (status, code));
                assert_eq!(refused.message.len(), 200);
            }
            other => panic!("{status} {code}: {other:?}"),
        }
    }
}

#[tokio::test]
async fn spec_compute_016_what_nessa_can_do_without_never_hides_a_machine() {
    let (cloud, lambda) = world().await;
    let mut odd = instance("active");
    for field in ["ssh_key_names", "file_system_names", "tags", "ip", "name"] {
        odd[field] = Value::Null;
    }
    odd["file_system_mounts"] = json!([{"mount_point": "/data"}]);
    odd["region"]["description"] = Value::Null;
    odd["instance_type"]["specs"] = Value::Null;
    odd["instance_type"]["price_cents_per_hour"] = json!("free");
    let answer = json!({"data": [odd, instance("active")]});
    cloud.lock().unwrap().answers.push_back((200, answer));
    assert_eq!(lambda.instances("key").await.unwrap().len(), 2);
    let mut unreadable = instance("active");
    unreadable["tags"] = json!("nessa-group=a");
    let answer = json!({"data": [unreadable]});
    cloud.lock().unwrap().answers.push_back((200, answer));
    assert!(matches!(
        lambda.instances("key").await,
        Err(LambdaError::NotDone(_))
    ));
}

#[tokio::test]
async fn spec_compute_016_a_clear_no_is_a_no_whatever_the_status() {
    let (cloud, lambda) = world().await;
    let launch = Launch::new("us-west-1", "gpu_1x_a10", "k");
    for (status, code, reason) in [
        (
            503,
            "instance-operations/launch/insufficient-capacity",
            Some(Reason::NoRoom),
        ),
        (429, "global/quota-exceeded", Some(Reason::Quota)),
        (500, "global/internal-error", None),
        (500, "global/invalid-parameters", None),
    ] {
        let refusal = json!({"error": {"code": code, "message": ""}});
        cloud.lock().unwrap().answers.push_back((status, refusal));
        match (lambda.launch("key", &launch).await, reason) {
            (Err(LambdaError::Refused(refused)), Some(reason)) => {
                assert_eq!(refused.reason(), reason);
            }
            (Err(LambdaError::MaybeDone(_)), None) => {}
            (other, _) => panic!("{status} {code}: {other:?}"),
        }
    }
}

#[tokio::test]
async fn spec_compute_016_an_odd_id_is_not_sent() {
    let (cloud, lambda) = world().await;
    for id in ["", "../instances", "a/b", "a?b", "a%2fb"] {
        for refused in [
            lambda.instance("key", id).await.map(|_| ()),
            lambda.delete_ssh_key("key", id).await,
            lambda.delete_filesystem("key", id).await,
        ] {
            assert!(matches!(refused, Err(LambdaError::NotDone(_))), "{id:?}");
        }
    }
    assert!(cloud.lock().unwrap().asked.is_empty());
}
