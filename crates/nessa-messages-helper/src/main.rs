#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

use std::process::ExitCode;

use nessa_messages_helper::{run_if_asked, Asker};

fn is_beside(Asker { own, asker, .. }: Asker<'_>) -> bool {
    cfg!(not(target_os = "macos")) || own.with_file_name("nessa") == asker
}

fn main() -> ExitCode {
    run_if_asked(is_beside).unwrap_or(ExitCode::FAILURE)
}
