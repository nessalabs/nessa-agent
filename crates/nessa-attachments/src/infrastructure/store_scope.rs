use super::{Attachment, ReleaseScope};

pub(super) enum OwnedScope {
    All,
    Only(Attachment),
}

impl From<ReleaseScope<'_>> for OwnedScope {
    fn from(scope: ReleaseScope<'_>) -> Self {
        match scope {
            ReleaseScope::All => Self::All,
            ReleaseScope::Only(file) => Self::Only(file.clone()),
        }
    }
}

impl OwnedScope {
    pub(super) fn borrowed(&self) -> ReleaseScope<'_> {
        match self {
            Self::All => ReleaseScope::All,
            Self::Only(file) => ReleaseScope::Only(file),
        }
    }
}
