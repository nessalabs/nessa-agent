use super::{MacKey, OutboxError, Registration, RegistrationStop, RegistrationStops, Target};
use crate::domain::{Destination, ExpiryObserver};
use async_trait::async_trait;
use nessa_auth_ports::application::{
    credential_admin::{
        CredentialAdmin, CredentialAdminError, CredentialIssuePurpose, IssueCredentialOutcome,
        IssueCredentialRequest, ListCredentialsRequest,
    },
    dto::{CredentialMetadataDto, CredentialTransitionDto},
    ports::{AccessAdmission, AccessError, Clock},
};
use nessa_auth_ports::domain::{
    Credential, CredentialId, CredentialLifecycle, CredentialTransition, Initiator, IssuanceCause,
    Membership, OrganizationId, PrincipalId, TransitionCause,
};
use std::sync::Arc;
use subtle::ConstantTimeEq;
use uuid::Uuid;

#[derive(Clone)]
pub struct RegistrationConfig {
    pub destination: Destination,
    pub key: Arc<MacKey>,
}

#[derive(Clone)]
pub struct RegistrationIntent {
    pub id: Uuid,
    pub issue: IssueCredentialRequest,
    pub config: RegistrationConfig,
    pub observed_at_ms: u64,
}

impl RegistrationIntent {
    pub(crate) fn resolve(&self, original: &Self) -> Result<Self, OutboxError> {
        let mut selected = original.clone();
        selected.id = self.id;
        selected.issue.credential_id = self.issue.credential_id.clone();
        selected.issue.issued_at = self.issue.issued_at;
        selected.observed_at_ms = self.observed_at_ms;
        self.registration()?;
        if self.same_values(&selected) {
            Ok(selected)
        } else {
            Err(OutboxError::Conflict)
        }
    }

    pub(crate) fn same_values(&self, other: &Self) -> bool {
        self.issue == other.issue
            && self.observed_at_ms == other.observed_at_ms
            && self.config.destination == other.config.destination
            && bool::from(
                self.config
                    .key
                    .expose_bytes()
                    .ct_eq(other.config.key.expose_bytes()),
            )
    }

    pub fn registration(&self) -> Result<Registration, OutboxError> {
        if self.issue.issued_at != self.observed_at_ms / 1000 {
            return Err(OutboxError::Invalid);
        }
        Ok(Registration {
            id: self.id,
            target: Target {
                credential: CredentialId::new(&self.issue.credential_id)
                    .map_err(|_| OutboxError::Invalid)?,
                principal: PrincipalId::new(&self.issue.principal.id)
                    .map_err(|_| OutboxError::Invalid)?,
                organization: OrganizationId::new(&self.issue.membership.organization_id)
                    .map_err(|_| OutboxError::Invalid)?,
                owner: PrincipalId::new(&self.issue.issuer_principal_id)
                    .map_err(|_| OutboxError::Invalid)?,
            },
            destination: self.config.destination.clone(),
            key: self.config.key.clone(),
        })
    }
}

#[async_trait]
pub trait RegistrationIntents: Send + Sync {
    async fn reserve(
        &self,
        proposed: RegistrationIntent,
    ) -> Result<RegistrationIntent, OutboxError>;
    async fn install(&self, intent: RegistrationIntent) -> Result<(), OutboxError>;
    async fn discard(&self, id: Uuid) -> Result<(), OutboxError>;
    async fn cancel_uninstalled(
        &self,
        intent: RegistrationIntent,
        stop: RegistrationStop,
    ) -> Result<UninstalledCancellation, OutboxError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UninstalledCancellation {
    Cancelled,
    Installed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegistrationFailure {
    Auth(CredentialAdminError),
    Store(OutboxError),
    NotInstalled(OutboxError),
    Inconsistent,
    Stopped,
    StoppedCleanup(OutboxError),
    OriginRecoveryRequired,
}

#[async_trait]
pub trait RegistrationLookup: Send + Sync {
    async fn registration(
        &self,
        credential: &CredentialId,
    ) -> Result<Option<Registration>, OutboxError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegisteredWebhook {
    pub registration_id: Uuid,
    pub credential: CredentialMetadataDto,
    pub transitions: Vec<CredentialTransitionDto>,
}

pub struct RegisterWebhook<'a> {
    pub credentials: &'a dyn CredentialAdmin,
    pub admission: &'a dyn AccessAdmission,
    pub intents: &'a dyn RegistrationIntents,
    pub stops: &'a dyn RegistrationStops,
    pub clock: &'a dyn Clock,
}

impl RegisterWebhook<'_> {
    pub async fn execute(
        &self,
        mut proposed: RegistrationIntent,
    ) -> Result<RegisteredWebhook, RegistrationFailure> {
        proposed.issue.purpose = CredentialIssuePurpose::Webhook;
        proposed.issue.issued_at = proposed.observed_at_ms / 1000;
        let reserved = self
            .intents
            .reserve(proposed.clone())
            .await
            .map_err(RegistrationFailure::Store)?;
        let intent = reserved
            .resolve(&proposed)
            .map_err(|_| RegistrationFailure::Inconsistent)?;
        let outcome = match self.credentials.issue(intent.issue.clone()).await {
            Ok(outcome) => outcome,
            Err(CredentialAdminError::OriginRecoveryRequired) => {
                return Err(RegistrationFailure::OriginRecoveryRequired);
            }
            Err(error @ (CredentialAdminError::Conflict | CredentialAdminError::Capacity)) => {
                self.intents
                    .discard(intent.id)
                    .await
                    .map_err(RegistrationFailure::Store)?;
                return Err(RegistrationFailure::Auth(error));
            }
            Err(error) => return Err(RegistrationFailure::Auth(error)),
        };
        let replay = matches!(
            &outcome,
            IssueCredentialOutcome::ExistingSecretUnavailable { .. }
        );
        let (metadata, transitions) = match outcome {
            IssueCredentialOutcome::Issued {
                metadata,
                transitions,
                evidence,
            } => {
                drop(evidence);
                (metadata, transitions)
            }
            IssueCredentialOutcome::ExistingSecretUnavailable {
                metadata,
                transitions,
            } => (metadata, transitions),
        };
        if replay && metadata.id != intent.issue.credential_id {
            let current = self
                .credentials
                .list(ListCredentialsRequest {
                    organization_id: intent.issue.membership.organization_id.clone(),
                })
                .await
                .map_err(RegistrationFailure::Auth)?
                .credentials;
            if current
                .iter()
                .any(|saved| saved.organization_id != intent.issue.membership.organization_id)
                || !current.iter().any(|saved| saved.id == metadata.id)
            {
                return Err(RegistrationFailure::Inconsistent);
            }
            if !current
                .iter()
                .any(|saved| saved.id == intent.issue.credential_id)
            {
                self.intents
                    .discard(intent.id)
                    .await
                    .map_err(RegistrationFailure::Store)?;
                return Err(RegistrationFailure::Auth(CredentialAdminError::Conflict));
            }
        }
        let expected = CredentialTransition::new(
            CredentialId::new(&intent.issue.credential_id)
                .map_err(|_| RegistrationFailure::Inconsistent)?,
            None,
            CredentialLifecycle {
                issued_at: intent.issue.issued_at,
                expires_at: intent.issue.expires_at,
                revoked_at: None,
            },
            TransitionCause::Issued(IssuanceCause::WebhookIssue),
            Initiator::Principal(
                PrincipalId::new(&intent.issue.issuer_principal_id)
                    .map_err(|_| RegistrationFailure::Inconsistent)?,
            ),
            intent.issue.issued_at,
        )
        .map_err(|_| RegistrationFailure::Inconsistent)?;
        if !matches_request(&intent.issue, &metadata) {
            return Err(RegistrationFailure::Inconsistent);
        }
        let credential = Credential::try_from(metadata.clone())
            .map_err(|_| RegistrationFailure::Inconsistent)?;
        let membership = Membership::try_from(intent.issue.membership.clone())
            .map_err(|_| RegistrationFailure::Inconsistent)?;
        let hold = self
            .admission
            .hold(credential.id())
            .await
            .map_err(|error: AccessError| {
                if error.is_momentary() {
                    RegistrationFailure::Auth(CredentialAdminError::Unavailable)
                } else {
                    RegistrationFailure::Stopped
                }
            })?;
        let revocation = hold
            .snapshot
            .revocation_fact()
            .map_err(|_| RegistrationFailure::Inconsistent)?;
        let expected_current = match revocation {
            Some(fact) if credential.revoked_at().is_none() => {
                Credential::try_from(CredentialMetadataDto {
                    revoked_at: fact.transition().after().revoked_at,
                    ..metadata.clone()
                })
                .map_err(|_| RegistrationFailure::Inconsistent)?
            }
            _ => credential.clone(),
        };
        if hold.snapshot.credential != expected_current
            || hold.snapshot.membership.id() != membership.id()
            || hold.snapshot.membership.principal_id() != membership.principal_id()
            || hold.snapshot.membership.organization_id() != membership.organization_id()
            || hold.snapshot.membership.principal_id() != credential.principal_id()
        {
            return Err(RegistrationFailure::Inconsistent);
        }
        let origin = &hold.snapshot.origin;
        if origin.requires_webhook_recovery() {
            return Err(RegistrationFailure::OriginRecoveryRequired);
        }
        if !origin.matches(&credential, hold.snapshot.revision)
            || origin.transition() != &expected
            || origin.correlation() != Some(intent.issue.request_id.as_str())
            || transitions.len() != 1
            || transitions[0].sequence != origin.sequence()
            || transitions[0].revision != origin.revision()
            || transitions[0].correlation.as_deref() != Some(intent.issue.request_id.as_str())
            || CredentialTransition::try_from(transitions[0].clone()).as_ref() != Ok(&expected)
        {
            return Err(RegistrationFailure::Inconsistent);
        }
        let now_ms = self.clock.unix_milliseconds();
        let stop = if let Some(fact) = revocation {
            Some(RegistrationStop::revoked(fact, now_ms))
        } else if credential
            .expires_at()
            .is_some_and(|at| now_ms / 1000 >= at)
        {
            Some(RegistrationStop::expired(
                ExpiryObserver::Owner(
                    intent
                        .registration()
                        .map_err(RegistrationFailure::NotInstalled)?
                        .target
                        .owner,
                ),
                now_ms,
            ))
        } else {
            None
        };
        if let Some(stop) = stop {
            let cleanup = match self.intents.cancel_uninstalled(intent, stop.clone()).await {
                Ok(UninstalledCancellation::Cancelled) => Ok(()),
                Ok(UninstalledCancellation::Installed) => {
                    self.stops
                        .stop_credential(credential.id().clone(), stop)
                        .await
                }
                Err(error) => Err(error),
            };
            drop(hold);
            cleanup.map_err(RegistrationFailure::StoppedCleanup)?;
            return Err(RegistrationFailure::Stopped);
        }
        if !hold.snapshot.membership.is_active() || !credential.is_valid_at(now_ms / 1000) {
            return Err(RegistrationFailure::Stopped);
        }
        if hold.snapshot.membership != membership {
            return Err(RegistrationFailure::Inconsistent);
        }
        let registration_id = intent.id;
        self.intents
            .install(intent)
            .await
            .map_err(RegistrationFailure::NotInstalled)?;
        drop(hold);
        Ok(RegisteredWebhook {
            registration_id,
            credential: metadata,
            transitions,
        })
    }
}

fn matches_request(request: &IssueCredentialRequest, metadata: &CredentialMetadataDto) -> bool {
    metadata.id == request.credential_id
        && metadata.principal_id == request.principal.id
        && metadata.organization_id == request.membership.organization_id
        && metadata.audience_id == request.audience_id
        && metadata.issued_at == request.issued_at
        && metadata.expires_at == request.expires_at
        && metadata.grants == request.grants
}
