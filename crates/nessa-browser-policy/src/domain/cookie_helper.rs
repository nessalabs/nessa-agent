use std::fmt;

/// Most helpers one enterprise file may list.
pub const MAX_COOKIE_HELPERS: usize = 8;
/// Most exact hosts one helper may list.
pub const MAX_HELPER_HOSTS: usize = 8;
/// Most arguments one helper may pass.
pub const MAX_HELPER_ARGS: usize = 16;
/// Longest argument, in bytes.
pub const MAX_HELPER_ARG_BYTES: usize = 256;
/// Longest command path, in bytes.
pub const MAX_HELPER_COMMAND_BYTES: usize = 1024;
/// Longest cookie name, in bytes.
pub const MAX_COOKIE_NAME_BYTES: usize = 128;
/// Longest cookie value a helper may print, in bytes.
pub const MAX_COOKIE_VALUE_BYTES: usize = 4096;
/// Most cookies one helper may declare.
pub const MAX_HELPER_COOKIES: usize = 8;
/// Longest output a helper may print: one longest `name=value` line with a
/// CRLF line end for each of the most cookies.
pub const MAX_HELPER_OUTPUT_BYTES: usize =
    MAX_HELPER_COOKIES * (MAX_COOKIE_NAME_BYTES + 1 + MAX_COOKIE_VALUE_BYTES + 2);
/// Shortest cache a helper may ask for, in seconds.
pub const MIN_CACHE_SECONDS: u32 = 30;
/// Longest cache a helper may ask for, in seconds.
pub const MAX_CACHE_SECONDS: u32 = 86_400;

/// One host a helper serves, matched exactly and lowercase.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct HelperHost(String);

impl HelperHost {
    /// Parse a bare host name or IPv4 address. A wildcard, a port, a path,
    /// a trailing dot, or a name that is not already in its lowercase
    /// ASCII form is refused.
    pub fn parse(text: &str) -> Option<Self> {
        if text.is_empty()
            || text.len() > 253
            || text.ends_with('.')
            || text.bytes().any(|byte| {
                !(byte.is_ascii_lowercase()
                    || byte.is_ascii_digit()
                    || byte == b'-'
                    || byte == b'.')
            })
        {
            return None;
        }
        match url::Host::parse(text).ok()? {
            url::Host::Domain(domain) if domain == text => Some(Self(domain)),
            url::Host::Ipv4(address) if address.to_string() == text => Some(Self(text.to_owned())),
            _ => None,
        }
    }

    /// The host as written.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether this is an IPv4 address rather than a name. An address has no
    /// subdomains, so its cookies are host cookies by construction.
    pub fn is_ipv4(&self) -> bool {
        self.0.parse::<std::net::Ipv4Addr>().is_ok()
    }
}

/// How the cookie is sent across sites.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SameSite {
    /// Sent on every request, including from other sites.
    None,
    /// Sent on top-level navigations from other sites.
    Lax,
    /// Sent only from the same site.
    Strict,
}

/// One cookie a helper declares; its output names it on one line.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HelperCookie {
    name: String,
    same_site: SameSite,
    http_only: bool,
}

impl HelperCookie {
    /// A cookie name of RFC 6265 token characters, up to
    /// [`MAX_COOKIE_NAME_BYTES`].
    pub fn new(name: &str, same_site: SameSite, http_only: bool) -> Option<Self> {
        if name.is_empty() || name.len() > MAX_COOKIE_NAME_BYTES || !name.bytes().all(token_byte) {
            return None;
        }
        Some(Self {
            name: name.to_owned(),
            same_site,
            http_only,
        })
    }

    /// The cookie name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The `SameSite` attribute.
    pub fn same_site(&self) -> SameSite {
        self.same_site
    }

    /// Whether page scripts are kept from reading it.
    pub fn http_only(&self) -> bool {
        self.http_only
    }
}

/// One helper the person configured.
#[derive(Clone, Eq, PartialEq)]
pub struct CookieHelper {
    hosts: Vec<HelperHost>,
    command: String,
    args: Vec<String>,
    cookies: Vec<HelperCookie>,
    cache_seconds: u32,
}

impl fmt::Debug for CookieHelper {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CookieHelper")
            .field("hosts", &self.hosts)
            .field("command", &self.command)
            .field("args", &self.args.len())
            .field(
                "cookies",
                &self
                    .cookies
                    .iter()
                    .map(HelperCookie::name)
                    .collect::<Vec<_>>(),
            )
            .field("cache_seconds", &self.cache_seconds)
            .finish()
    }
}

impl CookieHelper {
    /// A helper with 1 to [`MAX_HELPER_HOSTS`] distinct hosts, an absolute
    /// command, at most [`MAX_HELPER_ARGS`] arguments, 1 to
    /// [`MAX_HELPER_COOKIES`] cookies with distinct names, and a cache within
    /// [`MIN_CACHE_SECONDS`]..=[`MAX_CACHE_SECONDS`].
    pub fn new(
        hosts: Vec<HelperHost>,
        command: &str,
        args: Vec<String>,
        cookies: Vec<HelperCookie>,
        cache_seconds: u32,
    ) -> Option<Self> {
        let distinct = hosts
            .iter()
            .enumerate()
            .all(|(index, host)| !hosts[..index].contains(host));
        if hosts.is_empty() || hosts.len() > MAX_HELPER_HOSTS || !distinct {
            return None;
        }
        let distinct_names = cookies.iter().enumerate().all(|(index, cookie)| {
            !cookies[..index]
                .iter()
                .any(|earlier| earlier.name == cookie.name)
        });
        if cookies.is_empty() || cookies.len() > MAX_HELPER_COOKIES || !distinct_names {
            return None;
        }
        if !absolute_command(command) {
            return None;
        }
        if args.len() > MAX_HELPER_ARGS
            || args
                .iter()
                .any(|arg| arg.len() > MAX_HELPER_ARG_BYTES || arg.contains('\0'))
        {
            return None;
        }
        if !(MIN_CACHE_SECONDS..=MAX_CACHE_SECONDS).contains(&cache_seconds) {
            return None;
        }
        Some(Self {
            hosts,
            command: command.to_owned(),
            args,
            cookies,
            cache_seconds,
        })
    }

    /// The exact hosts this helper serves.
    pub fn hosts(&self) -> &[HelperHost] {
        &self.hosts
    }

    /// Whether this helper serves `host`, compared exactly.
    pub fn serves(&self, host: &str) -> bool {
        self.hosts.iter().any(|each| each.as_str() == host)
    }

    /// The absolute command path.
    pub fn command(&self) -> &str {
        &self.command
    }

    /// The arguments, in order.
    pub fn args(&self) -> &[String] {
        &self.args
    }

    /// The declared cookies, in file order.
    pub fn cookies(&self) -> &[HelperCookie] {
        &self.cookies
    }

    /// How long a token is used before the helper runs again.
    pub fn cache_seconds(&self) -> u32 {
        self.cache_seconds
    }
}

/// The helpers of one enterprise file. No host appears in two helpers.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CookieHelpers {
    helpers: Vec<CookieHelper>,
}

impl CookieHelpers {
    /// No helpers.
    pub fn empty() -> Self {
        Self::default()
    }

    /// Helpers in file order, or `None` when there are too many or a host
    /// repeats across helpers.
    pub fn try_new(helpers: Vec<CookieHelper>) -> Option<Self> {
        if helpers.len() > MAX_COOKIE_HELPERS {
            return None;
        }
        for (index, helper) in helpers.iter().enumerate() {
            if helpers[..index]
                .iter()
                .any(|earlier| helper.hosts.iter().any(|host| earlier.hosts.contains(host)))
            {
                return None;
            }
        }
        Some(Self { helpers })
    }

    /// The helpers, in file order.
    pub fn helpers(&self) -> &[CookieHelper] {
        &self.helpers
    }

    /// The index of the helper that serves `host`, compared exactly.
    pub fn for_host(&self, host: &str) -> Option<usize> {
        self.helpers.iter().position(|helper| helper.serves(host))
    }
}

/// The helper's stdout as one value per declared cookie, in declared order.
///
/// The output is one `name=value` line per declared cookie, in any order, at
/// most [`MAX_HELPER_OUTPUT_BYTES`]. One line feed after the last line is
/// allowed, and each line may end in a carriage return. A missing, undeclared or repeated
/// name, an empty line, or a value that is not 1 to
/// [`MAX_COOKIE_VALUE_BYTES`] cookie-octet bytes refuses the whole output.
pub fn cookie_values<'a>(
    declared: &'a [HelperCookie],
    output: &[u8],
) -> Option<Vec<(&'a HelperCookie, String)>> {
    if output.len() > MAX_HELPER_OUTPUT_BYTES {
        return None;
    }
    let body = output.strip_suffix(b"\n").unwrap_or(output);
    let mut values: Vec<Option<String>> = vec![None; declared.len()];
    for line in body.split(|byte| *byte == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let split = line.iter().position(|byte| *byte == b'=')?;
        let (name, value) = (&line[..split], &line[split + 1..]);
        let index = declared
            .iter()
            .position(|cookie| cookie.name.as_bytes() == name)?;
        if values[index].is_some()
            || value.is_empty()
            || value.len() > MAX_COOKIE_VALUE_BYTES
            || !value.iter().copied().all(cookie_octet)
        {
            return None;
        }
        values[index] = Some(String::from_utf8(value.to_vec()).ok()?);
    }
    declared
        .iter()
        .zip(values)
        .map(|(cookie, value)| value.map(|value| (cookie, value)))
        .collect()
}

fn absolute_command(command: &str) -> bool {
    if command.is_empty() || command.len() > MAX_HELPER_COMMAND_BYTES || command.contains('\0') {
        return false;
    }
    let unix = command.starts_with('/');
    let bytes = command.as_bytes();
    let windows = bytes.len() > 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/');
    unix || windows
}

fn token_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte)
}

fn cookie_octet(byte: u8) -> bool {
    matches!(byte, 0x21 | 0x23..=0x2B | 0x2D..=0x3A | 0x3C..=0x5B | 0x5D..=0x7E)
}
