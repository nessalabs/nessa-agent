use std::sync::atomic::Ordering;
use std::sync::Arc;

use serde_json::{json, Value};

use super::front::{cloud_of, signed_in, Front};
use crate::nessa_cloud::seat::{Seat, GENERATION, NOW_MS};

async fn asks(front: &Front, method: &str) -> Value {
    front.answers(&signed_in("person"), method, json!({})).await
}

fn front_of(seat: &Seat) -> Front {
    Front {
        cloud: Some(cloud_of(seat)),
        ..Front::default()
    }
}

#[tokio::test]
async fn only_the_person_who_began_a_sign_in_sees_its_address() {
    let front = front_of(&Seat::of("maya").await);
    let begun = asks(&front, "nessaCloud.signIn").await;
    assert_eq!(begun["payload"]["state"], "connected");
    assert_eq!(begun["payload"]["signIn"]["state"], "waiting");
    assert!(begun["payload"]["signIn"]["url"].is_string());

    let colleague = signed_in("colleague");
    let seen = front.answers(&colleague, "nessaCloud.status", json!({}));
    let seen = seen.await;
    assert_eq!(seen["payload"]["signIn"]["state"], "waiting");
    assert!(seen["payload"]["signIn"].get("url").is_none());

    let cancelled = asks(&front, "nessaCloud.cancelSignIn").await;
    assert!(cancelled["payload"]["signIn"].is_null());
}

#[tokio::test]
async fn an_account_call_takes_no_params() {
    let front = front_of(&Seat::of("maya").await);
    for method in [
        "nessaCloud.status",
        "nessaCloud.signIn",
        "nessaCloud.cancelSignIn",
        "nessaCloud.disconnect",
        "nessaCloud.usage",
    ] {
        for params in [json!([]), json!({"extra": true})] {
            let refused = front.answers(&signed_in("person"), method, params).await;
            assert_eq!(refused["error"]["code"], "invalid_request");
        }
    }
}

#[tokio::test]
async fn a_call_that_waited_through_an_unlock_changes_nothing() {
    let seat = Seat::of("maya").await;
    let front = Arc::new(front_of(&seat));
    seat.kept.stops_at_load.store(1, Ordering::SeqCst);
    let holding = front.clone();
    let status = tokio::spawn(async move { asks(&holding, "nessaCloud.status").await });
    seat.kept.reached.notified().await;

    let recorded = seat.audit.events();
    let mut disconnect = Box::pin(asks(&front, "nessaCloud.disconnect"));
    for _ in 0..64 {
        assert!(futures_util::poll!(disconnect.as_mut()).is_pending());
        tokio::task::yield_now().await;
    }
    seat.access.unlocks(GENERATION + 1);
    seat.kept.goes_on.notify_one();
    status.await.unwrap();

    let refused = disconnect.await;
    assert_eq!(
        refused["error"],
        json!({"code": "vault_locked", "applied": "unknown"})
    );
    assert_eq!(seat.audit.events(), recorded);
    assert_eq!(seat.kept.person().as_deref(), Some("maya"));
}

#[tokio::test]
async fn spec_ndev_055_nessa_cloud_status_names_the_directory_listing_when_connected() {
    let seat = Seat::of("maya").await;
    let cloud = cloud_of(&seat);
    let directory = cloud.directory.clone();
    let front = Front {
        cloud: Some(cloud),
        ..Front::default()
    };
    assert_eq!(
        asks(&front, "nessaCloud.status").await["payload"]["directory"],
        json!({"state": "notListed", "reason": "pending"})
    );
    directory.reconcile().await;
    assert_eq!(
        asks(&front, "nessaCloud.status").await["payload"]["directory"],
        json!({"state": "listed", "listedAtMs": NOW_MS})
    );
}
