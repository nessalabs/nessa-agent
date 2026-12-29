use nessa_account_key::application::RecoveryCodes;
use nessa_account_key::domain::CodeHalves;
use nessa_auth::domain::{AudienceId, OrganizationId, Resource, ResourceId};
use nessa_auth_adapters::cedar::CedarPolicyEvaluator;
use nessa_auth_adapters::local::SignInStore;
use nessa_contract_machines::methods::VaultCreate;
use nessa_gateway_frame::testing::{ask, owner_on, person, StandInConnection};
use nessa_gateway_frame::{ConnectionIds, OnConnection};
use serde_json::json;

use super::super::cloud_area::Cloud;
use super::super::nessa_cloud;
use super::*;

const PASSPHRASE: &str = "a long disposable test passphrase";

#[tokio::test]
async fn opening_the_vault_lends_it_to_the_account_keys() {
    let root = tempfile::tempdir().unwrap();
    let namespace = root.path().join("namespace");
    nessa_local_storage::create_directory(&namespace.join("auth")).unwrap();
    let kept = compose_with(&namespace, Arc::new(NoDeviceKeys));
    let vault = kept.vault.clone();
    let policy = Arc::new(CedarPolicyEvaluator::new().unwrap());
    let access = nessa_auth_adapters::local::RegistryFile::open(
        namespace.join("auth"),
        "credentials.json",
        policy.clone(),
    )
    .map(|file| SignInStore::new(std::sync::Arc::new(file)));
    let organization = OrganizationId::new("acme").unwrap();
    let tasks = nessa_deployment::infrastructure::TermTasks::new();
    let cloud = nessa_cloud::compose(nessa_cloud::Inputs {
        namespace: &namespace,
        vault: vault.clone(),
        audience: AudienceId::new("gateway").unwrap(),
        gateway_resource: Resource::new(organization, ResourceId::new("gateway").unwrap()),
        access: Arc::new(access.unwrap()),
        policy,
        native: None,
        linking: nessa_device_pairing::application::LinkingSwitch::new(false),
        copies_store: None,
        scheduler: &tasks,
    })
    .unwrap();
    let account_key = cloud.account_key.parts.clone();

    let reads_the_vault = Cloud {
        webhooks: Some(cloud.webhooks.clone()),
        account_key: Some(account_key.clone()),
        ..Cloud::default()
    };
    let area = area(kept, None, reads_the_vault.vault_opened());
    let connection = StandInConnection::with_room_for(1, &ConnectionIds::default());
    let _window = area.opened(connection.opened("ada", "acme"));
    let ada = owner_on(&connection, person("ada", "acme"));
    let typed = json!({ "passphrase": PASSPHRASE });
    ask::<VaultCreate>(&*area, &ada, typed).await.unwrap();

    let generation = vault.unlocked_generation().unwrap();
    let halves = CodeHalves {
        sealing: [7; 32],
        approver: [8; 32],
    };
    let taken = account_key.codes.take(generation, &halves).await;
    assert_eq!(taken, Ok(true), "only a lent vault takes a code");
}
