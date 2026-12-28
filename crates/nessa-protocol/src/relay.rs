use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::{
    fmt,
    io::{self, Read, Write},
    time::Duration,
};

pub const VERSION: u8 = 2;
pub const HEADER: usize = 4;
pub const MAX_CREDENTIAL: usize = nessa_auth_ports::domain::org_statement::MAX_STATEMENT_BYTES;
pub const MAX_PUBLISHED: usize = 255;
pub const ORIGIN_SIGNATURE: usize = 64;
pub const MAX_ORIGIN: usize = MAX_PUBLISHED - ORIGIN_SIGNATURE;
pub const MAX_FRAME: usize = HEADER + MAX_CREDENTIAL;
pub const PREAMBLE_DEADLINE: Duration = Duration::from_secs(10);
pub const JOIN_DEADLINE: Duration = Duration::from_secs(5);
pub const DIRECT_HEAD_START: Duration = Duration::from_millis(750);
pub const PING_INTERVAL: Duration = Duration::from_secs(15);
pub const MISSED_PINGS: u32 = 3;

pub type GatewayKey = [u8; 32];
pub type JoinToken = [u8; 16];

#[derive(Clone, PartialEq, Eq)]
pub enum RelayFrame {
    Serve {
        key: GatewayKey,
    },
    Connect {
        key: GatewayKey,
    },
    Accept {
        key: GatewayKey,
        token: JoinToken,
    },
    Challenge {
        nonce: [u8; 32],
    },
    Proof {
        signature: [u8; 64],
    },
    Registered,
    Incoming {
        token: JoinToken,
    },
    Ping,
    Pong,
    Joined,
    Offline,
    NoAnswer,
    Publish {
        origin: Box<PublishedOrigin>,
    },
    Lookup {
        key: GatewayKey,
    },
    Seal {
        mac: [u8; 32],
    },
    Admit {
        token: JoinToken,
        nonce: [u8; 32],
        mac: [u8; 32],
    },
    Allow {
        token: JoinToken,
    },
    Deny {
        token: JoinToken,
    },
    Located {
        origin: Box<PublishedOrigin>,
    },
    Unlisted,
    Credential {
        bytes: Credential,
    },
}

#[derive(Clone, PartialEq, Eq)]
pub struct Credential(Vec<u8>);

impl Credential {
    pub fn new(bytes: Vec<u8>) -> Option<Self> {
        (!bytes.is_empty() && bytes.len() <= MAX_CREDENTIAL).then_some(Self(bytes))
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    pub fn text(&self) -> Option<&str> {
        std::str::from_utf8(&self.0).ok()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PublishedOrigin {
    len: u8,
    bytes: [u8; MAX_PUBLISHED],
}

impl PublishedOrigin {
    pub fn new(text: &str) -> Option<Self> {
        Self::raw(text.as_bytes()).filter(|_| !text.is_empty() && text.is_ascii())
    }

    pub fn signed(signature: &[u8; ORIGIN_SIGNATURE], text: &str) -> Option<Self> {
        if text.is_empty() || !text.is_ascii() || text.len() > MAX_ORIGIN {
            return None;
        }
        let mut raw = [0; MAX_PUBLISHED];
        raw[..ORIGIN_SIGNATURE].copy_from_slice(signature);
        raw[ORIGIN_SIGNATURE..ORIGIN_SIGNATURE + text.len()].copy_from_slice(text.as_bytes());
        Some(Self {
            len: u8::try_from(ORIGIN_SIGNATURE + text.len()).unwrap_or(u8::MAX),
            bytes: raw,
        })
    }

    pub fn signature_and_text(&self) -> Option<([u8; ORIGIN_SIGNATURE], &str)> {
        let bytes = self.as_bytes();
        if bytes.len() <= ORIGIN_SIGNATURE {
            return None;
        }
        let mut signature = [0; ORIGIN_SIGNATURE];
        signature.copy_from_slice(&bytes[..ORIGIN_SIGNATURE]);
        let text = std::str::from_utf8(&bytes[ORIGIN_SIGNATURE..]).ok()?;
        if text.is_empty() || !text.is_ascii() {
            return None;
        }
        Some((signature, text))
    }

    fn raw(raw: &[u8]) -> Option<Self> {
        if raw.is_empty() || raw.len() > MAX_ORIGIN {
            return None;
        }
        let mut bytes = [0; MAX_PUBLISHED];
        bytes[..raw.len()].copy_from_slice(raw);
        Some(Self {
            len: u8::try_from(raw.len()).unwrap_or(u8::MAX),
            bytes,
        })
    }

    pub fn clear() -> Self {
        Self {
            len: 0,
            bytes: [0; MAX_PUBLISHED],
        }
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..usize::from(self.len)]
    }

    pub fn text(&self) -> Option<&str> {
        if self.len == 0 {
            None
        } else {
            std::str::from_utf8(self.as_bytes()).ok()
        }
    }
}

impl fmt::Debug for PublishedOrigin {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some((_, text)) = self.signature_and_text() {
            return write!(formatter, "PublishedOrigin({text})");
        }
        match self.text() {
            Some(text) => write!(formatter, "PublishedOrigin({text})"),
            None => formatter.write_str("PublishedOrigin(none)"),
        }
    }
}

pub fn tunnel_lookup_mac(secret: &[u8; 32], gateway: &GatewayKey, nonce: &[u8; 32]) -> [u8; 32] {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret).expect("hmac accepts a 32 byte key");
    mac.update(b"nessa-tunnel-lookup-v1\0");
    mac.update(gateway);
    mac.update(nonce);
    let bytes = mac.finalize().into_bytes();
    let mut out = [0; 32];
    out.copy_from_slice(&bytes);
    out
}

impl fmt::Debug for RelayFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Serve { key } => write!(f, "Serve({})", key_id(key)),
            Self::Connect { key } => write!(f, "Connect({})", key_id(key)),
            Self::Accept { key, .. } => write!(f, "Accept({})", key_id(key)),
            Self::Challenge { .. } => f.write_str("Challenge"),
            Self::Proof { .. } => f.write_str("Proof"),
            Self::Registered => f.write_str("Registered"),
            Self::Incoming { .. } => f.write_str("Incoming"),
            Self::Ping => f.write_str("Ping"),
            Self::Pong => f.write_str("Pong"),
            Self::Joined => f.write_str("Joined"),
            Self::Offline => f.write_str("Offline"),
            Self::NoAnswer => f.write_str("NoAnswer"),
            Self::Publish { origin } => write!(f, "Publish({origin:?})"),
            Self::Lookup { key } => write!(f, "Lookup({})", key_id(key)),
            Self::Seal { .. } => f.write_str("Seal"),
            Self::Admit { .. } => f.write_str("Admit"),
            Self::Allow { .. } => f.write_str("Allow"),
            Self::Deny { .. } => f.write_str("Deny"),
            Self::Located { origin } => write!(f, "Located({origin:?})"),
            Self::Unlisted => f.write_str("Unlisted"),
            Self::Credential { bytes } => write!(f, "Credential({} bytes)", bytes.0.len()),
        }
    }
}

pub const MAX_RELAY_ADDRESS: usize = 255;

pub const DEFAULT_NATIVE_RELAY: &str = "relay.nessalabs.ai:443";

const RELAY_URL_SCHEME: &str = "tcp://";

#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct RelayAddress(String);

impl RelayAddress {
    pub fn default_hosted() -> Self {
        Self::try_from(DEFAULT_NATIVE_RELAY.to_owned()).expect("DEFAULT_NATIVE_RELAY is host:port")
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn url(&self) -> String {
        format!("{RELAY_URL_SCHEME}{}", self.0)
    }

    pub fn from_url(url: &str) -> Result<Self, String> {
        url.strip_prefix(RELAY_URL_SCHEME)
            .ok_or_else(|| "relay must be tcp://host:port".to_owned())
            .and_then(|address| Self::try_from(address.to_owned()))
    }
}

impl From<RelayAddress> for String {
    fn from(address: RelayAddress) -> Self {
        address.0
    }
}

impl TryFrom<String> for RelayAddress {
    type Error = String;
    fn try_from(address: String) -> Result<Self, Self::Error> {
        let refuse = || format!("relay must be host:port, at most {MAX_RELAY_ADDRESS} bytes");
        if address.len() > MAX_RELAY_ADDRESS
            || address.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(refuse());
        }
        match host_port(&address) {
            Some(port) if port != 0 => Ok(Self(address)),
            _ => Err(refuse()),
        }
    }
}

pub fn host_port(address: &str) -> Option<u16> {
    let (host, port) = address.rsplit_once(':')?;
    let host_ok = !host.is_empty()
        && match host.strip_prefix('[') {
            Some(bracketed) => bracketed
                .strip_suffix(']')
                .is_some_and(|v6| v6.parse::<std::net::Ipv6Addr>().is_ok()),
            None => !host.contains(':'),
        };
    host_ok.then(|| port.parse().ok()).flatten()
}

pub fn key_id(key: &GatewayKey) -> String {
    key[..4].iter().map(|byte| format!("{byte:02x}")).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelayRefusal {
    Offline,
    NoAnswer,
}

impl RelayRefusal {
    pub fn of(frame: RelayFrame) -> Option<Self> {
        match frame {
            RelayFrame::Offline => Some(Self::Offline),
            RelayFrame::NoAnswer => Some(Self::NoAnswer),
            _ => None,
        }
    }
    pub fn carried(error: &io::Error) -> Option<Self> {
        error
            .get_ref()
            .and_then(|inner| inner.downcast_ref::<Self>())
            .copied()
    }
}

impl From<RelayRefusal> for io::Error {
    fn from(refusal: RelayRefusal) -> Self {
        io::Error::new(io::ErrorKind::ConnectionRefused, refusal)
    }
}

impl fmt::Display for RelayRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Offline => "the gateway is not registered at the relay",
            Self::NoAnswer => "the gateway did not accept through the relay in time",
        })
    }
}

impl std::error::Error for RelayRefusal {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelayFrameError {
    Version(u8),
    Type(u8),
    Length { kind: u8, length: u16 },
}

impl fmt::Display for RelayFrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Version(version) => write!(f, "relay preamble version {version}"),
            Self::Type(kind) => write!(f, "unknown relay frame type {kind}"),
            Self::Length { kind, length } => {
                write!(f, "relay frame type {kind} cannot be {length} bytes long")
            }
        }
    }
}

impl std::error::Error for RelayFrameError {}

const SERVE: u8 = 1;
const CONNECT: u8 = 2;
const ACCEPT: u8 = 3;
const CHALLENGE: u8 = 4;
const PROOF: u8 = 5;
const REGISTERED: u8 = 6;
const INCOMING: u8 = 7;
const PING: u8 = 8;
const PONG: u8 = 9;
const JOINED: u8 = 10;
const OFFLINE: u8 = 11;
const NO_ANSWER: u8 = 12;
const PUBLISH: u8 = 13;
const LOOKUP: u8 = 14;
const SEAL: u8 = 15;
const ADMIT: u8 = 16;
const ALLOW: u8 = 17;
const DENY: u8 = 18;
const LOCATED: u8 = 19;
const UNLISTED: u8 = 20;
const CREDENTIAL: u8 = 21;

enum Body {
    Fixed(usize),
    AtMost(usize),
}

fn body_rule(kind: u8) -> Option<Body> {
    match kind {
        SERVE | CONNECT | CHALLENGE | LOOKUP | SEAL => Some(Body::Fixed(32)),
        ACCEPT => Some(Body::Fixed(48)),
        PROOF => Some(Body::Fixed(64)),
        INCOMING | ALLOW | DENY => Some(Body::Fixed(16)),
        ADMIT => Some(Body::Fixed(80)),
        REGISTERED | PING | PONG | JOINED | OFFLINE | NO_ANSWER | UNLISTED => Some(Body::Fixed(0)),
        PUBLISH | LOCATED => Some(Body::AtMost(MAX_PUBLISHED)),
        CREDENTIAL => Some(Body::AtMost(MAX_CREDENTIAL)),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    kind: u8,
    length: usize,
}

impl Header {
    pub fn body(self) -> usize {
        self.length
    }
}

pub fn parse_header(bytes: [u8; HEADER]) -> Result<Header, RelayFrameError> {
    let [version, kind, high, low] = bytes;
    if version != VERSION {
        return Err(RelayFrameError::Version(version));
    }
    let declared = u16::from_be_bytes([high, low]);
    let length = usize::from(declared);
    let length = match body_rule(kind).ok_or(RelayFrameError::Type(kind))? {
        Body::Fixed(expected) if length == expected => expected,
        Body::AtMost(max) if length <= max && (kind != CREDENTIAL || length > 0) => length,
        Body::Fixed(_) | Body::AtMost(_) => {
            return Err(RelayFrameError::Length {
                kind,
                length: declared,
            })
        }
    };
    Ok(Header { kind, length })
}

pub fn parse_body(header: Header, body: &[u8]) -> Result<RelayFrame, RelayFrameError> {
    if body.len() != header.length {
        return Err(RelayFrameError::Length {
            kind: header.kind,
            length: u16::try_from(body.len()).unwrap_or(u16::MAX),
        });
    }
    let array32 = |from: usize| -> [u8; 32] {
        let mut bytes = [0; 32];
        bytes.copy_from_slice(&body[from..from + 32]);
        bytes
    };
    let token = |from: usize| -> JoinToken {
        let mut bytes = [0; 16];
        bytes.copy_from_slice(&body[from..from + 16]);
        bytes
    };
    Ok(match header.kind {
        SERVE => RelayFrame::Serve { key: array32(0) },
        CONNECT => RelayFrame::Connect { key: array32(0) },
        ACCEPT => RelayFrame::Accept {
            key: array32(0),
            token: token(32),
        },
        CHALLENGE => RelayFrame::Challenge { nonce: array32(0) },
        PROOF => {
            let mut signature = [0; 64];
            signature.copy_from_slice(body);
            RelayFrame::Proof { signature }
        }
        REGISTERED => RelayFrame::Registered,
        INCOMING => RelayFrame::Incoming { token: token(0) },
        PING => RelayFrame::Ping,
        PONG => RelayFrame::Pong,
        JOINED => RelayFrame::Joined,
        OFFLINE => RelayFrame::Offline,
        NO_ANSWER => RelayFrame::NoAnswer,
        PUBLISH => RelayFrame::Publish {
            origin: Box::new(published(body)),
        },
        LOOKUP => RelayFrame::Lookup { key: array32(0) },
        SEAL => RelayFrame::Seal { mac: array32(0) },
        ADMIT => RelayFrame::Admit {
            token: token(0),
            nonce: array32(16),
            mac: array32(48),
        },
        ALLOW => RelayFrame::Allow { token: token(0) },
        DENY => RelayFrame::Deny { token: token(0) },
        LOCATED => RelayFrame::Located {
            origin: Box::new(published(body)),
        },
        UNLISTED => RelayFrame::Unlisted,
        CREDENTIAL => RelayFrame::Credential {
            bytes: Credential(body.to_vec()),
        },
        kind => return Err(RelayFrameError::Type(kind)),
    })
}

fn published(body: &[u8]) -> PublishedOrigin {
    let mut bytes = [0; MAX_PUBLISHED];
    bytes[..body.len()].copy_from_slice(body);
    PublishedOrigin {
        len: u8::try_from(body.len()).unwrap_or(u8::MAX),
        bytes,
    }
}

impl RelayFrame {
    pub fn encode(&self) -> Vec<u8> {
        let (kind, body): (u8, &[&[u8]]) = match self {
            Self::Serve { key } => (SERVE, &[key]),
            Self::Connect { key } => (CONNECT, &[key]),
            Self::Accept { key, token } => (ACCEPT, &[key, token]),
            Self::Challenge { nonce } => (CHALLENGE, &[nonce]),
            Self::Proof { signature } => (PROOF, &[signature]),
            Self::Registered => (REGISTERED, &[]),
            Self::Incoming { token } => (INCOMING, &[token]),
            Self::Ping => (PING, &[]),
            Self::Pong => (PONG, &[]),
            Self::Joined => (JOINED, &[]),
            Self::Offline => (OFFLINE, &[]),
            Self::NoAnswer => (NO_ANSWER, &[]),
            Self::Publish { origin } => (PUBLISH, &[origin.as_bytes()]),
            Self::Lookup { key } => (LOOKUP, &[key]),
            Self::Seal { mac } => (SEAL, &[mac]),
            Self::Admit { token, nonce, mac } => (ADMIT, &[token, nonce, mac]),
            Self::Allow { token } => (ALLOW, &[token]),
            Self::Deny { token } => (DENY, &[token]),
            Self::Located { origin } => (LOCATED, &[origin.as_bytes()]),
            Self::Unlisted => (UNLISTED, &[]),
            Self::Credential { bytes } => (CREDENTIAL, &[bytes.as_bytes()]),
        };
        let length: usize = body.iter().map(|part| part.len()).sum();
        let mut bytes = Vec::with_capacity(HEADER + length);
        let length = u16::try_from(length).expect("every relay frame body fits in two bytes");
        bytes.push(VERSION);
        bytes.push(kind);
        bytes.extend_from_slice(&length.to_be_bytes());
        for part in body {
            bytes.extend_from_slice(part);
        }
        bytes
    }
}

pub fn read_frame(stream: &mut impl Read) -> io::Result<RelayFrame> {
    let mut header = [0; HEADER];
    stream.read_exact(&mut header)?;
    let header = parse_header(header).map_err(invalid)?;
    let mut body = [0; MAX_FRAME - HEADER];
    let body = &mut body[..header.body()];
    stream.read_exact(body)?;
    parse_body(header, body).map_err(invalid)
}

pub fn write_frame(stream: &mut impl Write, frame: &RelayFrame) -> io::Result<()> {
    stream.write_all(&frame.encode())?;
    stream.flush()
}

pub fn join_blocking(stream: &mut (impl Read + Write), key: GatewayKey) -> io::Result<()> {
    write_frame(stream, &RelayFrame::Connect { key })?;
    match read_frame(stream)? {
        RelayFrame::Joined => Ok(()),
        other => Err(RelayRefusal::of(other)
            .map_or_else(|| io::ErrorKind::InvalidData.into(), io::Error::from)),
    }
}

fn invalid(error: RelayFrameError) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error)
}

pub mod wire;

#[cfg(test)]
#[path = "../tests/relay/frames.rs"]
mod tests;
