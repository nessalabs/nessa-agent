use std::{
    collections::HashMap,
    fs, io,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use nessa_agent_launch::protocol::{HelperAnswer, HelperRefusal, HelperRequest};
use serde::{Deserialize, Serialize};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{UnixListener, UnixStream},
    sync::{
        mpsc::{unbounded_channel, UnboundedSender},
        oneshot,
    },
    task::JoinSet,
};

use crate::{
    application::ports::{Answers, Inbox},
    domain::runner::{Event, GitAnswer, Ticket, HELPER_V1},
    infrastructure::{archive::ArchiveFile, processes::Channels},
};

pub const MAX_LINE: usize = 4096;
const WRITER_DRAIN: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub enum ArchiveReply {
    Busy,
    Written(ArchiveFile),
    TooLarge { max_bytes: u64 },
    Failed(String),
}

struct StandIn {
    bound: oneshot::Sender<Option<(String, String)>>,
    writer: UnboundedSender<Option<Vec<u8>>>,
}

#[derive(Default)]
pub struct Tickets {
    next: AtomicU64,
    helper: Mutex<HashMap<Ticket, oneshot::Sender<HelperAnswer>>>,
    git: Mutex<HashMap<Ticket, oneshot::Sender<GitAnswer>>>,
    egress: Mutex<HashMap<Ticket, oneshot::Sender<bool>>>,
    mcp: Mutex<HashMap<Ticket, StandIn>>,
    channels: Channels,
    archive: Mutex<HashMap<Ticket, oneshot::Sender<ArchiveReply>>>,
}

fn take<T>(
    map: &Mutex<HashMap<Ticket, oneshot::Sender<T>>>,
    ticket: Ticket,
) -> Option<oneshot::Sender<T>> {
    map.lock().ok()?.remove(&ticket)
}

impl Tickets {
    fn open<T>(
        &self,
        map: &Mutex<HashMap<Ticket, oneshot::Sender<T>>>,
    ) -> (Ticket, oneshot::Receiver<T>) {
        let ticket = Ticket(self.next.fetch_add(1, Ordering::Relaxed) + 1);
        let (sender, receiver) = oneshot::channel();
        if let Ok(mut map) = map.lock() {
            map.insert(ticket, sender);
        }
        (ticket, receiver)
    }

    pub fn channels(&self) -> Channels {
        self.channels.clone()
    }

    fn open_mcp(
        &self,
        writer: UnboundedSender<Option<Vec<u8>>>,
    ) -> (Ticket, oneshot::Receiver<Option<(String, String)>>) {
        let ticket = self.next_ticket();
        let (bound, receiver) = oneshot::channel();
        if let Ok(mut map) = self.mcp.lock() {
            map.insert(ticket, StandIn { bound, writer });
        }
        (ticket, receiver)
    }

    pub fn open_egress(&self) -> (Ticket, oneshot::Receiver<bool>) {
        self.open(&self.egress)
    }

    pub fn next_ticket(&self) -> Ticket {
        Ticket(self.next.fetch_add(1, Ordering::Relaxed) + 1)
    }

    pub fn archive(&self, ticket: Ticket, reply: ArchiveReply) {
        if let Some(sender) = take(&self.archive, ticket) {
            let _ = sender.send(reply);
        }
    }
}

impl Answers for Tickets {
    fn helper(&self, ticket: Ticket, answer: HelperAnswer) {
        if let Some(sender) = take(&self.helper, ticket) {
            let _ = sender.send(answer);
        }
    }

    fn git(&self, ticket: Ticket, answer: GitAnswer) {
        if let Some(sender) = take(&self.git, ticket) {
            let _ = sender.send(answer);
        }
    }

    fn egress(&self, ticket: Ticket, allowed: bool) {
        if let Some(sender) = take(&self.egress, ticket) {
            let _ = sender.send(allowed);
        }
    }

    fn mcp(&self, ticket: Ticket, bound: Option<(String, String)>) {
        let Some(stand_in) = self.mcp.lock().ok().and_then(|mut map| map.remove(&ticket)) else {
            return;
        };
        if let (Some(key), Ok(mut channels)) = (bound.clone(), self.channels.lock()) {
            channels.insert(key, stand_in.writer);
        }
        let _ = stand_in.bound.send(bound);
    }

    fn snapshot_busy(&self, ticket: Ticket) {
        self.archive(ticket, ArchiveReply::Busy);
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GitRequest {
    pub host: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum GitReply {
    Issued { username: String, password: String },
    Refused { refused: bool },
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct McpHello {
    pub server: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArchiveAsk {
    pub max_bytes: u64,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ControlRequest {
    pub archive: ArchiveAsk,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ControlReply {
    Busy,
    TooLarge {
        max_bytes: u64,
    },
    Archived {
        path: PathBuf,
        bytes: u64,
        sha256: String,
        tree: String,
    },
    Failed(String),
}

pub fn bind(path: &Path, mode: u32) -> io::Result<UnixListener> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
        let found = fs::symlink_metadata(parent)?;
        let own = unsafe { libc::geteuid() };
        if !found.file_type().is_dir() || found.uid() != own {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("{} is not a folder this runner owns", parent.display()),
            ));
        }
        fs::set_permissions(parent, fs::Permissions::from_mode(0o755))?;
    }
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let listener = UnixListener::bind(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(mode))?;
    Ok(listener)
}

async fn read_line(stream: &mut BufReader<UnixStream>) -> Option<String> {
    let mut line = String::new();
    let mut limited = (&mut *stream).take(MAX_LINE as u64);
    limited.read_line(&mut line).await.ok()?;
    line.ends_with('\n').then(|| line.trim_end().to_owned())
}

async fn write_line<T: Serialize>(stream: &mut BufReader<UnixStream>, value: &T) {
    if let Ok(mut text) = serde_json::to_string(value) {
        text.push('\n');
        let _ = stream.get_mut().write_all(text.as_bytes()).await;
    }
}

fn peer_uid(stream: &UnixStream) -> Option<u32> {
    stream.peer_cred().ok().map(|credentials| credentials.uid())
}

pub fn serve_token(
    listener: UnixListener,
    tickets: Arc<Tickets>,
    inbox: Inbox,
    tasks: &mut JoinSet<()>,
) {
    tasks.spawn(async move {
        let mut connections = JoinSet::new();
        while let Ok((stream, _)) = listener.accept().await {
            while connections.try_join_next().is_some() {}
            let tickets = tickets.clone();
            let inbox = inbox.clone();
            connections.spawn(async move {
                let Some(uid) = peer_uid(&stream) else { return };
                let mut stream = BufReader::new(stream);
                let request = read_line(&mut stream)
                    .await
                    .and_then(|line| serde_json::from_str::<HelperRequest>(&line).ok());
                let answer = match request {
                    Some(request) if request.v == HELPER_V1 => {
                        let (ticket, answer) = tickets.open(&tickets.helper);
                        let _ = inbox.send(Event::HelperAsked {
                            ticket,
                            uid,
                            provider: request.provider,
                        });
                        answer.await.unwrap_or(HelperAnswer::Refused {
                            v: HELPER_V1,
                            refused: HelperRefusal::LeaderUnreachable,
                        })
                    }
                    _ => HelperAnswer::Refused {
                        v: HELPER_V1,
                        refused: HelperRefusal::NotThisTurn,
                    },
                };
                write_line(&mut stream, &answer).await;
            });
        }
    });
}

pub fn serve_git(
    listener: UnixListener,
    tickets: Arc<Tickets>,
    inbox: Inbox,
    tasks: &mut JoinSet<()>,
) {
    tasks.spawn(async move {
        let mut connections = JoinSet::new();
        while let Ok((stream, _)) = listener.accept().await {
            while connections.try_join_next().is_some() {}
            let tickets = tickets.clone();
            let inbox = inbox.clone();
            connections.spawn(async move {
                let Some(uid) = peer_uid(&stream) else { return };
                let mut stream = BufReader::new(stream);
                let request = read_line(&mut stream)
                    .await
                    .and_then(|line| serde_json::from_str::<GitRequest>(&line).ok());
                let reply = match request {
                    Some(request) => {
                        let (ticket, answer) = tickets.open(&tickets.git);
                        let _ = inbox.send(Event::GitAsked {
                            ticket,
                            uid,
                            host: request.host,
                        });
                        match answer.await.unwrap_or(GitAnswer::Refused) {
                            GitAnswer::Issued { username, password } => GitReply::Issued {
                                username,
                                password: password.0,
                            },
                            GitAnswer::Refused => GitReply::Refused { refused: true },
                        }
                    }
                    None => GitReply::Refused { refused: true },
                };
                write_line(&mut stream, &reply).await;
            });
        }
    });
}

pub fn serve_mcp(
    listener: UnixListener,
    tickets: Arc<Tickets>,
    channels: Channels,
    inbox: Inbox,
    tasks: &mut JoinSet<()>,
) {
    tasks.spawn(async move {
        let mut connections = JoinSet::new();
        while let Ok((stream, _)) = listener.accept().await {
            while connections.try_join_next().is_some() {}
            let tickets = tickets.clone();
            let inbox = inbox.clone();
            let channels = channels.clone();
            connections.spawn(async move {
                let Some(uid) = peer_uid(&stream) else { return };
                let mut stream = BufReader::new(stream);
                let Some(hello) = read_line(&mut stream)
                    .await
                    .and_then(|line| serde_json::from_str::<McpHello>(&line).ok())
                else {
                    return;
                };
                let (writer, mut queue) = unbounded_channel::<Option<Vec<u8>>>();
                let (ticket, bound) = tickets.open_mcp(writer);
                let _ = inbox.send(Event::McpConnected {
                    ticket,
                    uid,
                    server: hello.server,
                });
                let Ok(Some((run, channel))) = bound.await else {
                    return;
                };
                let early = stream.buffer().to_vec();
                if !early.is_empty() {
                    let _ = inbox.send(Event::ProcessOutput {
                        run: run.clone(),
                        channel: channel.clone(),
                        data: early,
                    });
                }
                let (mut reader, mut sink) = stream.into_inner().into_split();
                let mut writer_tasks = JoinSet::new();
                writer_tasks.spawn(async move {
                    while let Some(Some(bytes)) = queue.recv().await {
                        if sink.write_all(&bytes).await.is_err() {
                            break;
                        }
                    }
                });
                let mut buffer = vec![0; 32 * 1024];
                loop {
                    match reader.read(&mut buffer).await {
                        Ok(0) | Err(_) => break,
                        Ok(read) => {
                            let _ = inbox.send(Event::ProcessOutput {
                                run: run.clone(),
                                channel: channel.clone(),
                                data: buffer[..read].to_vec(),
                            });
                        }
                    }
                }
                if let Ok(mut channels) = channels.lock() {
                    channels.remove(&(run.clone(), channel.clone()));
                }
                if nessa_timer::clock::timeout(WRITER_DRAIN, writer_tasks.join_next())
                    .await
                    .is_err()
                {
                    writer_tasks.abort_all();
                }
                let _ = inbox.send(Event::ChannelClosed { run, channel });
            });
        }
    });
}

pub fn serve_control(
    listener: UnixListener,
    tickets: Arc<Tickets>,
    inbox: Inbox,
    tasks: &mut JoinSet<()>,
) {
    let own = unsafe { libc::geteuid() };
    tasks.spawn(async move {
        let mut connections = JoinSet::new();
        while let Ok((stream, _)) = listener.accept().await {
            while connections.try_join_next().is_some() {}
            let tickets = tickets.clone();
            let inbox = inbox.clone();
            connections.spawn(async move {
                if peer_uid(&stream) != Some(own) {
                    return;
                }
                let mut stream = BufReader::new(stream);
                let Some(request) = read_line(&mut stream)
                    .await
                    .and_then(|line| serde_json::from_str::<ControlRequest>(&line).ok())
                else {
                    return;
                };
                let (ticket, reply) = tickets.open(&tickets.archive);
                let _ = inbox.send(Event::SnapshotAsked {
                    ticket,
                    max_bytes: request.archive.max_bytes,
                });
                let reply = match reply.await {
                    Ok(ArchiveReply::Busy) => ControlReply::Busy,
                    Ok(ArchiveReply::TooLarge { max_bytes }) => {
                        ControlReply::TooLarge { max_bytes }
                    }
                    Ok(ArchiveReply::Written(file)) => ControlReply::Archived {
                        path: file.path,
                        bytes: file.bytes,
                        sha256: hex::encode(file.sha256),
                        tree: hex::encode(file.tree),
                    },
                    Ok(ArchiveReply::Failed(message)) => ControlReply::Failed(message),
                    Err(_) => ControlReply::Failed("the runner stopped".to_owned()),
                };
                write_line(&mut stream, &reply).await;
            });
        }
    });
}

pub async fn ask_control(path: &Path, max_bytes: u64) -> io::Result<ControlReply> {
    let stream = UnixStream::connect(path).await?;
    let mut stream = BufReader::new(stream);
    write_line(
        &mut stream,
        &ControlRequest {
            archive: ArchiveAsk { max_bytes },
        },
    )
    .await;
    let mut line = String::new();
    stream.read_line(&mut line).await?;
    serde_json::from_str(line.trim_end()).map_err(io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stand_ins_socket_can_be_closed_before_its_task_hears_of_its_channel() {
        let tickets = Tickets::default();
        let (writer, mut queue) = unbounded_channel::<Option<Vec<u8>>>();
        let (ticket, mut bound) = tickets.open_mcp(writer);
        let key = ("r1".to_owned(), "mcp:0".to_owned());

        Answers::mcp(&tickets, ticket, Some(key.clone()));
        let registered = tickets.channels().lock().unwrap().remove(&key);
        let registered = registered.expect("the channel's writer is registered with the answer");
        registered.send(None).unwrap();

        assert_eq!(queue.try_recv(), Ok(None));
        assert_eq!(bound.try_recv(), Ok(Some(key)));
    }

    #[test]
    fn a_refused_stand_in_registers_nothing() {
        let tickets = Tickets::default();
        let (writer, mut queue) = unbounded_channel::<Option<Vec<u8>>>();
        let (ticket, mut bound) = tickets.open_mcp(writer);
        Answers::mcp(&tickets, ticket, None);
        assert!(tickets.channels().lock().unwrap().is_empty());
        assert_eq!(bound.try_recv(), Ok(None));
        assert!(queue.try_recv().is_err());
    }
}
