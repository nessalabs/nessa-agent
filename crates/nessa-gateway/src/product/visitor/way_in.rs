use async_trait::async_trait;
use nessa_agent_domain::agent_execution::executions::Initiation;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_gateway_frame::{AdmittedAs, Allowed, Gate, NotAdmitted};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use serde_json::Value;

use crate::product::areas::{self, Journaled};
use crate::product::read_access::shared_standing;
use crate::product::state::ProductRouteState;

pub(super) async fn standing(
    state: &ProductRouteState,
    visitor: &AuthenticatedSession,
    frame: &RequestFrame,
) -> Result<Initiation, &'static str> {
    match frame.method.as_str() {
        "shares.listReceived" | "shares.listSessions" => Ok(Initiation::owner()),
        "artifacts.read" if crate::product::artifacts::names_no_chat(frame) => {
            Err("invalid_request")
        }
        "artifacts.read" => Ok(Initiation::owner()),
        _ => shared_standing(state, visitor, frame).await,
    }
}

pub(super) async fn answer(
    state: &ProductRouteState,
    visitor: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let gate = VisitorCalls { state };
    let asks = areas::standing_of(state);
    let connected = visitor.clone();
    areas::answer_in_a_lane(
        state,
        connected,
        frame,
        &gate,
        None,
        asks,
        Journaled::Nowhere,
    )
    .await
}

struct VisitorCalls<'a> {
    state: &'a ProductRouteState,
}

#[async_trait]
impl Gate for VisitorCalls<'_> {
    async fn admit(
        &self,
        connected: &AuthenticatedSession,
        method: &'static str,
        frame: &str,
        params: &Value,
    ) -> Result<Allowed, NotAdmitted> {
        let asked = areas::frame_of(method, frame, params);
        let initiation = standing(self.state, connected, &asked)
            .await
            .map_err(|code| NotAdmitted { code })?;
        let admitted_as = match areas::admitted_as(&initiation) {
            Some(AdmittedAs::Owner) => AdmittedAs::Visitor {
                person: connected.context().principal_id().clone(),
            },
            Some(by_a_share) => by_a_share,
            None => {
                return Err(NotAdmitted {
                    code: "not_allowed",
                })
            }
        };
        Ok(Allowed {
            session: connected.clone(),
            admitted_as,
        })
    }
}
