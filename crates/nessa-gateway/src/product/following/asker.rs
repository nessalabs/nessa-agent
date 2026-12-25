use super::access::not_admitted;
use crate::product::{app_session::AppAsk, socket::admit_now, state::ProductRouteState};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::PrincipalId;
use nessa_gateway_follows::NotRead;
use std::sync::Arc;

#[derive(Clone)]
pub(in crate::product) enum Asker {
    Person(AuthenticatedSession),
    App(Arc<AppAsk>),
}

impl Asker {
    pub(super) fn session(&self) -> &AuthenticatedSession {
        match self {
            Self::Person(session) => session,
            Self::App(app) => app.identity(),
        }
    }

    pub(super) fn person(&self) -> &PrincipalId {
        match self {
            Self::Person(session) => session.context().principal_id(),
            Self::App(app) => app.person(),
        }
    }

    pub(super) async fn admit(
        &self,
        state: &ProductRouteState,
        method: &str,
    ) -> Result<AuthenticatedSession, NotRead> {
        match self {
            Self::Person(session) => admit_now(state, session, method)
                .await
                .map_err(not_admitted),
            Self::App(app) => app.admit(state).await,
        }
    }
}
