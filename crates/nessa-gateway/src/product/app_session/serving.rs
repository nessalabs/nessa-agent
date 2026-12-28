use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::ws::Message;
use axum::Error;
use futures_util::{FutureExt, Sink, Stream, StreamExt};
use nessa_auth::application::session::ScopedAppSession;
use nessa_contract_desk::methods::names::{CONNECTION_GET, FOLLOWS_STOP};
use nessa_product_values::shapes::{ConnectionCloseReason, ConnectionReady};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame, MAX_PAYLOAD_BYTES};
use nessa_timer::clock::interval;
use nessa_types::app_rights::AppRightReach;
use serde_json::{Map, Value};
use tokio::sync::Semaphore;
use tokio::time::MissedTickBehavior;

use super::following::AppAsk;
use super::missing::told;
use super::way_in::{self, Asking, Stopped};
use super::{answer, current, offered, refused, right_of, target};
use crate::product::event_sequence::EventSequence;
use crate::product::following::{Asker, ConnectionFollows, NoRoom};
use crate::product::refusals::nothing_done;
use crate::product::session_journal::SocketJournal;
use crate::product::socket::{
    bounded_success, close_reason, close_session, send, valid_product_request, AnswerRoom,
    AppWriter, FULL,
};
use crate::product::state::{note_limit, ProductRouteState};
use crate::product::wire::ready_frame;

pub(crate) const MOST_CALLS_WAITING: usize = 64;

type Served = Result<(OutgoingMessage, AnswerRoom), ConnectionCloseReason>;

enum Ends {
    Quietly,
    Because(ConnectionCloseReason),
}

impl From<NoRoom> for Ends {
    fn from(_: NoRoom) -> Self {
        Self::Quietly
    }
}

struct Calls {
    app: App,
    room: Arc<Semaphore>,
    waiting: VecDeque<RequestFrame>,
    running: Option<Pin<Box<dyn Future<Output = Served> + Send>>>,
}

#[derive(Clone)]
struct App {
    state: ProductRouteState,
    session: ScopedAppSession,
    client: Arc<str>,
    journal: Arc<SocketJournal>,
}

fn takes_nothing(params: &Value) -> bool {
    params.is_null() || params.as_object().is_some_and(Map::is_empty)
}

fn ready(
    state: &ProductRouteState,
    session: &ScopedAppSession,
    methods: Vec<String>,
) -> ConnectionReady {
    ready_frame(
        state.gateway_id().as_str(),
        &state.build_version,
        session.app_identity(),
        Vec::new(),
        methods,
    )
}

pub(in crate::product) async fn serve<S>(
    mut socket: S,
    state: ProductRouteState,
    session: ScopedAppSession,
    request_id: String,
    client: String,
    journal: Arc<SocketJournal>,
) where
    S: Stream<Item = Result<Message, Error>> + Sink<Message> + Unpin + Send + 'static,
{
    let write_timeout = state.settings.write_timeout();
    let methods = match offered(&state, &session).await {
        Ok(methods) => methods,
        Err(error) => {
            refused(&journal, &session, "connection.authenticate", error);
            close_session(write_timeout, &mut socket, close_reason(error)).await;
            return;
        }
    };
    let ready = ready(&state, &session, methods);
    let response = bounded_success(&request_id, &ready);
    let accepted = response.is_success();
    if send(write_timeout, &mut socket, response).await.is_err() || !accepted {
        return;
    }
    tracing::info!(
        app = session.binding().app().as_str(),
        client = client.as_str(),
        "authenticated app session"
    );
    let app = App {
        state,
        session,
        client: client.into(),
        journal,
    };
    let (sink, incoming) = socket.split();
    let sequence = Arc::new(EventSequence::default());
    let connection_id = app.state.connection_work.next();
    let event_readers_guard = app.state.event_readers.keep(
        connection_id,
        Semaphore::new(crate::product::MOST_EVENT_READERS),
    );
    let follows = ConnectionFollows::new(
        connection_id,
        app.state.follow_name.clone(),
        sequence.clone(),
    );
    let writer = AppWriter::start(sink, write_timeout, sequence, follows.deliveries());
    app.serve(incoming, follows, writer).await;
    drop(event_readers_guard);
}

pub(in crate::product) async fn call_once(
    state: &ProductRouteState,
    session: ScopedAppSession,
    journal: SocketJournal,
    client: &str,
    frame: RequestFrame,
) -> Result<OutgoingMessage, &'static str> {
    if state.closed().now_or_never().is_some() {
        return Err("unavailable");
    }
    if !valid_product_request(&frame)
        || ConnectionFollows::handles(&state.follow_openers, &frame.method)
    {
        journal.denied_to_app(&session, &frame.method, target(&frame));
        return Err("not_allowed");
    }
    let app = App {
        state: state.clone(),
        session,
        client: client.into(),
        journal: Arc::new(journal),
    };
    app.call(frame).await.map_err(|reason| match reason {
        ConnectionCloseReason::TemporaryUnavailable => "unavailable",
        _ => "not_allowed",
    })
}

impl App {
    async fn serve(
        self,
        mut incoming: impl Stream<Item = Result<Message, Error>> + Unpin,
        mut follows: ConnectionFollows,
        mut writer: AppWriter,
    ) {
        let mut recheck = interval(self.state.settings.current_state_interval());
        recheck.set_missed_tick_behavior(MissedTickBehavior::Delay);
        recheck.tick().await;
        let expiry = self.clone().expires();
        tokio::pin!(expiry);
        let mut calls = Calls::new(self.clone(), writer.room());
        let ends = loop {
            calls.start_next();
            let text = tokio::select! {
                _ = self.state.closed() => {
                    break Ends::Because(ConnectionCloseReason::TemporaryUnavailable)
                }
                () = &mut expiry => break Ends::Because(ConnectionCloseReason::CredentialExpired),
                _ = recheck.tick() => {
                    if let Err(error) = current(&self.state, &self.session).await {
                        refused(&self.journal, &self.session, "session.recheck", error);
                        break Ends::Because(close_reason(error));
                    }
                    continue;
                }
                () = writer.finished() => break Ends::Quietly,
                served = calls.served(), if calls.running.is_some() => match served {
                    Ok((message, room)) => {
                        writer.answer(message, room);
                        continue;
                    }
                    Err(reason) => break Ends::Because(reason),
                },
                message = incoming.next() => match message {
                    Some(Ok(Message::Text(text))) => text,
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break Ends::Quietly,
                    Some(Ok(_)) => continue,
                },
            };
            if text.len() > MAX_PAYLOAD_BYTES as usize {
                break Ends::Quietly;
            }
            let Ok(frame) = RequestFrame::decode(&text) else {
                continue;
            };
            if let Err(ends) = self.take(frame, &mut follows, &mut calls).await {
                break ends;
            }
        };
        drop(follows);
        let reason = match ends {
            Ends::Quietly => None,
            Ends::Because(reason) => Some(reason),
        };
        writer.end(reason).await;
        calls.finish().await;
    }

    async fn expires(self) {
        let Some(at) = self.session.expires_at() else {
            return std::future::pending().await;
        };
        loop {
            let remaining = at.saturating_sub(self.state.clock.unix_seconds());
            if remaining == 0 {
                return;
            }
            crate::timer::clock::sleep(Duration::from_secs(remaining.min(3600))).await;
        }
    }

    async fn take(
        &self,
        frame: RequestFrame,
        follows: &mut ConnectionFollows,
        calls: &mut Calls,
    ) -> Result<(), Ends> {
        if !valid_product_request(&frame) {
            return Ok(follows.refuse(&frame.id, "invalid_request")?);
        }
        if frame.method == FOLLOWS_STOP {
            return Ok(follows.stop(&frame)?);
        }
        if frame.method == CONNECTION_GET {
            return Ok(follows.reply(self.now(&frame).await?)?);
        }
        let Some(right) = right_of(&frame.method) else {
            self.journal
                .denied_to_app(&self.session, &frame.method, target(&frame));
            let refused = nothing_done(&frame.id, "not_allowed");
            let reach = AppRightReach::Own;
            let refused = told(
                &self.state,
                &self.session,
                &frame.method,
                reach,
                &[],
                refused,
            )
            .await;
            return Ok(follows.reply(refused)?);
        };
        if !ConnectionFollows::handles(&self.state.follow_openers, &frame.method) {
            if !calls.has_room() {
                note_limit("socket.program_calls");
                return Ok(follows.refuse(&frame.id, FULL)?);
            }
            calls.waiting.push_back(frame);
            return Ok(());
        }
        let (id, method, target) = (frame.id.clone(), frame.method.clone(), target(&frame));
        let mut asked = frame.clone();
        match AppAsk::open(&self.state, &self.session, frame, right).await {
            Ok(ask) => {
                let frame = ask.frame().clone();
                Ok(follows.answer(&self.state, &Asker::App(Arc::new(ask)), &frame)?)
            }
            Err(Stopped::Refused(code)) => Ok(follows.refuse(&id, code)?),
            Err(Stopped::Denied(code)) => {
                self.journal.denied_to_app(&self.session, &method, target);
                let refused = nothing_done(&id, code);
                let asking = Asking::read(&self.state, &self.session, &mut asked, right).await;
                let (reach, asks) = (asking.reach(), asking.asks());
                let refused =
                    told(&self.state, &self.session, &method, reach, &asks, refused).await;
                Ok(follows.reply(refused)?)
            }
            Err(Stopped::SessionEnds(error)) => {
                refused(&self.journal, &self.session, &method, error);
                Err(Ends::Because(close_reason(error)))
            }
        }
    }

    async fn now(&self, frame: &RequestFrame) -> Result<OutgoingMessage, Ends> {
        if !takes_nothing(&frame.params) {
            return Ok(nothing_done(&frame.id, "invalid_request"));
        }
        match offered(&self.state, &self.session).await {
            Ok(methods) => {
                let ready = ready(&self.state, &self.session, methods);
                Ok(bounded_success(&frame.id, &ready))
            }
            Err(error) => {
                refused(&self.journal, &self.session, &frame.method, error);
                Err(Ends::Because(close_reason(error)))
            }
        }
    }

    async fn call(self, mut frame: RequestFrame) -> Result<OutgoingMessage, ConnectionCloseReason> {
        let Self {
            state,
            session,
            client,
            journal,
        } = &self;
        let method = frame.method.clone();
        let Some(right) = right_of(&method) else {
            journal.denied_to_app(session, &method, target(&frame));
            return Ok(nothing_done(&frame.id, "not_allowed"));
        };
        let asking = Asking::read(state, session, &mut frame, right).await;
        let answered = if state.areas.routes().answers(&method) {
            way_in::answer(state, session, journal, frame, client, &asking).await
        } else {
            match asking.admit(state, session, &method).await {
                Ok(()) => Ok(answer(state, session, journal, frame).await),
                Err(Stopped::Refused(code)) => Ok(nothing_done(&frame.id, code)),
                Err(Stopped::Denied(code)) => {
                    journal.denied_to_app(session, &method, target(&frame));
                    let refused = nothing_done(&frame.id, code);
                    let (reach, asks) = (asking.reach(), asking.asks());
                    Ok(told(state, session, &method, reach, &asks, refused).await)
                }
                Err(Stopped::SessionEnds(error)) => Err(error),
            }
        };
        answered.map_err(|error| {
            refused(journal, session, &method, error);
            close_reason(error)
        })
    }
}

impl Calls {
    fn new(app: App, room: Arc<Semaphore>) -> Self {
        Self {
            app,
            room,
            waiting: VecDeque::new(),
            running: None,
        }
    }

    fn has_room(&self) -> bool {
        self.waiting.len() < MOST_CALLS_WAITING
    }

    fn start_next(&mut self) {
        if self.running.is_some() {
            return;
        }
        let Some(frame) = self.waiting.pop_front() else {
            return;
        };
        let (app, room) = (self.app.clone(), self.room.clone());
        self.running = Some(Box::pin(async move {
            let room = room.acquire_owned().await;
            let room = room.map_err(|_| ConnectionCloseReason::TemporaryUnavailable)?;
            Ok((app.call(frame).await?, room))
        }));
    }

    async fn served(&mut self) -> Served {
        let Some(running) = &mut self.running else {
            return std::future::pending().await;
        };
        let served = running.await;
        self.running = None;
        served
    }

    async fn finish(self) {
        if let Some(running) = self.running {
            let _ = running.await;
        }
    }
}
