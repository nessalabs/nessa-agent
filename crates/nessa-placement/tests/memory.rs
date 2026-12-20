use futures_util::StreamExt;
use nessa_deployment_core::{CellId, SlotId};
use nessa_placement::application::contract_tests::{placement_contract, CONTRACT_DOMAIN};
use nessa_placement::application::{PlacementFeed, PlacementStore};
use nessa_placement::infrastructure::wire::WireSnapshot;
use nessa_placement::infrastructure::MemoryPlacement;
use nessa_placement::{apply, HostName, PlacementSnapshot, RouteAddress};
use std::time::Duration;

fn placement(buffer: usize) -> MemoryPlacement {
    MemoryPlacement::new(buffer, HostName::new(CONTRACT_DOMAIN).unwrap())
}

#[tokio::test]
async fn the_memory_store_keeps_the_placement_contract() {
    for buffer in [1, 4, 64] {
        let placement = placement(buffer);
        let last = placement_contract(&placement, &placement).await;
        assert_eq!(
            PlacementSnapshot::try_from(&WireSnapshot::from(&last)).unwrap(),
            last,
            "what the authority holds survives the wire"
        );
    }
}

#[tokio::test]
async fn a_subscriber_that_fell_behind_is_given_the_current_state() {
    let placement = placement(2);
    let mut watched = placement.watch();
    let early = CellId::new("us1").unwrap();
    let first = RouteAddress::new("10.1.0.1:7443").unwrap();
    placement
        .replica(&early, &SlotId::new("a").unwrap(), &first, None)
        .await
        .unwrap();
    let cell = CellId::new("eu1").unwrap();
    let mut epoch = None;
    for index in 0..40u8 {
        let slot = SlotId::new(format!("r{index}")).unwrap();
        let address = RouteAddress::new(format!("10.0.0.{index}:7443")).unwrap();
        epoch = Some(
            placement
                .replica(&cell, &slot, &address, epoch)
                .await
                .unwrap(),
        );
    }
    let last = placement.snapshot().await.unwrap();
    assert_eq!(last.cells.len(), 2);
    let mut cache = PlacementSnapshot::default();
    while cache != last {
        let next = tokio::time::timeout(Duration::from_secs(10), watched.next())
            .await
            .unwrap()
            .unwrap();
        apply(&mut cache, next);
    }
}
