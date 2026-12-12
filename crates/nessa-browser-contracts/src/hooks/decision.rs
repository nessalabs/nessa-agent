//! Decisions a wry hook can return.

use std::fmt;

use crate::caps::{MAX_CERTIFICATE_NAME_BYTES, MAX_EVAL_BYTES, MAX_WORLD_NAME_BYTES};
use crate::identity::TabId;
use crate::page::{ConcreteHost, PageUrl};

/// Whether a pop-up `window.close()` was handled.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum WindowCloseDecision {
    /// This build has no close hook. The adapter must not report the window closed.
    #[default]
    Unsupported,
    /// The pop-up's `window.close()` is honored.
    Close,
}

/// What kind of authentication challenge the platform raised.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuthChallengeKind {
    /// The server asked for a client certificate.
    ClientCertificate,
    /// The server certificate needs a trust decision, including an extra CA.
    ServerTrust,
}

/// One authentication challenge for a concrete host.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthChallenge {
    kind: AuthChallengeKind,
    host: ConcreteHost,
}

impl AuthChallenge {
    /// A challenge of `kind` for `host`.
    pub fn new(kind: AuthChallengeKind, host: ConcreteHost) -> Self {
        Self { kind, host }
    }

    /// Which challenge this is.
    pub fn kind(&self) -> AuthChallengeKind {
        self.kind
    }

    /// The host that asked.
    pub fn host(&self) -> &ConcreteHost {
        &self.host
    }
}

/// The subject named when a client certificate is selected.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CertificateName(String);

impl CertificateName {
    /// A non-empty name of at most [`MAX_CERTIFICATE_NAME_BYTES`] bytes, with no control character.
    pub fn parse(text: &str) -> Result<Self, EvalError> {
        bounded_text(text, MAX_CERTIFICATE_NAME_BYTES, false)
            .map(Self)
            .map_err(|_| EvalError::Certificate)
    }

    /// The subject as stored.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// How the adapter answers an authentication challenge.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum AuthDecision {
    /// This build has no auth hook. The adapter does not invent a trust decision.
    #[default]
    Unsupported,
    /// The challenge is cancelled.
    Cancel,
    /// Present the client certificate with this subject.
    SelectClientCertificate(CertificateName),
    /// Trust the server for this challenge.
    TrustServer,
}

/// A frame navigation the platform is about to commit.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FrameNavigation {
    target: PageUrl,
    iframe: bool,
    tab: TabId,
}

impl FrameNavigation {
    /// A navigation of `tab` to `target`. `iframe` is true when the frame is not the top frame.
    pub fn new(tab: TabId, target: PageUrl, iframe: bool) -> Self {
        Self {
            tab,
            target,
            iframe,
        }
    }

    /// The tab whose frame is navigating.
    pub fn tab(&self) -> TabId {
        self.tab
    }

    /// The address the frame is opening.
    pub fn target(&self) -> &PageUrl {
        &self.target
    }

    /// Whether the frame is an iframe rather than the top frame.
    pub fn iframe(&self) -> bool {
        self.iframe
    }
}

/// Whether an iframe navigation proceeds.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum FrameDecision {
    /// This build has no frame hook. The adapter does not allow or cancel on its own.
    #[default]
    Unsupported,
    /// The navigation proceeds.
    Allow,
    /// The navigation is cancelled.
    Cancel,
}

/// The name of an isolated script world.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IsolatedWorld(String);

impl IsolatedWorld {
    /// A non-empty ASCII name of at most [`MAX_WORLD_NAME_BYTES`] bytes.
    pub fn parse(text: &str) -> Result<Self, EvalError> {
        if text.is_empty()
            || text.len() > MAX_WORLD_NAME_BYTES
            || !text.bytes().all(|byte| byte.is_ascii_graphic())
        {
            return Err(EvalError::World);
        }
        Ok(Self(text.to_string()))
    }

    /// The name as stored.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Why hook text was rejected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EvalError {
    /// The world name is empty, too long, or not a visible ASCII word.
    World,
    /// The result is longer than [`MAX_EVAL_BYTES`] or contains a NUL.
    Body,
    /// The certificate subject is empty, too long, or contains a control character.
    Certificate,
}

impl fmt::Display for EvalError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::World => "isolated world",
            Self::Body => "evaluation result",
            Self::Certificate => "certificate name",
        })
    }
}

impl std::error::Error for EvalError {}

fn bounded_text(text: &str, max: usize, allow_empty: bool) -> Result<String, ()> {
    if text.len() > max
        || text
            .chars()
            .any(|character| character == '\0' || character.is_control())
    {
        return Err(());
    }
    if !allow_empty && text.is_empty() {
        return Err(());
    }
    Ok(text.to_string())
}

/// Text returned from an isolated world, within [`MAX_EVAL_BYTES`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EvalBody(String);

impl EvalBody {
    /// Evaluation text. Empty is allowed. A NUL or a string over the cap is not.
    pub fn parse(text: &str) -> Result<Self, EvalError> {
        if text.len() > MAX_EVAL_BYTES || text.chars().any(|character| character == '\0') {
            return Err(EvalError::Body);
        }
        Ok(Self(text.to_string()))
    }

    /// The text as stored.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What an isolated-world evaluation returned.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum IsolatedEval {
    /// This build cannot evaluate in an isolated world.
    #[default]
    Unsupported,
    /// The script returned JSON text. This crate does not parse it.
    Json(EvalBody),
    /// The script returned plain text.
    Text(EvalBody),
}
