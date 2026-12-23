use super::*;
use serde_json::Value;

fn identity(world: &World) -> (Value, Value, Value) {
    let item: Value = serde_json::from_slice(&world.keychain.item().unwrap()).unwrap();
    (
        item["device"].clone(),
        item["signing"].clone(),
        item["sealing"].clone(),
    )
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_001_the_id_and_keys_stay_after_signing_out() {
    let mut world = World::new();
    world.sign_in(ANN).await.unwrap();
    let first = identity(&world);
    let row = world.service.devices_of(ANN)[0].clone();
    world.phone.sign_out().unwrap();
    world.phone.finish_signing_out().await.unwrap();
    world.restart();
    world.sign_in(ANN).await.unwrap();
    assert_eq!(identity(&world), first);
    let again = world.service.devices_of(ANN)[0].clone();
    assert_eq!(
        (again.device, again.signing, again.sealing),
        (row.device, row.signing, row.sealing)
    );
    assert_ne!(again.sign_in, row.sign_in);
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_001_an_unknown_item_starts_again() {
    let mut world = World::new();
    world.sign_in(ANN).await.unwrap();
    let item: Value = serde_json::from_slice(&world.keychain.item().unwrap()).unwrap();
    let mut others = vec![
        b"not json".to_vec(),
        br#"{"seed":"00","userId":"u"}"#.to_vec(),
    ];
    for (field, value) in [
        ("signing", Value::from("short")),
        ("device", Value::from("device_other")),
        ("more", Value::from(1)),
    ] {
        let mut other = item.clone();
        other[field] = value;
        others.push(serde_json::to_vec(&other).unwrap());
    }
    for other in others {
        world.keychain.put(&other);
        world.restart();
        assert_eq!(world.phone.account().unwrap(), CloudAccount::SignedOut);
        assert_eq!(world.keychain.item().unwrap(), other);
        assert_eq!(world.sign_in(BEN).await, Ok(signed_in(BEN)));
        world.restart();
        assert_eq!(world.phone.account().unwrap(), signed_in(BEN));
    }
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_001_a_locked_keychain_changes_nothing() {
    let mut world = World::new();
    world.sign_in(ANN).await.unwrap();
    let item = world.keychain.item();
    world.restart();
    world.keychain.is_locked.store(true, Ordering::SeqCst);
    let sent = world.sent();
    assert_eq!(world.phone.account(), Err(CloudFailure::Store));
    assert_eq!(world.phone.devices().await, Err(CloudFailure::Store));
    assert_eq!(world.phone.sign_out(), Err(CloudFailure::Store));
    assert_eq!(world.sign_in(BEN).await, Err(CloudFailure::Store));
    assert_eq!(world.sent(), sent);
    assert_eq!(world.keychain.item(), item);
    world.keychain.is_locked.store(false, Ordering::SeqCst);
    assert_eq!(world.phone.account().unwrap(), signed_in(ANN));
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_001_a_renewed_token_is_kept() {
    let mut world = World::new();
    world.sign_in(ANN).await.unwrap();
    let before = world.keychain.item().unwrap();
    tokio::time::advance(std::time::Duration::from_secs(31 * 24 * 60 * 60)).await;
    assert_eq!(world.phone.devices().await.unwrap().len(), 1);
    assert_ne!(world.keychain.item().unwrap(), before);
    world.restart();
    assert_eq!(world.phone.devices().await.unwrap().len(), 1);
    assert_eq!(world.phone.account().unwrap(), signed_in(ANN));
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_001_the_id_and_keys_are_kept_before_the_service_has_them() {
    let mut world = World::new();
    world.service.next(vec![Fault::LosesTheAnswer; 4]);
    assert_eq!(world.sign_in(ANN).await, Err(CloudFailure::Unreachable));
    let first = world.service.devices_of(ANN)[0].clone();
    world.restart();
    world.sign_in(ANN).await.unwrap();
    let rows = world.service.devices_of(ANN);
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (&rows[0].device, &rows[0].signing),
        (&first.device, &first.signing)
    );
    assert_ne!(rows[0].sign_in, first.sign_in);
}
