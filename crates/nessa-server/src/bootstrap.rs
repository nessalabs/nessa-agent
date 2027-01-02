use crate::cli::entrypoint::{parse, Command};
use crate::composition::CompositionRoot;
#[cfg(target_os = "linux")]
use crate::core::process_memory::{before, NativeProcessMemory};
use crate::core::{ending, logging, Launch, RunError};
#[cfg(unix)]
use crate::{core::log_file, env::Environment};
use nessa_apis::read_apis;
use nessa_databases::read_database;
use nessa_databases_talk::PROGRAM_WORD;
use nessa_found_servers::find_servers;
use nessa_gateway_cloud::nessa_cloud::shared_docs::{move_app_content, MOVING_COMMAND};
use nessa_timer::clock;
use nessa_workflows_keel::{run_workflow_script, SCRIPT_COMMAND};
use std::future::Future;
use std::time::Duration;
use tokio::runtime::Runtime;

pub(crate) const BLOCKED_WORK_WAIT: Duration = Duration::from_secs(3);

pub fn run() -> std::process::ExitCode {
    logging::init();
    #[cfg(unix)]
    bound_log();
    #[cfg(target_os = "linux")]
    let status = match before(&NativeProcessMemory, run_protected) {
        Ok(status) => status,
        Err(reason) => {
            tracing::error!(%reason, "required process memory protections unavailable");
            std::process::ExitCode::FAILURE
        }
    };
    #[cfg(not(target_os = "linux"))]
    let status = run_protected();
    crate::composition::telemetry::flush_at_exit();
    status
}

fn run_protected() -> std::process::ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some(MOVING_COMMAND) => return move_app_content(),
        Some(PROGRAM_WORD) => return read_database(),
        Some(nessa_apis_talk::PROGRAM_WORD) => return read_apis(),
        Some(nessa_found_servers_talk::PROGRAM_WORD) => return find_servers(),
        Some(SCRIPT_COMMAND) => return run_workflow_script(),
        _ => {}
    }
    #[cfg(unix)]
    match crate::core::open_files::raise(&crate::core::open_files::ProcessLimits) {
        Some(files) => tracing::info!(files, "open-file limit"),
        None => tracing::warn!("could not read the open-file limit"),
    }
    let command = match parsed(&std::env::args().skip(1).collect::<Vec<_>>()) {
        Ok(command) => command,
        Err(failure) => {
            return ending::report(Err(failure), &Launch::Standalone);
        }
    };
    #[cfg(feature = "eval")]
    let _control = match crate::composition::eval_control(matches!(
        command,
        Command::Server(_)
            | Command::Enterprise(nessa_gateway_host::cli::entrypoint::EnterpriseCommand::Serve)
    )) {
        Ok(control) => control,
        Err(reason) => {
            tracing::error!(%reason, "eval control");
            return std::process::ExitCode::FAILURE;
        }
    };
    let launch = Launch::from_system(&command);
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            tracing::error!(%error, "failed to start async runtime");
            return std::process::ExitCode::FAILURE;
        }
    };

    run_to_end(
        runtime,
        CompositionRoot::run(command, &launch),
        &launch,
        BLOCKED_WORK_WAIT,
    )
}

fn run_to_end(
    runtime: Runtime,
    work: impl Future<Output = Result<(), RunError>>,
    launch: &Launch,
    blocked_work_wait: Duration,
) -> std::process::ExitCode {
    let status = ending::report(runtime.block_on(work), launch);
    if !finished_within(runtime, blocked_work_wait) {
        tracing::warn!("the wait for blocking work ran out before exit");
    }
    status
}

fn finished_within(runtime: Runtime, wait: Duration) -> bool {
    let began = clock::os::now();
    runtime.shutdown_timeout(wait);
    clock::os::now() - began < wait
}

fn parsed(arguments: &[String]) -> Result<Command, RunError> {
    parse(arguments).map_err(RunError::Usage)
}

#[cfg(unix)]
fn bound_log() {
    let Ok(Some(logs)) = Environment::log_directory_from_system() else {
        return;
    };
    if let Err(error) = log_file::bound(&logs.join(log_file::GATEWAY_LOG)) {
        tracing::warn!(%error, "could not keep the gateway log within its size bound");
    }
}

#[cfg(test)]
#[path = "../tests/core/bootstrap.rs"]
mod tests;
