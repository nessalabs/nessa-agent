//! Construct the CLI's local gateway adapter and route command output.
use super::local_auth::SystemClock;
#[cfg(unix)]
use crate::{cli::application::LentToolsPort, mcp_servers::application::LentToolsFailure};
use crate::{
    cli::{
        application::{invoke, issue_token, refusal_body, web_link, Gateway, LentToolCommand},
        infrastructure::{
            hosted::{token_store, LoopbackReturn},
            serve_mcp, LocalGateway,
        },
    },
    core::{local_timings, RunError},
    env::Environment,
};
use nessa_auth::application::ports::Clock;
use nessa_client_core::hosted::{self, HostedError, ReturnAddress};
use nessa_client_core::local_product::{HostedAddress, ProductCaller};
use nessa_gateway_endpoint::{
    application::DiscoverGatewayEndpoint, infrastructure::FileEndpointDiscovery,
};
use serde_json::{json, Value};
use std::{
    io::{self, Read, Write},
    net::SocketAddr,
    path::PathBuf,
};
use uuid::Uuid;
use zeroize::Zeroizing;

fn call_params(given: &str) -> Result<Value, RunError> {
    let mut read = String::new();
    let text = if given == "-" {
        std::io::stdin()
            .read_to_string(&mut read)
            .map_err(|error| failure(error.to_string()))?;
        &read
    } else {
        given
    };
    serde_json::from_str(text).map_err(|_| failure("call --params must be one JSON value"))
}

/// Send one catalog method and print the handler's JSON.
pub(super) fn call(
    method: &str,
    params: &str,
    credential_file: Option<PathBuf>,
) -> Result<(), RunError> {
    let params = call_params(params)?;
    let mut gateway = connect(credential_file, ProductCaller::CLI)?;
    finish(invoke(&mut gateway, method, params))
}

/// Send one catalog method to the hosted organization gateway at `gateway`,
/// signed in with the tokens `login` kept for it.
pub(super) fn hosted_call(method: &str, params: &str, gateway: &str) -> Result<(), RunError> {
    let params = call_params(params)?;
    let (origin, store) = hosted_store(gateway)?;
    let address = HostedAddress::parse(&origin)
        .ok_or_else(|| failure(HostedError::InvalidAddress.to_string()))?;
    let http = nessa_client_core::hosted::http::ReqwestHttp::new().map_err(hosted_failure)?;
    let now = SystemClock.unix_milliseconds() / 1000;
    let id_token =
        Zeroizing::new(hosted::current_token(&http, &store, &origin, now).map_err(hosted_failure)?);
    let mut gateway = LocalGateway::hosted(address, id_token, ProductCaller::CLI)
        .map_err(|error| failure(error.to_string()))?;
    finish(invoke(&mut gateway, method, params))
}

/// Sign in to the hosted organization gateway at `gateway` in a browser on
/// this computer, and keep the provider's tokens for that gateway only.
pub(super) fn login(gateway: &str) -> Result<(), RunError> {
    let (origin, store) = hosted_store(gateway)?;
    let http = nessa_client_core::hosted::http::ReqwestHttp::new().map_err(hosted_failure)?;
    let mut back = LoopbackReturn::open(LOGIN_WAIT).map_err(hosted_failure)?;
    if let Some(preferred) = back.fell_back_from() {
        Stderr.show(&format!(
            "Local port {preferred} is in use; using {} instead. Providers that require an exact port match will refuse this sign-in.",
            back.redirect_uri()
        ));
    }
    let mut entropy = Zeroizing::new([0u8; 72]);
    getrandom::fill(entropy.as_mut()).map_err(|_| failure("no randomness for the sign-in"))?;
    hosted::sign_in(&http, &store, &mut back, &origin, &entropy, &mut |url| {
        Stderr.show(&format!("Open this address to sign in to {origin}:\n{url}"));
    })
    .map_err(hosted_failure)?;
    Stderr.show(&format!("Signed in to {origin}."));
    Ok(())
}

/// Forget the sign-in kept for the hosted organization gateway at `gateway`.
pub(super) fn logout(gateway: &str) -> Result<(), RunError> {
    let (origin, store) = hosted_store(gateway)?;
    hosted::sign_out(&store, &origin).map_err(hosted_failure)
}

/// How long `login` waits for the person to finish in the browser.
const LOGIN_WAIT: std::time::Duration = std::time::Duration::from_secs(10 * 60);

fn hosted_store(
    gateway: &str,
) -> Result<(String, nessa_client_core::hosted::kept::SlotTokenStore), RunError> {
    let origin = hosted::gateway_origin(gateway).map_err(hosted_failure)?;
    let config = Environment::from_system()?;
    let root = config
        .auth_directory
        .as_ref()
        .ok_or_else(|| failure("local credential directory unavailable"))?;
    Ok((origin, token_store(root)))
}

fn hosted_failure(error: HostedError) -> RunError {
    failure(error.to_string())
}

pub(super) fn print_web_link(credential_file: Option<PathBuf>) -> Result<(), RunError> {
    let link = sign_in_link(credential_file)?;
    writeln!(io::stdout(), "{link}").map_err(|_| failure("web link output failed"))
}

pub(super) fn sign_in_link(credential_file: Option<PathBuf>) -> Result<String, RunError> {
    let config = Environment::from_system()?;
    let address = gateway_address(&config)?;
    let mut gateway = connect(credential_file, ProductCaller::CLI)?;
    web_link(&mut gateway, address).map_err(|error| failure(error.to_string()))
}

pub(super) trait Console {
    fn is_terminal(&self) -> bool;
    fn show(&self, text: &str);
}

pub(super) struct Stderr;

impl Console for Stderr {
    fn is_terminal(&self) -> bool {
        std::io::IsTerminal::is_terminal(&io::stderr())
    }
    fn show(&self, text: &str) {
        let _ = writeln!(io::stderr(), "{text}");
    }
}

pub(super) fn announce_sign_in(
    console: &dyn Console,
    link: impl FnOnce() -> Result<String, RunError>,
) {
    if !console.is_terminal() {
        return;
    }
    console.show(&match link() {
        Ok(link) => format!(
            "Open Nessa in a browser: {link}\nThe link works once, within two minutes. `nessa web link` prints another."
        ),
        Err(error) => format!(
            "Nessa serves its window at this address. Run `nessa web link` for a sign-in link ({error})."
        ),
    });
}

#[cfg(unix)]
struct ShellTools(nessa_conversation_local::mcp_servers::lent_tools::ShellPass);

#[cfg(unix)]
#[async_trait::async_trait]
impl LentToolsPort for ShellTools {
    async fn ask(
        &self,
        operation: &str,
        arguments: serde_json::Value,
    ) -> Result<serde_json::Value, LentToolsFailure> {
        self.0.ask(operation, arguments).await
    }
}

pub(super) async fn lent_tool(command: LentToolCommand) -> Result<(), RunError> {
    #[cfg(unix)]
    let shell = nessa_conversation_local::mcp_servers::lent_tools::ShellPass::read(|name| {
        std::env::var(name).ok()
    })
    .map(ShellTools);
    #[cfg(unix)]
    let chat = shell.as_ref().map(|shell| shell as &dyn LentToolsPort);
    #[cfg(not(unix))]
    let chat = None;
    match crate::cli::application::lent_tool(chat, command).await {
        Ok(printed) => {
            if let Some(note) = printed.note {
                Stderr.show(&note);
            }
            io::stdout()
                .write_all(printed.output.as_bytes())
                .map_err(|_| failure("tool output failed"))
        }
        Err(refusal) => {
            Stderr.show(&refusal);
            std::process::exit(1)
        }
    }
}

/// Serve the catalog as MCP tools on stdin and stdout, as the nessa-mcp credential.
pub(super) fn mcp(credential_file: Option<PathBuf>) -> Result<(), RunError> {
    let mut gateway = connect(credential_file, ProductCaller::MCP)?;
    serve_mcp(&mut gateway, std::io::stdin().lock(), std::io::stdout())
        .map_err(|error| failure(error.to_string()))
}

fn finish(
    outcome: Result<serde_json::Value, crate::cli::application::CallFailure>,
) -> Result<(), RunError> {
    match outcome {
        Ok(payload) => {
            serde_json::to_writer(io::stdout().lock(), &payload)
                .and_then(|()| writeln!(io::stdout()).map_err(serde_json::Error::io))
                .map_err(|_| failure("call output failed"))?;
            Ok(())
        }
        Err(error) => {
            serde_json::to_writer(io::stdout().lock(), &refusal_body(&error))
                .and_then(|()| writeln!(io::stdout()).map_err(serde_json::Error::io))
                .map_err(|_| failure("call output failed"))?;
            Err(failure(error.to_string()))
        }
    }
}

pub(super) fn online(
    token: bool,
    credential_file: Option<PathBuf>,
    ttl_seconds: Option<u64>,
) -> Result<(), RunError> {
    let config = Environment::from_system()?;
    let timings = (!token).then(|| {
        local_timings::doctor_timings(
            Environment::log_directory_from_system()
                .ok()
                .flatten()
                .as_deref(),
        )
    });
    let address = match gateway_address(&config) {
        Ok(address) => address,
        Err(error) => {
            return if let Some(timings) = timings {
                finish_doctor(json!({
                    "ok": false,
                    "backend": "local",
                    "authenticated": false,
                    "healthy": false,
                    "error": error.to_string(),
                    "timings": timings,
                }))
            } else {
                Err(error)
            };
        }
    };
    let file = match credential_file
        .or_else(|| {
            config
                .auth_directory
                .as_ref()
                .map(|root| root.join("surfaces/nessa-cli.token"))
        })
        .ok_or_else(|| failure("local credential directory unavailable"))
    {
        Ok(file) => file,
        Err(error) => {
            return if let Some(timings) = timings {
                finish_doctor(json!({
                    "ok": false,
                    "backend": "local",
                    "authenticated": false,
                    "healthy": false,
                    "error": error.to_string(),
                    "timings": timings,
                }))
            } else {
                Err(error)
            };
        }
    };
    let connected = LocalGateway::connect(address, &file);
    if !token {
        let mut report = match connected {
            Ok(mut gateway) => match gateway.health() {
                Ok(()) => {
                    json!({"ok":true,"backend":"local","stage":config.stage.as_str(),"gateway":address.to_string(),"authenticated":true,"healthy":true,"gatewayId":gateway.identity().gateway_id,"principalId":gateway.identity().principal_id})
                }
                Err(error) => {
                    json!({"ok":false,"backend":"local","authenticated":true,"healthy":false,"error":error.to_string()})
                }
            },
            Err(error) => {
                json!({"ok":false,"backend":"local","authenticated":false,"healthy":false,"error":error.to_string()})
            }
        };
        if let Some(object) = report.as_object_mut() {
            object.insert("timings".to_owned(), timings.unwrap_or_else(|| json!({})));
        }
        return finish_doctor(report);
    }
    let mut gateway = connected.map_err(|error| failure(error.to_string()))?;
    let request_id = Uuid::new_v4().to_string();
    tracing::info!(%request_id, "requesting browser credential; issuance is never automatically retried");
    let result = issue_token(&mut gateway, request_id.clone(), Uuid::new_v4().to_string(), Uuid::new_v4().to_string(), SystemClock.unix_seconds(), ttl_seconds)
        .map_err(|error| failure(format!("{error}; requestId={request_id}; if delivery was interrupted, inspect gateway credentials before issuing again")))?;
    tracing::info!(credential_id = %result.credential_id, %request_id, "browser credential issued");
    writeln!(io::stdout().lock(), "{}", result.secret).map_err(|_| {
        failure(format!(
            "credential {} was issued but token output failed; revoke it before issuing again",
            result.credential_id
        ))
    })?;
    Ok(())
}

pub(super) fn connect(
    credential_file: Option<PathBuf>,
    caller: ProductCaller,
) -> Result<LocalGateway, RunError> {
    let config = Environment::from_system()?;
    let address = gateway_address(&config)?;
    let file = credential_file
        .or_else(|| {
            config
                .auth_directory
                .as_ref()
                .map(|root| root.join(format!("surfaces/{}.token", caller.instance)))
        })
        .ok_or_else(|| failure("local credential directory unavailable"))?;
    LocalGateway::connect_as(address, &file, caller).map_err(|error| failure(error.to_string()))
}

fn gateway_address(config: &Environment) -> Result<SocketAddr, RunError> {
    if let Some(origin) = config.public_origin() {
        return Err(failure(format!(
            "this gateway answers only {origin}: open {origin}/ and sign in there, or use `nessa call --gateway {origin}`",
            origin = origin.as_str()
        )));
    }
    let address: SocketAddr = config
        .listen_addr()
        .parse()
        .map_err(|_| failure("invalid local gateway address"))?;
    match config.gateway_endpoint_storage() {
        Some((root, directory)) => Ok(DiscoverGatewayEndpoint::new(&FileEndpointDiscovery::new(
            root, directory,
        ))
        .execute()
        .map_err(|error| failure(error.to_string()))?
        .map(|endpoint| {
            endpoint
                .web_socket_url()
                .trim_start_matches("ws://")
                .parse()
                .map_err(|_| failure("invalid published gateway address"))
        })
        .transpose()?
        .unwrap_or(address)),
        None => Ok(address),
    }
}

fn finish_doctor(report: serde_json::Value) -> Result<(), RunError> {
    serde_json::to_writer(io::stdout().lock(), &report)
        .map_err(|_| failure("doctor output failed"))?;
    writeln!(io::stdout()).map_err(|_| failure("doctor output failed"))?;
    if report["ok"] == true {
        Ok(())
    } else {
        Err(failure("doctor found a local gateway problem"))
    }
}

fn failure(message: impl Into<String>) -> RunError {
    RunError::Authentication(message.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    struct Fake {
        terminal: bool,
        shown: RefCell<Vec<String>>,
    }

    impl Console for Fake {
        fn is_terminal(&self) -> bool {
            self.terminal
        }
        fn show(&self, text: &str) {
            self.shown.borrow_mut().push(text.to_owned());
        }
    }

    #[test]
    fn a_public_gateway_is_never_dialled_on_its_loopback_address() {
        let config = Environment::load(
            &crate::env::MockEnv::new()
                .set(crate::env::HOST, "0.0.0.0")
                .set("NESSA_PUBLIC_ORIGIN", "https://team.example.com"),
        )
        .unwrap();
        let refusal = gateway_address(&config).unwrap_err().to_string();
        assert!(refusal.contains("https://team.example.com/"), "{refusal}");
        assert!(refusal.contains("nessa call --gateway https://team.example.com"));
        assert!(gateway_address(&Environment::load(&crate::env::MockEnv::new()).unwrap()).is_ok());
    }

    #[test]
    fn a_sign_in_link_is_minted_and_shown_only_on_a_terminal() {
        let minted = Cell::new(0);
        let service = Fake {
            terminal: false,
            shown: RefCell::default(),
        };
        announce_sign_in(&service, || {
            minted.set(minted.get() + 1);
            Ok("http://127.0.0.1:1/#login=code".into())
        });
        assert_eq!((minted.get(), service.shown.borrow().len()), (0, 0));

        let person = Fake {
            terminal: true,
            shown: RefCell::default(),
        };
        announce_sign_in(&person, || {
            minted.set(minted.get() + 1);
            Ok("http://127.0.0.1:1/#login=code".into())
        });
        assert_eq!(minted.get(), 1);
        assert!(person.shown.borrow()[0]
            .starts_with("Open Nessa in a browser: http://127.0.0.1:1/#login=code\n"));

        let refused = Fake {
            terminal: true,
            shown: RefCell::default(),
        };
        announce_sign_in(&refused, || Err(failure("no credential")));
        assert!(refused.shown.borrow()[0].contains("Run `nessa web link`"));
    }
}
