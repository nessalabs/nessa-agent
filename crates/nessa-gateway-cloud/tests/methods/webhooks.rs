use std::sync::atomic::Ordering;

use serde_json::{json, Value};

use super::front::{signed_in, Front};
use crate::nessa_cloud::webhooks::domain::MAX_UNFINISHED_CHANGES;
use crate::nessa_cloud::webhooks_tests::world::{World, CHAT_A};
use crate::ChatClosed;

fn front_of(world: &World) -> Front {
    Front {
        webhooks: Some(world.starts().hooks),
        ..Front::default()
    }
}

async fn asks(front: &Front, method: &str, params: Value) -> Value {
    front.answers(&signed_in("person"), method, params).await
}

fn a_hook() -> Value {
    json!({"label": "Pull requests", "provider": "stripe", "conversationId": CHAT_A})
}

#[tokio::test(start_paused = true)]
async fn a_hook_is_made_given_its_secret_listed_and_removed() {
    let world = World::new();
    let front = front_of(&world);
    let made = asks(&front, "nessaCloudHooks.create", a_hook()).await["payload"].take();
    assert_eq!(made["hook"]["conversationId"], CHAT_A);
    assert_eq!(made["hook"]["needsSigningSecret"], true);
    assert!(made.get("signingSecret").is_none());
    let hook = &made["hook"]["hookId"];

    let given = json!({"hookId": hook, "signingSecret": "whsec_made-by-the-sender"});
    let given = asks(&front, "nessaCloudHooks.setSigningSecret", given).await;
    assert_eq!(given["payload"]["hooks"][0]["needsSigningSecret"], false);
    let listed = asks(&front, "nessaCloudHooks.list", json!({})).await;
    assert_eq!(listed["payload"]["hooks"][0]["hookId"], *hook);
    let gone = asks(&front, "nessaCloudHooks.revoke", json!({"hookId": hook})).await;
    assert_eq!(gone["payload"]["hooks"], json!([]));
    let audit = world.audit.told.lock().unwrap();
    assert!(!format!("{audit:?}").contains("whsec_"));
}

#[tokio::test(start_paused = true)]
async fn a_chat_the_person_may_not_act_in_gets_no_hook() {
    let world = World::new();
    for (closed, code) in [
        (ChatClosed::Forbidden, "conversation_forbidden"),
        (ChatClosed::NotFound, "conversation_not_found"),
        (ChatClosed::NotConfigured, "nessa_cloud_not_configured"),
        (ChatClosed::Unavailable, "nessa_cloud_storage_unavailable"),
    ] {
        let front = Front {
            chat: Err(closed),
            ..front_of(&world)
        };
        let refused = asks(&front, "nessaCloudHooks.create", a_hook()).await;
        assert_eq!(refused["error"], json!({"code": code, "applied": "no"}));
    }
    assert!(world.vault.saved().hooks.is_empty());
    assert!(world.cloud.state().names.is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_hook_that_could_not_be_saved_may_have_been_made() {
    let world = World::new();
    let front = front_of(&world);
    world.vault.is_full.store(true, Ordering::SeqCst);
    let refused = asks(&front, "nessaCloudHooks.create", a_hook()).await;
    assert_eq!(
        refused["error"],
        json!({"code": "nessa_cloud_storage_unavailable", "applied": "unknown"})
    );
}

#[tokio::test(start_paused = true)]
async fn a_hook_whose_address_cannot_be_used_was_made_all_the_same() {
    let world = World::new();
    let front = front_of(&world);
    world.cloud.state().makes_bad_urls = true;
    let refused = asks(&front, "nessaCloudHooks.create", a_hook()).await;
    assert_eq!(world.cloud.state().names.len(), 1);
    assert_eq!(
        refused["error"],
        json!({"code": "nessa_cloud_upstream_unavailable", "applied": "unknown"})
    );
}

#[tokio::test(start_paused = true)]
async fn what_is_not_there_is_refused_by_its_own_name() {
    let world = World::new();
    let front = front_of(&world);
    let nowhere = "hook_00000000000000000000000000000009";
    for (method, params, code) in [
        ("revoke", json!({"hookId": nowhere}), "hook_not_found"),
        (
            "setSigningSecret",
            json!({"hookId": nowhere, "signingSecret": "whsec_a-secret-of-theirs"}),
            "hook_not_found",
        ),
        (
            "dismissDeadLetter",
            json!({"id": nowhere}),
            "dead_letter_not_found",
        ),
    ] {
        let method = format!("nessaCloudHooks.{method}");
        let refused = asks(&front, &method, params).await;
        assert_eq!(
            refused["error"],
            json!({"code": code, "applied": "unknown"})
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_hook_is_not_removed_while_too_many_removals_wait() {
    let world = World::new();
    let front = front_of(&world);
    let mut hooks = Vec::new();
    for _ in 0..=MAX_UNFINISHED_CHANGES {
        let made = asks(&front, "nessaCloudHooks.create", a_hook()).await;
        hooks.push(made["payload"]["hook"]["hookId"].clone());
    }
    world.cloud.state().is_away = true;
    let mut told = Vec::new();
    for hook in hooks {
        let removed = asks(&front, "nessaCloudHooks.revoke", json!({"hookId": hook})).await;
        told.push(removed["error"]["code"].clone());
    }
    assert_eq!(told.pop().unwrap(), "hook_limit_reached");
    assert!(!told.contains(&json!("hook_limit_reached")));
}

#[tokio::test]
async fn a_gateway_without_webhooks_says_so() {
    for method in ["nessaCloudHooks.list", "nessaCloudHooks.deadLetters"] {
        let refused = asks(&Front::default(), method, json!({})).await;
        assert_eq!(refused["error"]["code"], "nessa_cloud_not_configured");
    }
}
