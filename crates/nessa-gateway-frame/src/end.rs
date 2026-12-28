use std::sync::Arc;
use std::time::Duration;

use futures_util::future::BoxFuture;
use nessa_auth_ports::application::session::AuthenticatedSession;
use nessa_gateway_frame_core::Happened;
use nessa_timer::clock::{self, Instant};

use crate::ports::Ends;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum How {
    Answered,
    Refused(&'static str),
    LaneFull { limit_id: &'static str },
    Broke,
    DeadlinePassed,
    CallerLeft,
}

#[derive(Clone, Debug)]
pub struct End {
    pub method: &'static str,
    pub frame: String,
    pub request: Option<String>,
    pub session: AuthenticatedSession,
    pub how: How,
    pub happened: Option<Happened>,
    pub took: Duration,
}

#[derive(Clone)]
pub(crate) struct Record {
    about: Arc<About>,
    ends: Arc<dyn Ends>,
}

struct About {
    method: &'static str,
    frame: String,
    request: Option<String>,
    session: AuthenticatedSession,
    began: Instant,
}

impl Record {
    pub(crate) fn new(
        method: &'static str,
        frame: String,
        request: Option<String>,
        session: AuthenticatedSession,
        ends: Arc<dyn Ends>,
    ) -> Self {
        Self {
            about: Arc::new(About {
                method,
                frame,
                request,
                session,
                began: clock::now(),
            }),
            ends,
        }
    }

    pub(crate) fn frame(&self) -> &str {
        &self.about.frame
    }

    pub(crate) fn carry(&self, work: BoxFuture<'static, ()>) -> BoxFuture<'static, ()> {
        self.ends.carry(work)
    }

    pub(crate) fn end(&self, how: How, happened: Option<Happened>) {
        self.ends.ended(&self.about.end(how, happened));
    }

    pub(crate) fn end_late(&self, how: How, happened: Option<Happened>) {
        self.ends.ended_late(&self.about.end(how, happened));
    }
}

impl About {
    fn end(&self, how: How, happened: Option<Happened>) -> End {
        End {
            method: self.method,
            frame: self.frame.clone(),
            request: self.request.clone(),
            session: self.session.clone(),
            how,
            happened,
            took: clock::now() - self.began,
        }
    }
}
