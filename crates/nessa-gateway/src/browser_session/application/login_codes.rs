use crate::browser_session::domain::value_objects::{
    LoginCode, LoginGrant, LOGIN_CODE_SECONDS, WINDOW_CREDENTIAL_SECONDS,
};
use nessa_auth::application::{
    credential_admin::{
        CredentialAdminError, IssueCredentialOutcome, IssueWindowRequest, WindowCredentials,
    },
    ports::{AccessError, Clock},
};
use std::sync::{Mutex, PoisonError};

/// How many unexpired codes may wait at once.
pub const LOGIN_CODE_CAPACITY: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginCodeRefusal {
    TooMany,
}

struct Waiting {
    digest: [u8; 32],
    expires_at: u64,
    grant: LoginGrant,
}

/// The gateway's waiting login codes, kept in memory as digests
/// (docs/state/services/host/startup/browser-login-claim.md). Taking a code
/// is one step under one lock that also judges its expiry by the clock the
/// caller read for that step, so two claims of one code cannot both pass.
///
/// `claims` orders a claim (take the code, issue its credential) against a
/// withdrawal: a revoke of a credential a code names either removes the code
/// before any claim takes it, or waits until the claim has issued the
/// credential, so the revoke then finds it.
#[derive(Default)]
pub struct LoginCodes {
    waiting: Mutex<Vec<Waiting>>,
    claims: tokio::sync::Mutex<()>,
}

/// Held while a revoke of a withdrawn code's credential runs; no claim
/// starts or finishes meanwhile.
pub struct Withdrawal<'a> {
    _claims: tokio::sync::MutexGuard<'a, ()>,
    /// Whether a waiting code naming the credential was removed.
    pub withdrew: bool,
}

impl LoginCodes {
    pub fn mint(
        &self,
        code: &LoginCode,
        now: u64,
        grant: LoginGrant,
    ) -> Result<u64, LoginCodeRefusal> {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.retain(|entry| now < entry.expires_at);
        if waiting.len() >= LOGIN_CODE_CAPACITY {
            return Err(LoginCodeRefusal::TooMany);
        }
        let expires_at = now.saturating_add(LOGIN_CODE_SECONDS);
        waiting.push(Waiting {
            digest: code.digest(),
            expires_at,
            grant,
        });
        Ok(expires_at)
    }

    /// Remove every waiting code that `minter` minted for `credential_id`,
    /// after any claim already under way has issued its credential.
    pub async fn withdraw(&self, credential_id: &str, minter: &str) -> Withdrawal<'_> {
        let claims = self.claims.lock().await;
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        let before = waiting.len();
        waiting.retain(|entry| {
            entry.grant.credential_id != credential_id || entry.grant.minter_credential_id != minter
        });
        Withdrawal {
            _claims: claims,
            withdrew: waiting.len() != before,
        }
    }

    pub fn take(&self, code: &LoginCode, now: u64) -> Option<LoginGrant> {
        let digest = code.digest();
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        let index = waiting.iter().position(|entry| entry.digest == digest)?;
        let entry = waiting.swap_remove(index);
        (now < entry.expires_at).then_some(entry.grant)
    }
}

/// Spend a login code and issue the window credential it names, answering
/// that credential's secret for the sign-in that follows. A code that is
/// unknown, spent or expired, or whose minter has ended, is
/// `InvalidCredential` and issues nothing
/// (docs/state/services/host/startup/browser-window-credential.md).
pub struct ClaimLoginCode<'a> {
    pub codes: &'a LoginCodes,
    pub windows: &'a dyn WindowCredentials,
    pub clock: &'a dyn Clock,
}

impl ClaimLoginCode<'_> {
    pub async fn execute(&self, code: &LoginCode) -> Result<String, AccessError> {
        let _claims = self.codes.claims.lock().await;
        let now = self.clock.unix_seconds();
        let grant = self
            .codes
            .take(code, now)
            .ok_or(AccessError::InvalidCredential)?;
        let outcome = self
            .windows
            .issue_window(IssueWindowRequest {
                credential_id: grant.credential_id,
                minter_credential_id: grant.minter_credential_id,
                lifetime_seconds: Some(WINDOW_CREDENTIAL_SECONDS),
            })
            .await
            .map_err(|error| match error {
                CredentialAdminError::NotFound => AccessError::InvalidCredential,
                _ => AccessError::Unavailable,
            })?;
        match outcome {
            IssueCredentialOutcome::Issued { evidence, .. } => {
                String::from_utf8(evidence.expose_bytes().to_vec())
                    .map_err(|_| AccessError::Unavailable)
            }
            IssueCredentialOutcome::ExistingSecretUnavailable { .. } => {
                Err(AccessError::InvalidCredential)
            }
        }
    }
}
