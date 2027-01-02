use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;

use crate::application::{https_url, OAuthCallFailure, OAuthHttp, OAuthResponse};
use nessa_https_archives::infrastructure::https_archives::install_tls_backend;
use nessa_mcp_protocol::NEWEST_INITIALIZE_VERSION;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const CALL_TIMEOUT: Duration = Duration::from_secs(30);
const BODY_LIMIT: usize = 1_048_576;
const MAX_ADDRESSES: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkScope {
    LocalDesktop,
    HostedPublicOnly,
}

#[async_trait]
trait HostResolver: Send + Sync {
    async fn resolve(&self, host: &str, port: u16) -> Result<Vec<IpAddr>, OAuthCallFailure>;
}

struct SystemHostResolver;

#[async_trait]
impl HostResolver for SystemHostResolver {
    async fn resolve(&self, host: &str, port: u16) -> Result<Vec<IpAddr>, OAuthCallFailure> {
        let addresses = tokio::net::lookup_host((host, port))
            .await
            .map_err(|_| OAuthCallFailure::NotSent)?;
        let mut result = Vec::new();
        for address in addresses {
            if result.len() == MAX_ADDRESSES {
                return Err(OAuthCallFailure::NotSent);
            }
            result.push(address.ip());
        }
        Ok(result)
    }
}

pub struct HttpsOAuth {
    client: reqwest::Client,
    scope: NetworkScope,
    connect_timeout: Duration,
    total_timeout: Duration,
    body_limit: usize,
    resolver: Arc<dyn HostResolver>,
}

impl HttpsOAuth {
    pub fn new() -> Option<Self> {
        Self::with_scope(NetworkScope::LocalDesktop)
    }

    pub fn hosted() -> Option<Self> {
        Self::with_scope(NetworkScope::HostedPublicOnly)
    }

    pub fn with_scope(scope: NetworkScope) -> Option<Self> {
        Self::build(
            scope,
            CONNECT_TIMEOUT,
            CALL_TIMEOUT,
            BODY_LIMIT,
            Arc::new(SystemHostResolver),
        )
    }

    fn build(
        scope: NetworkScope,
        connect: Duration,
        total: Duration,
        body_limit: usize,
        resolver: Arc<dyn HostResolver>,
    ) -> Option<Self> {
        install_tls_backend();
        let mut builder = reqwest::Client::builder()
            .connect_timeout(connect)
            .timeout(total)
            .redirect(reqwest::redirect::Policy::none());
        if scope == NetworkScope::HostedPublicOnly {
            builder = builder.https_only(true).no_proxy();
        }
        builder.build().ok().map(|client| Self {
            client,
            scope,
            connect_timeout: connect,
            total_timeout: total,
            body_limit,
            resolver,
        })
    }

    #[cfg(test)]
    fn bounded(timeout: Duration, body_limit: usize) -> Self {
        let connect = (timeout / 4).max(Duration::from_millis(50));
        Self::build(
            NetworkScope::LocalDesktop,
            connect,
            timeout,
            body_limit,
            Arc::new(SystemHostResolver),
        )
        .expect("oauth client")
    }

    #[cfg(test)]
    fn hosted_with_resolver(resolver: Arc<dyn HostResolver>) -> Self {
        Self::build(
            NetworkScope::HostedPublicOnly,
            Duration::from_secs(2),
            Duration::from_secs(5),
            BODY_LIMIT,
            resolver,
        )
        .expect("hosted oauth client")
    }

    async fn client_for(&self, url: &str) -> Result<reqwest::Client, OAuthCallFailure> {
        if !allowed(url, self.scope) {
            return Err(OAuthCallFailure::NotSent);
        }
        if self.scope == NetworkScope::LocalDesktop {
            return Ok(self.client.clone());
        }
        let parsed = url::Url::parse(url).map_err(|_| OAuthCallFailure::NotSent)?;
        let port = parsed
            .port_or_known_default()
            .ok_or(OAuthCallFailure::NotSent)?;
        match parsed.host() {
            Some(url::Host::Ipv4(ip)) => {
                if !public_address(IpAddr::V4(ip)) {
                    return Err(OAuthCallFailure::NotSent);
                }
                Ok(self.client.clone())
            }
            Some(url::Host::Ipv6(ip)) => {
                if !public_address(IpAddr::V6(ip)) {
                    return Err(OAuthCallFailure::NotSent);
                }
                Ok(self.client.clone())
            }
            Some(url::Host::Domain(domain)) => {
                let addresses = nessa_timer::clock::timeout(
                    self.connect_timeout,
                    self.resolver.resolve(domain, port),
                )
                .await
                .map_err(|_| OAuthCallFailure::NotSent)??;
                if addresses.is_empty()
                    || addresses.len() > MAX_ADDRESSES
                    || addresses.iter().any(|ip| !public_address(*ip))
                {
                    return Err(OAuthCallFailure::NotSent);
                }
                let socket_addrs: Vec<SocketAddr> = addresses
                    .into_iter()
                    .map(|ip| SocketAddr::new(ip, port))
                    .collect();
                reqwest::Client::builder()
                    .https_only(true)
                    .no_proxy()
                    .connect_timeout(self.connect_timeout)
                    .timeout(self.total_timeout)
                    .redirect(reqwest::redirect::Policy::none())
                    .resolve_to_addrs(domain, &socket_addrs)
                    .build()
                    .map_err(|_| OAuthCallFailure::NotSent)
            }
            None => Err(OAuthCallFailure::NotSent),
        }
    }
}

#[async_trait]
impl OAuthHttp for HttpsOAuth {
    async fn get(&self, url: &str) -> Result<OAuthResponse, OAuthCallFailure> {
        self.call(reqwest::Method::GET, url, None, None).await
    }

    async fn probe(&self, url: &str) -> Result<OAuthResponse, OAuthCallFailure> {
        let client = self.client_for(url).await?;
        let initialize = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": NEWEST_INITIALIZE_VERSION,
                "capabilities": {},
                "clientInfo": {"name": "nessa-connector-probe", "version": env!("CARGO_PKG_VERSION")},
            },
        });
        let response = match client
            .post(url)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .header(
                reqwest::header::ACCEPT,
                "application/json, text/event-stream",
            )
            .body(initialize.to_string())
            .send()
            .await
        {
            Ok(response) => response,
            Err(error) => return Err(classify_send(&error)),
        };
        let status = response.status().as_u16();
        let header = |name: &str| {
            response
                .headers()
                .get(name)
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned)
        };
        let www_authenticate = header(reqwest::header::WWW_AUTHENTICATE.as_str());
        let session = header("mcp-session-id");
        drop(response);
        if let Some(session) = session {
            let _closed = client
                .delete(url)
                .header("mcp-session-id", session)
                .send()
                .await;
        }
        Ok(OAuthResponse {
            status,
            body: String::new(),
            www_authenticate,
        })
    }

    async fn post_form(&self, url: &str, body: &str) -> Result<OAuthResponse, OAuthCallFailure> {
        self.call(
            reqwest::Method::POST,
            url,
            Some("application/x-www-form-urlencoded"),
            Some(body),
        )
        .await
    }

    async fn post_json(&self, url: &str, body: &str) -> Result<OAuthResponse, OAuthCallFailure> {
        self.call(
            reqwest::Method::POST,
            url,
            Some("application/json"),
            Some(body),
        )
        .await
    }
}

impl HttpsOAuth {
    async fn call(
        &self,
        method: reqwest::Method,
        url: &str,
        content_type: Option<&str>,
        body: Option<&str>,
    ) -> Result<OAuthResponse, OAuthCallFailure> {
        let client = self.client_for(url).await?;
        let mut request = client.request(method, url);
        if let Some(content_type) = content_type {
            request = request.header(reqwest::header::CONTENT_TYPE, content_type);
        }
        if let Some(body) = body {
            request = request.body(body.to_owned());
        }
        let mut response = match request.send().await {
            Ok(response) => response,
            Err(error) => return Err(classify_send(&error)),
        };
        let status = response.status().as_u16();
        let www_authenticate = response
            .headers()
            .get(reqwest::header::WWW_AUTHENTICATE)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let mut collected = Vec::new();
        loop {
            match response.chunk().await {
                Ok(Some(chunk)) => {
                    if collected.len().saturating_add(chunk.len()) > self.body_limit {
                        return Err(OAuthCallFailure::Lost);
                    }
                    collected.extend_from_slice(&chunk);
                }
                Ok(None) => break,
                Err(_) => return Err(OAuthCallFailure::Lost),
            }
        }
        let body = String::from_utf8(collected).map_err(|_| OAuthCallFailure::Lost)?;
        Ok(OAuthResponse {
            status,
            body,
            www_authenticate,
        })
    }
}

fn classify_send(error: &reqwest::Error) -> OAuthCallFailure {
    if error.is_builder() || error.is_connect() || connection_refused(error) {
        OAuthCallFailure::NotSent
    } else {
        OAuthCallFailure::Lost
    }
}

fn connection_refused(error: &(dyn std::error::Error + 'static)) -> bool {
    let mut current = Some(error);
    while let Some(item) = current {
        if let Some(io) = item.downcast_ref::<std::io::Error>() {
            if io.kind() == std::io::ErrorKind::ConnectionRefused
                || io.raw_os_error() == Some(10061)
            {
                return true;
            }
        }
        current = item.source();
    }
    false
}

fn allowed(url: &str, scope: NetworkScope) -> bool {
    if https_url(url) {
        return true;
    }
    if scope == NetworkScope::HostedPublicOnly {
        return false;
    }
    let Ok(parsed) = url::Url::parse(url) else {
        return false;
    };
    parsed.scheme() == "http"
        && matches!(
            parsed.host_str(),
            Some("localhost") | Some("127.0.0.1") | Some("::1") | Some("[::1]")
        )
}

fn public_address(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => public_v4(ip),
        IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
            Some(ip) => public_v4(ip),
            None => public_v6(ip),
        },
    }
}

fn public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    (1..224).contains(&a)
        && a != 10
        && a != 127
        && !(a == 100 && (64..128).contains(&b))
        && !(a == 169 && b == 254)
        && !(a == 172 && (16..32).contains(&b))
        && !(a == 192 && ((b == 0 && (c == 0 || c == 2)) || b == 168 || (b == 88 && c == 99)))
        && !(a == 198 && (b == 18 || b == 19 || (b == 51 && c == 100)))
        && !(a == 203 && b == 0 && c == 113)
}

fn public_v6(ip: Ipv6Addr) -> bool {
    let s = ip.segments();
    (s[0] & 0xe000) == 0x2000
        && !(s[0] == 0x2001 && (s[1] < 0x0200 || s[1] == 0x0db8))
        && s[0] != 0x2002
        && !(s[0] == 0x3fff && s[1] < 0x1000)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use crate::application::OAuthCallFailure;

    struct StaticResolver(Vec<IpAddr>);

    #[async_trait]
    impl HostResolver for StaticResolver {
        async fn resolve(&self, _host: &str, _port: u16) -> Result<Vec<IpAddr>, OAuthCallFailure> {
            Ok(self.0.clone())
        }
    }

    #[test]
    fn http_ipv6_loopback_is_allowed_in_local_desktop_and_rejected_in_hosted() {
        assert!(allowed("http://[::1]/mcp", NetworkScope::LocalDesktop));
        assert!(allowed("http://[::1]:9/mcp", NetworkScope::LocalDesktop));
        assert!(allowed("http://localhost/mcp", NetworkScope::LocalDesktop));
        assert!(allowed("http://127.0.0.1/mcp", NetworkScope::LocalDesktop));
        assert!(allowed(
            "https://mcp.example/mcp",
            NetworkScope::LocalDesktop
        ));
        assert!(!allowed("http://192.0.2.1/mcp", NetworkScope::LocalDesktop));
        assert!(!allowed(
            "http://[2001:db8::1]/mcp",
            NetworkScope::LocalDesktop
        ));

        assert!(!allowed("http://[::1]/mcp", NetworkScope::HostedPublicOnly));
        assert!(!allowed(
            "http://localhost/mcp",
            NetworkScope::HostedPublicOnly
        ));
        assert!(!allowed(
            "http://127.0.0.1/mcp",
            NetworkScope::HostedPublicOnly
        ));
        assert!(allowed(
            "https://mcp.example/mcp",
            NetworkScope::HostedPublicOnly
        ));
    }

    #[test]
    fn public_address_rejects_private_cgnat_loopback_imds_and_ula_ranges() {
        for blocked in [
            "0.0.0.0",
            "10.0.0.1",
            "100.64.0.1",
            "100.127.255.254",
            "127.0.0.1",
            "169.254.169.254",
            "172.16.0.1",
            "192.168.1.1",
            "224.0.0.1",
            "::1",
            "::",
            "fc00::1",
            "fd12:3456::1",
            "fe80::1",
            "::ffff:169.254.169.254",
            "::ffff:10.0.0.1",
            "::ffff:127.0.0.1",
        ] {
            let ip: IpAddr = blocked.parse().unwrap();
            assert!(!public_address(ip), "expected {blocked} to be rejected");
        }
        for ok in ["1.1.1.1", "8.8.8.8", "93.184.216.34", "2606:2800:220:1::"] {
            let ip: IpAddr = ok.parse().unwrap();
            assert!(public_address(ip), "expected {ok} to be allowed");
        }
    }

    #[tokio::test]
    async fn hosted_scope_rejects_localhost_and_private_dns_resolutions() {
        let hosted = HttpsOAuth::hosted().expect("hosted client");
        assert_eq!(
            hosted.get("http://localhost:8080/mcp").await,
            Err(OAuthCallFailure::NotSent)
        );
        assert_eq!(
            hosted.probe("http://127.0.0.1:8080/mcp").await,
            Err(OAuthCallFailure::NotSent)
        );
        assert_eq!(
            hosted
                .get("https://169.254.169.254/latest/meta-data/")
                .await,
            Err(OAuthCallFailure::NotSent)
        );
        assert_eq!(
            hosted.get("https://[::ffff:169.254.169.254]/").await,
            Err(OAuthCallFailure::NotSent)
        );
        assert_eq!(
            hosted.get("https://[fd00::1]/mcp").await,
            Err(OAuthCallFailure::NotSent)
        );

        let imds_resolver =
            HttpsOAuth::hosted_with_resolver(Arc::new(StaticResolver(vec!["169.254.169.254"
                .parse()
                .unwrap()])));
        assert_eq!(
            imds_resolver.get("https://evil.example/mcp").await,
            Err(OAuthCallFailure::NotSent)
        );
        assert_eq!(
            imds_resolver.probe("https://evil.example/mcp").await,
            Err(OAuthCallFailure::NotSent)
        );

        let mixed_resolver = HttpsOAuth::hosted_with_resolver(Arc::new(StaticResolver(vec![
            "93.184.216.34".parse().unwrap(),
            "10.0.0.5".parse().unwrap(),
        ])));
        assert_eq!(
            mixed_resolver.get("https://dual.example/mcp").await,
            Err(OAuthCallFailure::NotSent)
        );

        let empty_resolver = HttpsOAuth::hosted_with_resolver(Arc::new(StaticResolver(vec![])));
        assert_eq!(
            empty_resolver.get("https://empty.example/mcp").await,
            Err(OAuthCallFailure::NotSent)
        );
    }

    #[test]
    fn a_refused_io_error_buried_in_the_source_chain_is_refused() {
        #[derive(Debug)]
        struct Wrap(std::io::Error);
        impl std::fmt::Display for Wrap {
            fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                output.write_str("wrapped")
            }
        }
        impl std::error::Error for Wrap {
            fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
                Some(&self.0)
            }
        }
        let wrapped = Wrap(std::io::Error::new(
            std::io::ErrorKind::ConnectionRefused,
            "refused",
        ));
        assert!(connection_refused(&wrapped));
    }

    #[test]
    fn windows_connection_refused_code_is_refused_even_when_the_kind_is_not() {
        let refused = std::io::Error::from_raw_os_error(10061);
        assert!(connection_refused(&refused));
        let timeout = std::io::Error::new(std::io::ErrorKind::TimedOut, "timed out");
        assert!(!connection_refused(&timeout));
    }

    async fn read_headers(stream: &mut tokio::net::TcpStream) {
        let mut buf = Vec::new();
        let mut tmp = [0_u8; 1024];
        loop {
            let read = stream.read(&mut tmp).await.unwrap();
            if read == 0 {
                break;
            }
            buf.extend_from_slice(&tmp[..read]);
            if buf.windows(4).any(|mark| mark == b"\r\n\r\n") {
                break;
            }
        }
    }

    #[tokio::test]
    async fn a_stalled_peer_returns_within_the_call_timeout() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            read_headers(&mut stream).await;
            std::future::pending::<()>().await;
        });
        let client = HttpsOAuth::bounded(Duration::from_millis(200), 64);
        let started = std::time::Instant::now();
        let result = client.get(&format!("http://127.0.0.1:{port}/probe")).await;
        assert!(started.elapsed() < Duration::from_secs(2));
        assert_eq!(result, Err(OAuthCallFailure::Lost));
    }

    #[tokio::test]
    async fn a_refused_connection_is_not_sent() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let client = HttpsOAuth::bounded(Duration::from_millis(500), 64);
        let result = client.get(&format!("http://127.0.0.1:{port}/probe")).await;
        assert_eq!(result, Err(OAuthCallFailure::NotSent));
    }

    async fn request_head(stream: &mut tokio::net::TcpStream) -> String {
        let mut buf = Vec::new();
        let mut tmp = [0_u8; 1024];
        while !buf.windows(4).any(|mark| mark == b"\r\n\r\n") {
            let read = stream.read(&mut tmp).await.unwrap();
            if read == 0 {
                break;
            }
            buf.extend_from_slice(&tmp[..read]);
        }
        String::from_utf8_lossy(&buf).to_lowercase()
    }

    #[tokio::test]
    async fn a_probe_initializes_a_session_server_and_closes_its_session() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let (closed, mut closes) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let closed = closed.clone();
                tokio::spawn(async move {
                    let head = request_head(&mut stream).await;
                    if head.starts_with("post ") && head.contains("text/event-stream") {
                        let answer = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nmcp-session-id: s-1\r\n\r\n: open\n\n";
                        let _ = stream.write_all(answer.as_bytes()).await;
                        std::future::pending::<()>().await;
                    } else if head.starts_with("delete ") {
                        let _ = closed.send(head.contains("mcp-session-id: s-1"));
                        let answer =
                            "HTTP/1.1 200 OK\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
                        let _ = stream.write_all(answer.as_bytes()).await;
                    } else {
                        let answer = "HTTP/1.1 400 Bad Request\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
                        let _ = stream.write_all(answer.as_bytes()).await;
                    }
                });
            }
        });
        let client = HttpsOAuth::bounded(Duration::from_secs(2), 64);
        let started = std::time::Instant::now();
        let probed = client
            .probe(&format!("http://127.0.0.1:{port}/mcp"))
            .await
            .unwrap();
        assert_eq!(probed.status, 200);
        assert!(started.elapsed() < Duration::from_secs(1));
        assert_eq!(closes.recv().await, Some(true));
    }

    #[tokio::test]
    async fn a_body_past_the_limit_is_not_kept() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            read_headers(&mut stream).await;
            let body = "x".repeat(200);
            let response = format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes()).await;
        });
        let client = HttpsOAuth::bounded(Duration::from_secs(2), 32);
        let result = client.get(&format!("http://127.0.0.1:{port}/")).await;
        assert_eq!(result, Err(OAuthCallFailure::Lost));
    }
}
