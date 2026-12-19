use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use tauri::{AppHandle, Manager};
use tokio::io::BufReader;
use tokio::sync::{mpsc, oneshot};

use crate::app_link::infrastructure::socket;
use crate::app_link::{
    AppLauncher, Build, Hello, LinkFile, PanelAnswer, PanelAsk, Peer, Role, ToNessa, ToPanel,
    Welcome,
};
use crate::host_log;

const ATTEMPTS: u32 = 24;
const LAUNCH_EVERY: u32 = 4;
const BETWEEN_ATTEMPTS: Duration = Duration::from_millis(250);
const WATCH_EVERY: Duration = Duration::from_secs(2);
const HELLO_WAIT: Duration = Duration::from_secs(5);

struct Connection {
    generation: u64,
    outbox: mpsc::UnboundedSender<ToPanel>,
}

struct Pending {
    generation: u64,
    answer: oneshot::Sender<PanelAnswer>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Start,
    IfRunning,
}

enum Opened {
    Linked,
    Leaving,
    OtherVersion,
}

pub struct NessaLink {
    launcher: Arc<dyn AppLauncher>,
    link_file: Option<PathBuf>,
    peer: Peer,
    connection: Mutex<Option<Connection>>,
    connecting: tokio::sync::Mutex<()>,
    generation: AtomicU64,
    pending: Mutex<HashMap<u64, Pending>>,
    next_ask: AtomicU64,
}

impl NessaLink {
    pub fn new(launcher: Arc<dyn AppLauncher>, link_file: Option<PathBuf>, peer: Peer) -> Self {
        Self {
            launcher,
            link_file,
            peer,
            connection: Mutex::new(None),
            connecting: tokio::sync::Mutex::new(()),
            generation: AtomicU64::new(0),
            pending: Mutex::new(HashMap::new()),
            next_ask: AtomicU64::new(0),
        }
    }

    fn connection(&self) -> MutexGuard<'_, Option<Connection>> {
        self.connection
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn pending(&self) -> MutexGuard<'_, HashMap<u64, Pending>> {
        self.pending
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn connected(&self) -> bool {
        self.connection()
            .as_ref()
            .is_some_and(|connection| !connection.outbox.is_closed())
    }

    pub fn publish(&self, app: &AppHandle) {
        let connection = self.connection();
        if let Some(connection) = connection.as_ref() {
            let _ = connection.outbox.send(ToPanel::State {
                state: super::nessa_state(app),
            });
        }
    }

    pub fn tell(&self, message: ToPanel) -> bool {
        self.connection()
            .as_ref()
            .is_some_and(|connection| connection.outbox.send(message).is_ok())
    }

    pub fn ensure(&self, app: &AppHandle) {
        if self.connected() {
            return;
        }
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            if let Some(link) = app.try_state::<NessaLink>() {
                if let Err(reason) = link.ready(&app, Reach::Start).await {
                    host_log::warn(format!("Nessa Panel is not connected: {reason}"));
                }
            }
        });
    }

    pub fn watch(&self, app: &AppHandle) {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                nessa_timer::clock::sleep(WATCH_EVERY).await;
                let Some(link) = app.try_state::<NessaLink>() else {
                    return;
                };
                let _ = link.ready(&app, Reach::IfRunning).await;
            }
        });
    }

    async fn ready(&self, app: &AppHandle, reach: Reach) -> Result<(), String> {
        let _turn = self.connecting.lock().await;
        if self.connected() {
            return Ok(());
        }
        self.connect(app, reach).await
    }

    pub async fn ask(
        &self,
        app: &AppHandle,
        reach: Reach,
        ask: PanelAsk,
        wait: Duration,
    ) -> Result<PanelAnswer, String> {
        self.ready(app, reach).await?;
        let id = self.next_ask.fetch_add(1, Ordering::SeqCst) + 1;
        let (answer, answered) = oneshot::channel();
        {
            let connection = self.connection();
            let Some(connection) = connection.as_ref() else {
                return Err("Nessa Panel went away".to_owned());
            };
            self.pending().insert(
                id,
                Pending {
                    generation: connection.generation,
                    answer,
                },
            );
            if connection.outbox.send(ToPanel::Ask { id, ask }).is_err() {
                self.pending().remove(&id);
                return Err("Nessa Panel went away".to_owned());
            }
        }
        let outcome = nessa_timer::clock::timeout(wait, answered).await;
        self.pending().remove(&id);
        match outcome {
            Ok(Ok(answer)) => Ok(answer),
            Ok(Err(_)) => Err("Nessa Panel went away before it answered".to_owned()),
            Err(_) => Err("Nessa Panel did not answer in time".to_owned()),
        }
    }

    pub fn answered(&self, id: u64, answer: PanelAnswer) {
        if let Some(pending) = self.pending().remove(&id) {
            let _ = pending.answer.send(answer);
        }
    }

    fn closed(&self, generation: u64) {
        let mut connection = self.connection();
        if connection
            .as_ref()
            .is_some_and(|current| current.generation == generation)
        {
            *connection = None;
        }
        drop(connection);
        self.pending()
            .retain(|_, pending| pending.generation != generation);
    }

    async fn connect(&self, app: &AppHandle, reach: Reach) -> Result<(), String> {
        let link_file = self
            .link_file
            .as_deref()
            .ok_or("there is no folder for the link to Nessa Panel")?;
        let panel = self
            .launcher
            .executable(Role::Panel)
            .ok_or("Nessa Panel's executable was not found")?;
        let attempts = match reach {
            Reach::Start => ATTEMPTS,
            Reach::IfRunning => 1,
        };
        for attempt in 0..attempts {
            let build = socket::build_of(&panel)
                .map_err(|error| format!("could not read Nessa Panel's executable: {error}"))?;
            if let Ok(link) = socket::read_link_file(link_file) {
                match self.open(app, &link, build).await {
                    Ok(Opened::Linked) => return Ok(()),
                    Ok(Opened::OtherVersion) => {
                        return Err(
                            "Nessa Panel is another version; restart Nessa to finish the update"
                                .to_owned(),
                        )
                    }
                    Ok(Opened::Leaving) | Err(_) => {}
                }
            }
            if reach == Reach::Start && attempt % LAUNCH_EVERY == 0 {
                self.launcher
                    .launch(Role::Panel)
                    .map_err(|error| format!("could not start Nessa Panel: {error}"))?;
            }
            if attempt + 1 < attempts {
                nessa_timer::clock::sleep(BETWEEN_ATTEMPTS).await;
            }
        }
        Err("Nessa Panel did not start".to_owned())
    }

    async fn open(
        &self,
        app: &AppHandle,
        link: &LinkFile,
        build: Build,
    ) -> std::io::Result<Opened> {
        let stream = socket::connect_loopback(link.port).await?;
        let (reader, mut writer) = stream.into_split();
        let mut reader = BufReader::new(reader);
        socket::write_line(
            &mut writer,
            &Hello {
                token: link.token.clone(),
                panel: build,
                nessa: self.peer.clone(),
            },
        )
        .await?;
        let welcome: Welcome =
            nessa_timer::clock::timeout(HELLO_WAIT, socket::read_line::<_, Welcome>(&mut reader))
                .await
                .map_err(|_| std::io::Error::from(std::io::ErrorKind::TimedOut))??
                .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::UnexpectedEof))?;
        match welcome {
            Welcome::Leaving => return Ok(Opened::Leaving),
            Welcome::OtherVersion => return Ok(Opened::OtherVersion),
            Welcome::Accepted => {}
        }

        let (outbox, mut inbox) = mpsc::unbounded_channel::<ToPanel>();
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        {
            let mut connection = self.connection();
            let _ = outbox.send(ToPanel::State {
                state: super::nessa_state(app),
            });
            *connection = Some(Connection { generation, outbox });
        }
        tauri::async_runtime::spawn(async move {
            while let Some(message) = inbox.recv().await {
                if socket::write_line(&mut writer, &message).await.is_err() {
                    break;
                }
            }
        });
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            while let Ok(Some(message)) = socket::read_line::<_, ToNessa>(&mut reader).await {
                super::handle_to_nessa(&app, message);
            }
            if let Some(link) = app.try_state::<NessaLink>() {
                link.closed(generation);
            }
        });
        Ok(Opened::Linked)
    }
}
