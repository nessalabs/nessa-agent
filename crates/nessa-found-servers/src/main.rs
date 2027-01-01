#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

use std::process::ExitCode;

fn main() -> ExitCode {
    nessa_found_servers::find_servers()
}
