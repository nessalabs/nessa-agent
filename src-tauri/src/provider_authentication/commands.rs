use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{json, Value};
use tauri::{State, WebviewWindow};
use tokio_tungstenite::{connect_async, tungstenite::Message};

use super::{checked, CheckedSignIn, LoginFailure, Provider, ProviderLogin, SignInCommand};
use crate::{
    composition::{CredentialDeps, GatewayDeps},
    desktop_window,
    gateway::infrastructure::{desktop_startup_wait, GatewayReader},
    panel,
};

const GATEWAY_VERIFY_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_SKIPPED_FRAMES: usize = 32;
const MAX_ACCOUNTS_TO_CHECK: usize = 64;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListedAccounts {
    items: Vec<ListedAccount>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListedAccount {
    account_id: String,
    agent: String,
}

async fn launch(login: Arc<dyn ProviderLogin>, sign_in: CheckedSignIn) -> Result<(), LoginFailure> {
    tauri::async_runtime::spawn_blocking(move || login.open(&sign_in))
        .await
        .map_err(|_| LoginFailure::LaunchFailed)?
}

async fn next_json_frame<S>(socket: &mut S) -> Result<Value, LoginFailure>
where
    S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    for _ in 0..MAX_SKIPPED_FRAMES {
        let Some(Ok(message)) = socket.next().await else {
            return Err(LoginFailure::Unavailable);
        };
        if let Message::Text(text) = message {
            return serde_json::from_str(text.as_str()).map_err(|_| LoginFailure::Unavailable);
        }
    }
    Err(LoginFailure::Unavailable)
}

async fn wait_response<S>(socket: &mut S, expected_id: &str) -> Result<Value, LoginFailure>
where
    S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    for _ in 0..MAX_SKIPPED_FRAMES {
        let frame = next_json_frame(socket).await?;
        if frame.get("type").and_then(Value::as_str) == Some("res")
            && frame.get("id").and_then(Value::as_str) == Some(expected_id)
        {
            return Ok(frame);
        }
    }
    Err(LoginFailure::Unavailable)
}

async fn send_request<S>(
    socket: &mut S,
    id: &str,
    method: &str,
    params: Value,
) -> Result<(), LoginFailure>
where
    S: SinkExt<Message, Error = tokio_tungstenite::tungstenite::Error> + Unpin,
{
    let frame = json!({
        "type": "req",
        "id": id,
        "method": method,
        "params": params,
    });
    socket
        .send(Message::Text(frame.to_string().into()))
        .await
        .map_err(|_| LoginFailure::Unavailable)
}

async fn verify_against_endpoint(
    url: &str,
    token: &str,
    provider: Provider,
    requested: &SignInCommand,
) -> Result<SignInCommand, LoginFailure> {
    nessa_timer::clock::timeout(GATEWAY_VERIFY_TIMEOUT, async {
        let (mut socket, _) = connect_async(url)
            .await
            .map_err(|_| LoginFailure::Unavailable)?;
        let challenge = next_json_frame(&mut socket).await?;
        if challenge.get("type").and_then(Value::as_str) != Some("event")
            || challenge.get("event").and_then(Value::as_str) != Some("connection.challenged")
        {
            return Err(LoginFailure::Unavailable);
        }
        let nonce = challenge
            .pointer("/payload/nonce")
            .and_then(Value::as_str)
            .ok_or(LoginFailure::Unavailable)?;
        send_request(
            &mut socket,
            "1",
            "connection.authenticate",
            json!({
                "minVersion": 1,
                "maxVersion": 1,
                "nonce": nonce,
                "credential": token,
                "client": { "id": "nessa-desktop-host" },
                "surface": { "kind": "desktop", "instance": "provider-sign-in" },
            }),
        )
        .await?;
        let auth_reply = wait_response(&mut socket, "1").await?;
        if auth_reply.get("ok").and_then(Value::as_bool) != Some(true) {
            return Err(LoginFailure::Unavailable);
        }
        send_request(&mut socket, "2", "agentAccounts.list", json!({})).await?;
        let list_reply = wait_response(&mut socket, "2").await?;
        if list_reply.get("ok").and_then(Value::as_bool) != Some(true) {
            return Err(LoginFailure::Unavailable);
        }
        let listed: ListedAccounts = list_reply
            .get("payload")
            .cloned()
            .ok_or(LoginFailure::Unavailable)
            .and_then(|payload| {
                serde_json::from_value(payload).map_err(|_| LoginFailure::Unavailable)
            })?;
        let provider_name = provider.0.to_string();
        for (index, account) in listed
            .items
            .into_iter()
            .filter(|account| account.agent == provider_name)
            .take(MAX_ACCOUNTS_TO_CHECK)
            .enumerate()
        {
            let request_id = format!("sign-in-{index}");
            send_request(
                &mut socket,
                &request_id,
                "agentAccounts.getSignInCommand",
                json!({
                    "agent": provider_name,
                    "accountId": account.account_id,
                }),
            )
            .await?;
            let reply = wait_response(&mut socket, &request_id).await?;
            if reply.get("ok").and_then(Value::as_bool) != Some(true) {
                continue;
            }
            let Some(payload) = reply.get("payload").cloned() else {
                continue;
            };
            let Ok(resolved) = serde_json::from_value::<SignInCommand>(payload) else {
                continue;
            };
            if resolved == *requested {
                return Ok(resolved);
            }
        }
        Err(LoginFailure::InvalidCommand)
    })
    .await
    .map_err(|_| LoginFailure::Unavailable)?
}

async fn verify_with_gateway(
    label: &str,
    gateway: &GatewayDeps,
    provider: Provider,
    requested: &SignInCommand,
) -> Result<SignInCommand, LoginFailure> {
    let reader = GatewayReader::of_window(label).map_err(|_| LoginFailure::UntrustedCaller)?;
    if let Some(local) = &gateway.gateway {
        reader
            .ready(local, desktop_startup_wait())
            .await
            .map_err(|_| LoginFailure::Unavailable)?;
    }
    let endpoint = Arc::clone(&gateway.endpoint);
    let stage = endpoint.stage().to_owned();
    let stage_for_resolve = stage.clone();
    let url = tauri::async_runtime::spawn_blocking(move || endpoint.resolve(&stage_for_resolve))
        .await
        .map_err(|_| LoginFailure::Unavailable)?
        .map_err(|_| LoginFailure::Unavailable)?
        .ok_or(LoginFailure::Unavailable)?;
    let credential = Arc::clone(&gateway.credential);
    let token = tauri::async_runtime::spawn_blocking(move || credential.read(&stage))
        .await
        .map_err(|_| LoginFailure::Unavailable)?
        .map_err(|_| LoginFailure::Unavailable)?;
    verify_against_endpoint(&url, &token, provider, requested).await
}

#[tauri::command]
pub async fn sign_in_to_provider(
    window: WebviewWindow,
    deps: State<'_, CredentialDeps>,
    gateway: State<'_, GatewayDeps>,
    provider: Provider,
    command: SignInCommand,
) -> Result<(), LoginFailure> {
    admit(window.label())?;
    let _ = checked(provider, &command)?;
    let verified = verify_with_gateway(window.label(), &gateway, provider, &command).await?;
    let sign_in = checked(provider, &verified)?;
    launch(deps.provider_login.clone(), sign_in).await
}

#[tauri::command]
pub fn provider_login_available(
    window: WebviewWindow,
    deps: State<'_, CredentialDeps>,
) -> Result<bool, LoginFailure> {
    admit(window.label())?;
    Ok(deps.provider_login.available())
}

fn admit(label: &str) -> Result<(), LoginFailure> {
    if label == panel::MAIN_WINDOW || label == desktop_window::DESKTOP_WINDOW {
        Ok(())
    } else {
        Err(LoginFailure::UntrustedCaller)
    }
}

#[cfg(test)]
#[path = "../../tests/provider_authentication/commands.rs"]
mod tests;
