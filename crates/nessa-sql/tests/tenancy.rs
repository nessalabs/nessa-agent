use nessa_deployment::application::contract_tests::{tenancy_contract, tenancy_replay};
use nessa_sql::SqliteTenancy;
use std::path::PathBuf;

fn private(directory: &tempfile::TempDir) -> PathBuf {
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    private.join("tenancy.sqlite3")
}

#[tokio::test]
async fn the_sqlite_tenancy_keeps_the_contract() {
    let directory = tempfile::tempdir().unwrap();
    let path = private(&directory);
    let store = SqliteTenancy::open(&path).unwrap();
    let other = SqliteTenancy::open(&path).unwrap();
    tenancy_contract(&store, &other).await;
}

#[tokio::test]
async fn the_sqlite_tenancy_agrees_with_the_rule_on_random_puts() {
    for seed in [5, 11, 23] {
        let directory = tempfile::tempdir().unwrap();
        let path = private(&directory);
        let store = SqliteTenancy::open(&path).unwrap();
        let other = SqliteTenancy::open(&path).unwrap();
        tenancy_replay(&store, &other, seed, 150).await;
    }
}

#[tokio::test]
async fn a_reopened_file_keeps_its_rows() {
    use nessa_deployment::application::{OrgTenancy, Revision, TenancyState, TenancyStore};
    let directory = tempfile::tempdir().unwrap();
    let path = private(&directory);
    let row = OrgTenancy {
        deployment: nessa_deployment::DeploymentId::new("local").unwrap(),
        organization: "org-local".into(),
        state: TenancyState::Serving,
        placement_epoch: nessa_deployment::Epoch::FIRST,
        revision: Revision::new(1),
    };
    SqliteTenancy::open(&path)
        .unwrap()
        .put(None, row.clone())
        .await
        .unwrap();
    assert_eq!(
        SqliteTenancy::open(&path).unwrap().list().await.unwrap(),
        vec![row]
    );
}
