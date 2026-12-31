#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

use std::{env, io, path::PathBuf, process::ExitCode};

use nessa_messages::{Library, Missing};
use nessa_messages_apple::{OnThisMac, ThroughMessages, OSASCRIPT, WAITS_FOR_A_YES};

#[cfg(target_os = "macos")]
mod mac;

const MAY_READ: &str = "--may-read";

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
    if env::args_os().nth(1).is_some_and(|asked| asked == MAY_READ) {
        return match library.missing() {
            Ok(missing) if missing != Some(Missing::FullDiskAccess) => ExitCode::SUCCESS,
            _ => ExitCode::FAILURE,
        };
    }
    #[cfg(target_os = "macos")]
    if let Err(why) = mac::asked_by_nessa() {
        eprintln!("{why}");
        return ExitCode::FAILURE;
    }
    let sender = ThroughMessages::new(OSASCRIPT.into(), library.clone(), WAITS_FOR_A_YES);
    match nessa_messages_helper::answer(&library, &sender, io::stdin(), io::stdout()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
