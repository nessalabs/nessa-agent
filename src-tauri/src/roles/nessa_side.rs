use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use tokio::sync::{mpsc, oneshot};

use crate::app_link::infrastructure::socket;
use crate::app_link::{
    proof, proven, Build, Challenge, Ending, Hello, Launch, LaunchedApp, LinkFile, LinkPorts,
    NessaState, PanelAnswer, PanelAsk, Peer, Proof, RelaunchWhy, Restarts, Role, ToNessa, ToPanel,
    Welcome,
};
use crate::host_log;

const ATTEMPTS: u32 = 24;
const LAUNCH_EVERY: u32 = 4;
const REPLACE_TRIES: u32 = 3;
const BETWEEN_ATTEMPTS: Duration = Duration::from_millis(250);
const WATCH_EVERY: Duration = Duration::from_secs(2);
const SHOW_AGAIN_WAIT: Duration = Duration::from_secs(5);
const HELLO_WAIT: Duration = Duration::from_secs(5);

pub trait NessaHost: Send + Sync {
    fn state(&self) -> NessaState;
    fn received(&self, message: ToNessa);
}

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
    Return,
    IfRunning,
}

enum Opened {
    Linked { replaced: Option<Replacing> },
    Leaving { showing: bool },
    OtherVersion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Replacing {
    pub(super) was_showing: bool,
    tries_left: u32,
}

impl Replacing {
    pub(super) fn asked(before: Option<Self>, is_showing: bool) -> Self {
        Self {
            was_showing: is_showing || before.is_some_and(|before| before.was_showing),
            tries_left: before.map_or(REPLACE_TRIES, |before| before.tries_left),
        }
    }

    pub(super) fn after_a_failed_try(self) -> Option<Self> {
        let tries_left = self.tries_left - 1;
        (tries_left > 0).then_some(Self { tries_left, ..self })
    }
}

enum NotConnected {
    OtherVersion,
    Failed(String),
}

impl From<String> for NotConnected {
    fn from(reason: String) -> Self {
        Self::Failed(reason)
    }
}

struct Shared {
    ports: LinkPorts,
    came_with: Option<Build>,
    host: Arc<dyn NessaHost>,
    peer: Peer,
    connection: Mutex<Option<Connection>>,
    connecting: tokio::sync::Mutex<()>,
    launched: Mutex<Option<LaunchedApp>>,
    restarts: Mutex<Restarts>,
    generation: AtomicU64,
    pending: Mutex<HashMap<u64, Pending>>,
    next_ask: AtomicU64,
    replacing: Mutex<Option<Replacing>>,
}

pub struct NessaLink {
    shared: Arc<Shared>,
}

impl NessaLink {
    pub fn new(ports: LinkPorts, host: Arc<dyn NessaHost>, peer: Peer) -> Self {
        let came_with = ports.launcher.executable(Role::Panel).and_then(|panel| {
            ports
                .files
                .build_of(&panel)
                .inspect_err(|error| {
                    tracing::warn!(
                        target: "nessa.launch",
                        %error,
                        "could not read the Nessa Panel this Nessa came with"
                    );
                })
                .ok()
        });
        Self {
            shared: Arc::new(Shared {
                ports,
                came_with,
                host,
                peer,
                connection: Mutex::new(None),
                connecting: tokio::sync::Mutex::new(()),
                launched: Mutex::new(None),
                restarts: Mutex::new(Restarts::default()),
                generation: AtomicU64::new(0),
                pending: Mutex::new(HashMap::new()),
                next_ask: AtomicU64::new(0),
                replacing: Mutex::new(None),
            }),
        }
    }

    pub fn publish(&self) {
        let connection = self.shared.connection();
        if let Some(connection) = connection.as_ref() {
            let _ = connection.outbox.send(self.shared.snapshot());
        }
    }

    pub fn tell(&self, message: ToPanel) -> bool {
        self.shared
            .connection()
            .as_ref()
            .is_some_and(|connection| connection.outbox.send(message).is_ok())
    }

    pub fn ensure(&self) {
        if self.shared.connected() {
            return;
        }
        let shared = self.shared.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(reason) = shared.ready(Reach::Start).await {
                host_log::warn(format!("Nessa Panel is not connected: {reason}"));
            }
        });
    }

    pub fn watch(&self) {
        let shared = Arc::downgrade(&self.shared);
        tauri::async_runtime::spawn(async move {
            loop {
                nessa_timer::clock::sleep(WATCH_EVERY).await;
                let Some(shared) = shared.upgrade() else {
                    return;
                };
                let _ = shared.ready(Reach::IfRunning).await;
            }
        });
    }

    pub async fn ask(
        &self,
        reach: Reach,
        ask: PanelAsk,
        wait: Duration,
    ) -> Result<PanelAnswer, String> {
        self.shared.ask(reach, ask, wait).await
    }
}

struct Forget<'a> {
    shared: &'a Shared,
    id: u64,
}

impl Drop for Forget<'_> {
    fn drop(&mut self) {
        self.shared.pending().remove(&self.id);
    }
}

impl Shared {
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

    fn replacing(&self) -> MutexGuard<'_, Option<Replacing>> {
        self.replacing
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn replace(&self, showing: bool) {
        let mut replacing = self.replacing();
        *replacing = Some(Replacing::asked(*replacing, showing));
    }

    fn snapshot(&self) -> ToPanel {
        ToPanel::State {
            state: self.host.state().fitted(),
        }
    }

    fn connected(&self) -> bool {
        self.connection()
            .as_ref()
            .is_some_and(|connection| !connection.outbox.is_closed())
    }

    async fn ready(self: &Arc<Self>, reach: Reach) -> Result<(), String> {
        let _turn = self.connecting.lock().await;
        if self.connected() {
            return Ok(());
        }
        self.connect(reach).await
    }

    async fn ask(
        self: &Arc<Self>,
        reach: Reach,
        ask: PanelAsk,
        wait: Duration,
    ) -> Result<PanelAnswer, String> {
        match reach {
            Reach::Start | Reach::Return => self.ask_once_ready(reach, ask, wait).await,
            Reach::IfRunning => {
                nessa_timer::clock::timeout(wait, self.ask_once_ready(reach, ask, wait))
                    .await
                    .unwrap_or_else(|_| Err("Nessa Panel did not answer in time".to_owned()))
            }
        }
    }

    async fn ask_once_ready(
        self: &Arc<Self>,
        reach: Reach,
        ask: PanelAsk,
        wait: Duration,
    ) -> Result<PanelAnswer, String> {
        self.ready(reach).await?;
        let id = self.next_ask.fetch_add(1, Ordering::SeqCst) + 1;
        let _forget = Forget { shared: self, id };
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
                return Err("Nessa Panel went away".to_owned());
            }
        }
        let outcome = nessa_timer::clock::timeout(wait, answered).await;
        match outcome {
            Ok(Ok(answer)) => Ok(answer),
            Ok(Err(_)) => Err("Nessa Panel went away before it answered".to_owned()),
            Err(_) => Err("Nessa Panel did not answer in time".to_owned()),
        }
    }

    fn on_current(&self, generation: u64, change: impl FnOnce(&Connection)) {
        let connection = self.connection();
        match connection
            .as_ref()
            .filter(|current| current.generation == generation)
        {
            Some(current) => change(current),
            None => tracing::info!(
                target: "nessa.launch",
                "an older link to Nessa Panel spoke of starting it again; not counted"
            ),
        }
    }

    fn received(&self, generation: u64, message: ToNessa) {
        match message {
            ToNessa::Answer { id, answer } => {
                if let Some(pending) = self.pending().remove(&id) {
                    let _ = pending.answer.send(answer);
                }
            }
            ToNessa::Relaunch { why, showing } => {
                tracing::info!(
                    target: "nessa.launch",
                    ?why,
                    showing,
                    "Nessa Panel asked to be started again"
                );
                if why == RelaunchWhy::NessaDidNotStartIt && !self.is_still_on_disk() {
                    tracing::info!(
                        target: "nessa.launch",
                        "the app was replaced on disk, so Nessa Panel stays until Nessa restarts"
                    );
                    return;
                }
                self.on_current(generation, |connection| {
                    self.replace(showing);
                    let _ = connection.outbox.send(ToPanel::Leave { why });
                });
            }
            ToNessa::Stays => {
                tracing::info!(
                    target: "nessa.launch",
                    "Nessa Panel is in use again and stays for now"
                );
                self.on_current(generation, |_| *self.replacing() = None);
            }
            other => self.host.received(other),
        }
    }

    fn closed(self: &Arc<Self>, generation: u64) {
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
        if self.replacing().is_some() {
            let shared = self.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(reason) = shared.ready(Reach::Start).await {
                    host_log::warn(format!("Nessa Panel did not come back: {reason}"));
                }
            });
        }
    }

    fn launched(&self) -> MutexGuard<'_, Option<LaunchedApp>> {
        self.launched
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn launch_unless_running(
        self: &Arc<Self>,
        launch: Launch,
    ) -> std::io::Result<Option<LaunchedApp>> {
        let mut launched = self.launched();
        if launched.as_ref().is_some_and(LaunchedApp::running) {
            return Ok(None);
        }
        let panel = self.ports.launcher.launch(Role::Panel, launch)?;
        let shared = Arc::downgrade(self);
        let followed = panel.clone();
        tokio::spawn(async move {
            let Some(ending) = followed.ending().await else {
                return;
            };
            if let Some(shared) = shared.upgrade() {
                shared.panel_ended(&followed, ending).await;
            }
        });
        *launched = Some(panel.clone());
        Ok(Some(panel))
    }

    async fn panel_ended(self: Arc<Self>, panel: &LaunchedApp, ending: Ending) {
        let how = ending.how();
        if !ending.crashed() {
            host_log::info(format!("Nessa Panel ended: {how}"));
            return;
        }
        let pause = self
            .restarts
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .next(nessa_timer::clock::now());
        let Some(pause) = pause else {
            host_log::warn(format!(
                "Nessa Panel crashed: {how}. It crashed too often and is not started again by itself"
            ));
            return;
        };
        host_log::warn(format!(
            "Nessa Panel crashed: {how}. Starting it again in {} s",
            pause.as_secs()
        ));
        nessa_timer::clock::sleep(pause).await;
        let _turn = self.connecting.lock().await;
        let is_the_latest = self
            .launched()
            .as_ref()
            .is_some_and(|latest| latest.is(panel));
        if self.connected() || !is_the_latest {
            return;
        }
        if !self.is_still_on_disk() {
            host_log::warn(
                "The app was replaced on disk, so Nessa Panel waits for Nessa to restart",
            );
            return;
        }
        match self.connect(Reach::Return).await {
            Ok(()) => host_log::info("Nessa Panel is back after a crash"),
            Err(reason) => host_log::warn(format!("Nessa Panel is not back yet: {reason}")),
        }
    }

    async fn connect(self: &Arc<Self>, reach: Reach) -> Result<(), String> {
        match self.connect_or_replace(reach).await {
            Ok(replaced) => {
                if let Some(Replacing { was_showing, .. }) = replaced {
                    tracing::info!(target: "nessa.launch", was_showing, "Nessa Panel was replaced");
                    if was_showing {
                        self.show_again();
                    }
                }
                Ok(())
            }
            Err(NotConnected::OtherVersion) => {
                *self.replacing() = None;
                Err("Nessa Panel is another build; restart Nessa to finish the update".to_owned())
            }
            Err(NotConnected::Failed(reason)) => {
                self.replacing_failed(&reason);
                Err(reason)
            }
        }
    }

    fn replacing_failed(&self, reason: &str) {
        let mut replacing = self.replacing();
        let Some(failed) = replacing.take() else {
            return;
        };
        *replacing = failed.after_a_failed_try();
        tracing::warn!(
            target: "nessa.launch",
            %reason,
            tries_again = replacing.is_some(),
            "Nessa Panel was not replaced"
        );
    }

    fn is_still_on_disk(&self) -> bool {
        let on_disk = self
            .ports
            .launcher
            .executable(Role::Panel)
            .and_then(|panel| self.ports.files.build_of(&panel).ok());
        on_disk.is_some() && on_disk == self.came_with
    }

    async fn connect_or_replace(
        self: &Arc<Self>,
        reach: Reach,
    ) -> Result<Option<Replacing>, NotConnected> {
        if !self.ports.files.has_folder() {
            return Err("there is no folder for the link to Nessa Panel"
                .to_owned()
                .into());
        }
        let panel = self
            .ports
            .launcher
            .executable(Role::Panel)
            .ok_or_else(|| "Nessa Panel's executable was not found".to_owned())?;
        let mut attempt = 0;
        let mut started = None;
        loop {
            let build = self
                .ports
                .files
                .build_of(&panel)
                .map_err(|error| format!("could not read Nessa Panel's executable: {error}"))?;
            if let Ok(link) = self.ports.files.read() {
                match self.open(&link, build).await {
                    Ok(Opened::Linked { replaced }) => return Ok(replaced),
                    Ok(Opened::OtherVersion) => return Err(NotConnected::OtherVersion),
                    Ok(Opened::Leaving { showing }) => self.replace(showing),
                    Err(_) => {}
                }
            }
            if started.as_ref().is_some_and(LaunchedApp::crashed) {
                return Err("Nessa Panel crashed while it started".to_owned().into());
            }
            let waits_to_restart = self.launched().as_ref().is_some_and(LaunchedApp::crashed);
            let starts =
                reach != Reach::IfRunning || (self.replacing().is_some() && !waits_to_restart);
            if starts && attempt % LAUNCH_EVERY == 0 {
                let launched = self
                    .launch_unless_running(match reach {
                        Reach::Return => Launch::AfterACrash,
                        Reach::Start | Reach::IfRunning => Launch::ByNessa,
                    })
                    .map_err(|error| format!("could not start Nessa Panel: {error}"))?;
                started = launched.or(started);
            }
            attempt += 1;
            if !starts || attempt >= ATTEMPTS {
                return Err("Nessa Panel did not start".to_owned().into());
            }
            nessa_timer::clock::sleep(BETWEEN_ATTEMPTS).await;
        }
    }

    fn show_again(self: &Arc<Self>) {
        let shared = self.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(reason) = shared
                .ask(Reach::IfRunning, PanelAsk::Show, SHOW_AGAIN_WAIT)
                .await
            {
                host_log::warn(format!("Nessa Panel did not show again: {reason}"));
            }
        });
    }

    async fn open(self: &Arc<Self>, link: &LinkFile, build: Build) -> std::io::Result<Opened> {
        let ended_before = self.launched().clone().filter(|panel| !panel.running());
        let stream = self.ports.network.dial(link.port).await?;
        let mut reader = stream.reader;
        let mut writer = stream.writer;
        let nonce = socket::new_token()?;
        socket::write_line(
            &mut writer,
            &Hello {
                nonce: nonce.clone(),
                panel: build,
                came_with: self.came_with,
                nessa: self.peer.clone(),
            },
        )
        .await?;
        let challenge: Challenge = socket::expect_line(&mut reader, HELLO_WAIT).await?;
        if !proven(&link.token, Role::Panel, &nonce, &challenge.proof) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "the listener did not prove it is Nessa Panel",
            ));
        }
        socket::write_line(
            &mut writer,
            &Proof {
                proof: proof(&link.token, Role::Nessa, &challenge.nonce),
            },
        )
        .await?;
        let welcome: Welcome = socket::expect_line(&mut reader, HELLO_WAIT).await?;
        match welcome {
            Welcome::Leaving { why, showing } => {
                tracing::info!(
                    target: "nessa.launch",
                    ?why,
                    showing,
                    "Nessa Panel leaves and is started again"
                );
                return Ok(Opened::Leaving { showing });
            }
            Welcome::OtherVersion => return Ok(Opened::OtherVersion),
            Welcome::Accepted => {}
        }
        if let Some(ended) = ended_before {
            self.launched().take_if(|latest| latest.is(&ended));
        }

        let replaced = self.replacing().take();
        let (outbox, mut inbox) = mpsc::unbounded_channel::<ToPanel>();
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        {
            let mut connection = self.connection();
            let _ = outbox.send(self.snapshot());
            *connection = Some(Connection { generation, outbox });
        }
        tauri::async_runtime::spawn(async move {
            while let Some(message) = inbox.recv().await {
                if socket::write_line(&mut writer, &message).await.is_err() {
                    break;
                }
            }
        });
        let shared = Arc::downgrade(self);
        tauri::async_runtime::spawn(async move {
            while let Ok(Some(message)) = socket::read_line::<_, ToNessa>(&mut reader).await {
                let Some(shared) = shared.upgrade() else {
                    return;
                };
                shared.received(generation, message);
            }
            if let Some(shared) = shared.upgrade() {
                shared.closed(generation);
            }
        });
        Ok(Opened::Linked { replaced })
    }
}
