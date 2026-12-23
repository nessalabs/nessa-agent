use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::{CredentialId, OrganizationId, PrincipalId};
use nessa_types::app_identity::ExtensionAppId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdmittedAs {
    Owner,
    Grant {
        receiver: String,
        policy_revision: u64,
    },
    Share {
        person: String,
    },
    Visitor {
        person: PrincipalId,
    },
    App {
        app: ExtensionAppId,
        person: PrincipalId,
        project: Option<String>,
    },
}

#[derive(Clone, Debug)]
pub struct Caller {
    session: AuthenticatedSession,
    admitted_as: AdmittedAs,
    frame: String,
}

impl Caller {
    pub(crate) fn new(
        session: AuthenticatedSession,
        admitted_as: AdmittedAs,
        frame: String,
    ) -> Self {
        Self {
            session,
            admitted_as,
            frame,
        }
    }

    pub fn session(&self) -> &AuthenticatedSession {
        &self.session
    }

    pub fn organization(&self) -> &OrganizationId {
        self.session.context().organization_id()
    }

    pub fn principal(&self) -> &PrincipalId {
        self.session.context().principal_id()
    }

    pub fn credential(&self) -> &CredentialId {
        self.session.context().credential_id()
    }

    pub fn frame(&self) -> &str {
        &self.frame
    }

    pub fn admitted_as(&self) -> &AdmittedAs {
        &self.admitted_as
    }
}
