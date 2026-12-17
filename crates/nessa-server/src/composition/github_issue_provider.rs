//! `nessa issue-provider github`: the built-in GitHub issue provider (#2283)
//! composed from its data directory and served on stdio, or signed in or out.
//!
//! ```text
//! NESSA_PROVIDER_DATA ──▶ KeychainSignIns + IntentFiles
//! configured_app()    ──▶ GithubHttps ──▶ GraphGithub ──▶ GithubProvider ──▶ mcp::serve(stdin, stdout)
//! ```
//! Arrows are what each part is built from.
use std::path::PathBuf;
use std::sync::Arc;

use nessa_gateway::cli::entrypoint::IssueProviderCommand;
use nessa_gateway::github::application::GithubApi;
use nessa_gateway::github::infrastructure::GithubHttps;
use nessa_github_provider::application::provider::GithubProvider;
use nessa_github_provider::application::sign_in::{sign_in, SignInStore};
use nessa_github_provider::infrastructure::contract::Contract;
use nessa_github_provider::infrastructure::github::GraphGithub;
use nessa_github_provider::infrastructure::intent_files::IntentFiles;
use nessa_github_provider::infrastructure::mcp::{self, Stopped};
use nessa_github_provider::infrastructure::sign_in_store::KeychainSignIns;
use serde_json::json;
use tokio::io::{AsyncWriteExt, BufReader};

use crate::core::RunError;

/// The one entry of the provider's environment the gateway sets: its own
/// directory, made by the gateway before the provider starts.
const DATA: &str = "NESSA_PROVIDER_DATA";

fn failed(what: &str) -> RunError {
    RunError::Agent(format!("nessa issue-provider github: {what}"))
}

fn data_directory() -> Result<PathBuf, RunError> {
    let data = std::env::var_os(DATA)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or_else(|| failed("NESSA_PROVIDER_DATA must name an absolute directory"))?;
    if !data.is_dir() {
        return Err(failed("NESSA_PROVIDER_DATA is not a directory"));
    }
    Ok(data)
}

fn github() -> Result<Arc<dyn GithubApi>, RunError> {
    let app = super::github_app::configured_app()
        .ok_or_else(|| failed("the GitHub App NESSA_GITHUB_APP names is unusable"))?;
    let api = GithubHttps::new(app).ok_or_else(|| failed("no HTTPS client"))?;
    Ok(Arc::new(api))
}

pub(super) async fn execute(command: IssueProviderCommand) -> Result<(), RunError> {
    let data = data_directory()?;
    let api = github()?;
    let sign_ins: Arc<dyn SignInStore> = Arc::new(
        KeychainSignIns::new(&data)
            .map_err(|_| failed("the OS credential store is unavailable"))?,
    );
    match command {
        IssueProviderCommand::Serve => serve(data, api, sign_ins).await,
        IssueProviderCommand::SignIn => {
            let mut show =
                |authorization: &nessa_gateway::github::application::DeviceAuthorization| {
                    line(&json!({
                        "code": authorization.user_code,
                        "url": authorization.verification_uri,
                    }));
                };
            let account = sign_in(api.as_ref(), sign_ins.as_ref(), &mut show)
                .await
                .map_err(|end| failed(&format!("sign-in ended: {end:?}")))?;
            line(&json!({"signedIn": account.login}));
            Ok(())
        }
        IssueProviderCommand::SignOut => {
            sign_ins
                .delete()
                .map_err(|_| failed("the OS credential store refused"))?;
            line(&json!({"signedOut": true}));
            Ok(())
        }
    }
}

/// One JSON line on stdout: sign-in's only output, read by whoever started it.
fn line(value: &serde_json::Value) {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{value}");
    let _ = out.flush();
}

async fn serve(
    data: PathBuf,
    api: Arc<dyn GithubApi>,
    sign_ins: Arc<dyn SignInStore>,
) -> Result<(), RunError> {
    let intents = IntentFiles::new(data).map_err(|_| failed("the intent record is unreadable"))?;
    let contract = Contract::load().ok_or_else(|| failed("the built-in contract is invalid"))?;
    let provider =
        GithubProvider::new(Arc::new(GraphGithub::new(api, sign_ins)), Arc::new(intents));
    let mut output = tokio::io::stdout();
    let stopped = mcp::serve(
        &provider,
        &contract,
        BufReader::new(tokio::io::stdin()),
        &mut output,
    )
    .await;
    let _ = output.flush().await;
    match stopped {
        Stopped::Closed => Ok(()),
        Stopped::Refused => Err(failed("a message over the bound or not text")),
        Stopped::Output => Err(failed("stdout closed")),
    }
}
