// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]
use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments = std::env::args_os().skip(1).collect::<Vec<_>>();
    ExitCode::from(nessa_server::composition::run_restore_planner(
        &arguments,
        &mut std::io::stdout(),
    ))
}
