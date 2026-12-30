use async_trait::async_trait;
use futures_util::StreamExt;
use nessa_agent_ports::agent_execution::mcp_servers::{
    HeaderWait, HttpBody, HttpChunks, HttpExchange, HttpFailure, HttpMethod, HttpRequest,
    HttpResponse,
};
use nessa_https_archives::infrastructure::https_archives::install_tls_backend;
use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    pin::Pin,
    sync::Arc,
    time::Duration,
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const RESPONSE_HEADERS_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_RESOLVED_ADDRESSES: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkScope {
    /// Local desktop gateway: loopback and LAN MCP servers are permitted.
    LocalDesktop,
    /// Hosted / team gateway: HTTPS only, no ambient proxy, DNS-pinned public IPs only.
    HostedPublicOnly,
}

#[async_trait]
trait HostResolver: Send + Sync {
    async fn resolve(&self, host: &str, port: u16) -> Result<Vec<SocketAddr>, HttpFailure>;
}

struct SystemHostResolver;

#[async_trait]
impl HostResolver for SystemHostResolver {
    async fn resolve(&self, host: &str, port: u16) -> Result<Vec<SocketAddr>, HttpFailure> {
        let resolved = tokio::net::lookup_host((host, port))
            .await
            .map_err(|_| HttpFailure::Unreachable)?;
        let mut addresses = Vec::new();
        for address in resolved {
            if addresses.len() == MAX_RESOLVED_ADDRESSES {
                return Err(HttpFailure::Unreachable);
            }
            addresses.push(address);
        }
        Ok(addresses)
    }
}

pub struct ReqwestExchange {
    client: reqwest::Client,
    header_timeout: Duration,
    scope: NetworkScope,
    resolver: Arc<dyn HostResolver>,
}

impl ReqwestExchange {
    pub fn new() -> Option<Self> {
        Self::with_scope(NetworkScope::LocalDesktop)
    }

    pub fn hosted() -> Option<Self> {
        Self::with_scope(NetworkScope::HostedPublicOnly)
    }

    pub fn with_scope(scope: NetworkScope) -> Option<Self> {
        Self::bounded_with_scope(RESPONSE_HEADERS_TIMEOUT, scope, Arc::new(SystemHostResolver))
    }

    #[cfg(test)]
    fn bounded(header_timeout: Duration) -> Option<Self> {
        Self::bounded_with_scope(
            header_timeout,
            NetworkScope::LocalDesktop,
            Arc::new(SystemHostResolver),
        )
    }

    fn bounded_with_scope(
        header_timeout: Duration,
        scope: NetworkScope,
        resolver: Arc<dyn HostResolver>,
    ) -> Option<Self> {
        install_tls_backend();
        base_client_builder(scope)
            .build()
            .ok()
            .map(|client| Self {
                client,
                header_timeout,
                scope,
                resolver,
            })
    }

    async fn client_for(&self, raw_url: &str) -> Result<reqwest::Client, HttpFailure> {
        match self.scope {
            NetworkScope::LocalDesktop => Ok(self.client.clone()),
            NetworkScope::HostedPublicOnly => {
                let url = reqwest::Url::parse(raw_url).map_err(|_| HttpFailure::Unreachable)?;
                if url.scheme() != "https" {
                    return Err(HttpFailure::Unreachable);
                }
                let host = url.host_str().ok_or(HttpFailure::Unreachable)?;
                let literal = host.trim_start_matches('[').trim_end_matches(']');
                if let Ok(ip) = literal.parse::<IpAddr>() {
                    if !public_address(ip) {
                        return Err(HttpFailure::Unreachable);
                    }
                    return Ok(self.client.clone());
                }
                let port = url.port_or_known_default().unwrap_or(443);
                let addresses = self.resolver.resolve(host, port).await?;
                if addresses.is_empty()
                    || addresses.len() > MAX_RESOLVED_ADDRESSES
                    || addresses.iter().any(|addr| !public_address(addr.ip()))
                {
                    return Err(HttpFailure::Unreachable);
                }
                base_client_builder(NetworkScope::HostedPublicOnly)
                    .resolve_to_addrs(host, &addresses)
                    .build()
                    .map_err(|_| HttpFailure::Unreachable)
            }
        }
    }
}

fn base_client_builder(scope: NetworkScope) -> reqwest::ClientBuilder {
    let builder = reqwest::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none());
    match scope {
        NetworkScope::LocalDesktop => builder,
        NetworkScope::HostedPublicOnly => builder.https_only(true).no_proxy(),
    }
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
        && !(a == 192 && (b == 0 || b == 168 || (b == 88 && c == 99)))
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

struct Chunks {
    stream: Pin<Box<dyn futures_util::Stream<Item = Result<Vec<u8>, HttpFailure>> + Send>>,
}

#[async_trait]
impl HttpChunks for Chunks {
    async fn next(&mut self) -> Result<Option<Vec<u8>>, HttpFailure> {
        match self.stream.next().await {
            Some(Ok(bytes)) => Ok(Some(bytes)),
            Some(Err(failure)) => Err(failure),
            None => Ok(None),
        }
    }
}

#[async_trait]
impl HttpExchange for ReqwestExchange {
    async fn exchange(&self, request: HttpRequest) -> Result<HttpResponse, HttpFailure> {
        let method = match request.method {
            HttpMethod::Get => reqwest::Method::GET,
            HttpMethod::Post => reqwest::Method::POST,
            HttpMethod::Delete => reqwest::Method::DELETE,
        };
        let mut headers = reqwest::header::HeaderMap::new();
        for (name, value) in &request.headers {
            let name = reqwest::header::HeaderName::from_bytes(name.as_bytes())
                .map_err(|_| HttpFailure::Unreachable)?;
            let value = reqwest::header::HeaderValue::from_str(value)
                .map_err(|_| HttpFailure::Unreachable)?;
            headers.append(name, value);
        }
        let sending = async {
            let client = self.client_for(&request.url).await?;
            client
                .request(method, &request.url)
                .headers(headers)
                .body(request.body)
                .send()
                .await
                .map_err(|_| HttpFailure::Unreachable)
        };
        let response = match request.header_wait {
            HeaderWait::Bounded => nessa_timer::clock::timeout(self.header_timeout, sending)
                .await
                .map_err(|_| HttpFailure::Unreachable)??,
            HeaderWait::UntilAnswered => sending.await?,
        };
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .filter_map(|(name, value)| {
                value
                    .to_str()
                    .ok()
                    .map(|value| (name.as_str().to_owned(), value.to_owned()))
            })
            .collect();
        let stream = response.bytes_stream().map(|chunk| {
            chunk
                .map(|bytes| bytes.to_vec())
                .map_err(|_| HttpFailure::Unreachable)
        });
        Ok(HttpResponse {
            status,
            headers,
            body: HttpBody::Stream(Box::new(Chunks {
                stream: Box::pin(stream),
            })),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    async fn serve(body: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 1024];
            let _ = socket.read(&mut buf).await;
            socket.write_all(body.as_bytes()).await.unwrap();
        });
        format!("http://127.0.0.1:{port}/mcp")
    }

    #[tokio::test]
    async fn a_redirect_is_a_status_and_is_not_followed() {
        let url = serve(
            "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/other\r\nContent-Length: 0\r\n\r\n",
        )
        .await;
        let exchange = ReqwestExchange::new().expect("client");
        let response = exchange
            .exchange(HttpRequest {
                method: HttpMethod::Post,
                url,
                headers: Vec::new(),
                body: b"{}".to_vec(),
                header_wait: HeaderWait::Bounded,
            })
            .await
            .expect("status");
        assert_eq!(response.status, 302);
        assert_eq!(
            response.header("location"),
            Some("http://127.0.0.1:1/other")
        );
    }

    #[tokio::test]
    async fn a_json_body_is_delivered_whole() {
        let url = serve(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{}",
        )
        .await;
        let exchange = ReqwestExchange::new().expect("client");
        let response = exchange
            .exchange(HttpRequest {
                method: HttpMethod::Get,
                url,
                headers: Vec::new(),
                body: Vec::new(),
                header_wait: HeaderWait::Bounded,
            })
            .await
            .expect("status");
        assert_eq!(response.status, 200);
        assert_eq!(response.bytes(16).await.unwrap(), b"{}");
    }

    #[tokio::test]
    async fn a_peer_that_never_sends_headers_is_unreachable() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = [0_u8; 1024];
            let _ = socket.read(&mut buf).await;
            std::future::pending::<()>().await;
        });
        let exchange = ReqwestExchange::bounded(Duration::from_millis(200)).expect("client");
        let started = std::time::Instant::now();
        let result = exchange
            .exchange(HttpRequest {
                method: HttpMethod::Post,
                url: format!("http://127.0.0.1:{port}/mcp"),
                headers: Vec::new(),
                body: b"{}".to_vec(),
                header_wait: HeaderWait::Bounded,
            })
            .await;
        assert!(started.elapsed() < Duration::from_secs(2));
        assert!(matches!(result, Err(HttpFailure::Unreachable)));
    }

    #[tokio::test]
    async fn a_call_waits_for_headers_past_the_bound() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = [0_u8; 1024];
            let _ = socket.read(&mut buf).await;
            nessa_timer::clock::sleep(Duration::from_millis(400)).await;
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{}")
                .await
                .unwrap();
        });
        let exchange = ReqwestExchange::bounded(Duration::from_millis(100)).expect("client");
        let response = exchange
            .exchange(HttpRequest {
                method: HttpMethod::Post,
                url: format!("http://127.0.0.1:{port}/mcp"),
                headers: Vec::new(),
                body: b"{}".to_vec(),
                header_wait: HeaderWait::UntilAnswered,
            })
            .await
            .expect("answer");
        assert_eq!(response.bytes(16).await.unwrap(), b"{}");
    }

    #[tokio::test]
    async fn a_body_after_the_header_timeout_is_still_read() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = [0_u8; 1024];
            let _ = socket.read(&mut buf).await;
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n")
                .await
                .unwrap();
            nessa_timer::clock::sleep(Duration::from_millis(400)).await;
            socket.write_all(b"{}").await.unwrap();
        });
        let exchange = ReqwestExchange::bounded(Duration::from_millis(150)).expect("client");
        let response = exchange
            .exchange(HttpRequest {
                method: HttpMethod::Post,
                url: format!("http://127.0.0.1:{port}/mcp"),
                headers: Vec::new(),
                body: b"{}".to_vec(),
                header_wait: HeaderWait::Bounded,
            })
            .await
            .expect("headers");
        assert_eq!(response.bytes(16).await.unwrap(), b"{}");
    }

    struct FixedResolver(Vec<SocketAddr>);

    #[async_trait]
    impl HostResolver for FixedResolver {
        async fn resolve(&self, _host: &str, _port: u16) -> Result<Vec<SocketAddr>, HttpFailure> {
            Ok(self.0.clone())
        }
    }

    #[tokio::test]
    async fn hosted_scope_rejects_loopback_http_and_private_ip_literals() {
        let url = serve(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{}",
        )
        .await;
        let hosted = ReqwestExchange::hosted().expect("hosted client");
        for blocked in [
            url,
            "https://127.0.0.1/mcp".to_owned(),
            "https://169.254.169.254/latest/meta-data".to_owned(),
            "https://10.0.0.1/mcp".to_owned(),
            "https://100.64.0.1/mcp".to_owned(),
            "https://[::1]/mcp".to_owned(),
            "https://[::ffff:169.254.169.254]/mcp".to_owned(),
            "https://[fc00::1]/mcp".to_owned(),
        ] {
            let result = hosted
                .exchange(HttpRequest {
                    method: HttpMethod::Post,
                    url: blocked.clone(),
                    headers: Vec::new(),
                    body: b"{}".to_vec(),
                    header_wait: HeaderWait::Bounded,
                })
                .await;
            assert!(
                matches!(result, Err(HttpFailure::Unreachable)),
                "expected hosted scope to reject {blocked}"
            );
        }
    }

    #[tokio::test]
    async fn hosted_scope_rejects_domains_resolving_to_non_public_ips() {
        let cases = [
            vec![SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 443)],
            vec![SocketAddr::new(
                IpAddr::V4(Ipv4Addr::new(169, 254, 169, 254)),
                443,
            )],
            vec![
                SocketAddr::new(IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34)), 443),
                SocketAddr::new(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)), 443),
            ],
            vec![SocketAddr::new(
                IpAddr::V6("fd00::1".parse::<Ipv6Addr>().unwrap()),
                443,
            )],
        ];
        for addrs in cases {
            let exchange = ReqwestExchange::bounded_with_scope(
                Duration::from_millis(200),
                NetworkScope::HostedPublicOnly,
                Arc::new(FixedResolver(addrs)),
            )
            .expect("hosted client");
            let result = exchange
                .exchange(HttpRequest {
                    method: HttpMethod::Post,
                    url: "https://remote-mcp.example/mcp".to_owned(),
                    headers: Vec::new(),
                    body: b"{}".to_vec(),
                    header_wait: HeaderWait::Bounded,
                })
                .await;
            assert!(matches!(result, Err(HttpFailure::Unreachable)));
        }
    }

    #[test]
    fn public_address_accepts_global_unicast_and_rejects_internal_ranges() {
        assert!(public_address(IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34))));
        assert!(public_address(IpAddr::V6(
            "2606:2800:220:1:248:1893:25c8:1946".parse().unwrap()
        )));
        assert!(!public_address(IpAddr::V4(Ipv4Addr::LOCALHOST)));
        assert!(!public_address(IpAddr::V4(Ipv4Addr::new(169, 254, 169, 254))));
        assert!(!public_address(IpAddr::V4(Ipv4Addr::new(100, 64, 0, 1))));
        assert!(!public_address(IpAddr::V6(Ipv6Addr::LOCALHOST)));
        assert!(!public_address(IpAddr::V6("fe80::1".parse().unwrap())));
        assert!(!public_address(IpAddr::V6("fc00::1".parse().unwrap())));
    }
}

#[cfg(all(test, unix))]
#[path = "../../tests/mcp_servers/events_beta.rs"]
mod events_beta_tests;
