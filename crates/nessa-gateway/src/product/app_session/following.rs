use nessa_auth::application::session::{AuthenticatedSession, ScopedAppSession};
use nessa_auth::domain::OwnerRef;
use nessa_contract_work::methods::names::ISSUES_FOLLOW;
use nessa_gateway_follows::{NotRead, Refusal};
use nessa_product_values::{ErrorCode, SharedRefusal};
use nessa_protocol::protocol::RequestFrame;
use nessa_types::app_identity::ExtensionAppId;
use nessa_types::app_rights::AppMethodRight;
use serde_json::{json, Value};

use super::own_project;
use super::way_in::{Asking, Stopped};
use crate::product::issue_access::plugins_owner;
use crate::product::state::ProductRouteState;

#[derive(Clone)]
pub(in crate::product) struct AppAsk {
    session: ScopedAppSession,
    frame: RequestFrame,
    right: AppMethodRight,
}

impl AppAsk {
    pub(super) async fn open(
        state: &ProductRouteState,
        session: &ScopedAppSession,
        mut frame: RequestFrame,
        right: AppMethodRight,
    ) -> Result<Self, Stopped> {
        if frame.method == ISSUES_FOLLOW {
            on_the_plugins_board(state, session, &mut frame).await?;
        }
        let ask = Self {
            session: session.clone(),
            frame,
            right,
        };
        ask.asked(state).await?;
        Ok(ask)
    }

    pub(super) fn frame(&self) -> &RequestFrame {
        &self.frame
    }

    pub(in crate::product) fn app(&self) -> &ExtensionAppId {
        self.session.binding().app()
    }

    pub(in crate::product) fn identity(&self) -> &AuthenticatedSession {
        self.session.app_identity()
    }

    pub(in crate::product) async fn admit(
        &self,
        state: &ProductRouteState,
    ) -> Result<AuthenticatedSession, NotRead> {
        match self.asked(state).await {
            Ok(()) => Ok(self.identity().clone()),
            Err(Stopped::Refused(code) | Stopped::Denied(code)) => {
                Err(NotRead::Refused(Refusal {
                    code,
                    details: None,
                }))
            }
            Err(Stopped::SessionEnds(_)) => Err(NotRead::Again(None)),
        }
    }

    async fn asked(&self, state: &ProductRouteState) -> Result<(), Stopped> {
        let mut frame = self.frame.clone();
        let asking = Asking::read(state, &self.session, &mut frame, self.right).await;
        asking
            .admit(state, &self.session, &self.frame.method)
            .await
    }
}

async fn on_the_plugins_board(
    state: &ProductRouteState,
    session: &ScopedAppSession,
    frame: &mut RequestFrame,
) -> Result<(), Stopped> {
    let own = own_project(state, session).await;
    let owner = plugins_owner(state, own.as_deref())
        .await
        .map_err(|code| Stopped::Denied(code.as_str()))?;
    let Value::Object(params) = &mut frame.params else {
        return Err(Stopped::Refused(SharedRefusal::InvalidRequest.code()));
    };
    let (kind, id) = match owner.subject() {
        OwnerRef::Person(person) => ("person", person.as_str()),
        OwnerRef::Group(group) => ("group", group.as_str()),
    };
    params.insert("owner".into(), json!({ "kind": kind, "id": id }));
    params
        .entry("projectId")
        .or_insert_with(|| json!(own.unwrap_or_default()));
    Ok(())
}
