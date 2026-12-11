use super::{adds, private_namespace, recorded, service, write_override};
use nessa_agent_launch::protocol::TurnPrices;
use nessa_agent_launch::spec::EgressProvider;
use nessa_catalog::application::CatalogReader;
use nessa_catalog::infrastructure::{PriceFiles, StampRefused, TurnPriceStamps, HELD_PRICE_TABLES};
use nessa_model_egress::application::{PriceSource, PricesPending};
use serde_json::json;
use std::sync::Arc;

const BASELINE_MODEL: &str = "gpt-5.6-terra";

fn stamps(
    namespace: &std::path::Path,
    service: &nessa_catalog::application::CatalogService,
) -> TurnPriceStamps {
    let catalog: Arc<dyn CatalogReader> = Arc::new(service.catalog().clone());
    TurnPriceStamps::new(catalog, PriceFiles::in_namespace(namespace))
}

fn priced(table: &nessa_model_egress::domain::PriceTable, model: &str) -> bool {
    table.model(EgressProvider::Openai, model).is_some()
}

#[tokio::test]
async fn spec_catalog_008_egress_prices_follow_the_catalog() {
    let namespace = private_namespace();
    let service = service(namespace.path(), recorded());
    let stamps = stamps(namespace.path(), &service);
    write_override(namespace.path(), &adds("gpt-test-1"));
    service.refresh().unwrap();
    let turn = stamps.stamp(EgressProvider::Openai, "gpt-test-1").unwrap();
    assert_eq!(
        turn.digest,
        service.catalog().current().prices().digest().hex()
    );
    let standalone = PriceFiles::in_namespace(namespace.path());
    let table = standalone.for_turn(&turn).await.unwrap();
    assert!(priced(&table, "gpt-test-1"));
    write_override(namespace.path(), &json!({}));
    service.refresh().unwrap();
    assert_ne!(
        stamps
            .stamp(EgressProvider::Openai, BASELINE_MODEL)
            .unwrap(),
        turn
    );
    let again = PriceFiles::in_namespace(namespace.path())
        .for_turn(&turn)
        .await
        .unwrap();
    assert!(priced(&again, "gpt-test-1"));
}

#[tokio::test]
async fn spec_catalog_015_stamped_digest_kept() {
    let namespace = private_namespace();
    let service = service(namespace.path(), recorded());
    let stamps = stamps(namespace.path(), &service);
    let first = stamps
        .stamp(EgressProvider::Openai, BASELINE_MODEL)
        .unwrap();
    for index in 0..3 {
        write_override(namespace.path(), &adds(&format!("gpt-test-{index}")));
        service.refresh().unwrap();
        stamps
            .stamp(EgressProvider::Openai, BASELINE_MODEL)
            .unwrap();
    }
    let file = namespace
        .path()
        .join("catalog/prices")
        .join(format!("{}.json", first.digest));
    assert!(file.exists());
    assert!(PriceFiles::in_namespace(namespace.path())
        .for_turn(&first)
        .await
        .is_ok());
}

#[tokio::test]
async fn spec_catalog_008_a_turn_keeps_the_table_it_was_first_priced_with() {
    let namespace = private_namespace();
    let service = service(namespace.path(), recorded());
    let stamps = stamps(namespace.path(), &service);
    let turn = stamps
        .stamp(EgressProvider::Openai, BASELINE_MODEL)
        .unwrap();
    let egress = PriceFiles::in_namespace(namespace.path());
    let first = egress.for_turn(&turn).await.unwrap();
    std::fs::remove_file(
        namespace
            .path()
            .join("catalog/prices")
            .join(format!("{}.json", turn.digest)),
    )
    .unwrap();
    let later = egress.for_turn(&turn).await.unwrap();
    assert!(Arc::ptr_eq(&first, &later));
}

#[tokio::test]
async fn a_digest_with_no_readable_table_is_pending_never_unpriced() {
    let namespace = private_namespace();
    let service = service(namespace.path(), recorded());
    let turn = stamps(namespace.path(), &service)
        .stamp(EgressProvider::Openai, BASELINE_MODEL)
        .unwrap();
    let egress = PriceFiles::in_namespace(namespace.path());
    let unknown = TurnPrices {
        digest: "0".repeat(64),
    };
    assert_eq!(egress.for_turn(&unknown).await.err(), Some(PricesPending));
    let malformed = TurnPrices {
        digest: "not-a-digest".into(),
    };
    assert_eq!(egress.for_turn(&malformed).await.err(), Some(PricesPending));
    let path = namespace
        .path()
        .join("catalog/prices")
        .join(format!("{}.json", turn.digest));
    let mut bytes = std::fs::read(&path).unwrap();
    bytes.push(b' ');
    std::fs::write(&path, bytes).unwrap();
    assert_eq!(egress.for_turn(&turn).await.err(), Some(PricesPending));
}

#[tokio::test]
async fn the_egress_holds_a_bounded_number_of_tables() {
    let namespace = private_namespace();
    let service = service(namespace.path(), recorded());
    let stamps = stamps(namespace.path(), &service);
    let egress = PriceFiles::in_namespace(namespace.path());
    let mut turns = vec![stamps
        .stamp(EgressProvider::Openai, BASELINE_MODEL)
        .unwrap()];
    for index in 0..HELD_PRICE_TABLES {
        write_override(namespace.path(), &adds(&format!("gpt-held-{index}")));
        service.refresh().unwrap();
        turns.push(
            stamps
                .stamp(EgressProvider::Openai, BASELINE_MODEL)
                .unwrap(),
        );
    }
    for turn in &turns {
        egress.for_turn(turn).await.unwrap();
    }
    std::fs::remove_dir_all(namespace.path().join("catalog/prices")).unwrap();
    assert_eq!(egress.for_turn(&turns[0]).await.err(), Some(PricesPending));
    for turn in &turns[1..] {
        assert!(egress.for_turn(turn).await.is_ok());
    }
}

#[test]
fn spec_catalog_008_a_turn_on_a_model_the_current_table_does_not_price_is_never_stamped() {
    let namespace = private_namespace();
    let service = service(namespace.path(), recorded());
    let stamps = stamps(namespace.path(), &service);
    assert_eq!(
        stamps.stamp(EgressProvider::Openai, "gpt-test-1"),
        Err(StampRefused::ModelUnpriced)
    );
    assert_eq!(
        stamps.stamp(EgressProvider::Anthropic, BASELINE_MODEL),
        Err(StampRefused::ModelUnpriced)
    );
    assert!(!namespace.path().join("catalog/prices").exists());
    write_override(namespace.path(), &adds("gpt-test-1"));
    service.refresh().unwrap();
    assert!(stamps.stamp(EgressProvider::Openai, "gpt-test-1").is_ok());
    write_override(namespace.path(), &json!({}));
    service.refresh().unwrap();
    assert_eq!(
        stamps.stamp(EgressProvider::Openai, "gpt-test-1"),
        Err(StampRefused::ModelUnpriced)
    );
}
