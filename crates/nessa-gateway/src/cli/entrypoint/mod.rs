//! Parse the user-facing command contract before any network or storage effects.
mod arguments;
pub use arguments::{
    parse, CellCommand, Command, DeploymentCommand, IssueProviderCommand, LocalProvisioning,
    RelayOrg, ServerOptions, CELL_HELP, DEPLOYMENT_HELP, EGRESS_HELP, HELP,
};
