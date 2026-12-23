use super::*;
use crate::nessa_cloud::usage::UsageRefusal;
use crate::nessa_cloud::usage_tests::{example, reader, ACCOUNT};

async fn asked(
    role: MembershipRole,
    grants: &[&str],
    answer: Option<Result<Value, UsageRefusal>>,
    params: Value,
) -> Value {
    let (state, authority) = fixture(role);
    *authority.snapshot.lock().unwrap() = snapshot_with(role, MembershipStatus::Active, grants);
    let session = authenticate(&state).await;
    let state = match answer {
        Some(answer) => state.with_nessa_cloud_usage(reader(answer)),
        None => state,
    };
    let mut frame = request("asked", "nessaCloud.usage");
    frame.params = params;
    serde_json::to_value(dispatch(&state, &session, frame).await).unwrap()
}

const MANAGES: &[&str] = &nessa_types::permissions::MANAGE;

#[tokio::test]
async fn cloud_usage_is_the_clouds_own_answer_in_the_wires_words() {
    let answer = asked(
        MembershipRole::Admin,
        MANAGES,
        Some(Ok(example())),
        json!({}),
    )
    .await;
    assert_eq!(
        answer["payload"],
        json!({
            "account": ACCOUNT,
            "tier": "free",
            "publishing": "allowed",
            "pages": {"used": 12, "limit": 10},
            "liveSeconds": {"used": 0, "limit": 72_000},
            "copiedBytes": {"used": 50_331_648, "limit": 262_144_000},
            "publishesToday": {"used": 3, "limit": 50},
            "liveBytes": 10_485_760,
            "pageBytes": 5_242_880,
            "readAt": 1_797_933_600_000_u64,
        })
    );
    for (paused, publishing) in [
        ("on", "allowed"),
        ("paused_for_account", "paused"),
        ("paused_for_everyone", "paused"),
    ] {
        let mut body = example();
        body["features"]["publishing"] = json!(paused);
        let answer = asked(MembershipRole::Admin, MANAGES, Some(Ok(body)), json!({})).await;
        assert_eq!(answer["payload"]["publishing"], publishing);
    }
    for plan in ["free", "pro", "max", "custom"] {
        let mut body = example();
        body["plan"] = json!(plan);
        let answer = asked(MembershipRole::Admin, MANAGES, Some(Ok(body)), json!({})).await;
        assert_eq!(answer["payload"]["tier"], plan);
    }
}

#[tokio::test]
async fn cloud_usage_says_why_it_has_no_numbers() {
    let mut beyond = example();
    beyond["used"]["copyBytes"]["used"] = json!(1_u64 << 53);
    let admin = MembershipRole::Admin;
    for (answer, params, code) in [
        (
            Some(Ok(example())),
            json!({"account": ACCOUNT}),
            "invalid_request",
        ),
        (Some(Ok(example())), Value::Null, "invalid_request"),
        (None, json!({}), "nessa_cloud_not_configured"),
        (
            Some(Err(UsageRefusal::VaultLocked)),
            json!({}),
            "vault_locked",
        ),
        (
            Some(Err(UsageRefusal::NotConnected)),
            json!({}),
            "nessa_cloud_not_connected",
        ),
        (
            Some(Err(UsageRefusal::Unavailable)),
            json!({}),
            "nessa_cloud_upstream_unavailable",
        ),
        (
            Some(Ok(beyond)),
            json!({}),
            "nessa_cloud_upstream_unavailable",
        ),
    ] {
        let refused = asked(admin, MANAGES, answer, params).await;
        assert_eq!(refused["error"]["code"], code);
    }
}

#[tokio::test]
async fn cloud_usage_needs_an_admin_who_manages_credentials() {
    for (role, grants) in [
        (MembershipRole::Member, MANAGES),
        (MembershipRole::Admin, &["machines.read", "agents.read"][..]),
    ] {
        let refused = asked(role, grants, Some(Ok(example())), json!("params")).await;
        assert_eq!(refused["error"]["code"], "forbidden");
    }
}
