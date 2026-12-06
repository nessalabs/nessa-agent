mod gate;
#[cfg(unix)]
mod infrastructure;

pub const TOKEN_HELPER_SUBCOMMAND: &str = "token-helper";

pub fn native_home_name(agent: nessa_agent_launch::spec::LaunchAgent) -> &'static str {
    match agent {
        nessa_agent_launch::spec::LaunchAgent::Claude => "claude",
        nessa_agent_launch::spec::LaunchAgent::Codex => "codex",
    }
}

pub use gate::{GateEffect, TurnGate};
#[cfg(unix)]
pub use infrastructure::{
    print_token, LocalTeamHosts, LocalTeamParts, LocalTerm, TOKEN_SOCKET_VARIABLE,
};
