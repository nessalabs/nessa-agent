#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignInVersion(String);

impl SignInVersion {
    pub fn new(mark: String) -> Self {
        Self(mark)
    }
}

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
    pub fn worked(settled_at_ms: u64) -> Self {
        Self {
            settled_at_ms,
            refusal: None,
        }
    }

    pub fn refused(settled_at_ms: u64, version: Option<SignInVersion>) -> Self {
        Self {
            settled_at_ms,
            refusal: Some(Refusal { version }),
        }
    }

    pub fn replaces(&self, kept: Option<&Self>) -> bool {
        kept.is_none_or(|kept| self.rank() > kept.rank())
    }

    fn rank(&self) -> (u64, bool) {
        (self.settled_at_ms, self.refusal.is_none())
    }

    pub fn still_refused(&self, current: Option<&SignInVersion>) -> bool {
        matches!(
            &self.refusal,
            Some(Refusal { version: Some(seen) }) if current == Some(seen)
        )
    }

    pub fn is_refusal(&self) -> bool {
        self.refusal.is_some()
    }
}
