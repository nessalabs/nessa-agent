use std::{
    future::poll_fn,
    sync::Arc,
    task::{Context, Poll},
    time::Duration,
};

use futures_util::future::join;
use nessa_cloud_client_core::{Beat, Heartbeat};
use nessa_timer::{timeout, Moment, Timer};
use tokio::sync::{mpsc, oneshot, Semaphore};

use super::{
    client::whole_ms,
    signed_in::Caller,
    socket::{Arrived, SocketClosed},
    CannotSend, Clock, Line, LineEnd, SignIn,
};
use crate::domain::{on_a_slow_line, DeviceToken};

const PING: &str = "ping";
const PONG: &str = "pong";
const MOST_ARRIVED: usize = 256;
const MOST_ARRIVED_BYTES: u32 = 1024 * 1024;
const GOES_ON_READING: Duration = Duration::from_secs(5);
const SAYS_GOODBYE_WITHIN: Duration = Duration::from_secs(5);

enum Happened {
    Heard(Result<String, LineEnd>),
    Left(Result<(), CannotSend>),
    SaidGoodbye,
    OwnerTookOne,
    OwnerSends(Option<String>),
    OwnerWent,
    TimePassed,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sending {
    Idle,
    Busy,
    Broken { since: Moment },
    Goodbye,
    Over,
}

pub(super) struct SocketWorker {
    line: Box<dyn Line>,
    clock: Arc<dyn Clock>,
    opened: Moment,
    beat: Heartbeat,
    from_owner: mpsc::Receiver<String>,
    to_owner: mpsc::Sender<Arrived>,
    room: Arc<Semaphore>,
    no_room_for: Option<String>,
    sending: Sending,
    is_turn_to_write: bool,
    is_ping_waiting: bool,
    owner_says_goodbye: bool,
    heard_bytes: u64,
    bytes_up_to_ping: usize,
    bytes_after_ping: usize,
}

impl SocketWorker {
    pub(super) fn over(
        line: Box<dyn Line>,
        clock: Arc<dyn Clock>,
    ) -> (Self, mpsc::Sender<String>, mpsc::Receiver<Arrived>) {
        let (to_send, from_owner) = mpsc::channel(1);
        let (to_owner, arrived) = mpsc::channel(MOST_ARRIVED);
        let worker = Self {
            heard_bytes: line.heard_bytes(),
            line,
            opened: clock.now(),
            clock,
            beat: Heartbeat::opened(0),
            from_owner,
            to_owner,
            room: Arc::new(Semaphore::new(MOST_ARRIVED_BYTES as usize)),
            no_room_for: None,
            sending: Sending::Idle,
            is_turn_to_write: false,
            is_ping_waiting: false,
            owner_says_goodbye: false,
            bytes_up_to_ping: 0,
            bytes_after_ping: 0,
        };
        (worker, to_send, arrived)
    }

    pub(super) async fn works_for(
        mut self,
        sign_in: Arc<dyn SignIn>,
        began_with: DeviceToken,
        ends: oneshot::Sender<SocketClosed>,
    ) {
        let caller = Caller {
            sign_in: sign_in.as_ref(),
            began_with: &began_with,
        };
        let why = caller
            .while_it_counts(self.talks())
            .await
            .unwrap_or(SocketClosed::SignInEnded);
        let Self {
            line,
            clock,
            from_owner,
            to_owner,
            room,
            mut no_room_for,
            ..
        } = self;
        drop(from_owner);
        let is_asked_to_close = matches!(why, SocketClosed::ByService { .. });
        let to_answer = is_asked_to_close.then_some(line);
        let tells = async {
            if no_room_for.is_some() {
                tokio::select! {
                    () = to_owner.closed() => {}
                    _ = hands_over(&to_owner, &room, &mut no_room_for) => {}
                }
            }
            let _ = ends.send(why);
            drop(to_owner);
        };
        let answers = async {
            if let Some(mut line) = to_answer {
                let timer: &dyn Timer = clock.as_ref();
                let closes = poll_fn(|cx| line.poll_close(cx));
                let _ = timeout(timer, SAYS_GOODBYE_WITHIN, closes).await;
            }
        };
        let _ = caller.while_it_counts(join(tells, answers)).await;
    }

    async fn talks(&mut self) -> SocketClosed {
        loop {
            let wait = match self.waits_for() {
                Ok(wait) => wait,
                Err(why) => return why,
            };
            let happened = self.happens_within(wait).await;
            self.counts_what_was_heard();
            match happened {
                Happened::Heard(Ok(text)) if text == PONG => {
                    self.beat = self.beat.answered();
                    self.bytes_up_to_ping = 0;
                }
                Happened::Heard(Ok(text)) => self.no_room_for = Some(text),
                Happened::Heard(Err(end)) => return end.into(),
                Happened::Left(Ok(())) => self.sending = Sending::Idle,
                Happened::Left(Err(CannotSend)) => {
                    self.from_owner.close();
                    self.sending = Sending::Broken {
                        since: self.clock.now(),
                    };
                }
                Happened::SaidGoodbye => self.sending = Sending::Over,
                Happened::OwnerSends(Some(text)) => self.starts(text),
                Happened::OwnerSends(None) => self.owner_says_goodbye = true,
                Happened::OwnerWent => return SocketClosed::Lost,
                Happened::OwnerTookOne | Happened::TimePassed => {}
            }
        }
    }

    fn waits_for(&mut self) -> Result<Duration, SocketClosed> {
        let now = self.clock.now();
        if let Sending::Broken { since } = &mut self.sending {
            if self.no_room_for.is_some() {
                *since = now;
            }
            return match GOES_ON_READING.saturating_sub(now.since(*since)) {
                Duration::ZERO => Err(SocketClosed::Lost),
                wait => Ok(wait),
            };
        }
        if self.no_room_for.is_some() && self.sending != Sending::Busy {
            self.beat = self.beat.answered();
        }
        let now_ms = whole_ms(now.since(self.opened));
        let is_leaving = self.bytes_up_to_ping.saturating_add(self.bytes_after_ping);
        let more_ms = whole_ms(on_a_slow_line(is_leaving));
        let mut beat = self.beat.at(now_ms, more_ms);
        if beat == Beat::Ping {
            self.is_ping_waiting = true;
            self.beat = self.beat.pinged(now_ms);
            beat = self.beat.at(now_ms, more_ms);
        }
        if self.sending == Sending::Idle {
            if std::mem::take(&mut self.is_ping_waiting) {
                self.starts(PING.to_owned());
                self.bytes_up_to_ping = self
                    .bytes_up_to_ping
                    .saturating_add(std::mem::take(&mut self.bytes_after_ping));
            } else if self.owner_says_goodbye {
                self.sending = Sending::Goodbye;
            }
        }
        match beat {
            Beat::Listen { ms } => Ok(Duration::from_millis(ms)),
            Beat::Ping | Beat::Gone => Err(SocketClosed::Quiet),
        }
    }

    fn starts(&mut self, text: String) {
        self.bytes_after_ping = self.bytes_after_ping.saturating_add(text.len());
        self.sending = Sending::Busy;
        self.line.start(text);
    }

    fn counts_what_was_heard(&mut self) {
        let heard_bytes = self.line.heard_bytes();
        if heard_bytes != self.heard_bytes {
            self.heard_bytes = heard_bytes;
            let now_ms = whole_ms(self.clock.now().since(self.opened));
            self.beat = self.beat.heard(now_ms);
        }
    }

    async fn happens_within(&mut self, wait: Duration) -> Happened {
        let Self {
            line,
            clock,
            from_owner,
            to_owner,
            room,
            no_room_for,
            sending,
            is_turn_to_write,
            ..
        } = self;
        let has_room = no_room_for.is_none();
        let talks = |cx: &mut Context<'_>| {
            let writes_first = *is_turn_to_write;
            for is_write in [writes_first, !writes_first] {
                let happened = if is_write {
                    poll_write(line.as_mut(), *sending, from_owner, cx)
                } else if has_room {
                    line.poll_next(cx).map(Happened::Heard)
                } else {
                    Poll::Pending
                };
                if happened.is_ready() {
                    *is_turn_to_write = !is_write;
                    return happened;
                }
            }
            Poll::Pending
        };
        tokio::select! {
            biased;
            () = to_owner.closed() => Happened::OwnerWent,
            is_taken = hands_over(to_owner, room, no_room_for), if !has_room => {
                if is_taken { Happened::OwnerTookOne } else { Happened::OwnerWent }
            }
            happened = poll_fn(talks) => happened,
            () = clock.sleep(wait) => Happened::TimePassed,
        }
    }
}

fn poll_write(
    line: &mut dyn Line,
    sending: Sending,
    from_owner: &mut mpsc::Receiver<String>,
    cx: &mut Context<'_>,
) -> Poll<Happened> {
    match sending {
        Sending::Idle => from_owner.poll_recv(cx).map(Happened::OwnerSends),
        Sending::Busy => line.poll_sent(cx).map(Happened::Left),
        Sending::Goodbye => line.poll_close(cx).map(|()| Happened::SaidGoodbye),
        Sending::Broken { .. } | Sending::Over => Poll::Pending,
    }
}

async fn hands_over(
    to_owner: &mpsc::Sender<Arrived>,
    room: &Arc<Semaphore>,
    waiting: &mut Option<String>,
) -> bool {
    let bytes = waiting.as_ref().map_or(0, String::len);
    let bytes = u32::try_from(bytes)
        .unwrap_or(MOST_ARRIVED_BYTES)
        .min(MOST_ARRIVED_BYTES);
    let Ok(room) = Arc::clone(room).acquire_many_owned(bytes).await else {
        return false;
    };
    let Ok(slot) = to_owner.reserve().await else {
        return false;
    };
    if let Some(text) = waiting.take() {
        slot.send((text, room));
    }
    true
}
