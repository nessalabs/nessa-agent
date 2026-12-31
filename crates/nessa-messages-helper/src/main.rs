#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

use std::{env, io, path::PathBuf, process::ExitCode};

use nessa_messages_apple::OnThisMac;

#[cfg(target_os = "macos")]
mod mac;

fn main() -> ExitCode {
    #[cfg(target_os = "macos")]
    if let Err(why) = mac::answer_for_itself() {
        eprintln!("{why}");
        return ExitCode::FAILURE;
    }
    let Some(home) = env::var_os("HOME").map(PathBuf::from) else {
        return ExitCode::FAILURE;
    };
    let library = OnThisMac::new(home);
    match nessa_messages_helper::answer(&library, io::stdin(), io::stdout()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
