#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemovalReason {
    AbandonedLogin,
    SignOut,
    IdleExpired,
    CredentialRevoked,
    CredentialExpired,
    InactiveMembership,
    IdentityMismatch,
    InvalidCredential,
    Restored,
}
