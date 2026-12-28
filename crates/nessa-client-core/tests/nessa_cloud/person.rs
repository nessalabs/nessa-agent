use super::*;
use crate::nessa_cloud::CloudPerson;
use nessa_cloud_client::{contract::Account, stand_in::success};
use serde_json::Value;

const EXAMPLES: &str = include_str!("../../../nessa-cloud-contract/generated/examples.json");

fn account() -> Account {
    let examples: Value = serde_json::from_str(EXAMPLES).unwrap();
    serde_json::from_value(examples["accounts"][0]["answer"]["body"].clone()).unwrap()
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_009_the_person_is_told() {
    let world = World::new();
    assert_eq!(world.phone.person().await, Err(CloudFailure::SignedOut));
    world.sign_in(ANN).await.unwrap();
    let told = account();
    world.service.next([Fault::Says(success(&told))]);
    assert_eq!(
        world.phone.person().await,
        Ok(CloudPerson {
            name: Some("Ana Silva".to_owned()),
            email: Some("ana@example.com".to_owned()),
        })
    );
    let sent = world.service.sent();
    assert!(sent.last().unwrap().target.ends_with("/accounts/me"));
    world.service.next([Fault::Says(success(&Account {
        name: None,
        email: None,
        ..told
    }))]);
    assert_eq!(world.phone.person().await, Ok(CloudPerson::default()));
    let kept = String::from_utf8(world.keychain.item().unwrap()).unwrap();
    assert!(!kept.contains("Ana") && !kept.contains("example.com"));
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_009_a_person_of_another_account_is_refused() {
    let world = World::new();
    world.sign_in(BEN).await.unwrap();
    world.service.next([Fault::Says(success(&account()))]);
    assert_eq!(world.phone.person().await, Err(CloudFailure::InvalidAnswer));
}
