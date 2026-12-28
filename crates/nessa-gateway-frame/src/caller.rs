use std::sync::Arc;

use nessa_auth_ports::application::session::AuthenticatedSession;
use nessa_auth_ports::domain::{CredentialId, OrganizationId, PrincipalId};
use nessa_types::app_identity::ExtensionAppId;

use crate::connection::ConnectionId;
use crate::standing::{AskAgain, Standing};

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

#[derive(Clone)]
pub struct Connected {
    pub session: AuthenticatedSession,
    pub connection: ConnectionId,
    pub client: Option<Arc<str>>,
    pub asks: Arc<dyn AskAgain>,
}

#[derive(Clone)]
pub struct Caller {
    connected: Connected,
    admitted_as: AdmittedAs,
    frame: String,
}

impl Caller {
    pub(crate) fn new(connected: Connected, admitted_as: AdmittedAs, frame: String) -> Self {
        Self {
            connected,
            admitted_as,
            frame,
        }
    }

    pub fn session(&self) -> &AuthenticatedSession {
        &self.connected.session
    }

    pub fn standing(&self) -> Standing {
        Standing::new(self.session().clone(), self.connected.asks.clone())
    }

    pub fn connection(&self) -> ConnectionId {
        self.connected.connection
    }

    pub fn client(&self) -> Option<&str> {
        self.connected.client.as_deref()
    }

    pub fn organization(&self) -> &OrganizationId {
        self.session().context().organization_id()
    }

    pub fn principal(&self) -> &PrincipalId {
        self.session().context().principal_id()
    }

    pub fn credential(&self) -> &CredentialId {
        self.session().context().credential_id()
    }

    pub fn frame(&self) -> &str {
        &self.frame
    }

    pub fn admitted_as(&self) -> &AdmittedAs {
        &self.admitted_as
    }
}
