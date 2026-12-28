use crate::{
    application::{
        AttachmentService, PortFuture, TicketSecret, UploadBody, UploadError, UploadInterrupted,
    },
    domain::Attachment,
};
use nessa_timer::clock;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex as StdMutex},
    time::Duration,
};
use tokio::sync::{mpsc, oneshot, Mutex, Notify};

pub const MAX_PIECE_BYTES: usize = 32 * 1024;
pub const MAX_SOCKET_UPLOADS: usize = 256;
const ANSWER_KEPT: Duration = Duration::from_secs(30);

#[derive(Debug)]
pub enum PieceOutcome {
    Taken { received: u64 },
    Stored(Attachment),
}

#[derive(Debug)]
pub enum PieceError {
    TicketInvalid,
    OutOfOrder,
    Busy,
    Upload(UploadError),
}

type Key = [u8; 32];

#[derive(Clone, Default)]
pub struct SocketUploads {
    entries: Arc<StdMutex<HashMap<Key, Arc<Upload>>>>,
}

struct Upload {
    progress: Mutex<Progress>,
    released: Notify,
}
enum Piece {
    Bytes(Vec<u8>),
    End,
}
struct Progress {
    received: u64,
    pieces: Option<mpsc::Sender<Piece>>,
    answer: Option<oneshot::Receiver<Result<Attachment, UploadError>>>,
}

impl SocketUploads {
    pub async fn write(
        &self,
        service: &AttachmentService,
        ticket: &str,
        offset: u64,
        bytes: Vec<u8>,
        last: bool,
    ) -> Result<PieceOutcome, PieceError> {
        if TicketSecret::parse(ticket).is_none() {
            return Err(PieceError::TicketInvalid);
        }
        let key: Key = Sha256::digest(ticket.as_bytes()).into();
        let upload = self.entry(service, ticket, key, offset)?;
        let mut progress = upload.progress.lock().await;
        if offset != progress.received || progress.pieces.is_none() {
            progress.pieces = None;
            self.remove(&key, &upload);
            return Err(PieceError::OutOfOrder);
        }
        let length = bytes.len() as u64;
        if !bytes.is_empty() {
            let sent = match progress.pieces.as_ref() {
                Some(pieces) => pieces.send(Piece::Bytes(bytes)).await.is_ok(),
                None => false,
            };
            if !sent {
                return Err(self.finish(&key, &upload, &mut progress).await);
            }
        }
        progress.received += length;
        if last {
            if let Some(pieces) = progress.pieces.take() {
                if pieces.send(Piece::End).await.is_err() {
                    return Err(self.finish(&key, &upload, &mut progress).await);
                }
            }
            return match self.answer(&key, &upload, &mut progress).await {
                Ok(stored) => Ok(PieceOutcome::Stored(stored)),
                Err(error) => Err(error),
            };
        }
        if let Some(answer) = progress.answer.as_mut() {
            if let Ok(outcome) = answer.try_recv() {
                progress.answer = None;
                progress.pieces = None;
                self.remove(&key, &upload);
                return Err(match outcome {
                    Err(error) => PieceError::Upload(error),
                    Ok(_) => PieceError::OutOfOrder,
                });
            }
        }
        Ok(PieceOutcome::Taken {
            received: progress.received,
        })
    }

    fn entry(
        &self,
        service: &AttachmentService,
        ticket: &str,
        key: Key,
        offset: u64,
    ) -> Result<Arc<Upload>, PieceError> {
        let mut entries = self.entries.lock().expect("socket uploads");
        if let Some(upload) = entries.get(&key) {
            return Ok(upload.clone());
        }
        if offset != 0 {
            return Err(PieceError::OutOfOrder);
        }
        if entries.len() >= MAX_SOCKET_UPLOADS {
            return Err(PieceError::Busy);
        }
        let (pieces, received) = mpsc::channel(1);
        let (answered, answer) = oneshot::channel();
        let upload = Arc::new(Upload {
            progress: Mutex::new(Progress {
                received: 0,
                pieces: Some(pieces),
                answer: Some(answer),
            }),
            released: Notify::new(),
        });
        entries.insert(key, upload.clone());
        let service = service.clone();
        let ticket = ticket.to_owned();
        let uploads = self.clone();
        let owned = upload.clone();
        nessa_telemetry::spawn(async move {
            let outcome = service
                .receive(&ticket, None, Box::new(PieceBody(received)))
                .await;
            drop(ticket);
            let _ = answered.send(outcome);
            tokio::select! {
                () = owned.released.notified() => {}
                () = clock::sleep(ANSWER_KEPT) => uploads.remove(&key, &owned),
            }
        });
        Ok(upload)
    }

    async fn answer(
        &self,
        key: &Key,
        upload: &Arc<Upload>,
        progress: &mut Progress,
    ) -> Result<Attachment, PieceError> {
        self.remove(key, upload);
        let Some(answer) = progress.answer.take() else {
            return Err(PieceError::OutOfOrder);
        };
        match answer.await {
            Ok(Ok(stored)) => Ok(stored),
            Ok(Err(error)) => Err(PieceError::Upload(error)),
            Err(_) => Err(PieceError::OutOfOrder),
        }
    }

    async fn finish(&self, key: &Key, upload: &Arc<Upload>, progress: &mut Progress) -> PieceError {
        progress.pieces = None;
        match self.answer(key, upload, progress).await {
            Err(error) => error,
            Ok(_) => PieceError::OutOfOrder,
        }
    }

    fn remove(&self, key: &Key, upload: &Arc<Upload>) {
        upload.released.notify_one();
        let mut entries = self.entries.lock().expect("socket uploads");
        if entries
            .get(key)
            .is_some_and(|current| Arc::ptr_eq(current, upload))
        {
            entries.remove(key);
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn in_progress(&self) -> usize {
        self.entries.lock().expect("socket uploads").len()
    }
}

struct PieceBody(mpsc::Receiver<Piece>);
impl UploadBody for PieceBody {
    fn next(&mut self) -> PortFuture<'_, Option<Vec<u8>>, UploadInterrupted> {
        Box::pin(async move {
            match self.0.recv().await {
                Some(Piece::Bytes(bytes)) => Ok(Some(bytes)),
                Some(Piece::End) => Ok(None),
                None => Err(UploadInterrupted),
            }
        })
    }
}
