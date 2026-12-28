use super::{BootstrapRequest, PeopleStore, RegistryFile, SignInStore};
use crate::cedar::CedarPolicyEvaluator;
use nessa_auth::application::contract_tests::HostedStore;
use nessa_auth::domain::AudienceId;
use nessa_auth::{
    application::dto::CredentialGrantDto, application::dto::MembershipInputDto,
    application::dto::MembershipRoleDto, application::dto::MembershipStateDto,
    application::dto::OrganizationInputDto, application::dto::PrincipalInputDto,
    application::dto::PrincipalKindDto, application::dto::ResourceDto,
};
use std::sync::Arc;

const GATEWAY: &str = "contract-gateway";
const ORGANIZATION: &str = "contract-org";

pub struct FreshStore {
    pub store: Arc<SignInStore>,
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
    let file = Arc::new(
        RegistryFile::open(
            &root,
            "credentials.v1.json",
            Arc::new(CedarPolicyEvaluator::new().expect("the checked-in policies")),
        )
        .expect("an empty registry"),
    );
    let store = SignInStore::new(Arc::clone(&file));
    store.bootstrap(owner()).expect("a bootstrapped registry");
    let people = Arc::new(PeopleStore::new(file));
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
    pub fn lead(&self, epoch: u64) -> Arc<RegistryFile> {
        let root = self.directory.path().join("auth");
        if !root.exists() {
            nessa_local_storage::create_directory(&root).expect("a private directory");
        }
        let file = Arc::new(
            RegistryFile::open_shared(
                root,
                self.registry.clone(),
                nessa_deployment::Epoch::new(epoch).expect("a leader's epoch"),
                super::LocalStoreConfig::default(),
                Arc::new(CedarPolicyEvaluator::new().expect("the checked-in policies")),
            )
            .expect("the registry opens for the newest leader"),
        );
        if !file.is_initialized() {
            SignInStore::new(Arc::clone(&file))
                .bootstrap(owner())
                .expect("a bootstrapped registry");
        }
        file
    }
}

pub fn shared_stores() -> SharedStores {
    SharedStores {
        registry: Arc::new(nessa_deployment::infrastructure::MemoryRegistry::new()),
        directory: tempfile::tempdir().expect("a temporary directory"),
    }
}
