mod gate;
#[cfg(unix)]
mod infrastructure;

pub use nessa_protocol::sandbox_runner_cli::TOKEN_HELPER_SUBCOMMAND;

pub fn native_home_name(agent: nessa_agent_launch::spec::LaunchAgent) -> String {
    agent.agent().name().to_owned()
}

pub use gate::{GateEffect, TurnGate};
#[cfg(unix)]
pub use infrastructure::{
    print_token, LocalTeamHosts, LocalTeamParts, LocalTerm, TOKEN_SOCKET_VARIABLE,
};

#[cfg(all(test, unix))]
#[path = "../../tests/local_team/supervised.rs"]
pub(crate) mod supervised_test;
