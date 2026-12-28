use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use nessa_auth::application::ports::AccessError;
use nessa_auth::{
    application::session::AppCallAsk, application::session::AppCallFacts,
    application::session::AuthenticatedSession, application::session::ScopedAppSession,
};
use nessa_contract_work::shapes::IssueErrorCode;
use nessa_gateway_frame::{AdmittedAs, Allowed, AskAgain, Gate, NotAdmitted};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_types::app_rights::{AppMethodRight, AppRightReach};
use serde_json::Value;

use super::missing::told;
use super::{admit, asked, keep_call, keep_opened, own_project, target, Asked};
use crate::product::app_tabs::{self, TAB_OPEN};
use crate::product::areas::{self, Journaled};
use crate::product::session_journal::SocketJournal;
use crate::product::socket::admission_code;
use crate::product::state::ProductRouteState;

pub(super) struct Asking {
    right: AppMethodRight,
    pub(super) project: Option<String>,
    asked: Result<Asked, Stopped>,
}

#[derive(Clone, Copy)]
pub(super) enum Stopped {
    Refused(&'static str),
    Denied(&'static str),
    SessionEnds(AccessError),
}

impl Asking {
    pub(super) async fn read(
        state: &ProductRouteState,
        session: &ScopedAppSession,
        frame: &mut RequestFrame,
        right: AppMethodRight,
    ) -> Self {
        let project = match own_project(state, session).await {
            Ok(project) => project,
            Err(error) => {
                return Self {
                    right,
                    project: None,
                    asked: Err(Stopped::SessionEnds(error)),
                }
            }
        };
        let own = project.as_deref();
        let asked = if frame.method == TAB_OPEN {
            app_tabs::asked(state, session, frame, right, own).await
        } else {
            asked(frame, right, own)
        };
        Self {
            right,
            project,
            asked: asked.map_err(Stopped::Refused),
        }
    }

    pub(super) fn reach(&self) -> AppRightReach {
        self.asked
            .as_ref()
            .map_or(self.right.reach, |asked| asked.reach)
    }

    pub(super) fn asks(&self) -> Vec<AppCallAsk> {
        self.asked
            .as_ref()
            .map(|asked| asked.asks.clone())
            .unwrap_or_default()
    }

    pub(super) async fn admit(
        &self,
        state: &ProductRouteState,
        session: &ScopedAppSession,
        method: &str,
    ) -> Result<(), Stopped> {
        let Asked { reach, asks } = self.asked.as_ref().map_err(|stopped| *stopped)?;
        let Some(grant) = crate::product::method_list::ProductMethod::parse(method)
            .and_then(crate::product::method_list::ProductMethod::grant)
        else {
            return Err(Stopped::Denied("not_allowed"));
        };
        let call = AppCallFacts {
            method,
            grant,
            right: self.right,
            reach: *reach,
            asks,
        };
        match admit(state, session, call).await {
            Ok(true) => Ok(()),
            Ok(false) if method == TAB_OPEN => Err(Stopped::Denied(
                app_tabs::refusal(state, session, asks).await,
            )),
            Ok(false) => Err(Stopped::Denied("not_allowed")),
            Err(error) => Err(Stopped::SessionEnds(error)),
        }
    }
}

pub(super) async fn answer(
    state: &ProductRouteState,
    session: &ScopedAppSession,
    journal: &Arc<SocketJournal>,
    frame: RequestFrame,
    client: &str,
    asking: &Asking,
) -> Result<OutgoingMessage, AccessError> {
    let call = Arc::new(AppCall {
        state: state.clone(),
        project: asking.project.clone(),
        out_of_reach: AtomicBool::new(false),
        method: frame.method.clone(),
        asks: asking.asks(),
        session: session.clone(),
        journal: journal.clone(),
        target: target(&frame),
        stopped: OnceLock::new(),
    });
    let gate = AppGate {
        state,
        asking,
        call: &call,
    };
    let connected = session.app_identity().clone();
    let method = frame.method.clone();
    let journaled = Journaled::App(call.clone());
    let answer = areas::answer_in_a_lane(
        state,
        connected,
        frame,
        &gate,
        Some(client),
        call.clone(),
        journaled,
    )
    .await;
    match call.stopped.get() {
        Some(Stopped::SessionEnds(error)) => Err(*error),
        _ => {
            keep_opened(session, journal, &method, &answer).await;
            let reach = if call.out_of_reach.load(Ordering::Acquire) {
                AppRightReach::Everywhere
            } else {
                asking.reach()
            };
            Ok(told(state, session, &method, reach, &call.asks, answer).await)
        }
    }
}

pub(in crate::product) struct AppCall {
    state: ProductRouteState,
    project: Option<String>,
    out_of_reach: AtomicBool,
    method: String,
    asks: Vec<AppCallAsk>,
    session: ScopedAppSession,
    journal: Arc<SocketJournal>,
    target: Option<String>,
    stopped: OnceLock<Stopped>,
}

impl AppCall {
    pub(in crate::product) fn refused(&self, method: &str, code: &str) {
        let denied = match self.stopped.get() {
            Some(stopped) => matches!(stopped, Stopped::Denied(_)),
            None => {
                super::is_journaled(method, code)
                    || code == IssueErrorCode::NotAllowed.as_str()
                        && self.out_of_reach.load(Ordering::Acquire)
            }
        };
        if denied {
            self.journal
                .denied_to_app(&self.session, method, self.target.clone());
        }
    }
}

#[async_trait]
impl AskAgain for AppCall {
    async fn may_call(
        &self,
        _: &AuthenticatedSession,
        method: &'static str,
    ) -> Result<bool, AccessError> {
        let Some(right) = super::right_of(method) else {
            return Ok(false);
        };
        super::still_reaches(&self.state, &self.session, method, right.reach).await
    }

    async fn may_reach(&self, method: &'static str, project: &str) -> Result<bool, AccessError> {
        let reach = if self.project.as_deref() == Some(project) {
            AppRightReach::Own
        } else {
            AppRightReach::Everywhere
        };
        let asks = if self.method == method {
            &self.asks
        } else {
            super::always_asks(method)
        };
        let reaches = super::still_admits(&self.state, &self.session, method, reach, asks).await?;
        if !reaches {
            self.out_of_reach.store(true, Ordering::Release);
        }
        Ok(reaches)
    }
}

struct AppGate<'a> {
    state: &'a ProductRouteState,
    asking: &'a Asking,
    call: &'a AppCall,
}

#[async_trait]
impl Gate for AppGate<'_> {
    async fn admit(
        &self,
        connected: &AuthenticatedSession,
        method: &'static str,
        _frame: &str,
        _params: &Value,
    ) -> Result<Allowed, NotAdmitted> {
        let app = &self.call.session;
        let admitted = match self.asking.admit(self.state, app, method).await {
            Ok(()) => keep_call(app, &self.call.journal, method, self.call.target.clone())
                .await
                .map_err(Stopped::Refused),
            Err(stopped) => Err(stopped),
        };
        match admitted {
            Ok(()) => Ok(Allowed {
                session: connected.clone(),
                admitted_as: AdmittedAs::App {
                    app: app.binding().app().clone(),
                    person: app.binding().person().clone(),
                    project: self.asking.project.clone(),
                },
            }),
            Err(stopped) => {
                let code = match &stopped {
                    Stopped::Refused(code) | Stopped::Denied(code) => code,
                    Stopped::SessionEnds(error) => admission_code(*error),
                };
                let _ = self.call.stopped.set(stopped);
                Err(NotAdmitted { code })
            }
        }
    }
}
