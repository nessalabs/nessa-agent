use std::sync::Arc;

use futures_util::future::BoxFuture;
use nessa_gateway_frame::{End, Ends, How};
use nessa_product_values::{ErrorCode, SharedRefusal};
use nessa_telemetry::Run;
use tracing::Instrument;

use super::app_session::AppCall;
use super::conversation;
use super::request_runs;
use super::session_journal::SocketJournal;
use super::state::note_limit;

pub(super) enum Journaled {
    Nowhere,
    Socket(Arc<SocketJournal>),
    App(Arc<AppCall>),
}

impl Journaled {
    fn refused(&self, end: &End, code: &str) {
        match self {
            Self::Nowhere => {}
            Self::Socket(journal) if code == "not_allowed" => {
                journal.denied(&end.session, end.method, None);
            }
            Self::Socket(_) => {}
            Self::App(call) => call.refused(end.method, code),
        }
    }
}

pub(super) struct RunEnds {
    pub(super) run: Run,
    pub(super) journaled: Journaled,
}

impl Ends for RunEnds {
    fn ended(&self, end: &End) {
        self.record(end, "a request ended");
        match &end.how {
            How::Answered | How::CallerLeft => {}
            How::Refused(code) => self.refused(end, code),
            How::LaneFull { limit_id } => {
                note_limit(limit_id);
                self.refused(end, SharedRefusal::Busy.code());
            }
            How::Broke => request_runs::broke(&self.run, end.method, "broke"),
            How::DeadlinePassed => {
                request_runs::broke(&self.run, end.method, "deadline_passed");
            }
        }
    }

    fn ended_late(&self, end: &End) {
        self.record(end, "a request's work ended after its answer");
    }

    fn carry(&self, work: BoxFuture<'static, ()>) -> BoxFuture<'static, ()> {
        Box::pin(self.run.carry(work.in_current_span()))
    }
}

impl RunEnds {
    fn record(&self, end: &End, message: &'static str) {
        macro_rules! record_at {
            ($level:ident) => {
                tracing::$level!(
                    run = %self.run.id(),
                    method = end.method,
                    principal = end.session.context().principal_id().as_str(),
                    how = ?end.how,
                    happened = ?end.happened,
                    took_ms = end.took.as_millis() as u64,
                    "{message}"
                )
            };
        }
        match end.how {
            How::Answered => record_at!(debug),
            _ => record_at!(info),
        }
    }

    fn refused(&self, end: &End, code: &str) {
        conversation::trace_refused(end.method, code);
        request_runs::told(&self.run, end.method, code);
        self.journaled.refused(end, code);
    }
}
