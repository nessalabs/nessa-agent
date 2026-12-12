use std::net::IpAddr;
use std::{cmp::Ordering, collections::BTreeSet, fmt};

use super::{
    host::{dns_under, MAX_HOST_INPUT_BYTES},
    EndpointHost, PatternError,
};

/// How many patterns one set holds.
pub const MAX_PATTERNS: usize = 256;

/// Whether a single-label wildcard suffix is a pattern.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WildcardScope {
    /// The suffix has two or more labels. `*.corp.example` parses. `*.com` does not.
    Registrable,
    /// The suffix has one or more labels. `*` still does not parse.
    Broad,
}

/// What a pattern names, for a caller that branches on the stored form.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HostShape<'a> {
    /// One DNS name.
    ExactDns(&'a str),
    /// One IP address.
    ExactIp(IpAddr),
    /// One or more labels under a DNS suffix.
    WildcardDns(&'a str),
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
enum PatternBody {
    ExactDns(Box<str>),
    ExactIp(IpAddr),
    WildcardDns(Box<str>),
}

/// An allowlist entry: one host or a wildcard suffix, and an optional port.
///
/// The stored form is the parse of the canonical text. `A.Example.` and
/// `a.example` are one pattern. A wildcard matches a name with at least one
/// label in front of the suffix, so `corp.example` and `evilcorp.example`
/// do not match `*.corp.example`.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct HostPattern {
    body: PatternBody,
    port: Option<u16>,
}

impl HostPattern {
    /// Parse with [`WildcardScope::Registrable`].
    pub fn parse(input: &str) -> Result<Self, PatternError> {
        Self::parse_with(input, WildcardScope::Registrable)
    }

    /// Parse `input`, using `scope` for a wildcard whose suffix is one label.
    pub fn parse_with(input: &str, scope: WildcardScope) -> Result<Self, PatternError> {
        if input.is_empty() || input.len() > MAX_HOST_INPUT_BYTES {
            return Err(PatternError::Malformed);
        }
        let (wildcard, token, port) = split(input)?;
        let host = EndpointHost::parse(token)?;
        let body = match (wildcard, host.dns(), host.ip()) {
            (false, Some(name), None) => PatternBody::ExactDns(Box::from(name)),
            (false, None, Some(addr)) => PatternBody::ExactIp(addr),
            (true, Some(name), None) if wildcard_ok(name, scope) => {
                PatternBody::WildcardDns(Box::from(name))
            }
            (true, Some(_), None) => return Err(PatternError::TooBroad),
            (true, _, _) => return Err(PatternError::NotAHost),
            (false, _, _) => return Err(PatternError::NotAHost),
        };
        Ok(Self { body, port })
    }

    /// The port this pattern requires, or none when every port fits.
    pub fn port(&self) -> Option<u16> {
        self.port
    }

    /// The stored host shape.
    pub fn shape(&self) -> HostShape<'_> {
        match &self.body {
            PatternBody::ExactDns(name) => HostShape::ExactDns(name),
            PatternBody::ExactIp(addr) => HostShape::ExactIp(*addr),
            PatternBody::WildcardDns(name) => HostShape::WildcardDns(name),
        }
    }

    /// A wildcard whose suffix is one label.
    pub fn is_single_label_wildcard(&self) -> bool {
        match &self.body {
            PatternBody::WildcardDns(name) => !wildcard_ok(name, WildcardScope::Registrable),
            _ => false,
        }
    }

    /// Whether `host` at `port` fits this pattern.
    ///
    /// An unparseable host does not fit. Port 0 does not fit.
    pub fn matches(&self, host: &str, port: u16) -> bool {
        if port == 0 || self.port.is_some_and(|required| required != port) {
            return false;
        }
        let Ok(candidate) = EndpointHost::parse(host) else {
            return false;
        };
        self.covers_host(&candidate)
    }

    /// Whether every host and port of `other` fits `self`.
    ///
    /// One broader wildcard can cover a narrower wildcard. A list of exact
    /// names does not cover a wildcard: the check is one pattern against one
    /// pattern, and a wildcard names more hosts than a finite list of them.
    pub fn covers(&self, other: &Self) -> bool {
        if !port_covers(self.port, other.port) {
            return false;
        }
        match (&self.body, &other.body) {
            (PatternBody::ExactDns(left), PatternBody::ExactDns(right)) => left == right,
            (PatternBody::ExactIp(left), PatternBody::ExactIp(right)) => left == right,
            (PatternBody::WildcardDns(suffix), PatternBody::ExactDns(name)) => {
                dns_under(name, suffix)
            }
            (PatternBody::WildcardDns(broad), PatternBody::WildcardDns(narrow)) => {
                broad == narrow || dns_under(narrow, broad)
            }
            _ => false,
        }
    }

    fn covers_host(&self, host: &EndpointHost) -> bool {
        match &self.body {
            PatternBody::ExactDns(name) => host.dns() == Some(name),
            PatternBody::ExactIp(addr) => host.ip() == Some(*addr),
            PatternBody::WildcardDns(suffix) => {
                host.dns().is_some_and(|name| dns_under(name, suffix))
            }
        }
    }
}

impl fmt::Display for HostPattern {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.body {
            PatternBody::WildcardDns(suffix) => write!(formatter, "*.{suffix}")?,
            PatternBody::ExactDns(name) => formatter.write_str(name)?,
            PatternBody::ExactIp(addr) => {
                if self.port.is_some() && addr.is_ipv6() {
                    write!(formatter, "[{addr}]")?;
                } else {
                    write!(formatter, "{addr}")?;
                }
            }
        }
        if let Some(port) = self.port {
            write!(formatter, ":{port}")?;
        }
        Ok(())
    }
}

impl PartialOrd for HostPattern {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for HostPattern {
    fn cmp(&self, other: &Self) -> Ordering {
        self.to_string().cmp(&other.to_string())
    }
}

fn wildcard_ok(name: &str, scope: WildcardScope) -> bool {
    let labels = name.split('.').count();
    match scope {
        WildcardScope::Registrable => labels >= 2,
        WildcardScope::Broad => labels >= 1,
    }
}

fn port_covers(have: Option<u16>, need: Option<u16>) -> bool {
    match have {
        None => true,
        Some(port) => need == Some(port),
    }
}

fn split(input: &str) -> Result<(bool, &str, Option<u16>), PatternError> {
    let (host, port) = if input.starts_with('[') {
        let rest = input.strip_prefix('[').ok_or(PatternError::Malformed)?;
        let (_, after) = rest.split_once(']').ok_or(PatternError::Malformed)?;
        let port = if after.is_empty() {
            None
        } else {
            let digits = after.strip_prefix(':').ok_or(PatternError::Malformed)?;
            Some(parse_port(digits)?)
        };
        let host_len = input.len() - after.len();
        (&input[..host_len], port)
    } else if input.bytes().filter(|byte| *byte == b':').count() == 1 {
        let (host, digits) = input.split_once(':').ok_or(PatternError::Malformed)?;
        (host, Some(parse_port(digits)?))
    } else {
        (input, None)
    };
    if host.is_empty() {
        return Err(PatternError::Malformed);
    }
    let (wildcard, token) = split_wildcard(host)?;
    if token.is_empty() {
        return Err(PatternError::Malformed);
    }
    Ok((wildcard, token, port))
}

fn split_wildcard(host: &str) -> Result<(bool, &str), PatternError> {
    if host == "*" || host == "*." {
        return Err(PatternError::TooBroad);
    }
    if let Some(suffix) = host.strip_prefix("*.") {
        if suffix.is_empty() || suffix.starts_with('*') {
            return Err(PatternError::Malformed);
        }
        return Ok((true, suffix));
    }
    if host.starts_with('*') {
        return Err(PatternError::Malformed);
    }
    Ok((false, host))
}

fn parse_port(text: &str) -> Result<u16, PatternError> {
    let digits = !text.is_empty()
        && text.len() <= 5
        && !text.starts_with('0')
        && text.bytes().all(|byte| byte.is_ascii_digit());
    if !digits {
        return Err(PatternError::NotAPort);
    }
    let port: u16 = text.parse().map_err(|_| PatternError::NotAPort)?;
    if port == 0 {
        return Err(PatternError::NotAPort);
    }
    Ok(port)
}

/// Why a set of patterns was not built.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SetError {
    /// The iterator had more than [`MAX_PATTERNS`] entries before duplicates collapsed.
    TooMany,
}

impl fmt::Display for SetError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("too many host patterns")
    }
}

impl std::error::Error for SetError {}

/// A set of host patterns, ordered by their canonical text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PatternSet {
    patterns: BTreeSet<HostPattern>,
}

impl PatternSet {
    /// Build a set. More than [`MAX_PATTERNS`] inputs is [`SetError::TooMany`].
    /// Duplicate patterns, including ones that normalize to the same text, collapse.
    pub fn new(patterns: impl IntoIterator<Item = HostPattern>) -> Result<Self, SetError> {
        let mut collected = Vec::new();
        for pattern in patterns {
            if collected.len() == MAX_PATTERNS {
                return Err(SetError::TooMany);
            }
            collected.push(pattern);
        }
        Ok(Self {
            patterns: collected.into_iter().collect(),
        })
    }

    /// How many distinct patterns the set holds.
    pub fn len(&self) -> usize {
        self.patterns.len()
    }

    /// Whether [`Self::len`] is zero.
    pub fn is_empty(&self) -> bool {
        self.patterns.is_empty()
    }

    /// Patterns in canonical text order.
    pub fn iter(&self) -> impl Iterator<Item = &HostPattern> {
        self.patterns.iter()
    }

    /// Whether any pattern matches `host` at `port`.
    pub fn matches(&self, host: &str, port: u16) -> bool {
        self.patterns
            .iter()
            .any(|pattern| pattern.matches(host, port))
    }

    /// Whether some pattern of `previous` is not covered by any pattern here.
    ///
    /// A set is not a shrink of itself. Adding a pattern is not a shrink.
    /// Dropping an exact name that a remaining wildcard still covers is not a shrink.
    pub fn is_shrink_of(&self, previous: &Self) -> bool {
        previous
            .patterns
            .iter()
            .any(|old| !self.patterns.iter().any(|new| new.covers(old)))
    }

    /// Whether some pattern here is not covered by any pattern of `previous`.
    pub fn is_growth_of(&self, previous: &Self) -> bool {
        previous.is_shrink_of(self)
    }
}
