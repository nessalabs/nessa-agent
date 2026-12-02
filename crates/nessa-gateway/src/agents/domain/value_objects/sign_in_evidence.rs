/// An opaque mark of the credential an agent would sign in with. It changes
/// when the person signs in again; it never holds the credential.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignInVersion(String);

impl SignInVersion {
    /// The mark a probe read.
    pub fn new(mark: String) -> Self {
        Self(mark)
    }
}

/// The newest settled turn's word on an agent's sign-in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignInEvidence {
    settled_at_ms: u64,
    refusal: Option<Refusal>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Refusal {
    version: Option<SignInVersion>,
}

impl SignInEvidence {
    /// A turn that ran.
    pub fn worked(settled_at_ms: u64) -> Self {
        Self {
            settled_at_ms,
            refusal: None,
        }
    }

    /// A turn refused for sign-in, with the credential's version when the
    /// refusal was seen.
    pub fn refused(settled_at_ms: u64, version: Option<SignInVersion>) -> Self {
        Self {
            settled_at_ms,
            refusal: Some(Refusal { version }),
        }
    }

    /// Whether this replaces `kept`: a turn settled later does, and of two
    /// settled in the same millisecond one that worked outranks a refusal,
    /// whichever arrives first.
    pub fn replaces(&self, kept: Option<&Self>) -> bool {
        kept.is_none_or(|kept| self.rank() > kept.rank())
    }

    fn rank(&self) -> (u64, bool) {
        (self.settled_at_ms, self.refusal.is_none())
    }

    /// Whether the kept turn was refused for sign-in and the credential is
    /// still the one read when that refusal was seen.
    pub fn still_refused(&self, current: Option<&SignInVersion>) -> bool {
        matches!(
            &self.refusal,
            Some(Refusal { version: Some(seen) }) if current == Some(seen)
        )
    }

    /// Whether the kept turn was refused for sign-in.
    pub fn is_refusal(&self) -> bool {
        self.refusal.is_some()
    }
}
