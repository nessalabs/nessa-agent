use crate::browser_session::domain::value_objects::{
    LoginCode, LoginGrant, BROWSER_ACTIONS, LOGIN_CODE_SECONDS,
};
use nessa_auth::application::{
    credential_admin::{
        CredentialAdmin, CredentialIssuePurpose, IssueCredentialOutcome, IssueCredentialRequest,
    },
    dto::{
        CredentialGrantDto, MembershipInputDto, MembershipRoleDto, MembershipStateDto,
        PrincipalInputDto, PrincipalKindDto, ResourceDto,
    },
    ports::{AccessError, Clock},
};
use nessa_auth::domain::AudienceId;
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
#[derive(Default)]
pub struct LoginCodes {
    waiting: Mutex<Vec<Waiting>>,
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

    pub fn take(&self, code: &LoginCode, now: u64) -> Option<LoginGrant> {
        let digest = code.digest();
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        let index = waiting.iter().position(|entry| entry.digest == digest)?;
        let entry = waiting.swap_remove(index);
        (now < entry.expires_at).then_some(entry.grant)
    }
}

/// Spend a login code and mint the browser credential it names, answering
/// that credential's secret for the sign-in that follows. A code that is
/// unknown, spent or expired is `InvalidCredential`, and mints nothing.
pub struct ClaimLoginCode<'a> {
    pub codes: &'a LoginCodes,
    pub admin: &'a dyn CredentialAdmin,
    pub clock: &'a dyn Clock,
    pub audience: &'a AudienceId,
}

impl ClaimLoginCode<'_> {
    pub async fn execute(&self, code: &LoginCode) -> Result<String, AccessError> {
        let now = self.clock.unix_seconds();
        let grant = self
            .codes
            .take(code, now)
            .ok_or(AccessError::InvalidCredential)?;
        let outcome = self
            .admin
            .issue(IssueCredentialRequest {
                purpose: CredentialIssuePurpose::Product,
                request_id: grant.credential_id.clone(),
                issuer_principal_id: grant.issuer_principal_id,
                credential_id: grant.credential_id,
                principal: PrincipalInputDto {
                    id: grant.principal_id.clone(),
                    kind: PrincipalKindDto::Integration,
                },
                membership: MembershipInputDto {
                    id: grant.principal_id.clone(),
                    principal_id: grant.principal_id,
                    organization_id: grant.organization_id.clone(),
                    role: MembershipRoleDto::Member,
                    state: MembershipStateDto::Active,
                },
                audience_id: self.audience.as_str().to_owned(),
                issued_at: now,
                expires_at: grant.credential_expires_at,
                grants: BROWSER_ACTIONS
                    .iter()
                    .map(|action| CredentialGrantDto {
                        action: (*action).to_owned(),
                        resource: ResourceDto {
                            organization_id: grant.organization_id.clone(),
                            id: self.audience.as_str().to_owned(),
                        },
                    })
                    .collect(),
            })
            .await
            .map_err(|_| AccessError::Unavailable)?;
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
