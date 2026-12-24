#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

fn main() -> std::process::ExitCode {
    nessa_workflows::infrastructure::run_workflow_script()
}
