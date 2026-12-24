//! Bounded product transport shared by native surfaces and CLI: numeric
//! loopback to this machine's gateway, or TLS to a hosted organization
//! gateway's https origin ([`LocalProduct::connect_hosted`]).
//! The connection lifetime owns server-side session resources; dropping it closes
//! the socket. Consumers own command interpretation and authorization remains at
//! the gateway. No protocol payload or server message enters diagnostics.
use nessa_contract_machines::shapes::{VaultErrorCode, VaultPassphraseChangeStatus};
use nessa_product_values::shapes::{ConnectionChallenge, ConnectionReady};
use nessa_product_values::SharedRefusal;
use nessa_protocol::protocol::{OutgoingMessage, ResponseFrame};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream, ToSocketAddrs},
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};
use tungstenite::{client::client_with_config, protocol::WebSocketConfig, Message, WebSocket};
use zeroize::Zeroizing;

/// How long a probe such as health or token issuance waits. A surface call
/// passes its own budget; this is not that budget.
const PROBE_WAIT: Duration = Duration::from_secs(10);

/// Who presents a credential on the product socket. Cedar sees the credential's
/// principal, not this name. The surface kind stays `cli`: the schema has no
/// separate MCP kind, and the instance distinguishes the two callers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProductCaller {
    /// Client id sent in `connection.authenticate`.
    pub id: &'static str,
    /// Surface instance sent in `connection.authenticate`.
    pub instance: &'static str,
}

impl ProductCaller {
    /// The `nessa call` and `nessa doctor` caller.
    pub const CLI: Self = Self {
        id: "nessa-cli",
        instance: "nessa-cli",
    };
    /// The `nessa mcp` caller.
    pub const MCP: Self = Self {
        id: "nessa-mcp",
        instance: "nessa-mcp",
    };
}

/// The socket under a product session: plain TCP to this machine, or TLS to
/// a hosted gateway, checked against the platform's trust store.
pub enum ProductStream {
    /// Numeric loopback, or a hosted gateway's loopback test origin.
    Plain(TcpStream),
    /// A hosted gateway's https origin.
    Tls(Box<rustls::StreamOwned<rustls::ClientConnection, TcpStream>>),
}
impl ProductStream {
    fn tcp(&self) -> &TcpStream {
        match self {
            Self::Plain(stream) => stream,
            Self::Tls(stream) => &stream.sock,
        }
    }
}
impl Read for ProductStream {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Self::Plain(stream) => stream.read(buffer),
            Self::Tls(stream) => stream.read(buffer),
        }
    }
}
impl Write for ProductStream {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        match self {
            Self::Plain(stream) => stream.write(buffer),
            Self::Tls(stream) => stream.write(buffer),
        }
    }
    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Self::Plain(stream) => stream.flush(),
            Self::Tls(stream) => stream.flush(),
        }
    }
}

/// Where a hosted organization gateway is served: an https origin, or http
/// on this machine (a test gateway beside its provider). Nothing else.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostedAddress {
    host: String,
    port: u16,
    tls: bool,
}
impl HostedAddress {
    /// `https://host[:port]`, or `http://` to a loopback host, else `None`.
    /// The origin only: a path, query, fragment or user name is refused.
    pub fn parse(origin: &str) -> Option<Self> {
        let (tls, rest) = if let Some(rest) = origin.strip_prefix("https://") {
            (true, rest)
        } else {
            (false, origin.strip_prefix("http://")?)
        };
        let rest = rest.strip_suffix('/').unwrap_or(rest);
        if rest.is_empty()
            || rest.contains(['/', '?', '#', '@'])
            || rest.chars().any(char::is_whitespace)
        {
            return None;
        }
        let (host, port) = if let Some(after) = rest.strip_prefix('[') {
            let (inside, tail) = after.split_once(']')?;
            let host = &rest[..inside.len() + 2];
            match tail {
                "" => (host, None),
                _ => (host, Some(tail.strip_prefix(':')?)),
            }
        } else {
            match rest.split_once(':') {
                Some((host, port)) => (host, Some(port)),
                None => (rest, None),
            }
        };
        let port = match port {
            Some(port) => port.parse::<u16>().ok().filter(|port| *port != 0)?,
            None if tls => 443,
            None => 80,
        };
        let host = host.to_ascii_lowercase();
        if host.is_empty() {
            return None;
        }
        let loopback = matches!(host.as_str(), "127.0.0.1" | "localhost" | "[::1]");
        (tls || loopback).then_some(Self { host, port, tls })
    }
    pub(crate) fn host(&self) -> &str {
        &self.host
    }
    pub(crate) fn port(&self) -> u16 {
        self.port
    }
    pub(crate) fn tls(&self) -> bool {
        self.tls
    }
    /// The origin as `scheme://host[:port]`, the key its tokens are kept under.
    pub fn origin(&self) -> String {
        let scheme = if self.tls { "https" } else { "http" };
        let default = if self.tls { 443 } else { 80 };
        if self.port == default {
            format!("{scheme}://{}", self.host)
        } else {
            format!("{scheme}://{}:{}", self.host, self.port)
        }
    }
    pub(crate) fn socket_url(&self) -> String {
        let scheme = if self.tls { "wss" } else { "ws" };
        format!("{scheme}://{}:{}/connection", self.host, self.port)
    }
}

/// A product session to this machine's gateway or to a hosted one.
pub struct LocalProduct {
    socket: WebSocket<ProductStream>,
    identity: LocalProductIdentity,
    deadline: Instant,
    next_id: u64,
    /// Set once an exchange's outcome is unknown. Later calls do not read it.
    retired: bool,
}
impl LocalProduct {
    /// An independent cancellation handle. Shutting it down ends the connection
    /// even while another thread is blocked waiting for a command response.
    pub fn cancellation(&self) -> Result<LocalProductCancellation, LocalProductError> {
        Ok(LocalProductCancellation(
            self.socket
                .get_ref()
                .tcp()
                .try_clone()
                .map_err(|_| LocalProductError::Transport)?,
        ))
    }
    /// Verified identity from this connection's handshake; permissions are rechecked by the server.
    pub fn identity(&self) -> &LocalProductIdentity {
        &self.identity
    }
    /// Connect and authenticate with a private credential file in at most ten seconds.
    /// Numeric loopback only; dropping the client closes its session.
    pub fn connect(address: SocketAddr, credential_file: &Path) -> Result<Self, LocalProductError> {
        Self::connect_as(address, credential_file, ProductCaller::CLI)
    }
    /// [`connect`] as `caller`. The credential is the principal Cedar sees;
    /// `caller` only names who presented it.
    pub fn connect_as(
        address: SocketAddr,
        credential_file: &Path,
        caller: ProductCaller,
    ) -> Result<Self, LocalProductError> {
        if !address.ip().is_loopback() {
            return Err(LocalProductError::NonLocal);
        }
        let mut file =
            nessa_local_storage::open(credential_file, nessa_local_storage::OpenMode::Read)
                .map_err(|_| LocalProductError::CredentialUnavailable)?;
        let mut bytes = Zeroizing::new(Vec::new());
        Read::by_ref(&mut file)
            .take(16386)
            .read_to_end(&mut bytes)
            .map_err(|_| LocalProductError::CredentialUnavailable)?;
        let credential = std::str::from_utf8(&bytes)
            .map_err(|_| LocalProductError::InvalidCredential)?
            .trim();
        if credential.is_empty() || credential.len() > 16384 {
            return Err(LocalProductError::InvalidCredential);
        }
        Self::connect_with_caller(address, credential, caller)
    }
    /// Authenticate an app-owned connection with transient credential input.
    /// The caller keeps the secret out of arguments, environment and persistence.
    pub fn connect_with_credential(
        address: SocketAddr,
        credential: &str,
    ) -> Result<Self, LocalProductError> {
        Self::connect_with_caller(address, credential, ProductCaller::CLI)
    }
    /// [`connect_with_credential`] as `caller`.
    pub fn connect_with_caller(
        address: SocketAddr,
        credential: &str,
        caller: ProductCaller,
    ) -> Result<Self, LocalProductError> {
        if !address.ip().is_loopback() {
            return Err(LocalProductError::NonLocal);
        }
        valid_credential(credential)?;
        let deadline = nessa_timer::clock::os::now() + Duration::from_secs(10);
        let stream = dial(&address)?;
        Self::authenticate(
            format!("ws://{address}/connection"),
            ProductStream::Plain(stream),
            credential,
            caller,
            deadline,
        )
    }
    /// Sign in to a hosted organization gateway at `address` with the
    /// identity provider's ID token. The token is sent to this address and
    /// no other; over https the gateway's certificate is checked against the
    /// platform's trust store first.
    pub fn connect_hosted(
        address: &HostedAddress,
        id_token: &str,
        caller: ProductCaller,
    ) -> Result<Self, LocalProductError> {
        valid_credential(id_token)?;
        let deadline = nessa_timer::clock::os::now() + Duration::from_secs(10);
        let resolved = (address.host.trim_matches(['[', ']']), address.port)
            .to_socket_addrs()
            .map_err(|_| LocalProductError::Unreachable)?
            .collect::<Vec<_>>();
        if !address.tls && resolved.iter().any(|each| !each.ip().is_loopback()) {
            return Err(LocalProductError::NonLocal);
        }
        let stream = resolved
            .iter()
            .find_map(|each| dial(each).ok())
            .ok_or(LocalProductError::Unreachable)?;
        let stream = if address.tls {
            ProductStream::Tls(Box::new(tls(&address.host, stream)?))
        } else {
            ProductStream::Plain(stream)
        };
        Self::authenticate(address.socket_url(), stream, id_token, caller, deadline)
    }
    fn authenticate(
        url: String,
        stream: ProductStream,
        credential: &str,
        caller: ProductCaller,
        deadline: Instant,
    ) -> Result<Self, LocalProductError> {
        let (socket, _) = client_with_config(
            url,
            stream,
            Some(
                WebSocketConfig::default()
                    .max_message_size(Some(1_048_576))
                    .max_frame_size(Some(1_048_576)),
            ),
        )
        .map_err(|_| LocalProductError::Transport)?;
        let mut result = Self {
            socket,
            deadline,
            next_id: 0,
            retired: false,
            identity: LocalProductIdentity {
                gateway_id: String::new(),
                build_version: String::new(),
                organization_id: String::new(),
                principal_id: String::new(),
                expires_at: None,
            },
        };
        let OutgoingMessage::Event(challenge) = result.read()? else {
            return Err(LocalProductError::Protocol);
        };
        if challenge.event != "connection.challenged" {
            return Err(LocalProductError::Protocol);
        }
        let challenge: ConnectionChallenge = decode(challenge.payload)?;
        if challenge.min_version > 1 || challenge.max_version < 1 {
            return Err(LocalProductError::Protocol);
        }
        let ready: ConnectionReady = result.request("connection.authenticate", json!({"minVersion":1,"maxVersion":1,"nonce":challenge.nonce,"credential":credential,"client":{"id":caller.id},"surface":{"kind":"cli","instance":caller.instance}}))?;
        if ready.version != 1
            || !ready.complete
            || ready.gateway_id.is_empty()
            || ready.organization_id.is_empty()
            || ready.principal_id.is_empty()
            || ready
                .expires_at_seconds
                .is_some_and(|expiry| expiry > MAX_SAFE_TIMESTAMP)
        {
            return Err(LocalProductError::Protocol);
        }
        result.identity = LocalProductIdentity {
            gateway_id: ready.gateway_id,
            build_version: ready.build_version,
            organization_id: ready.organization_id,
            principal_id: ready.principal_id,
            expires_at: ready.expires_at_seconds,
        };
        Ok(result)
    }
    fn read(&mut self) -> Result<OutgoingMessage, LocalProductError> {
        loop {
            let remaining = self
                .deadline
                .checked_duration_since(nessa_timer::clock::os::now())
                .filter(|v| !v.is_zero())
                .ok_or(LocalProductError::TimedOut)?;
            self.socket
                .get_ref()
                .tcp()
                .set_read_timeout(Some(remaining))
                .map_err(|_| LocalProductError::Transport)?;
            match self
                .socket
                .read()
                .map_err(|_| LocalProductError::Transport)?
            {
                Message::Text(text) if text.len() <= 1_048_576 => {
                    return OutgoingMessage::decode(&text).map_err(|_| LocalProductError::Protocol)
                }
                Message::Ping(_) | Message::Pong(_) => continue,
                _ => return Err(LocalProductError::Protocol),
            }
        }
    }
    /// Send one correlated command and decode its bounded reply. Calls are serialized
    /// by the mutable borrow; no command replay occurs after an uncertain delivery.
    /// An unconfirmed passphrase-change delivery retires the connection so a late
    /// response cannot be consumed by the next request.
    pub fn request<T: DeserializeOwned>(
        &mut self,
        method: &str,
        params: Value,
    ) -> Result<T, LocalProductError> {
        if self.retired {
            return Err(LocalProductError::Transport);
        }
        let result = match self.request_once(method, params, PROBE_WAIT) {
            Ok(Reply::Payload(payload)) => decode(payload),
            Ok(Reply::Refused(code)) => Err(refusal(method, &code)),
            Err(error) => Err(error),
        };
        after_dispatch(method, result, || self.retire())
    }
    /// [`request`] without collapsing the gateway's refusal code.
    ///
    /// `wait` is how long this call may run before its outcome is unknown.
    /// The payload is the JSON the handler returned. A refusal keeps that
    /// handler's `code` and drops its message. An outcome that is not a
    /// correlated reply retires the connection, so a later call cannot read it.
    pub fn exchange(
        &mut self,
        method: &str,
        params: Value,
        wait: Duration,
    ) -> Result<Value, ExchangeError> {
        if self.retired {
            return Err(ExchangeError::Session(LocalProductError::Transport));
        }
        match self.request_once(method, params, wait) {
            Ok(Reply::Payload(payload)) => Ok(payload),
            Ok(Reply::Refused(code)) => match lost_answer(method, preserved_code(method, &code)) {
                Some(lost) => {
                    self.retire();
                    Err(ExchangeError::Session(LocalProductError::Vault(lost)))
                }
                None => Err(ExchangeError::Refused { code }),
            },
            Err(error) => Err(ExchangeError::Session(
                lost_answer(method, preserved_error(&error))
                    .map_or(error, LocalProductError::Vault),
            )),
        }
    }
    /// This connection will not be read again. Idempotent.
    pub fn retired(&self) -> bool {
        self.retired
    }
    fn retire(&mut self) {
        if self.retired {
            return;
        }
        self.retired = true;
        // A late answer must not be consumed by the next call.
        let _ = self
            .socket
            .get_ref()
            .tcp()
            .shutdown(std::net::Shutdown::Both);
    }
    fn request_once(
        &mut self,
        method: &str,
        params: Value,
        wait: Duration,
    ) -> Result<Reply, LocalProductError> {
        self.deadline = nessa_timer::clock::os::now() + wait;
        self.next_id += 1;
        let id = self.next_id.to_string();
        if self
            .socket
            .send(Message::Text(
                json!({"type":"req","id":id,"method":method,"params":params})
                    .to_string()
                    .into(),
            ))
            .is_err()
        {
            self.retire();
            return Err(LocalProductError::Transport);
        }
        // Product sessions may push review snapshots before a command response.
        // This command-only transport does not subscribe; bound ignored notices
        // as well as bytes and time so a stream cannot starve correlation.
        let response = match self.correlated(&id) {
            Ok(response) => response,
            Err(error) => {
                self.retire();
                return Err(error);
            }
        };
        if !response.ok {
            // The shared envelope decoder has already proved a boolean outcome
            // with exactly one error/payload. Arbitrary server text stays private.
            let Some(error) = response.error else {
                self.retire();
                return Err(LocalProductError::Protocol);
            };
            return Ok(Reply::Refused(error.code));
        }
        let Some(payload) = response.payload else {
            self.retire();
            return Err(LocalProductError::Protocol);
        };
        // Validate before generic decoding: Value callers must obey the same
        // Locked-only change contract as callers requesting the generated DTO.
        if method == "vault.setPassphrase"
            && decode::<VaultPassphraseChangeStatus>(payload.clone()).is_err()
        {
            self.retire();
            return Err(LocalProductError::Protocol);
        }
        Ok(Reply::Payload(payload))
    }
    fn correlated(&mut self, id: &str) -> Result<ResponseFrame, LocalProductError> {
        let mut response = self.read()?;
        for _ in 0..64 {
            if !matches!(response, OutgoingMessage::Event(_)) {
                break;
            }
            response = self.read()?;
        }
        let OutgoingMessage::Response(response) = response else {
            return Err(LocalProductError::Correlation);
        };
        if response.id != id {
            return Err(LocalProductError::Correlation);
        }
        Ok(response)
    }
}

enum Reply {
    Payload(Value),
    Refused(String),
}

/// A product call's outcome. `Refused` is the handler's code; `Session` is
/// this transport, and it carries no server text.
#[derive(Debug)]
pub enum ExchangeError {
    /// The handler refused the call. The message is dropped.
    Refused {
        /// The product error code.
        code: String,
    },
    /// The exchange did not produce a handler answer.
    Session(LocalProductError),
}

fn refusal(method: &str, code: &str) -> LocalProductError {
    let of_the_vault = serde_json::from_value::<VaultErrorCode>(Value::String(code.to_owned()))
        .map(LocalProductError::Vault);
    match (code, of_the_vault) {
        ("not_signed_in", _) => LocalProductError::Unauthorized,
        ("not_allowed", _) => LocalProductError::Denied,
        ("credential_capacity", _) => LocalProductError::Capacity,
        (_, Ok(refused)) if method.starts_with("vault.") => refused,
        (code, _) if SharedRefusal::passes(code) => LocalProductError::Unavailable,
        (_, Ok(refused)) => refused,
        (_, Err(_)) => LocalProductError::Rejected,
    }
}

fn preserved_error(error: &LocalProductError) -> bool {
    matches!(
        error,
        LocalProductError::Vault(_)
            | LocalProductError::Unauthorized
            | LocalProductError::Unavailable
            | LocalProductError::Denied
    )
}

fn preserved_code(method: &str, code: &str) -> bool {
    preserved_error(&refusal(method, code))
}

/// The settlement of a change that may not be sent twice, one decision for every
/// caller.
///
/// A decoded status confirms the change. So does a vault, unauthorized,
/// temporarily unavailable or forbidden refusal: those are the handler's or
/// admission's answer, and admission answers before the handler runs. Any other failure after
/// the request was sent is unconfirmed. The caller then retires the connection
/// and reports the code returned here.
fn lost_answer(method: &str, answered: bool) -> Option<VaultErrorCode> {
    match method {
        _ if answered => None,
        "vault.setPassphrase" => Some(VaultErrorCode::VaultChangeUnconfirmed),
        "vault.confirmRecoveryCode" => Some(VaultErrorCode::VaultRecoveryCodeNotConfirmed),
        _ => None,
    }
}

/// A recognized response preserves the gateway's publication/audit fact. Any
/// unrecognized or missing answer after sending a change is an uncertain
/// mutation. [`lost_answer`] is that decision.
fn after_dispatch<T>(
    method: &str,
    result: Result<T, LocalProductError>,
    retire: impl FnOnce(),
) -> Result<T, LocalProductError> {
    result.map_err(|error| match lost_answer(method, preserved_error(&error)) {
        Some(lost) => {
            retire();
            LocalProductError::Vault(lost)
        }
        None => error,
    })
}

fn decode<T: DeserializeOwned>(value: Value) -> Result<T, LocalProductError> {
    serde_json::from_value(value).map_err(|_| LocalProductError::Protocol)
}

impl Drop for LocalProduct {
    fn drop(&mut self) {
        let _ = self.socket.close(None);
    }
}
/// Redacted transport failures. Server messages never become diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalProductError {
    /// A recognized redacted vault refusal; arbitrary server text is discarded.
    Vault(VaultErrorCode),
    /// The requested address is not numeric loopback.
    NonLocal,
    /// The private credential file cannot be read.
    CredentialUnavailable,
    /// The file does not contain a bounded credential.
    InvalidCredential,
    /// The listener could not be reached.
    Unreachable,
    /// The connection ended or delivery failed.
    Transport,
    /// The operation deadline expired.
    TimedOut,
    /// The reply does not satisfy the product contract.
    Protocol,
    /// The reply names another request.
    Correlation,
    /// Authentication was refused.
    Unauthorized,
    /// The gateway could not check the credential or its access now; asking
    /// again later can pass.
    Unavailable,
    /// Current policy refused the operation.
    Denied,
    /// The credential registry is full.
    Capacity,
    /// The server refused with another redacted code.
    Rejected,
}
/// Verified handshake identity, without any cached permission decision.
#[derive(Clone, Debug)]
pub struct LocalProductIdentity {
    /// Gateway proven by the handshake.
    pub gateway_id: String,
    /// The gateway's build, from its ready reply.
    pub build_version: String,
    /// Organization of the authenticated gateway.
    pub organization_id: String,
    /// Authenticated principal.
    pub principal_id: String,
    /// Exclusive credential expiry in Unix seconds, when present.
    pub expires_at: Option<u64>,
}

/// Closing the caller's input can interrupt an in-flight native request.
pub struct LocalProductCancellation(TcpStream);
impl LocalProductCancellation {
    /// Stop both transport directions; the gateway's connection guard owns sealing.
    pub fn close(&self) {
        let _ = self.0.shutdown(std::net::Shutdown::Both);
    }
}

impl Drop for LocalProductCancellation {
    fn drop(&mut self) {
        self.close();
    }
}

fn valid_credential(credential: &str) -> Result<(), LocalProductError> {
    if credential.is_empty() || credential.len() > 16384 || credential.chars().any(char::is_control)
    {
        return Err(LocalProductError::InvalidCredential);
    }
    Ok(())
}

fn dial(address: &SocketAddr) -> Result<TcpStream, LocalProductError> {
    let stream = TcpStream::connect_timeout(address, Duration::from_secs(3))
        .map_err(|_| LocalProductError::Unreachable)?;
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|_| LocalProductError::Transport)?;
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(|_| LocalProductError::Transport)?;
    Ok(stream)
}

/// TLS to a hosted gateway, its certificate checked against the platform's
/// trust store, finished before anything is sent.
fn tls(
    host: &str,
    mut stream: TcpStream,
) -> Result<rustls::StreamOwned<rustls::ClientConnection, TcpStream>, LocalProductError> {
    use rustls::pki_types::ServerName;
    use rustls_platform_verifier::BuilderVerifierExt;
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|_| LocalProductError::Transport)?
        .with_platform_verifier()
        .map_err(|_| LocalProductError::Transport)?
        .with_no_client_auth();
    let name = ServerName::try_from(host.trim_matches(['[', ']']).to_owned())
        .map_err(|_| LocalProductError::Unreachable)?;
    let mut connection = rustls::ClientConnection::new(Arc::new(config), name)
        .map_err(|_| LocalProductError::Transport)?;
    while connection.is_handshaking() {
        connection
            .complete_io(&mut stream)
            .map_err(|_| LocalProductError::Unreachable)?;
    }
    Ok(rustls::StreamOwned::new(connection, stream))
}

/// Largest integer exactly represented by product JSON consumers.
pub const MAX_SAFE_TIMESTAMP: u64 = 9_007_199_254_740_991;

#[cfg(test)]
#[path = "../tests/product/local_product.rs"]
mod tests;
