use url::Url;

const MAX_BROWSER_SESSION_ORIGIN_BYTES: usize = 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserSessionOrigin(Box<str>);

impl BrowserSessionOrigin {
    pub fn new(value: String) -> Option<Self> {
        if value.len() > MAX_BROWSER_SESSION_ORIGIN_BYTES
            || value
                .bytes()
                .any(|byte| byte.is_ascii_whitespace() || byte.is_ascii_control())
        {
            return None;
        }
        let parsed = Url::parse(&value).ok()?;
        let authority = value.split_once("://")?.1;
        if !matches!(parsed.scheme(), "http" | "https")
            || parsed.cannot_be_a_base()
            || parsed.host().is_none()
            || !parsed.username().is_empty()
            || parsed.password().is_some()
            || parsed.query().is_some()
            || parsed.fragment().is_some()
            || parsed.path() != "/"
            || authority.ends_with(':')
            || authority
                .bytes()
                .any(|byte| matches!(byte, b'/' | b'?' | b'#' | b'@' | b'\\'))
        {
            return None;
        }
        Some(Self(value.into_boxed_str()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
