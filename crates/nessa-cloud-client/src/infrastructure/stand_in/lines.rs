use std::{
    sync::{Arc, Mutex, MutexGuard},
    task::{ready, Context, Poll, Waker},
};

use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};

use crate::application::{CannotSend, Line, LineEnd};

type Said = Result<String, LineEnd>;

struct ServiceSide {
    sign_in: String,
    target: String,
    says: UnboundedSender<Said>,
}

#[derive(Default)]
struct Lines {
    open: Vec<ServiceSide>,
    heard: Vec<String>,
    is_silent: bool,
    is_full: bool,
    half_heard_bytes: u64,
    is_broken: bool,
    waits_for_room: Option<Waker>,
    closed_politely: usize,
}

#[derive(Clone, Default)]
pub(super) struct StandInLines(Arc<Mutex<Lines>>);

struct DeviceSide {
    lines: StandInLines,
    says: UnboundedSender<Said>,
    hears: UnboundedReceiver<Said>,
    to_send: Option<String>,
    heard_bytes: u64,
}

impl StandInLines {
    fn lines(&self) -> MutexGuard<'_, Lines> {
        self.0.lock().expect("a test holds no lock")
    }

    pub(super) fn open(&self, sign_in: &str, target: &str) -> Box<dyn Line> {
        let (says, hears) = unbounded_channel();
        self.lines().open.push(ServiceSide {
            sign_in: sign_in.to_owned(),
            target: target.to_owned(),
            says: says.clone(),
        });
        Box::new(DeviceSide {
            lines: self.clone(),
            says,
            hears,
            to_send: None,
            heard_bytes: 0,
        })
    }

    pub(super) fn say(&self, target: &str, text: &str) {
        for line in self
            .lines()
            .open
            .iter()
            .filter(|line| line.target == target)
        {
            let _ = line.says.send(Ok(text.to_owned()));
        }
    }

    pub(super) fn end(&self, which: impl Fn(&str) -> bool, why: LineEnd) {
        self.lines().open.retain(|line| {
            let ends = which(&line.sign_in);
            if ends {
                let _ = line.says.send(Err(why));
            }
            !ends
        });
    }

    pub(super) fn fall_silent(&self) {
        self.lines().is_silent = true;
    }

    pub(super) fn has_room(&self, has_room: bool) {
        let mut lines = self.lines();
        lines.is_full = !has_room;
        if let Some(waiting) = lines.waits_for_room.take() {
            waiting.wake();
        }
    }

    pub(super) fn say_a_part(&self, bytes: u64) {
        self.lines().half_heard_bytes += bytes;
    }

    pub(super) fn break_sending(&self) {
        self.lines().is_broken = true;
    }

    pub(super) fn closed_politely(&self) -> usize {
        self.lines().closed_politely
    }

    pub(super) fn heard(&self) -> Vec<String> {
        self.lines().heard.clone()
    }

    pub(super) fn count(&self) -> usize {
        let mut lines = self.lines();
        lines.open.retain(|line| !line.says.is_closed());
        lines.open.len()
    }
}

impl Line for DeviceSide {
    fn poll_next(&mut self, cx: &mut Context<'_>) -> Poll<Said> {
        let said = ready!(self.hears.poll_recv(cx)).unwrap_or(Err(LineEnd::Lost));
        self.heard_bytes += said.as_ref().map_or(0, |text| text.len() as u64 + 2);
        Poll::Ready(said)
    }

    fn start(&mut self, text: String) {
        self.to_send = Some(text);
    }

    fn poll_sent(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), CannotSend>> {
        let mut lines = self.lines.lines();
        if lines.is_broken {
            return Poll::Ready(Err(CannotSend));
        }
        if lines.is_full {
            lines.waits_for_room = Some(cx.waker().clone());
            return Poll::Pending;
        }
        if let Some(text) = self.to_send.take() {
            if text == "ping" && !lines.is_silent {
                let _ = self.says.send(Ok("pong".to_owned()));
            }
            lines.heard.push(text);
        }
        Poll::Ready(Ok(()))
    }

    fn poll_close(&mut self, _: &mut Context<'_>) -> Poll<()> {
        self.lines.lines().closed_politely += 1;
        self.hears.close();
        Poll::Ready(())
    }

    fn heard_bytes(&self) -> u64 {
        self.heard_bytes + self.lines.lines().half_heard_bytes
    }
}
