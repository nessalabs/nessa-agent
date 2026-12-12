use std::fmt;

use nessa_host_pattern::EndpointHost;

/// Why a proxy endpoint was rejected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProxyError {
    /// The port is 0.
    Port,
}

impl fmt::Display for ProxyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("proxy port is 0")
    }
}

impl std::error::Error for ProxyError {}

/// How the webview reaches the proxy. wry 0.55 has these two and no TLS-to-proxy kind.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum ProxyScheme {
    /// HTTP CONNECT, wry's `ProxyConfig::Http`.
    Http,
    /// SOCKS5, wry's `ProxyConfig::Socks5`.
    Socks5,
}

impl ProxyScheme {
    /// `http` or `socks5`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Http => "http",
            Self::Socks5 => "socks5",
        }
    }

    /// Parse `http` or `socks5`.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "http" => Some(Self::Http),
            "socks5" => Some(Self::Socks5),
            _ => None,
        }
    }
}

impl fmt::Display for ProxyScheme {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// A proxy endpoint safe to hand to wry.
///
/// macOS wry 0.55 unwraps `nw_endpoint_t::try_from`, which fails when the host
/// or the port string is empty or contains a NUL. The host stored here is a
/// normalized [`EndpointHost`] and the port is 1–65535, so both strings are
/// non-empty and free of NUL.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProxyConfig {
    scheme: ProxyScheme,
    host: EndpointHost,
    port: u16,
}

impl ProxyConfig {
    /// `scheme` plus a parsed host and a port that is not 0.
    pub fn new(scheme: ProxyScheme, host: EndpointHost, port: u16) -> Result<Self, ProxyError> {
        if port == 0 {
            return Err(ProxyError::Port);
        }
        Ok(Self { scheme, host, port })
    }

    /// HTTP CONNECT or SOCKS5.
    pub fn scheme(&self) -> ProxyScheme {
        self.scheme
    }

    /// The normalized host, without brackets.
    pub fn host(&self) -> &EndpointHost {
        &self.host
    }

    /// The port, from 1 to 65535.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Host string for `nw_endpoint_create_host`: no brackets, no NUL.
    pub fn wry_host(&self) -> String {
        self.host.to_string()
    }

    /// `host:port`, or `[ipv6]:port` when the host is IPv6.
    ///
    /// Linux and Windows wry interpolate the host into a URL. An IPv6 host
    /// needs brackets there. macOS wants [`Self::wry_host`] instead.
    pub fn url_authority(&self) -> String {
        match self.host.ip() {
            Some(addr) if addr.is_ipv6() => format!("[{addr}]:{}", self.port),
            _ => format!("{}:{}", self.host, self.port),
        }
    }
}
