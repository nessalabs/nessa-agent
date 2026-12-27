use super::{BootstrapRequest, LocalCredentialStore, PeopleStore};
use crate::cedar::CedarPolicyEvaluator;
use nessa_auth::application::contract_tests::HostedStore;
use nessa_auth::application::dto::{
    CredentialGrantDto, MembershipInputDto, MembershipRoleDto, MembershipStateDto,
    OrganizationInputDto, PrincipalInputDto, PrincipalKindDto, ResourceDto,
};
use nessa_auth::domain::AudienceId;
use std::sync::Arc;

const GATEWAY: &str = "contract-gateway";
const ORGANIZATION: &str = "contract-org";

pub struct FreshStore {
    pub store: Arc<LocalCredentialStore>,
    pub people: Arc<PeopleStore>,
    _directory: tempfile::TempDir,
}

impl FreshStore {
    pub fn hosted(&self) -> HostedStore {
        HostedStore {
            members: self.people.clone(),
            access: self.store.clone(),
            people: self.people.clone(),
            names: self.people.clone(),
            audience: AudienceId::new(GATEWAY).expect("a valid audience"),
        }
    }
}

pub fn fresh_store() -> FreshStore {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let root = directory.path().join("auth");
    nessa_local_storage::create_directory(&root).expect("a private directory");
    let store = LocalCredentialStore::open(
        &root,
        "credentials.v1.json",
        Arc::new(CedarPolicyEvaluator::new().expect("the checked-in policies")),
    )
    .expect("an empty registry");
    store.bootstrap(owner()).expect("a bootstrapped registry");
    let people = Arc::new(PeopleStore::new(Arc::clone(store.file())));
    FreshStore {
        store: Arc::new(store),
        people,
        _directory: directory,
    }
}

fn owner() -> BootstrapRequest {
    BootstrapRequest {
        gateway_id: GATEWAY.into(),
        organization: OrganizationInputDto {
            id: ORGANIZATION.into(),
        },
        principal: PrincipalInputDto {
            id: "contract-owner".into(),
            kind: PrincipalKindDto::Human,
            display_name: Some("Owner".into()),
        },
        membership: MembershipInputDto {
            id: "contract-owner-membership".into(),
            principal_id: "contract-owner".into(),
            organization_id: ORGANIZATION.into(),
            role: MembershipRoleDto::Admin,
            state: MembershipStateDto::Active,
        },
        credential_id: "contract-owner-credential".into(),
        issued_at: 100,
        expires_at: None,
        grants: vec![CredentialGrantDto {
            action: "organization.manage".into(),
            resource: ResourceDto {
                organization_id: ORGANIZATION.into(),
                id: GATEWAY.into(),
            },
        }],
    }
}

pub struct SharedStores {
    registry: Arc<nessa_deployment::infrastructure::MemoryRegistry>,
    directory: tempfile::TempDir,
}

impl SharedStores {
    pub fn lead(&self, epoch: u64) -> Arc<LocalCredentialStore> {
        let root = self.directory.path().join("auth");
        if !root.exists() {
            nessa_local_storage::create_directory(&root).expect("a private directory");
        }
        let store = LocalCredentialStore::open_shared(
            root,
            self.registry.clone(),
            nessa_deployment::Epoch::new(epoch).expect("a leader's epoch"),
            super::LocalStoreConfig::default(),
            Arc::new(CedarPolicyEvaluator::new().expect("the checked-in policies")),
        )
        .expect("the registry opens for the newest leader");
        if !store.is_initialized() {
            store.bootstrap(owner()).expect("a bootstrapped registry");
        }
        Arc::new(store)
    }
}

pub fn shared_stores() -> SharedStores {
    SharedStores {
        registry: Arc::new(nessa_deployment::infrastructure::MemoryRegistry::new()),
        directory: tempfile::tempdir().expect("a temporary directory"),
    }
}
