//! Runtime configuration — sole gateway for process env and stage policy.
//!
//! Nothing else in the crate reads `std::env` or `env!` for config. Stage drives
//! runtime behavior. Serving requires the local auth registry in every stage;
//! Tests inject config via `MockEnv` instead of mutating the real environment.
//!
//! The listen port comes from the stage unless `NESSA_PORT` names one; the
//! stage → port table lives in `protocol/defaults/gateway-ports.json` and is
//! read by [`stage_port`].
//!
//! ```text
//! NESSA_STAGE / NESSA_HOST / NESSA_PORT
//!        │
//!        ▼
//!   Environment::load(source)
//!        │
//!        ├──► composition (bind addr, stage log)
//!        └──► app::AppState (stage, version, uptime)
//! ```

mod cell;
mod config;
mod environment;
mod error;
mod hosted_identity;
mod source;
mod stage;
mod stage_port;

pub use cell::{inherited_from_system, CellSettings, CellStore, CellTenancy, CELL_SETTINGS};
pub use config::key::{DEPLOYMENT_ID, HOST, PORT, PUBLIC_ORIGIN, SOCKET_DIR, STAGE};
pub use environment::{
    home_folder_from_system, BlobSettings, BoatCompute, DeploymentDatabase, Ec2Compute,
    Ec2Endpoint, Environment, FakeAwsKeys, HostedSandboxes, SandboxCompute, SandboxProviderConfig,
    SandboxTimingConfig, SharedDeployment,
};
pub use error::EnvironmentError;
pub use hosted_identity::{
    CognitoPool, HostedIdentity, HostedMembership, WorkosDirectorySettings, COGNITO_ROLE_CLAIM,
};
/// This build's release version: the one `src-tauri/tauri.conf.json` names
/// and the updater carries (`build.rs`), so a gateway and the app built
/// beside it report the same.
pub const VERSION: &str = env!("NESSA_BUILD_VERSION");
pub use source::MockEnv;
pub use stage::Stage;
pub use stage_port::stage_port;

mod backend;
pub use backend::UptimeBackend;

mod paths;
pub use paths::{
    egress_ledger, egress_listen, egress_report_accounts, gateway_lock, gateway_socket,
    host_data_root, host_install_root, listen_record, GATEWAY_SOCKET,
};
mod namespace_lock;
pub use namespace_lock::{
    epoch_file, forget_incarnation, incarnation_file, read_local_term, write_fresh_incarnation,
    LocalLease, MissingNamespace, NamespaceLock, NamespaceLockError,
};
