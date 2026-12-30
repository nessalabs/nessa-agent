use crate::{
    application::{
        AttachmentService, PortFuture, TicketSecret, TicketSession, UploadBody, UploadError,
        UploadInterrupted,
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
pub const MAX_SOCKET_UPLOADS_PER_SESSION: usize = 16;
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
    session: TicketSession,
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
        let Some(secret) = TicketSecret::parse(ticket) else {
            return Err(PieceError::TicketInvalid);
        };
        let key: Key = Sha256::digest(ticket.as_bytes()).into();
        let upload = self.entry(service, ticket, &secret, key, offset)?;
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
        secret: &TicketSecret,
        key: Key,
        offset: u64,
    ) -> Result<Arc<Upload>, PieceError> {
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(upload) = entries.get(&key) {
            return Ok(upload.clone());
        }
        if offset != 0 {
            return Err(PieceError::OutOfOrder);
        }
        let Some(session) = service.peek_ticket_session(secret) else {
            return Err(PieceError::Upload(UploadError::TicketInvalid));
        };
        if entries.len() >= MAX_SOCKET_UPLOADS {
            return Err(PieceError::Busy);
        }
        let session_active = entries
            .values()
            .filter(|active| active.session == session)
            .count();
        if session_active >= MAX_SOCKET_UPLOADS_PER_SESSION {
            return Err(PieceError::Busy);
        }
        let (pieces, received) = mpsc::channel(1);
        let (answered, answer) = oneshot::channel();
        let upload = Arc::new(Upload {
            session,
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
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if entries
            .get(key)
            .is_some_and(|current| Arc::ptr_eq(current, upload))
        {
            entries.remove(key);
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn in_progress(&self) -> usize {
        self.entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .len()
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        application::{AttachmentLimits, BeginOutcome, BeginUpload},
        domain::TicketLimits,
        test_support::{caller, digest_of, Fixture, CONVERSATION},
    };

    #[tokio::test]
    async fn fabricated_tickets_do_not_consume_socket_upload_slots() {
        let fixture = Fixture::new(AttachmentLimits::default());
        let uploads = SocketUploads::default();

        for index in 0..(MAX_SOCKET_UPLOADS + 16) {
            let fake = format!("{index:064x}");
            let result = uploads
                .write(&fixture.service, &fake, 0, vec![b'x'], false)
                .await;
            assert!(
                matches!(result, Err(PieceError::Upload(UploadError::TicketInvalid))),
                "unexpected result for fabricated ticket {index}: {result:?}"
            );
        }
        assert_eq!(uploads.in_progress(), 0);

        let body = b"real payload".to_vec();
        let BeginOutcome::UploadRequired { ticket, .. } = fixture
            .service
            .begin(
                caller("org", "owner"),
                BeginUpload {
                    conversation_id: CONVERSATION.to_owned(),
                    request_id: "legit-req".to_owned(),
                    digest: digest_of(&body).to_string(),
                    media_type: "text/plain".to_owned(),
                    size: body.len() as u64,
                },
            )
            .await
            .unwrap()
        else {
            panic!("expected UploadRequired");
        };
        let outcome = uploads
            .write(&fixture.service, &ticket.expose(), 0, body, true)
            .await;
        assert!(
            matches!(outcome, Ok(PieceOutcome::Stored(_))),
            "{outcome:?}"
        );
        assert_eq!(uploads.in_progress(), 0);
    }

    #[tokio::test]
    async fn per_session_cap_prevents_one_session_from_exhausting_socket_uploads() {
        let limits = AttachmentLimits {
            tickets: TicketLimits {
                total: 64,
                per_organization: 64,
                per_conversation: 64,
            },
            max_uploads: 64,
            ..AttachmentLimits::default()
        };
        let fixture = Fixture::new(limits);
        let uploads = SocketUploads::default();

        let mint = |owner: &str, tag: usize| {
            let fixture_service = fixture.service.clone();
            let owner = owner.to_owned();
            async move {
                let body = format!("payload-{owner}-{tag}").into_bytes();
                let BeginOutcome::UploadRequired { ticket, .. } = fixture_service
                    .begin(
                        caller("org", &owner),
                        BeginUpload {
                            conversation_id: CONVERSATION.to_owned(),
                            request_id: format!("req-{owner}-{tag}"),
                            digest: digest_of(&body).to_string(),
                            media_type: "text/plain".to_owned(),
                            size: body.len() as u64,
                        },
                    )
                    .await
                    .unwrap()
                else {
                    panic!("expected UploadRequired");
                };
                (ticket, body)
            }
        };

        for index in 0..MAX_SOCKET_UPLOADS_PER_SESSION {
            let (ticket, body) = mint("owner", index).await;
            let outcome = uploads
                .write(
                    &fixture.service,
                    &ticket.expose(),
                    0,
                    body[..1].to_vec(),
                    false,
                )
                .await;
            assert!(
                matches!(outcome, Ok(PieceOutcome::Taken { received: 1 })),
                "slot {index}: {outcome:?}"
            );
        }
        assert_eq!(uploads.in_progress(), MAX_SOCKET_UPLOADS_PER_SESSION);

        let (extra_ticket, extra_body) = mint("owner", MAX_SOCKET_UPLOADS_PER_SESSION).await;
        let refused = uploads
            .write(
                &fixture.service,
                &extra_ticket.expose(),
                0,
                extra_body[..1].to_vec(),
                false,
            )
            .await;
        assert!(matches!(refused, Err(PieceError::Busy)), "{refused:?}");

        let mut other_caller = caller("org", "owner");
        other_caller.surface_id = "other-surface".to_owned();
        let other_body = b"other-session-payload".to_vec();
        let BeginOutcome::UploadRequired {
            ticket: other_ticket,
            ..
        } = fixture
            .service
            .begin(
                other_caller,
                BeginUpload {
                    conversation_id: CONVERSATION.to_owned(),
                    request_id: "req-other".to_owned(),
                    digest: digest_of(&other_body).to_string(),
                    media_type: "text/plain".to_owned(),
                    size: other_body.len() as u64,
                },
            )
            .await
            .unwrap()
        else {
            panic!("expected UploadRequired");
        };
        let other_outcome = uploads
            .write(
                &fixture.service,
                &other_ticket.expose(),
                0,
                other_body,
                true,
            )
            .await;
        assert!(
            matches!(other_outcome, Ok(PieceOutcome::Stored(_))),
            "{other_outcome:?}"
        );
    }
}
