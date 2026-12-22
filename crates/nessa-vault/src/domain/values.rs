use zeroize::Zeroizing;
/// Secret bytes erase their allocation on drop and redact diagnostic formatting.
#[derive(Clone)]
pub struct Secret(Zeroizing<Vec<u8>>);
impl Secret {
    /// Take ownership of an allocation that will be erased on drop.
    pub fn new(value: Vec<u8>) -> Self {
        Self(Zeroizing::new(value))
    }
    /// Borrow secret bytes for their intended consumer; keep them out of logs.
    pub fn as_slice(&self) -> &[u8] {
        self.0.as_slice()
    }
    /// Transfer the erasing allocation into an existing internal byte-store port.
    pub fn into_zeroizing(self) -> Zeroizing<Vec<u8>> {
        self.0
    }
}
impl std::ops::Deref for Secret {
    type Target = [u8];
    fn deref(&self) -> &Self::Target {
        self.as_slice()
    }
}
impl From<Zeroizing<Vec<u8>>> for Secret {
    fn from(value: Zeroizing<Vec<u8>>) -> Self {
        Self(value)
    }
}
impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[REDACTED]")
    }
}
/// Internal, application-chosen entry identity, never a caller-selected wire path.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct EntryName(String);
impl EntryName {
    /// Admit a bounded lowercase ASCII entry identity, not a filesystem path.
    pub fn new(name: impl Into<String>) -> Result<Self, Failure> {
        let name = name.into();
        if name.is_empty()
            || name.len() > 64
            || !name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.')
        {
            return Err(Failure::InvalidEntry);
        }
        Ok(Self(name))
    }
    /// Borrow the validated application entry identity.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
/// What an open vault is worked with, visible only to the encrypted repository.
/// `password` wraps the next data key for the same password. It is absent when
/// the vault was opened with the recovery code, or with a password too short to
/// stay its only protection.
pub struct VaultKey {
    pub(crate) data: Zeroizing<[u8; 32]>,
    pub(crate) password: Option<Zeroizing<[u8; 32]>>,
}
impl VaultKey {
    pub(crate) fn keeps_its_password(&self) -> bool {
        self.password.is_some()
    }
}
/// State without any secret or stored entry metadata.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Unconfigured,
    Locked,
    Unlocked,
}
impl Status {
    /// As records spell it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Unconfigured => "unconfigured",
            Self::Locked => "locked",
            Self::Unlocked => "unlocked",
        }
    }
}
/// Redacted failures are typed; wrong input and damaged ciphertext do not reset data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Locked,
    PassphrasePolicy,
    WrongPassphrase,
    Unavailable,
    Busy,
    Cooldown,
    SessionClosed,
    SessionOwned,
    AlreadyConfigured,
    InvalidEntry,
    Capacity,
    AuditUnavailable,
    MigrationUnavailable,
    /// The vault needs this computer's key and the key store no longer has it.
    DeviceKeyMissing,
    /// This computer has no key store, or it is locked or refuses.
    DeviceKeyUnavailable,
    /// A short password needs a recovery code that was typed back.
    RecoveryCodeNeeded,
    /// Not a code anyone could have been given: a letter is wrong or missing.
    RecoveryCodeMistyped,
    WrongRecoveryCode,
    /// The new code's write was tried and could not be confirmed. Keep both.
    RecoveryCodeNotConfirmed,
    /// Set a new password before making a new code.
    PasswordChangeNeeded,
}
