use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_gateway_frame::{Allowed, Gate, NotAdmitted};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use serde_json::Value;

use crate::conversation::application::SetterSignIn;
use crate::product::app_session::target;
use crate::product::areas::{self, SocketGate};
use crate::product::run_ends::Journaled;
use crate::product::session_journal::SocketJournal;
use crate::product::state::ProductRouteState;

pub(super) async fn call(
    state: &ProductRouteState,
    signed_in: SetterSignIn,
    journal: SocketJournal,
    client: &str,
    frame: RequestFrame,
) -> OutgoingMessage {
    let session = signed_in.0.session().clone();
    let method = frame.method.clone();
    let target = target(&frame);
    let gate = ForAnAgent {
        person: SocketGate::of(state, &frame),
        signed_in,
        journal: &journal,
        target: target.clone(),
        denied: AtomicBool::new(false),
    };
    let answer = areas::answer_in_a_lane(
        state,
        session.clone(),
        frame,
        &gate,
        Some(client),
        areas::standing_of(state),
        Journaled::Nowhere,
    )
    .await;
    if gate.denied.load(Ordering::Acquire) || is_denied(&answer) {
        journal.denied(&session, &method, target);
    }
    answer
}

fn is_denied(answer: &OutgoingMessage) -> bool {
    let OutgoingMessage::Response(frame) = answer else {
        return false;
    };
    let error = frame.error.as_ref();
    error.is_some_and(|error| error.code == "not_allowed")
}

struct ForAnAgent<'a> {
    person: SocketGate<'a>,
    signed_in: SetterSignIn,
    journal: &'a SocketJournal,
    target: Option<String>,
    denied: AtomicBool,
}

impl ForAnAgent<'_> {
    fn refused(&self, code: &'static str) -> NotAdmitted {
        if code == "busy" {
            return NotAdmitted { code };
        }
        self.denied(code)
    }

    fn denied(&self, code: &'static str) -> NotAdmitted {
        self.denied.store(true, Ordering::Release);
        NotAdmitted { code }
    }
}

#[async_trait]
impl Gate for ForAnAgent<'_> {
    async fn admit(
        &self,
        connected: &AuthenticatedSession,
        method: &'static str,
        frame: &str,
        params: &Value,
    ) -> Result<Allowed, NotAdmitted> {
        let admitted = self.person.admit(connected, method, frame, params).await;
        let allowed = admitted.map_err(|refused| self.refused(refused.code))?;
        let may_still = self.signed_in.0.may_still_call(method).await;
        match may_still {
            Ok(true) => {}
            Ok(false) => return Err(self.refused("not_allowed")),
            Err(_) => return Err(self.refused("busy")),
        }
        let going_on = self.journal.may_go_on().await;
        let _steady = going_on.map_err(|code| self.denied(code))?;
        self.journal
            .allowed_for_an_agent(method, self.target.clone())
            .await
            .map_err(|_| NotAdmitted {
                code: "audit_unavailable",
            })?;
        self.journal.goes_ahead();
        Ok(allowed)
    }
}
