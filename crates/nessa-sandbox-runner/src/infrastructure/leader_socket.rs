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
use tokio::{
    sync::mpsc::{unbounded_channel, UnboundedSender},
    task::JoinSet,
};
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

#[derive(Clone, Default)]
pub struct Dials(Arc<AtomicU32>);

impl Dials {
    pub fn wait(&self) -> Option<Duration> {
        let failures = self.0.load(Ordering::Relaxed);
        (failures > 0).then(|| backoff(failures - 1))
    }

    pub fn failed(&self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }

    pub fn heard(&self, frame: &LeaderFrame) {
        if matches!(frame, LeaderFrame::Adopt(_)) {
            self.0.store(0, Ordering::Relaxed);
        }
    }
}

type Writers = Arc<Mutex<HashMap<ConnectionId, UnboundedSender<Option<Vec<u8>>>>>>;

pub struct WebSocketLeader {
    url: String,
    next: AtomicU64,
    dials: Dials,
    writers: Writers,
    tasks: Mutex<JoinSet<()>>,
}

impl WebSocketLeader {
    pub fn new(url: String) -> Self {
        nessa_https_archives::infrastructure::https_archives::install_tls_backend();
        Self {
            url,
            next: AtomicU64::new(1),
            dials: Dials::default(),
            writers: Arc::new(Mutex::new(HashMap::new())),
            tasks: Mutex::new(JoinSet::new()),
        }
    }
}

impl LeaderLink for WebSocketLeader {
    fn dial(&self, inbox: Inbox) {
        let url = self.url.clone();
        let connection = ConnectionId(self.next.fetch_add(1, Ordering::Relaxed));
        let dials = self.dials.clone();
        let writers = self.writers.clone();
        let mut tasks = self
            .tasks
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        while tasks.try_join_next().is_some() {}
        tasks.spawn(async move {
            let stream = loop {
                if let Some(wait) = dials.wait() {
                    nessa_timer::clock::sleep(wait).await;
                }
                match tokio_tungstenite::connect_async(url.as_str()).await {
                    Ok((stream, _)) => break stream,
                    Err(error) => {
                        dials.failed();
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
            let mut writer = JoinSet::new();
            writer.spawn(async move {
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
                        dials.heard(&frame);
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
            writer.abort_all();
            dials.failed();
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

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_protocol::sandbox_runner::{
        Adopt, EgressPolicy, Keepalive, Refused, RefusedReason, Secret, WorkloadCertificatePem,
    };

    #[test]
    fn a_refused_dial_backs_off_like_a_failed_one_and_only_an_adoption_starts_over() {
        let dials = Dials::default();
        assert_eq!(dials.wait(), None);
        let mut waits = Vec::new();
        for _ in 0..9 {
            dials.heard(&LeaderFrame::Refused(Refused {
                reason: RefusedReason::NotLeading,
            }));
            dials.heard(&LeaderFrame::Keepalive(Keepalive {}));
            dials.failed();
            waits.push(dials.wait().unwrap());
        }
        assert_eq!(waits[0], FIRST_BACKOFF);
        assert!(waits.windows(2).all(|pair| pair[0] <= pair[1]));
        assert_eq!(waits[8], MAX_BACKOFF);
        dials.heard(&LeaderFrame::Adopt(Adopt {
            epoch: 1,
            store_incarnation: "store".to_owned(),
            session: Secret("nss1.x.y".to_owned()),
            proxy: "https://egress.invalid".to_owned(),
            workload_certificate: WorkloadCertificatePem {
                cert_pem: String::new(),
                key_pem: Secret(String::new()),
                chain_pem: String::new(),
                subject: String::new(),
                expires_at_ms: 0,
            },
            egress_policy: EgressPolicy {
                revision: 1,
                hosts: Vec::new(),
                git_hosts: Vec::new(),
            },
            idle_report_ms: 0,
        }));
        assert_eq!(dials.wait(), None);
    }
}
