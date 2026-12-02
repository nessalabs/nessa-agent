use std::process::ExitCode;

#[cfg(target_os = "macos")]
mod gate;
#[cfg(target_os = "macos")]
mod native;
#[cfg(target_os = "macos")]
mod navigation;

#[cfg(target_os = "macos")]
fn main() -> ExitCode {
    match native::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!("packaged_dictation_close: FAIL: {reason}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn main() -> ExitCode {
    eprintln!("packaged_dictation_close: NOT RUN: requires macOS Tauri/Wry");
    ExitCode::SUCCESS
}
