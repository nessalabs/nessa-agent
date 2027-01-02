mod administration;
mod audit;
mod identity;
mod leadership;
mod lease;
mod registry;
mod route;
mod scheduler;
mod tenancy;

#[cfg(feature = "contract-tests")]
pub mod contract_tests;

pub use administration::{
    AdminError, DeploymentAdministration, Recreated, RestoreSource, SchemaVersion,
};
pub use audit::{
    AuditEvent, AuditSink, Initiator, DEPLOYMENT_BOAT_KEY_SET, DEPLOYMENT_RECREATED,
    DEPLOYMENT_RESTORED, DEPLOYMENT_SANDBOXES_DESTROYED, DEPLOYMENT_SANDBOX_CA_IMPORTED,
};
pub use identity::{IdentityUnavailable, WorkloadCredentials, WorkloadIdentity};
pub use leadership::{Leadership, LeadershipEnd, LeaseExpiry, Standing, Term};
pub use lease::{DeploymentLease, Held, LeaseError, LeaseGrant, DEFAULT_LEASE_TTL};
pub use registry::{
    Applied, ChangeNotify, RegistryError, RegistryScope, RegistryStore, Revision, StoredDocument,
};
pub use route::{admit, relay_target, Admission, LeaderRoute, Published, RelayTarget, Route};
pub use scheduler::{each_run, Job, MakeJob, Scheduler};
pub use tenancy::{
    decide, OrgTenancy, TenancyApplied, TenancyError, TenancyRefusal, TenancyState, TenancyStore,
    MAX_COUNTER,
};
