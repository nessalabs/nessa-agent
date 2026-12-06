use nessa_placement::application::contract_tests::placement_contract;
use nessa_placement::infrastructure::MemoryPlacement;

#[tokio::test]
async fn the_memory_store_keeps_the_placement_contract() {
    let placement = MemoryPlacement::new(64);
    placement_contract(&placement, &placement).await;
}
