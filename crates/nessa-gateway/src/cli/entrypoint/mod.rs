//! Parse the user-facing command contract before any network or storage effects.
mod arguments;
pub mod host;
pub use arguments::{
    parse, CellCommand, Command, DeploymentCommand, EnterpriseCommand, EnterpriseFoundOptions,
    EnterpriseInviteOptions, EnterpriseRegisterOrgOptions, IssueProviderCommand, LocalProvisioning,
    RelayOrg, ServerOptions, CELL_HELP, DEPLOYMENT_HELP, EGRESS_HELP, ENTERPRISE_HELP, HELP,
};
