use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};

pub const MAX_HEAD_BYTES: usize = 8 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProxyBody {
    ContentLength(u64),
    Chunked,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProxyRequest {
    Connect {
        host: String,
        port: u16,
    },
    Forward {
        host: String,
        port: u16,
        head: Vec<u8>,
        body: ProxyBody,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProxyRefusal {
    Malformed,
    Method,
}

impl ProxyRequest {
    pub fn host(&self) -> &str {
        match self {
            Self::Connect { host, .. } | Self::Forward { host, .. } => host,
        }
    }

    pub fn port(&self) -> u16 {
        match self {
            Self::Connect { port, .. } | Self::Forward { port, .. } => *port,
        }
    }
}

pub fn head_end(buffer: &[u8]) -> Option<usize> {
    buffer
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .map(|at| at + 4)
}

fn split_authority(authority: &str, default_port: Option<u16>) -> Option<(String, u16)> {
    let (host, port) = if let Some(rest) = authority.strip_prefix('[') {
        let (host, after) = rest.split_once(']')?;
        let port = match after.strip_prefix(':') {
            Some(port) => Some(port.parse().ok()?),
            None if after.is_empty() => default_port,
            None => return None,
        };
        (host.to_owned(), port?)
    } else {
        match authority.rsplit_once(':') {
            Some((host, port)) => (host.to_owned(), port.parse().ok()?),
            None => (authority.to_owned(), default_port?),
        }
    };
    let valid = !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '_'));
    (valid && port != 0).then(|| (host.to_ascii_lowercase(), port))
}

fn format_host_header(host: &str, port: u16) -> String {
    if host.contains(':') {
        if port == 80 {
            format!("[{host}]")
        } else {
            format!("[{host}]:{port}")
        }
    } else if port == 80 {
        host.to_owned()
    } else {
        format!("{host}:{port}")
    }
}

fn is_tchar(byte: u8) -> bool {
    byte.is_ascii_alphanumeric()
        || matches!(
            byte,
            b'!' | b'#'
                | b'$'
                | b'%'
                | b'&'
                | b'\''
                | b'*'
                | b'+'
                | b'-'
                | b'.'
                | b'^'
                | b'_'
                | b'`'
                | b'|'
                | b'~'
        )
}

fn has_request_line_ctl(line: &str) -> bool {
    line.bytes().any(|b| b < 0x20 || b == 0x7f)
}

fn has_header_ctl(line: &str) -> bool {
    line.bytes().any(|b| (b < 0x20 && b != b'\t') || b == 0x7f)
}

pub fn parse_head(head: &[u8]) -> Result<ProxyRequest, ProxyRefusal> {
    let text = std::str::from_utf8(head).map_err(|_| ProxyRefusal::Malformed)?;
    let (request_line, rest) = text.split_once("\r\n").ok_or(ProxyRefusal::Malformed)?;
    if has_request_line_ctl(request_line) {
        return Err(ProxyRefusal::Malformed);
    }
    let mut parts = request_line.split(' ');
    let (Some(method), Some(target), Some(version), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(ProxyRefusal::Malformed);
    };
    if method.is_empty() || !method.bytes().all(is_tchar) {
        return Err(ProxyRefusal::Malformed);
    }
    if !version.starts_with("HTTP/1.") {
        return Err(ProxyRefusal::Malformed);
    }
    if method == "CONNECT" {
        for line in rest.split("\r\n") {
            if line.is_empty() {
                continue;
            }
            if has_header_ctl(line) {
                return Err(ProxyRefusal::Malformed);
            }
            let Some((raw_name, _)) = line.split_once(':') else {
                return Err(ProxyRefusal::Malformed);
            };
            if raw_name.is_empty() || !raw_name.bytes().all(is_tchar) {
                return Err(ProxyRefusal::Malformed);
            }
        }
        let (host, port) = split_authority(target, None).ok_or(ProxyRefusal::Malformed)?;
        return Ok(ProxyRequest::Connect { host, port });
    }
    let after_scheme = target.strip_prefix("http://").ok_or(ProxyRefusal::Method)?;
    let (authority, path) = match after_scheme.find('/') {
        Some(at) => (&after_scheme[..at], &after_scheme[at..]),
        None => (after_scheme, "/"),
    };
    if authority.contains('@') {
        return Err(ProxyRefusal::Malformed);
    }
    let (host, port) = split_authority(authority, Some(80)).ok_or(ProxyRefusal::Malformed)?;
    let host_header = format_host_header(&host, port);
    let mut forwarded =
        format!("{method} {path} {version}\r\nHost: {host_header}\r\nConnection: close\r\n")
            .into_bytes();
    let mut content_length: Option<u64> = None;
    let mut chunked = false;
    for line in rest.split("\r\n") {
        if line.is_empty() {
            continue;
        }
        if has_header_ctl(line) {
            return Err(ProxyRefusal::Malformed);
        }
        let Some((raw_name, raw_value)) = line.split_once(':') else {
            return Err(ProxyRefusal::Malformed);
        };
        if raw_name.is_empty() || !raw_name.bytes().all(is_tchar) {
            return Err(ProxyRefusal::Malformed);
        }
        let name = raw_name.to_ascii_lowercase();
        if name == "transfer-encoding" {
            let trimmed = raw_value.trim_matches(|c| c == ' ' || c == '\t');
            if !trimmed.eq_ignore_ascii_case("chunked") || chunked {
                return Err(ProxyRefusal::Malformed);
            }
            chunked = true;
        }
        if name == "content-length" {
            let parsed = raw_value
                .trim_matches(|c| c == ' ' || c == '\t')
                .parse::<u64>()
                .map_err(|_| ProxyRefusal::Malformed)?;
            if content_length.is_some() {
                return Err(ProxyRefusal::Malformed);
            }
            content_length = Some(parsed);
        }
        if matches!(
            name.as_str(),
            "host"
                | "connection"
                | "keep-alive"
                | "proxy-connection"
                | "proxy-authorization"
                | "upgrade"
        ) {
            continue;
        }
        forwarded.extend_from_slice(line.as_bytes());
        forwarded.extend_from_slice(b"\r\n");
    }
    if chunked && content_length.is_some() {
        return Err(ProxyRefusal::Malformed);
    }
    let body = if chunked {
        ProxyBody::Chunked
    } else {
        ProxyBody::ContentLength(content_length.unwrap_or(0))
    };
    forwarded.extend_from_slice(b"\r\n");
    Ok(ProxyRequest::Forward {
        host,
        port,
        head: forwarded,
        body,
    })
}

fn parse_v4(hex: &str) -> Option<Ipv4Addr> {
    let word = u32::from_str_radix(hex, 16).ok()?;
    Some(Ipv4Addr::from(word.to_le_bytes()))
}

fn parse_v6(hex: &str) -> Option<Ipv6Addr> {
    if hex.len() != 32 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let mut octets = [0u8; 16];
    for word in 0..4 {
        let value = u32::from_str_radix(&hex[word * 8..word * 8 + 8], 16).ok()?;
        octets[word * 4..word * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    Some(Ipv6Addr::from(octets))
}

fn parse_address(text: &str) -> Option<SocketAddr> {
    let (ip, port) = text.split_once(':')?;
    let port = u16::from_str_radix(port, 16).ok()?;
    let ip = match ip.len() {
        8 => parse_v4(ip)?.into(),
        _ => parse_v6(ip)?.into(),
    };
    Some(SocketAddr::new(ip, port))
}

fn same(left: SocketAddr, right: SocketAddr) -> bool {
    let canonical = |address: SocketAddr| match address.ip() {
        std::net::IpAddr::V6(v6) => v6
            .to_ipv4_mapped()
            .map_or(address, |v4| SocketAddr::new(v4.into(), address.port())),
        _ => address,
    };
    canonical(left) == canonical(right)
}

pub fn socket_owner(table: &str, local: SocketAddr, remote: SocketAddr) -> Option<u32> {
    table.lines().skip(1).find_map(|line| {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let (from, to, uid) = (fields.get(1)?, fields.get(2)?, fields.get(7)?);
        (same(parse_address(from)?, local) && same(parse_address(to)?, remote))
            .then(|| uid.parse().ok())
            .flatten()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connect_and_forward_heads() {
        assert_eq!(
            parse_head(b"CONNECT Example.com:443 HTTP/1.1\r\nHost: example.com\r\n\r\n"),
            Ok(ProxyRequest::Connect {
                host: "example.com".to_owned(),
                port: 443
            })
        );
        assert_eq!(
            parse_head(b"CONNECT [::1]:8443 HTTP/1.1\r\n\r\n").map(|r| r.port()),
            Ok(8443)
        );
        assert_eq!(
            parse_head(b"CONNECT example.com HTTP/1.1\r\n\r\n"),
            Err(ProxyRefusal::Malformed)
        );
        assert_eq!(
            parse_head(b"GET /x HTTP/1.1\r\n\r\n"),
            Err(ProxyRefusal::Method)
        );
        assert_eq!(
            parse_head(b"GET http://u:p@evil/ HTTP/1.1\r\n\r\n"),
            Err(ProxyRefusal::Malformed)
        );
        let forwarded = parse_head(
            b"GET http://example.com/a?b HTTP/1.1\r\nHost: evil.internal\r\nConnection: keep-alive\r\nProxy-Connection: keep-alive\r\nX-Test: 1\r\n\r\n",
        )
        .unwrap();
        assert_eq!(
            forwarded,
            ProxyRequest::Forward {
                host: "example.com".to_owned(),
                port: 80,
                head: b"GET /a?b HTTP/1.1\r\nHost: example.com\r\nConnection: close\r\nX-Test: 1\r\n\r\n".to_vec(),
                body: ProxyBody::ContentLength(0),
            }
        );
        let with_port = parse_head(
            b"POST http://Example.COM:8080/submit HTTP/1.1\r\nHost: other\r\nContent-Length: 5\r\n\r\n",
        )
        .unwrap();
        assert_eq!(
            with_port,
            ProxyRequest::Forward {
                host: "example.com".to_owned(),
                port: 8080,
                head: b"POST /submit HTTP/1.1\r\nHost: example.com:8080\r\nConnection: close\r\nContent-Length: 5\r\n\r\n".to_vec(),
                body: ProxyBody::ContentLength(5),
            }
        );
        let chunked = parse_head(
            b"POST http://example.com/upload HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n",
        )
        .unwrap();
        assert_eq!(
            chunked,
            ProxyRequest::Forward {
                host: "example.com".to_owned(),
                port: 80,
                head: b"POST /upload HTTP/1.1\r\nHost: example.com\r\nConnection: close\r\nTransfer-Encoding: chunked\r\n\r\n".to_vec(),
                body: ProxyBody::Chunked,
            }
        );
        assert_eq!(
            parse_head(
                b"POST http://example.com/ HTTP/1.1\r\nTransfer-Encoding: chunked\r\nContent-Length: 5\r\n\r\n"
            ),
            Err(ProxyRefusal::Malformed)
        );
        assert_eq!(
            parse_head(b"POST http://example.com/ HTTP/1.1\r\nTransfer-Encoding: gzip\r\n\r\n"),
            Err(ProxyRefusal::Malformed)
        );
        assert_eq!(
            parse_head(
                b"POST http://example.com/ HTTP/1.1\r\nTransfer-Encoding: chunked\r\nTransfer-Encoding: chunked\r\n\r\n"
            ),
            Err(ProxyRefusal::Malformed)
        );
        assert_eq!(
            parse_head(
                b"POST http://example.com/ HTTP/1.1\r\nContent-Length: 1\r\nContent-Length: 2\r\n\r\n"
            ),
            Err(ProxyRefusal::Malformed)
        );
    }

    #[test]
    fn owner_from_proc_net_tcp() {
        let table = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n\
   0: 0100007F:D431 0100007F:1D41 01 00000000:00000000 00:00000000 00000000 20003        0 1 1\n\
   1: 0100007F:1D41 0100007F:D431 01 00000000:00000000 00:00000000 00000000     0        0 2 1\n";
        let client: SocketAddr = "127.0.0.1:54321".parse().unwrap();
        let listener: SocketAddr = "127.0.0.1:7489".parse().unwrap();
        assert_eq!(socket_owner(table, client, listener), Some(20003));
        assert_eq!(socket_owner(table, listener, client), Some(0));
        let v6 = "header\n 0: 0000000000000000FFFF00000100007F:D431 0000000000000000FFFF00000100007F:1D41 01 0:0 0:0 0 1234 0 3\n";
        assert_eq!(socket_owner(v6, client, listener), Some(1234));
    }

    #[test]
    fn a_multibyte_character_in_an_ipv6_word_is_not_an_owner() {
        let word = format!("{}€{}", "a".repeat(7), "b".repeat(22));
        assert_eq!(word.len(), 32);
        let table = format!("header\n 0: {word}:0001 {word}:0001 01 0:0 0:0 0 1 0 1\n");
        let client: SocketAddr = "127.0.0.1:1".parse().unwrap();
        assert_eq!(socket_owner(&table, client, client), None);
    }

    #[test]
    fn parse_head_rejects_bare_lf_cr_nul_and_non_tchar_header_names() {
        let bad_requests: &[&[u8]] = &[
            b"GET http://example.com/ HTTP/1.1\r\nX-A: 1\nTransfer-Encoding: chunked\r\n\r\n",
            b"GET http://example.com/ HTTP/1.1\r\nX-A: 1\nHost: evil.internal\r\n\r\n",
            b"GET http://example.com/ HTTP/1.1\r\nX-A: 1\rHost: evil.internal\r\n\r\n",
            b"GET http://example.com/\nfoo HTTP/1.1\r\nHost: example.com\r\n\r\n",
            b"GET http://example.com/\rfoo HTTP/1.1\r\nHost: example.com\r\n\r\n",
            b"GET http://example.com/ HTTP/1.1\r\nX-Null: a\0b\r\n\r\n",
            b"GET http://example.com/ HTTP/1.1\r\nBad Name: 1\r\n\r\n",
            b"GET http://example.com/ HTTP/1.1\r\n Host: example.com\r\n\r\n",
            b"GET http://example.com/ HTTP/1.1\r\nHost : example.com\r\n\r\n",
            b"CONNECT example.com:443 HTTP/1.1\r\nX-A: 1\nHost: evil\r\n\r\n",
        ];
        for raw in bad_requests {
            assert_eq!(
                parse_head(raw),
                Err(ProxyRefusal::Malformed),
                "expected malformed for {:?}",
                String::from_utf8_lossy(raw)
            );
        }
    }
}
