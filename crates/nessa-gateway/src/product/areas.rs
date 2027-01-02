use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_domain::agent_execution::executions::{Initiation, Initiator};
use nessa_auth::application::ports::AccessError;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_gateway_frame::{
    AdmittedAs, Allowed, AskAgain, Connected, Gate, NotAdmitted, Refusal, Routes, WayIn, Wire,
};

use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_telemetry::Run;
use serde_json::Value;

use super::admission::Admitted;
use super::refusals::{nothing_done, on_the_wire};
use super::request_runs;
use super::run_ends::{Journaled, RunEnds};
use super::session_journal::SocketJournal;
use super::socket::{
    admission_code, calling_identity, failure, failure_with_details, fits, success,
    valid_product_request,
};
use super::state::{note_limit, ProductRouteState};

use super::method_list::ProductMethod;

pub(super) const fn answered_by_an_area(method: ProductMethod) -> bool {
    !matches!(
        method,
        ProductMethod::SessionsGetRecordsHead
            | ProductMethod::SessionsListRecords
            | ProductMethod::SessionsGetCatalogHead
            | ProductMethod::SessionsListCatalog
            | ProductMethod::SessionsGetCatalogEntry
            | ProductMethod::WindowOpenTab
            | ProductMethod::ConnectionAuthenticate
            | ProductMethod::ConnectionGet
            | ProductMethod::ConnectionRefresh
            | ProductMethod::AgentsFollow
            | ProductMethod::SessionsFollow
            | ProductMethod::SessionsFollowView
            | ProductMethod::SessionsFollowList
            | ProductMethod::TurnsFollowView
            | ProductMethod::FollowsStop
            | ProductMethod::GrantsFollow
            | ProductMethod::IssuesFollow
            | ProductMethod::ArtifactsFollow
            | ProductMethod::KeptPagesFollow
            | ProductMethod::RecordsFollow
            | ProductMethod::BookmarksFollow
            | ProductMethod::RemindersFollow
            | ProductMethod::WindowFollowAgentTabs
            | ProductMethod::ProjectsFollowRules
            | ProductMethod::WorkflowsFollowList
            | ProductMethod::WorkflowRunsFollowList
            | ProductMethod::WorkflowRunsFollowView
    )
}

pub(super) fn none_set_up() -> Areas {
    let routes = ProductMethod::ALL
        .iter()
        .copied()
        .filter(|&method| answered_by_an_area(method))
        .fold(Routes::new(), |routes, method| method.not_set_up(routes));
    WayIn::new(routes, SocketWire)
}

pub(super) type Areas = WayIn<SocketWire>;

#[cfg(test)]
pub(super) fn only(routes: Routes) -> Areas {
    WayIn::new(routes, SocketWire)
}

pub(super) fn set_up(areas: &Areas, routes: Routes) -> Areas {
    WayIn::new(areas.routes().clone().set_up(routes), SocketWire)
}

pub(super) async fn answer(
    state: &ProductRouteState,
    connected: Connected,
    admitted: Admitted,
    journal: Option<Arc<SocketJournal>>,
    run: Run,
) -> OutgoingMessage {
    let (request, place) = admitted.into_parts();
    let frame = request.into_frame();
    let gate = SocketGate::of(state, &frame);
    let ends = Arc::new(RunEnds {
        run: run.clone(),
        journaled: journal.map_or(Journaled::Nowhere, Journaled::Socket),
    });
    let RequestFrame {
        id, method, params, ..
    } = frame;
    let areas = &state.areas;
    let Some(request) = areas.request(&method, id.clone(), params, connected, ends) else {
        return nothing_done(&id, "not_supported");
    };
    request_runs::carried(&run, areas.answer(request.holding(place), &gate)).await
}

pub(super) async fn answer_in_a_lane(
    state: &ProductRouteState,
    connected: AuthenticatedSession,
    frame: RequestFrame,
    gate: &dyn Gate,
    client: Option<&str>,
    asks: Arc<dyn AskAgain>,
    journaled: Journaled,
) -> OutgoingMessage {
    let run = request_runs::begin(&state.runs, &frame);
    let ends = Arc::new(RunEnds {
        run: run.clone(),
        journaled,
    });
    let RequestFrame {
        id, method, params, ..
    } = frame;
    let connected = state
        .connection_work
        .connected(&connected, None, client, asks);
    let areas = &state.areas;
    let Some(request) = areas.request(&method, id.clone(), params, connected, ends) else {
        return nothing_done(&id, "not_supported");
    };
    match areas.admit(state.admission.lanes(), request) {
        Ok(admitted) => request_runs::carried(&run, areas.answer(admitted, gate)).await,
        Err(busy) => busy,
    }
}

pub(super) fn frame_of(method: &str, id: &str, params: &Value) -> RequestFrame {
    RequestFrame {
        kind: "req".to_owned(),
        id: id.to_owned(),
        method: method.to_owned(),
        params: params.clone(),
    }
}

pub(super) struct SocketWire;

impl Wire for SocketWire {
    type Message = OutgoingMessage;

    fn answer(&self, frame: &str, answer: &Value) -> Option<OutgoingMessage> {
        let message = success(frame, answer);
        if !fits(&message) {
            note_limit("product.max_payload_bytes");
            return None;
        }
        Some(message)
    }

    fn refusal(&self, frame: &str, refusal: Refusal) -> OutgoingMessage {
        let refused = match refusal.details {
            Some(details) => failure_with_details(frame, refusal.code, details),
            None => failure(frame, refusal.code),
        };
        match refused {
            OutgoingMessage::Response(refused) => {
                OutgoingMessage::Response(refused.applied(on_the_wire(refusal.happened)))
            }
            other => other,
        }
    }
}

struct AsTheyStandNow(ProductRouteState);

#[async_trait]
impl AskAgain for AsTheyStandNow {
    async fn may_call(
        &self,
        session: &AuthenticatedSession,
        method: &'static str,
    ) -> Result<bool, AccessError> {
        match super::socket::admit_now(&self.0, session, method).await {
            Ok(_) => Ok(true),
            Err("busy") => Err(AccessError::Unavailable),
            Err(_) => Ok(false),
        }
    }

    async fn may_reach(&self, _: &'static str, _: &str) -> Result<bool, AccessError> {
        Err(AccessError::Denied)
    }
}

pub(super) fn standing_of(state: &ProductRouteState) -> Arc<dyn AskAgain> {
    Arc::new(AsTheyStandNow(state.clone()))
}

pub(super) struct SocketGate<'a> {
    state: &'a ProductRouteState,
    well_formed: bool,
}

impl<'a> SocketGate<'a> {
    pub(super) fn of(state: &'a ProductRouteState, frame: &RequestFrame) -> Self {
        Self {
            state,
            well_formed: valid_product_request(frame),
        }
    }
}

#[async_trait]
impl Gate for SocketGate<'_> {
    async fn admit(
        &self,
        connected: &AuthenticatedSession,
        method: &'static str,
        frame: &str,
        params: &Value,
    ) -> Result<Allowed, NotAdmitted> {
        let refused = |code| NotAdmitted { code };
        let (session, _) = calling_identity(self.state, connected, method)
            .await
            .map_err(|error| refused(admission_code(error)))?;
        if !self.well_formed {
            return Err(refused("invalid_request"));
        }
        let asked = frame_of(method, frame, params);
        let initiation = super::read_access::admit_request(self.state, &session, &asked)
            .await
            .map_err(refused)?;
        super::second_right::admit(self.state, &session, method, params)
            .await
            .map_err(refused)?;
        let admitted_as = match admitted_as(&initiation) {
            Some(AdmittedAs::Owner) if super::socket::is_visitor(&session) => AdmittedAs::Visitor {
                person: session.context().principal_id().clone(),
            },
            admitted_as => admitted_as.ok_or(refused("not_allowed"))?,
        };
        Ok(Allowed {
            admitted_as,
            session,
        })
    }
}

pub(super) fn admitted_as(initiation: &Initiation) -> Option<AdmittedAs> {
    match initiation.initiator() {
        Initiator::Owner => Some(AdmittedAs::Owner),
        Initiator::Grant(grant) => Some(AdmittedAs::Grant {
            receiver: grant.grant().to_owned(),
            policy_revision: grant.policy_revision(),
        }),
        Initiator::Shared(shared) => Some(AdmittedAs::Share {
            person: shared.person().to_owned(),
        }),
        Initiator::Agent(_) => None,
    }
}

#[cfg(test)]
#[path = "../../tests/product/areas.rs"]
pub(super) mod tests;
