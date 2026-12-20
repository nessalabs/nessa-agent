use std::error::Error;
use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DomainError {
    InvalidValue {
        field: &'static str,
        reason: &'static str,
    },
    InvalidCredentialLifetime {
        issued_at: u64,
        expires_at: u64,
    },
    GrantOrganizationMismatch,
    RevokedBeforeIssued {
        issued_at: u64,
        revoked_at: u64,
    },
    InvalidTransition {
        reason: &'static str,
    },
    ReservedAppNamespace,
}

impl fmt::Display for DomainError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidValue { field, reason } => {
                write!(formatter, "invalid {field}: {reason}")
            }
            Self::InvalidCredentialLifetime {
                issued_at,
                expires_at,
            } => write!(
                formatter,
                "credential expiration {expires_at} must be after issuance {issued_at}"
            ),
            Self::GrantOrganizationMismatch => {
                formatter.write_str("credential grant belongs to another organization")
            }
            Self::RevokedBeforeIssued {
                issued_at,
                revoked_at,
            } => write!(
                formatter,
                "credential revocation {revoked_at} precedes issuance {issued_at}"
            ),
            Self::InvalidTransition { reason } => {
                write!(formatter, "invalid credential transition: {reason}")
            }
            Self::ReservedAppNamespace => {
                formatter.write_str("app namespace \"nessa\" is reserved for the default app")
            }
        }
    }
}

impl Error for DomainError {}
