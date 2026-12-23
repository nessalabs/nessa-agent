use std::path::PathBuf;
use std::sync::Arc;

use nessa_gateway::cli::entrypoint::IssueProviderCommand;
use nessa_gateway::github::application::GithubApi;
use nessa_github_https::GithubHttps;
use nessa_github_provider::application::provider::GithubProvider;
use nessa_github_provider::application::sign_in::{sign_in, SignInStore};
use nessa_github_provider::infrastructure::contract::Contract;
use nessa_github_provider::infrastructure::github::GraphGithub;
use nessa_github_provider::infrastructure::handed_sign_in::{
    HandedSignIn, HANDED_ACCOUNT, HANDED_LOGIN, HANDED_TOKEN,
};
use nessa_github_provider::infrastructure::intent_files::IntentFiles;
use nessa_github_provider::infrastructure::lineage_files::LineageFiles;
use nessa_github_provider::infrastructure::mcp::{self, Stopped};
use nessa_github_provider::infrastructure::sign_in_store::{KeychainSignIns, SECRET_PURPOSE};
use nessa_keychain::KeychainSecret;
use serde_json::json;
use tokio::io::{AsyncWriteExt, BufReader};

use crate::core::RunError;

use nessa_gateway::providers::github_host::PROVIDER_DATA as DATA;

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
    if let (IssueProviderCommand::Serve, Some(handed)) = (&command, handed()) {
        let handed = handed.ok_or_else(|| failed("the handed GitHub sign-in is unusable"))?;
        return serve(data, github()?, Arc::new(handed)).await;
    }
    let unavailable = || failed("the OS credential store is unavailable");
    let secret = KeychainSecret::new(&data, SECRET_PURPOSE).map_err(|_| unavailable())?;
    let sign_ins: Arc<dyn SignInStore> =
        Arc::new(KeychainSignIns::over(Box::new(secret), &data).map_err(|_| unavailable())?);
    match command {
        IssueProviderCommand::Serve => serve(data, github()?, sign_ins).await,
        IssueProviderCommand::SignIn => {
            let api = github()?;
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
                .sign_out()
                .map_err(|_| failed("the OS credential store refused"))?;
            line(&json!({"signedOut": true}));
            Ok(())
        }
    }
}

fn handed() -> Option<Option<HandedSignIn>> {
    let token = std::env::var_os(HANDED_TOKEN)?;
    let read = |name: &str| std::env::var(name).ok();
    Some(
        token
            .into_string()
            .ok()
            .zip(read(HANDED_ACCOUNT))
            .zip(read(HANDED_LOGIN))
            .and_then(|((token, account), login)| HandedSignIn::new(token, &account, login)),
    )
}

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
    let lineage =
        LineageFiles::new(&data).map_err(|_| failed("the lineage record is unreadable"))?;
    let intents = IntentFiles::new(data).map_err(|_| failed("the intent record is unreadable"))?;
    let contract = Contract::load().ok_or_else(|| failed("the built-in contract is invalid"))?;
    let provider = GithubProvider::new(
        Arc::new(GraphGithub::new(api, sign_ins)),
        Arc::new(intents),
        Arc::new(lineage),
    );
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
