use super::*;
use crate::nessa_cloud::usage::UsageRefusal;
use crate::nessa_cloud::usage_tests::{example, reader, ACCOUNT};
use nessa_cloud_contract::{Account, Plan};

async fn asked(
    role: MembershipRole,
    grants: &[&str],
    answer: Option<Result<Account, UsageRefusal>>,
    params: Value,
) -> Value {
    let (state, authority) = fixture(role);
    *authority.snapshot.lock().unwrap() = snapshot_with(role, MembershipStatus::Active, grants);
    let session = authenticate(&state).await;
    let state = match answer {
        Some(answer) => state.with_nessa_cloud_usage(reader(answer).await),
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
            "username": ACCOUNT,
            "needsUsername": false,
            "tier": "free",
            "publishing": "allowed",
            "pages": {"used": 1, "limit": 3},
            "liveSeconds": {"used": 600, "limit": 360_000},
            "storedBytes": {"used": 5_000, "limit": 104_857_600},
            "publishesToday": {"used": 2, "limit": 20},
            "liveBytes": 26_214_400,
            "pageBytes": 20_971_520,
            "readAt": 1_798_016_400_000_u64,
        })
    );
    for (on, publishing) in [(true, "allowed"), (false, "paused")] {
        let mut account = example();
        account.on.publishing = on;
        let answer = asked(MembershipRole::Admin, MANAGES, Some(Ok(account)), json!({})).await;
        assert_eq!(answer["payload"]["publishing"], publishing);
    }
    for (plan, tier) in [
        (Plan::Free, "free"),
        (Plan::Pro, "pro"),
        (Plan::Max, "max"),
        (Plan::Custom, "custom"),
    ] {
        let mut account = example();
        account.plan = plan;
        let answer = asked(MembershipRole::Admin, MANAGES, Some(Ok(account)), json!({})).await;
        assert_eq!(answer["payload"]["tier"], tier);
    }
}

#[tokio::test]
async fn cloud_usage_says_a_username_is_missing_only_when_the_cloud_does() {
    for needs_username in [true, false] {
        let mut account = example();
        account.username = None;
        account.needs_username = needs_username;
        let answer = asked(MembershipRole::Admin, MANAGES, Some(Ok(account)), json!({})).await;
        assert_eq!(answer["payload"]["needsUsername"], needs_username);
        assert!(answer["payload"].get("username").is_none());
    }
}

#[tokio::test]
async fn cloud_usage_says_why_it_has_no_numbers() {
    let mut beyond = example();
    beyond.used.stored_bytes = 1 << 53;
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
