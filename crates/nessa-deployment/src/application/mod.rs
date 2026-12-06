mod identity;
mod leadership;
mod lease;
mod registry;
mod route;
mod scheduler;
mod tenancy;

#[cfg(feature = "contract-tests")]
pub mod contract_tests;

pub use identity::{IdentityUnavailable, WorkloadCredentials, WorkloadIdentity};
pub use leadership::{Leadership, LeadershipEnd, Standing, Term};
pub use lease::{DeploymentLease, Held, LeaseError, LeaseGrant, DEFAULT_LEASE_TTL};
pub use registry::{
    Applied, ChangeNotify, RegistryError, RegistryScope, RegistryStore, Revision, StoredDocument,
};
pub use route::{admit, relay_target, Admission, LeaderRoute, Published, RelayTarget, Route};
pub use scheduler::{Job, Scheduler};
pub use tenancy::{
    decide, OrgTenancy, TenancyApplied, TenancyError, TenancyRefusal, TenancyState, TenancyStore,
    MAX_COUNTER,
};
