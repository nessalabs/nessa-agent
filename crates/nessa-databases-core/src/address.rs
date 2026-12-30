use std::fmt;
use std::net::{IpAddr, Ipv6Addr};

const USUAL_PORT: u16 = 5432;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Socket(String),
    Loopback(IpAddr),
    Localhost,
    Elsewhere(String),
}

impl Place {
    fn of(host: &str) -> Option<Self> {
        if host.contains([',', '\0']) {
            return None;
        }
        if host.is_empty() || host.eq_ignore_ascii_case("localhost") {
            return Some(Self::Localhost);
        }
        if host.starts_with('/') {
            return Some(Self::Socket(host.into()));
        }
        let bare = host
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
            .unwrap_or(host);
        match bare.parse::<IpAddr>() {
            Ok(number) if number.is_loopback() => Some(Self::Loopback(number)),
            Ok(IpAddr::V6(number)) if is_mapped_loopback(number) => {
                Some(Self::Loopback(number.to_canonical()))
            }
            _ => Some(Self::Elsewhere(bare.into())),
        }
    }

    pub fn is_here(&self) -> bool {
        !matches!(self, Self::Elsewhere(_))
    }

    pub fn host(&self) -> String {
        match self {
            Self::Socket(path) => path.clone(),
            Self::Loopback(number) => number.to_string(),
            Self::Localhost => "localhost".into(),
            Self::Elsewhere(host) => host.clone(),
        }
    }
}

fn is_mapped_loopback(number: Ipv6Addr) -> bool {
    number
        .to_ipv4_mapped()
        .is_some_and(|four| four.is_loopback())
}

#[derive(Clone, PartialEq, Eq)]
pub struct Address {
    pub user: Option<String>,
    pub password: Option<String>,
    pub place: Place,
    pub port: u16,
    pub name: Option<String>,
}

impl fmt::Debug for Address {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("Address")
            .field("place", &self.place)
            .field("port", &self.port)
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl Address {
    pub fn read(text: &str) -> Option<Self> {
        let (scheme, rest) = text.split_once("://")?;
        let kind = scheme.split_once('+').map_or(scheme, |(kind, _)| kind);
        if !["postgres", "postgresql"].contains(&kind.to_ascii_lowercase().as_str()) {
            return None;
        }
        let (rest, options) = rest.split_once('?').unwrap_or((rest, ""));
        let (server, name) = rest.split_once('/').unwrap_or((rest, ""));
        if name.contains('@') || options.contains('@') {
            return None;
        }
        let (who, server) = server.rsplit_once('@').unwrap_or(("", server));
        let (user, password) = match who.split_once(':') {
            Some((user, password)) => (user, Some(plain(password)?)),
            None => (who, None),
        };
        let (host, port) = split_port(server)?;
        let mut host = plain(host)?;
        let mut read = Self {
            user: filled(plain(user)?),
            password,
            place: Place::Localhost,
            port: number(port)?,
            name: filled(plain(name)?),
        };
        for (key, value) in options.split('&').filter_map(|pair| pair.split_once('=')) {
            let value = plain(value)?;
            match key {
                "host" => host = value,
                "port" => read.port = number(&value)?,
                "user" => read.user = filled(value),
                "password" => read.password = Some(value),
                "dbname" => read.name = filled(value),
                _ => {}
            }
        }
        read.place = Place::of(&host)?;
        Some(read)
    }

    pub fn name(&self) -> &str {
        let user = self.user.as_deref();
        self.name.as_deref().or(user).unwrap_or("postgres")
    }
}

fn filled(text: String) -> Option<String> {
    (!text.is_empty()).then_some(text)
}

fn number(port: &str) -> Option<u16> {
    match port {
        "" => Some(USUAL_PORT),
        port => port.parse().ok().filter(|port| *port > 0),
    }
}

fn split_port(server: &str) -> Option<(&str, &str)> {
    if let Some(end) = server.strip_prefix('[').and_then(|rest| rest.find(']')) {
        let (host, rest) = server.split_at(end + 2);
        return match rest {
            "" => Some((host, "")),
            rest => Some((host, rest.strip_prefix(':')?)),
        };
    }
    Some(server.split_once(':').unwrap_or((server, "")))
}

fn plain(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.bytes();
    while let Some(byte) = rest.next() {
        bytes.push(match byte {
            b'%' => hex(rest.next()?)? * 16 + hex(rest.next()?)?,
            byte => byte,
        });
    }
    let text = String::from_utf8(bytes).ok()?;
    (!text.contains('\0')).then_some(text)
}

fn hex(byte: u8) -> Option<u8> {
    char::from(byte)
        .to_digit(16)
        .and_then(|digit| u8::try_from(digit).ok())
}
