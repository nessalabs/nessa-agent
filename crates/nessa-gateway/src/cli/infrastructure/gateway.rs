//! CLI command interpretation over the shared bounded local product transport.
use super::surface_call_wait;
use crate::cli::application::{
    BrowserToken, CliError, Gateway, GatewayCallError, GatewayIdentity, TokenRequest,
};
use nessa_auth::application::dto::CredentialMetadataDto;
use nessa_browser_sessions::domain::value_objects::browser_actions;
use nessa_client_core::local_product::{
    ExchangeError, HostedAddress, LocalProduct, LocalProductError, ProductCaller,
};
use nessa_contract_machines::shapes::VaultErrorCode;
use nessa_contract_people::shapes::ProductCredentialMetadata;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::{
    net::SocketAddr,
    path::{Path, PathBuf},
    time::Duration,
};
use zeroize::Zeroizing;
/// Which gateway a session reaches, and what it signs in with.
enum Dial {
    /// This machine's gateway, with a private credential file.
    Local {
        address: SocketAddr,
        credential: PathBuf,
    },
    /// A hosted organization gateway, with its provider's ID token. The
    /// token is only ever sent to `address`.
    Hosted {
        address: HostedAddress,
        id_token: Zeroizing<String>,
    },
}

pub struct LocalGateway {
    client: Option<LocalProduct>,
    identity: GatewayIdentity,
    dial: Dial,
    caller: ProductCaller,
    wait: Option<Duration>,
}
impl LocalGateway {
    pub fn connect(address: SocketAddr, credential_file: &Path) -> Result<Self, CliError> {
        Self::connect_as(address, credential_file, ProductCaller::CLI)
    }
    /// [`connect`] as `caller`. The credential file is whose grants Cedar sees.
    pub fn connect_as(
        address: SocketAddr,
        credential_file: &Path,
        caller: ProductCaller,
    ) -> Result<Self, CliError> {
        Self::open(address, credential_file.to_path_buf(), caller, None)
    }
    /// `wait` is how long one surface call may run before its outcome is unknown.
    pub fn open(
        address: SocketAddr,
        credential: PathBuf,
        caller: ProductCaller,
        wait: Option<Duration>,
    ) -> Result<Self, CliError> {
        Self::dial(
            Dial::Local {
                address,
                credential,
            },
            caller,
            wait,
        )
    }
    /// A session to the hosted gateway at `address`, signed in with `id_token`.
    pub fn hosted(
        address: HostedAddress,
        id_token: Zeroizing<String>,
        caller: ProductCaller,
    ) -> Result<Self, CliError> {
        Self::dial(Dial::Hosted { address, id_token }, caller, None)
    }
    fn dial(dial: Dial, caller: ProductCaller, wait: Option<Duration>) -> Result<Self, CliError> {
        let mut gateway = Self {
            client: None,
            identity: GatewayIdentity {
                gateway_id: String::new(),
                organization_id: String::new(),
                principal_id: String::new(),
                expires_at: None,
            },
            dial,
            caller,
            wait,
        };
        gateway.live()?;
        Ok(gateway)
    }
    fn live(&mut self) -> Result<&mut LocalProduct, CliError> {
        if self.client.is_none() {
            let client = match &self.dial {
                Dial::Local {
                    address,
                    credential,
                } => LocalProduct::connect_as(*address, credential, self.caller),
                Dial::Hosted { address, id_token } => {
                    LocalProduct::connect_hosted(address, id_token, self.caller)
                }
            }
            .map_err(problem)?;
            let found = client.identity();
            self.identity = GatewayIdentity {
                gateway_id: found.gateway_id.clone(),
                organization_id: found.organization_id.clone(),
                principal_id: found.principal_id.clone(),
                expires_at: found.expires_at,
            };
            self.client = Some(client);
        }
        self.client.as_mut().ok_or(CliError::Transport)
    }
    fn retire_if_unknown(&mut self) {
        if self.client.as_ref().is_some_and(LocalProduct::retired) {
            self.client = None;
        }
    }
    fn request<T: DeserializeOwned>(&mut self, method: &str, params: Value) -> Result<T, CliError> {
        let result = self.live()?.request(method, params).map_err(problem);
        self.retire_if_unknown();
        result
    }
}
fn decode<T: DeserializeOwned>(value: Value) -> Result<T, CliError> {
    serde_json::from_value(value).map_err(|_| CliError::Protocol)
}
fn problem(error: LocalProductError) -> CliError {
    match error {
        LocalProductError::NonLocal => CliError::NonLocal,
        LocalProductError::CredentialUnavailable => CliError::CredentialUnavailable,
        LocalProductError::InvalidCredential => CliError::InvalidCredential,
        LocalProductError::Unreachable => CliError::Unreachable,
        LocalProductError::Transport => CliError::Transport,
        LocalProductError::TimedOut => CliError::TimedOut,
        LocalProductError::Protocol => CliError::Protocol,
        LocalProductError::Correlation => CliError::Correlation,
        LocalProductError::Unauthorized => CliError::Unauthorized,
        LocalProductError::Unavailable => CliError::Unavailable,
        LocalProductError::Denied => CliError::Denied,
        LocalProductError::Capacity => CliError::Capacity,
        LocalProductError::Vault(VaultErrorCode::VaultChangeNotConfirmed) => {
            CliError::VaultChangeNotConfirmed
        }
        LocalProductError::Rejected | LocalProductError::Vault(_) => CliError::Rejected,
    }
}
impl Gateway for LocalGateway {
    fn identity(&self) -> &GatewayIdentity {
        &self.identity
    }
    fn health(&mut self) -> Result<(), CliError> {
        let health: Value = self.request("server.health", json!({}))?;
        if health["ok"] != true {
            return Err(CliError::Unhealthy);
        }
        Ok(())
    }
    fn call(&mut self, method: &str, params: Value) -> Result<Value, GatewayCallError> {
        let wait = self
            .wait
            .unwrap_or_else(|| surface_call_wait(method, &params));
        let outcome = {
            let client = self.live().map_err(GatewayCallError::Transport)?;
            client.exchange(method, params, wait)
        };
        self.retire_if_unknown();
        outcome.map_err(|error| match error {
            ExchangeError::Refused { code } => GatewayCallError::Refused { code },
            ExchangeError::Session(LocalProductError::Vault(
                VaultErrorCode::VaultChangeNotConfirmed,
            )) => GatewayCallError::Unconfirmed {
                code: VaultErrorCode::VaultChangeNotConfirmed.as_str().to_owned(),
            },
            ExchangeError::Session(error) => GatewayCallError::Transport(problem(error)),
        })
    }
    fn issue(&mut self, request: TokenRequest) -> Result<BrowserToken, CliError> {
        let actions = browser_actions();
        let result: Value = self.request("credential.issue", json!({
            "requestId":request.request_id,
            "principal":{"id":request.principal_id,"kind":"integration"},
            "membership":{"id":request.membership_id,"principalId":request.principal_id,"organizationId":request.organization_id,"role":"member","state":"active"},
            "expiresAt":request.expires_at,
            "grants":actions.iter().map(|action| json!({"action":action,"resource":{"organizationId":request.organization_id,"id":request.gateway_id}})).collect::<Vec<_>>()
        }))?;
        let secret = result["secret"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or(CliError::SecretUnavailable)?;
        let metadata: ProductCredentialMetadata = decode(result["credential"].clone())?;
        if metadata.id.is_empty()
            || metadata.principal_id != request.principal_id
            || metadata.organization_id != request.organization_id
            || metadata.audience_id != request.gateway_id
            || metadata.expires_at != request.expires_at
            || metadata.revoked_at.is_some()
            || metadata.grants.len() != actions.len()
            || actions.iter().any(|action| {
                !metadata.grants.iter().any(|grant| {
                    grant.action == *action
                        && grant.resource.id == request.gateway_id
                        && grant.resource.organization_id == request.organization_id
                })
            })
        {
            return Err(CliError::ScopeMismatch);
        }
        let id = metadata.id;
        Ok(BrowserToken {
            credential_id: id,
            secret: secret.into(),
        })
    }
}
