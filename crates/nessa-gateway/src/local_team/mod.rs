mod gate;
#[cfg(unix)]
mod infrastructure;

pub const TOKEN_HELPER_SUBCOMMAND: &str = "token-helper";

pub fn native_home_name(agent: nessa_agent_launch::spec::LaunchAgent) -> String {
    agent.agent().name().to_owned()
}

pub use gate::{GateEffect, TurnGate};
#[cfg(unix)]
pub use infrastructure::{
    print_token, LocalTeamHosts, LocalTeamParts, LocalTerm, TOKEN_SOCKET_VARIABLE,
};
