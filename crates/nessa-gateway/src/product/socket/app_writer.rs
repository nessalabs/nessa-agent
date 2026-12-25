use super::writer::{write_authenticated, QueuedResponse, WireResponse};
use crate::product::{event_sequence::EventSequence, following::Deliveries};
use axum::{extract::ws::Message, Error};
use futures_util::{stream::SplitSink, Sink, Stream};
use nessa_product_values::shapes::ConnectionCloseReason;
use nessa_protocol::protocol::OutgoingMessage;
use std::{sync::Arc, time::Duration};
use tokio::{
    sync::{mpsc, oneshot, OwnedSemaphorePermit, Semaphore},
    task::JoinHandle,
};

pub(in crate::product) struct AppWriter {
    answers: mpsc::Sender<QueuedResponse>,
    room: Arc<Semaphore>,
    close: oneshot::Sender<ConnectionCloseReason>,
    writing: JoinHandle<()>,
    finished: bool,
}

pub(in crate::product) type AnswerRoom = OwnedSemaphorePermit;

impl AppWriter {
    pub fn start<S>(
        sink: SplitSink<S, Message>,
        write_timeout: Duration,
        sequence: Arc<EventSequence>,
        follows: Arc<Deliveries>,
    ) -> Self
    where
        S: Stream<Item = Result<Message, Error>> + Sink<Message> + Unpin + Send + 'static,
    {
        let (_, controls) = mpsc::channel(1);
        let (_, refusals) = mpsc::channel(1);
        let (_, records) = mpsc::channel(1);
        let (answers, ordinary) = mpsc::channel(1);
        let (close, closed) = oneshot::channel();
        Self {
            answers,
            room: Arc::new(Semaphore::new(1)),
            close,
            writing: tokio::spawn(write_authenticated(
                sink,
                controls,
                closed,
                refusals,
                ordinary,
                records,
                write_timeout,
                sequence,
                follows,
            )),
            finished: false,
        }
    }

    pub fn room(&self) -> Arc<Semaphore> {
        self.room.clone()
    }

    pub fn answer(&self, message: OutgoingMessage, room: AnswerRoom) {
        let _ = self.answers.try_send(QueuedResponse {
            message: WireResponse::ordinary(message),
            _slot: Arc::new(room),
            _record_work: None,
            _mount: None,
        });
    }

    pub async fn finished(&mut self) {
        let _ = (&mut self.writing).await;
        self.finished = true;
    }

    pub async fn end(self, reason: Option<ConnectionCloseReason>) {
        match reason {
            Some(reason) => {
                let _ = self.close.send(reason);
            }
            None => drop(self.close),
        }
        drop(self.answers);
        if !self.finished {
            let _ = self.writing.await;
        }
    }
}
