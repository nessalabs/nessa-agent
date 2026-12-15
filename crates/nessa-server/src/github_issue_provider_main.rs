#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

fn main() -> std::process::ExitCode {
    #[cfg(unix)]
    if nessa_server::composition::run_github_issue_provider().is_ok() {
        return std::process::ExitCode::SUCCESS;
    }
    std::process::ExitCode::FAILURE
}
