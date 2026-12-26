use nessa_data::SqliteTenancy;
use nessa_deployment::application::contract_tests::{tenancy_contract, tenancy_replay};
use std::path::PathBuf;

fn private(directory: &tempfile::TempDir) -> PathBuf {
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    private.join("tenancy.sqlite3")
}

#[tokio::test]
async fn spec_tenancy_003_contract_sqlite() {
    let directory = tempfile::tempdir().unwrap();
    let path = private(&directory);
    let store = SqliteTenancy::open(&path).unwrap();
    let other = SqliteTenancy::open(&path).unwrap();
    tenancy_contract(&store, &other).await;
}

#[tokio::test]
async fn spec_tenancy_003_replay_sqlite() {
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

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_tenancy_003_racing_puts_sqlite() {
    use nessa_deployment::application::{
        OrgTenancy, Revision, TenancyApplied, TenancyState, TenancyStore,
    };
    let directory = tempfile::tempdir().unwrap();
    let path = private(&directory);
    let handles: Vec<_> = (0..4)
        .map(|_| std::sync::Arc::new(SqliteTenancy::open(&path).unwrap()))
        .collect();
    for round in 0..6u64 {
        let expected = (round > 0).then(|| Revision::new(round));
        let racers: Vec<_> = handles
            .iter()
            .map(|store| {
                let store = std::sync::Arc::clone(store);
                let next = OrgTenancy {
                    deployment: nessa_deployment::DeploymentId::new("local").unwrap(),
                    organization: "org-local".into(),
                    state: TenancyState::Serving,
                    placement_epoch: nessa_deployment::Epoch::new(1 + round).unwrap(),
                    revision: Revision::new(1),
                };
                tokio::spawn(async move { store.put(expected, next).await.unwrap() })
            })
            .collect();
        let mut committed = 0;
        for racer in racers {
            match racer.await.unwrap() {
                TenancyApplied::Committed(revision) => {
                    assert_eq!(revision.get(), round + 1);
                    committed += 1;
                }
                applied => assert_eq!(applied, TenancyApplied::Conflict),
            }
        }
        assert_eq!(committed, 1, "round {round}");
    }
}
