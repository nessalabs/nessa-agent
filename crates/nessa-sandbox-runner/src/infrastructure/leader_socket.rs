use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicU32, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use futures_util::{SinkExt, StreamExt};
use nessa_protocol::sandbox_runner::{LeaderFrame, RunnerFrame};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use tokio_tungstenite::tungstenite::Message;

use crate::{
    application::ports::{Inbox, LeaderLink},
    domain::runner::{ConnectionId, Event},
};

const FIRST_BACKOFF: Duration = Duration::from_millis(250);
const MAX_BACKOFF: Duration = Duration::from_secs(30);

pub fn backoff(failures: u32) -> Duration {
    FIRST_BACKOFF
        .saturating_mul(1u32.checked_shl(failures.min(16)).unwrap_or(u32::MAX))
        .min(MAX_BACKOFF)
}

type Writers = Arc<Mutex<HashMap<ConnectionId, UnboundedSender<Option<Vec<u8>>>>>>;

pub struct WebSocketLeader {
    url: String,
    next: AtomicU64,
    failures: Arc<AtomicU32>,
    writers: Writers,
}

impl WebSocketLeader {
    pub fn new(url: String) -> Self {
        nessa_agent_install::infrastructure::https_archives::install_tls_backend();
        Self {
            url,
            next: AtomicU64::new(1),
            failures: Arc::new(AtomicU32::new(0)),
            writers: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

impl LeaderLink for WebSocketLeader {
    fn dial(&self, inbox: Inbox) {
        let url = self.url.clone();
        let connection = ConnectionId(self.next.fetch_add(1, Ordering::Relaxed));
        let failures = self.failures.clone();
        let writers = self.writers.clone();
        tokio::spawn(async move {
            let stream = loop {
                let waited = failures.load(Ordering::Relaxed);
                if waited > 0 {
                    nessa_timer::clock::sleep(backoff(waited - 1)).await;
                }
                match tokio_tungstenite::connect_async(url.as_str()).await {
                    Ok((stream, _)) => break stream,
                    Err(error) => {
                        failures.fetch_add(1, Ordering::Relaxed);
                        eprintln!("nessa-sandbox-runner: dial {url}: {error}");
                    }
                }
            };
            let (outgoing, mut queue) = unbounded_channel::<Option<Vec<u8>>>();
            if let Ok(mut writers) = writers.lock() {
                writers.insert(connection, outgoing);
            }
            if inbox.send(Event::Connected(connection)).is_err() {
                return;
            }
            let (mut sink, mut source) = stream.split();
            let writer = tokio::spawn(async move {
                while let Some(Some(bytes)) = queue.recv().await {
                    if sink.send(Message::Binary(bytes.into())).await.is_err() {
                        break;
                    }
                }
                let _ = sink.close().await;
            });
            while let Some(message) = source.next().await {
                let bytes = match message {
                    Ok(Message::Binary(bytes)) => bytes.to_vec(),
                    Ok(Message::Text(text)) => text.as_bytes().to_vec(),
                    Ok(Message::Close(_)) | Err(_) => break,
                    Ok(_) => continue,
                };
                match LeaderFrame::decode(&bytes) {
                    Ok(frame) => {
                        failures.store(0, Ordering::Relaxed);
                        if inbox.send(Event::Frame(connection, frame)).is_err() {
                            break;
                        }
                    }
                    Err(error) => eprintln!("nessa-sandbox-runner: leader frame refused: {error}"),
                }
            }
            if let Ok(mut writers) = writers.lock() {
                writers.remove(&connection);
            }
            writer.abort();
            failures.fetch_add(1, Ordering::Relaxed);
            let _ = inbox.send(Event::Disconnected(connection));
        });
    }

    fn send(&self, connection: ConnectionId, frame: RunnerFrame) {
        let bytes = match frame.encode() {
            Ok(bytes) => bytes,
            Err(error) => {
                eprintln!("nessa-sandbox-runner: frame not sent: {error}");
                return;
            }
        };
        if let Ok(writers) = self.writers.lock() {
            if let Some(writer) = writers.get(&connection) {
                let _ = writer.send(Some(bytes));
            }
        }
    }

    fn close(&self, connection: ConnectionId) {
        if let Ok(mut writers) = self.writers.lock() {
            if let Some(writer) = writers.remove(&connection) {
                let _ = writer.send(None);
            }
        }
    }
}
