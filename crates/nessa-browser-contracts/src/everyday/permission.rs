//! One permission answer per origin and prompt.

#[cfg(any(test, feature = "test-doubles"))]
use std::collections::BTreeMap;
use std::fmt;

/// The prompts a site can ask about.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum SitePrompt {
    /// Camera.
    Camera,
    /// Microphone.
    Microphone,
    /// Location.
    Location,
    /// Notifications.
    Notifications,
    /// Clipboard.
    Clipboard,
}

/// The answer stored for a prompt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PermissionAnswer {
    /// The site may use the capability.
    Allow,
    /// The site may not use the capability.
    Deny,
}

/// Why an origin was rejected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OriginError {
    /// The text is not an `http` or `https` origin.
    Address,
}

impl fmt::Display for OriginError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("site origin")
    }
}

impl std::error::Error for OriginError {}

/// The origin a permission answer is stored for. The path is not part of it.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct SiteOrigin(String);

impl SiteOrigin {
    /// The `http` or `https` origin of `text`. A path does not change it.
    pub fn parse(text: &str) -> Result<Self, OriginError> {
        let url = url::Url::parse(text).map_err(|_| OriginError::Address)?;
        match url.origin() {
            url::Origin::Tuple(scheme, _, _) if scheme == "http" || scheme == "https" => {
                Ok(Self(url.origin().ascii_serialization()))
            }
            _ => Err(OriginError::Address),
        }
    }

    /// The origin's ASCII serialization.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Remembered answers.
pub trait SitePermissionStore: Send {
    /// Store `answer` for `origin` and `prompt`. The same pair replaces its answer.
    fn remember(&mut self, origin: SiteOrigin, prompt: SitePrompt, answer: PermissionAnswer);

    /// The stored answer, or nothing when this origin and prompt have not been answered.
    fn answer(&self, origin: &SiteOrigin, prompt: SitePrompt) -> Option<PermissionAnswer>;
}

/// In-memory permission answers.
#[cfg(any(test, feature = "test-doubles"))]
#[derive(Clone, Debug, Default)]
pub struct FakeSitePermissions {
    answers: BTreeMap<(SiteOrigin, SitePrompt), PermissionAnswer>,
}

#[cfg(any(test, feature = "test-doubles"))]
impl FakeSitePermissions {
    /// No stored answers.
    pub fn new() -> Self {
        Self::default()
    }
}

#[cfg(any(test, feature = "test-doubles"))]
impl SitePermissionStore for FakeSitePermissions {
    fn remember(&mut self, origin: SiteOrigin, prompt: SitePrompt, answer: PermissionAnswer) {
        self.answers.insert((origin, prompt), answer);
    }

    fn answer(&self, origin: &SiteOrigin, prompt: SitePrompt) -> Option<PermissionAnswer> {
        self.answers.get(&(origin.clone(), prompt)).copied()
    }
}
