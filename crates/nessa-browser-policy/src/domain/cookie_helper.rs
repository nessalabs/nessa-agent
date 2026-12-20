use std::fmt;

use nessa_browser_policy_core::absolute_command;
pub use nessa_browser_policy_core::{
    cookie_values, HelperCookie, SameSite, MAX_CACHE_SECONDS, MAX_COOKIE_HELPERS,
    MAX_COOKIE_NAME_BYTES, MAX_COOKIE_VALUE_BYTES, MAX_HELPER_ARGS, MAX_HELPER_ARG_BYTES,
    MAX_HELPER_COMMAND_BYTES, MAX_HELPER_COOKIES, MAX_HELPER_HOSTS, MAX_HELPER_OUTPUT_BYTES,
    MIN_CACHE_SECONDS,
};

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
                .any(|earlier| earlier.name() == cookie.name())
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
