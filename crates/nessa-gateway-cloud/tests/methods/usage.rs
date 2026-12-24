use nessa_cloud_contract::{Account, Plan};
use serde_json::{json, Value};

use super::front::{cloud_of, signed_in, Front};
use crate::nessa_cloud::seat::Seat;
use crate::nessa_cloud::usage::UsageRefusal;
use crate::nessa_cloud::usage_tests::{example, reader, ACCOUNT};
use crate::ConnectedCloud;

async fn asked(answer: Option<Result<Account, UsageRefusal>>, params: Value) -> Value {
    let cloud = match answer {
        Some(answer) => Some(ConnectedCloud {
            usage: reader(answer).await,
            ..cloud_of(&Seat::of(ACCOUNT).await)
        }),
        None => None,
    };
    let front = Front {
        cloud,
        ..Front::default()
    };
    front
        .answers(&signed_in("person"), "nessaCloud.usage", params)
        .await
}

#[tokio::test]
async fn cloud_usage_is_the_clouds_own_answer_in_the_wires_words() {
    let answer = asked(Some(Ok(example())), json!({})).await;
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
        let answer = asked(Some(Ok(account)), json!({})).await;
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
        let answer = asked(Some(Ok(account)), json!({})).await;
        assert_eq!(answer["payload"]["tier"], tier);
    }
}

#[tokio::test]
async fn cloud_usage_says_a_username_is_missing_only_when_the_cloud_does() {
    for needs_username in [true, false] {
        let mut account = example();
        account.username = None;
        account.needs_username = needs_username;
        let answer = asked(Some(Ok(account)), json!({})).await;
        assert_eq!(answer["payload"]["needsUsername"], needs_username);
        assert!(answer["payload"].get("username").is_none());
    }
}

#[tokio::test]
async fn cloud_usage_says_why_it_has_no_numbers() {
    let mut beyond = example();
    beyond.used.stored_bytes = 1 << 53;
    for (answer, params, code) in [
        (
            Some(Ok(example())),
            json!({"account": ACCOUNT}),
            "invalid_request",
        ),
        (Some(Ok(example())), json!([]), "invalid_request"),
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
        let refused = asked(answer, params).await;
        assert_eq!(refused["error"]["code"], code);
    }
}
