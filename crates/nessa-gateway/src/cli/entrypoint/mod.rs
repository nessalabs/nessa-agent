//! Parse the user-facing command contract before any network or storage effects.
mod arguments;
pub use arguments::{
    parse, Command, DeploymentCommand, LocalProvisioning, RelayOrg, ServerOptions, DEPLOYMENT_HELP,
    EGRESS_HELP, HELP,
};
