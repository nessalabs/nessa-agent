use std::process::ExitCode;

#[cfg(target_os = "macos")]
mod native;
#[cfg(target_os = "macos")]
mod page;

#[cfg(target_os = "macos")]
fn main() -> ExitCode {
    match native::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!("dictation_close_acceptance: FAIL: {reason}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn main() -> ExitCode {
    eprintln!("dictation_close_acceptance: NOT RUN: requires native macOS WKWebView");
    ExitCode::SUCCESS
}
