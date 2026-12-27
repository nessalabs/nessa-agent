//! Scoped app authentication reuses the credential owner and current-session
//! checks without creating an ordinary Product or browser session.

use super::{validate_current, AuthenticatedSession};
use crate::{
    application::{
        app_credential::{AppCredentialBinding, AppCredentialSnapshot, AppCredentials},
        origin::CredentialOrigin,
        ports::{AccessError, Clock, CredentialEvidence, Decision, PolicyEvaluator},
    },
    domain::{
        Action, AppCall, AppCallUsage, AudienceId, AuthContext, CredentialId, OrganizationId,
        PrincipalId, Resource, ResourceId,
    },
};
use nessa_types::app_rights::{AppMethodRight, AppRightReach};

/// Authenticated app identity. This is not an ordinary session and grants
/// no request or conversation operation.
#[derive(Clone, Debug)]
pub struct ScopedAppSession {
    identity: AuthenticatedSession,
    origin: CredentialOrigin,
    binding: AppCredentialBinding,
}

impl ScopedAppSession {
    /// Identity selectors stamped with the registry-proven app namespace.
    pub fn context(&self) -> &AuthContext {
        self.identity.context()
    }

    /// Exclusive expiry reported by the credential owner.
    pub fn expires_at(&self) -> Option<u64> {
        self.identity.expires_at()
    }

    /// Auth revision at entry, not proof of a current permission.
    pub fn auth_revision(&self) -> u64 {
        self.identity.auth_revision()
    }

    pub fn binding(&self) -> &AppCredentialBinding {
        &self.binding
    }

    pub fn app_identity(&self) -> &AuthenticatedSession {
        &self.identity
    }
}

/// Authenticate app proof for a trusted app composition, not a mounted route.
pub struct AuthenticateAppSession<'a> {
    pub credentials: &'a dyn AppCredentials,
    pub clock: &'a dyn Clock,
    pub policy: &'a dyn PolicyEvaluator,
}

impl AuthenticateAppSession<'_> {
    pub async fn execute(
        &self,
        evidence: &CredentialEvidence,
        audience: &AudienceId,
    ) -> Result<ScopedAppSession, AccessError> {
        let snapshot = self.credentials.verify_app(evidence, audience).await?;
        self.enter(snapshot, audience)
    }

    pub async fn of_principal(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
        audience: &AudienceId,
    ) -> Result<ScopedAppSession, AccessError> {
        let now = self.clock.unix_seconds();
        let live = self.credentials.live_app(organization, principal, now);
        self.enter(live.await?.ok_or(AccessError::Denied)?, audience)
    }

    fn enter(
        &self,
        snapshot: AppCredentialSnapshot,
        audience: &AudienceId,
    ) -> Result<ScopedAppSession, AccessError> {
        let AppCredentialSnapshot { access, binding } = snapshot;
        let credential = &access.credential;
        if credential.audience_id() != audience {
            return Err(AccessError::IdentityMismatch);
        }
        let context = AuthContext::new(
            credential.principal_id().clone(),
            credential.organization_id().clone(),
            access.membership.id().clone(),
            credential.id().clone(),
            credential.audience_id().clone(),
        )
        .with_verified_app(binding.app().clone());
        let identity = AuthenticatedSession {
            context,
            expires_at: credential.expires_at().into(),
            auth_revision: access.revision,
            kind: super::SessionKind::App,
        };
        validate_current(&identity, &access, self.clock)?;
        let action = Action::new("appCredential.enter").map_err(|_| AccessError::Unavailable)?;
        let gateway = Resource::new(
            credential.organization_id().clone(),
            ResourceId::new(audience.as_str()).map_err(|_| AccessError::Unavailable)?,
        );
        if self
            .policy
            .evaluate(identity.context(), &action, &gateway, &access)?
            != Decision::Allow
        {
            return Err(AccessError::Denied);
        }
        Ok(ScopedAppSession {
            identity,
            origin: access.origin,
            binding,
        })
    }
}

pub struct ReadCurrentAppSession<'a> {
    pub credentials: &'a dyn AppCredentials,
    pub clock: &'a dyn Clock,
}

impl ReadCurrentAppSession<'_> {
    pub async fn execute(
        &self,
        session: &ScopedAppSession,
    ) -> Result<AppCredentialBinding, AccessError> {
        let AppCredentialSnapshot { access, binding } = self
            .credentials
            .read_app(session.context().credential_id())
            .await?;
        validate_current(&session.identity, &access, self.clock)?;
        if access.origin != session.origin || binding != session.binding {
            return Err(AccessError::IdentityMismatch);
        }
        Ok(binding)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AppCallAsk {
    /// A new conversation in `full` approval mode.
    FullAccess,
    StartLead,
    NamedChat,
    StartChat,
    StartCall,
    DecisionsCall,
    /// A new conversation in a named environment.
    Environment,
    /// A message linking files or uploads from this computer.
    LinkedFiles,
    WebPage,
    OtherChat,
}

impl AppCallAsk {
    /// The ask as policy spells it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FullAccess => "fullAccess",
            Self::StartLead => "startLead",
            Self::NamedChat => "namedChat",
            Self::StartChat => "startChat",
            Self::StartCall => "startCall",
            Self::DecisionsCall => "decisionsCall",
            Self::Environment => "environment",
            Self::LinkedFiles => "linkedFiles",
            Self::WebPage => "webPage",
            Self::OtherChat => "otherChat",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AppCallFacts<'a> {
    pub method: &'a str,
    pub grant: &'a str,
    pub right: AppMethodRight,
    pub reach: AppRightReach,
    pub asks: &'a [AppCallAsk],
}

/// What an app already has, as the conversation service finds it where a
/// create or a send takes effect: how many conversations it keeps, how many
/// of them have work not yet settled, and what this call would add.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AppUsage {
    pub kept: u64,
    pub busy: u64,
    /// The call makes a new conversation.
    pub creates: bool,
    /// The call starts work in a conversation that has none.
    pub starts_work: bool,
}

pub struct AdmitAppCall<'a> {
    pub credentials: &'a dyn AppCredentials,
    pub clock: &'a dyn Clock,
    pub policy: &'a dyn PolicyEvaluator,
}

impl AdmitAppCall<'_> {
    pub async fn execute(
        &self,
        session: &ScopedAppSession,
        call: AppCallFacts<'_>,
    ) -> Result<AppCredentialBinding, AccessError> {
        let AppCredentialSnapshot { access, binding } = self
            .credentials
            .read_app(session.context().credential_id())
            .await?;
        validate_current(&session.identity, &access, self.clock)?;
        if access.origin != session.origin || binding != session.binding {
            return Err(AccessError::IdentityMismatch);
        }
        let action = Action::new("appCredential.call").map_err(|_| AccessError::Unavailable)?;
        let grant_action = Action::new(call.grant).map_err(|_| AccessError::Denied)?;
        let resource = Resource::new(
            session.context().organization_id().clone(),
            ResourceId::new(session.context().audience_id().as_str())
                .map_err(|_| AccessError::Unavailable)?,
        )
        .with_app_call(AppCall {
            method: call.method.to_owned(),
            rights: binding.rights().iter().collect(),
            need: Some((call.right, call.reach)),
            asks: call
                .asks
                .iter()
                .map(|ask| ask.as_str().to_owned())
                .collect(),
            usage: None,
        });
        if self
            .policy
            .evaluate(session.context(), &action, &resource, &access)?
            != Decision::Allow
        {
            return Err(AccessError::Denied);
        }
        match self
            .policy
            .evaluate(session.context(), &grant_action, &resource, &access)?
        {
            Decision::Allow => Ok(binding),
            _ => Err(AccessError::Denied),
        }
    }
}

/// Whether the app `principal`, signed in with `credential`, may have one more
/// conversation, or start work in one more, given its `usage`
/// (`appCredential.use`, policy `app_use.limits`). Asked by the conversation
/// service where the create or the send takes effect, after a replay of a
/// request that already did was answered from its receipt. `Ok(false)` is
/// over a limit; an error is that it could not be decided, or the
/// credential is no longer current.
pub struct AdmitAppUsage<'a> {
    pub credentials: &'a dyn AppCredentials,
    pub clock: &'a dyn Clock,
    pub policy: &'a dyn PolicyEvaluator,
}

impl AdmitAppUsage<'_> {
    pub async fn execute(
        &self,
        principal: &PrincipalId,
        credential: &CredentialId,
        usage: AppUsage,
    ) -> Result<bool, AccessError> {
        let AppCredentialSnapshot { access, binding } =
            self.credentials.read_app(credential).await?;
        let held = &access.credential;
        // The work is counted as `principal`'s: only its own credential
        // speaks for it.
        if held.principal_id() != principal {
            return Err(AccessError::IdentityMismatch);
        }
        let context = AuthContext::new(
            held.principal_id().clone(),
            held.organization_id().clone(),
            access.membership.id().clone(),
            held.id().clone(),
            held.audience_id().clone(),
        )
        .with_verified_app(binding.app().clone());
        let identity = AuthenticatedSession {
            context,
            expires_at: held.expires_at().into(),
            auth_revision: access.revision,
            kind: super::SessionKind::App,
        };
        validate_current(&identity, &access, self.clock)?;
        let action = Action::new("appCredential.use").map_err(|_| AccessError::Unavailable)?;
        let call = Resource::new(
            held.organization_id().clone(),
            ResourceId::new(held.audience_id().as_str()).map_err(|_| AccessError::Unavailable)?,
        )
        .with_app_call(AppCall {
            method: if usage.creates {
                AppCall::CREATES
            } else {
                AppCall::SENDS
            }
            .to_owned(),
            rights: binding.rights().iter().collect(),
            need: None,
            asks: Vec::new(),
            usage: Some(AppCallUsage {
                conversations: usage.kept,
                running: usage.busy,
                starts_run: usage.starts_work,
            }),
        });
        match self
            .policy
            .evaluate(identity.context(), &action, &call, &access)
        {
            Ok(Decision::Allow) => Ok(true),
            Ok(_) | Err(AccessError::Denied) => Ok(false),
            Err(error) => Err(error),
        }
    }
}
