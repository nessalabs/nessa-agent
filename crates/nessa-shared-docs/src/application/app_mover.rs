use super::carrier::{until, Carried, ANSWER_WAIT};
use super::locked::{Bytes, Cover};
use super::page_side::{is_not_found, Kept, PageSide};
use super::ports::{AppChange, MovingProblem, SharedDocPorts};
use super::rooms::Rooms;
use crate::domain::{after_end, after_join_refusal, PageLock, Rest, Then};
use nessa_cloud_contract::{LiveMessage, LiveMessageRequest, LivePage, Mode};
use nessa_shared_docs_core::switch::Step;
use nessa_sync::shared_log::domain::Welcome;
use nessa_timer::clock;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{oneshot, watch};

const AROUND_A_CHANGE: usize = 512;
const LOOK_AGAIN: Duration = Duration::from_secs(3_600);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedApp {
    pub page: String,
    pub lock: PageLock,
    pub was_public: bool,
}

struct OldContent {
    mode: Mode,
    saved: Option<Bytes>,
    changes: Vec<AppChange>,
}

struct Reading {
    content: OldContent,
    at: u64,
    head: u64,
    left_bytes: usize,
}

impl Reading {
    fn takes(&mut self, bytes: usize) -> Kept<()> {
        let left = self.left_bytes.checked_sub(bytes);
        self.left_bytes = left.ok_or_else(|| {
            tracing::warn!(at = self.at, "an app's history is more than can be moved");
            Then::Rest(Rest::NotMoved)
        })?;
        Ok(())
    }
}

pub(super) struct AppMover {
    ports: SharedDocPorts,
    shared: SharedApp,
    side: PageSide,
    rooms: Arc<Rooms>,
}

impl AppMover {
    pub(super) fn new(ports: SharedDocPorts, shared: SharedApp, rooms: Arc<Rooms>) -> Self {
        let side = PageSide::new(ports.clone(), &shared.page, shared.lock, shared.was_public);
        Self {
            ports,
            shared,
            side,
            rooms,
        }
    }

    pub(super) async fn turn(
        &mut self,
        settled: &mut Vec<oneshot::Sender<Result<(), Then>>>,
        status: &watch::Sender<Carried>,
    ) -> Then {
        loop {
            let moved = self.settle().await;
            let answer = moved.as_ref().map(|_| ()).map_err(|then| *then);
            for asker in settled.drain(..) {
                let _gone = asker.send(answer);
            }
            let page = match moved {
                Ok(page) => page,
                Err(then) => return then,
            };
            self.rooms.entered(&page.page, &page.room);
            status.send_replace(Carried::InStep);
            until(Some(clock::now() + LOOK_AGAIN)).await;
        }
    }

    async fn settle(&mut self) -> Kept<LivePage> {
        let mut page = self.side.page().await?;
        let mut old = None;
        loop {
            match self.side.next(&page, old.is_some()).await? {
                Step::ReadOld => {
                    let room = page.moved_from.clone().ok_or(Then::AGAIN)?;
                    old = Some(self.read_old(&room).await?);
                }
                Step::SetKey => page = self.side.set_key(&page).await?,
                Step::Fill => {
                    let content = old.take().ok_or(Then::AGAIN)?;
                    let moved = self.moved(content).await?;
                    page = self.side.fill(&page, 0, &moved).await?;
                }
                Step::Open => return Ok(page),
            }
        }
    }

    async fn moved(&self, old: OldContent) -> Kept<Bytes> {
        let goes_public = old.mode == Mode::Private && self.shared.lock.mode() == Mode::Public;
        let moved = self
            .ports
            .moving
            .moved(old.saved, old.changes, !goes_public)
            .await;
        moved.map_err(|problem| {
            tracing::warn!(page = %self.shared.page, ?problem, "an app's content was not moved");
            match problem {
                MovingProblem::SavedCopyUnreadable | MovingProblem::NotMoved => {
                    Then::Rest(Rest::NotMoved)
                }
            }
        })
    }

    async fn read_old(&mut self, room: &str) -> Kept<OldContent> {
        let line = self.ports.live.connect(room).await;
        if is_not_found(&line) {
            return Err(Then::AGAIN);
        }
        let mut line = line?;
        let join = LiveMessageRequest::Join {
            held: None,
            release: None,
            guest_name: None,
            agent: None,
        };
        line.send.send(join).await.map_err(|_| Then::AGAIN)?;
        let mut reading = None;
        loop {
            let message = clock::timeout(ANSWER_WAIT, line.receive.recv()).await;
            let message = message.ok().flatten().ok_or(Then::AGAIN)?;
            self.hear(room, &mut reading, message).await?;
            if reading
                .as_ref()
                .is_some_and(|reading| reading.at >= reading.head)
            {
                return reading.map(|reading| reading.content).ok_or(Then::AGAIN);
            }
        }
    }

    async fn hear(
        &mut self,
        room: &str,
        reading: &mut Option<Reading>,
        message: LiveMessage,
    ) -> Kept<()> {
        match message {
            LiveMessage::Joined {
                page,
                saved,
                start_over,
                after,
                head,
                ..
            } => {
                if page.room != room || !self.side.may_be(page.mode) {
                    return Err(Then::Rest(Rest::NotAllowed));
                }
                let welcome = Welcome {
                    generation: page.generation,
                    start_over,
                    saved: saved.as_ref().map(|saved| saved.through),
                    after,
                    head,
                };
                if !welcome.adds_up(0) {
                    return Err(Then::AGAIN);
                }
                let saved = match saved {
                    None => None,
                    Some(saved) => {
                        let plain = self.side.read_saved(room, Some(page.mode), &saved).await?;
                        Some(plain.ok_or(Then::Rest(Rest::NotMoved))?)
                    }
                };
                let saved_bytes = saved.as_ref().map_or(0, |saved| saved.len());
                let mut read = Reading {
                    content: OldContent {
                        mode: page.mode,
                        saved,
                        changes: Vec::new(),
                    },
                    at: after,
                    head,
                    left_bytes: self.ports.moving.most_given_bytes(),
                };
                read.takes(saved_bytes)?;
                *reading = Some(read);
                Ok(())
            }
            LiveMessage::Change {
                order,
                at_ms,
                request_id,
                by,
                agent,
                part,
                content,
            } => {
                let reading = reading.as_mut().ok_or(Then::AGAIN)?;
                if order != reading.at + 1 {
                    return Err(Then::AGAIN);
                }
                let cover = Cover::Change {
                    room,
                    request: &request_id,
                    part,
                };
                let plain = self.side.open(Some(reading.content.mode), &content, cover);
                if let Some(plain) = plain.await? {
                    let named = agent.as_ref().map_or(0, String::len);
                    reading.takes(plain.len() + named + AROUND_A_CHANGE)?;
                    reading.content.changes.push(AppChange {
                        part,
                        by,
                        agent,
                        at_ms,
                        plain,
                    });
                } else {
                    tracing::warn!(
                        %room,
                        order,
                        "left out a change to an app that can't be opened"
                    );
                }
                reading.at = order;
                Ok(())
            }
            LiveMessage::Refused {
                request_id: None,
                error,
            } => Err(match after_join_refusal(&error) {
                Then::Rest(Rest::NotFound) => Then::AGAIN,
                then => then,
            }),
            LiveMessage::Ended { reason } => Err(after_end(reason)),
            _ => Ok(()),
        }
    }
}
