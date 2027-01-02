use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use tokio::sync::mpsc;

use crate::app_link::infrastructure::socket;
use crate::app_link::{
    greet, proof, proven, Applied, Build, Challenge, Greeting, Hello, Launch, LinkFile, LinkPorts,
    LinkStream, NessaState, PanelAsk, Proof, RelaunchWhy, Replica, Role, StartedBy, ToNessa,
    ToPanel, Welcome,
};
use crate::host::GatewayStartup;
use crate::host_log;
use crate::updater::{Downloaded, Release};

const HELLO_WAIT: Duration = Duration::from_secs(5);
const NESSA_RESTARTED: &str = "Nessa restarted before the update was installed. Try again.";
const INSTALL_ENDED_UNLINKED: &str =
    "The update stopped while Nessa Panel was away from Nessa. Try again.";
const NESSA_CLOSED: &str =
    "Nessa closed before the update was installed. Open Nessa and try again.";

const INSTALL_GRACE: Duration = Duration::from_secs(30);

const FIRST_PAUSE: Duration = Duration::from_millis(100);
const LONGEST_PAUSE: Duration = Duration::from_secs(5);

pub trait PanelHost: Send + Sync {
    fn applied(&self, applied: Applied);
    fn asked(&self, generation: u64, id: u64, ask: PanelAsk);
    fn progress(&self, progress: Downloaded);
    fn update_failed(&self, reason: &str);
    fn leave(&self);
    fn start_itself_again(&self);
    fn is_showing(&self) -> bool;
    fn is_asking(&self) -> bool;
    fn started_by(&self) -> StartedBy;
}

type Outbox = mpsc::UnboundedSender<ToNessa>;

#[derive(Default)]
struct Side {
    outbox: Option<(u64, Outbox)>,
    wants_nessa_to_start_it: bool,
    person_waits_on: Option<u64>,
    is_in_use: bool,
    replica: Replica,
}

struct Shared {
    ports: LinkPorts,
    host: Arc<dyn PanelHost>,
    side: Mutex<Side>,
    publication: Mutex<()>,
    generation: AtomicU64,
    published: Mutex<Option<LinkFile>>,
}

pub struct PanelLink {
    shared: Arc<Shared>,
}

impl PanelLink {
    pub fn new(ports: LinkPorts, host: Arc<dyn PanelHost>) -> Self {
        Self {
            shared: Arc::new(Shared {
                ports,
                host,
                side: Mutex::new(Side::default()),
                publication: Mutex::new(()),
                generation: AtomicU64::new(0),
                published: Mutex::new(None),
            }),
        }
    }

    pub fn tell(&self, message: ToNessa) -> bool {
        self.shared
            .side()
            .outbox
            .as_ref()
            .is_some_and(|(_, outbox)| outbox.send(message).is_ok())
    }

    pub fn tell_on(&self, generation: u64, message: ToNessa) -> bool {
        self.shared
            .side()
            .outbox
            .as_ref()
            .filter(|(current, _)| *current == generation)
            .is_some_and(|(_, outbox)| outbox.send(message).is_ok())
    }

    pub fn relaunch(&self) -> bool {
        let why = RelaunchWhy::PersonAsked;
        let showing = self.shared.host.is_showing();
        let mut side = self.shared.side();
        let told = side
            .outbox
            .as_ref()
            .filter(|(_, outbox)| outbox.send(ToNessa::Relaunch { why, showing }).is_ok())
            .map(|(generation, _)| *generation);
        if told.is_some() {
            side.person_waits_on = told;
        }
        told.is_some()
    }

    pub fn use_changed(&self, is_in_use: bool) {
        self.shared.side().is_in_use = is_in_use;
        self.start_again_when_free();
    }

    pub fn start_again_when_free(&self) {
        self.shared.start_again_when_free();
    }

    pub fn above_setup(&self) -> bool {
        self.shared.side().replica.above_setup()
    }

    pub fn update(&self) -> Option<Release> {
        self.shared.side().replica.update()
    }

    pub fn gateway(&self) -> GatewayStartup {
        self.shared.side().replica.gateway()
    }

    pub fn install(&self, version: String) -> bool {
        let mut side = self.shared.side();
        let asked = side
            .outbox
            .as_ref()
            .is_some_and(|(_, outbox)| outbox.send(ToNessa::InstallUpdate { version }).is_ok());
        if asked {
            side.replica.install_asked();
        }
        asked
    }

    pub fn open_nessa(&self) {
        if self.tell(ToNessa::OpenWindow) {
            return;
        }
        let shared = self.shared.clone();
        tauri::async_runtime::spawn_blocking(move || shared.launch_nessa());
    }

    pub fn launch_nessa(&self) {
        self.shared.launch_nessa();
    }

    pub fn forget_link_file(&self) {
        let ours = self
            .shared
            .published
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some(ours) = ours {
            self.shared.ports.files.withdraw(&ours);
        }
    }

    pub fn own_build(&self, executable: Option<&Path>) -> Option<Build> {
        executable.and_then(|path| self.shared.ports.files.build_of(path).ok())
    }

    pub fn listen(&self, own: Option<Build>, gateway_home: Option<Arc<str>>) {
        let Some(own) = own else {
            host_log::warn("Nessa Panel cannot listen for Nessa: its executable was not read");
            return;
        };
        let shared = self.shared.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(error) = shared.listen(own, gateway_home).await {
                host_log::warn(format!("Nessa Panel cannot listen for Nessa: {error}"));
            }
        });
    }
}

impl Shared {
    fn launch_nessa(&self) {
        if let Err(error) = self.ports.launcher.launch(Role::Nessa, Launch::Plain) {
            host_log::warn(format!("could not open Nessa: {error}"));
        }
    }

    fn side(&self) -> MutexGuard<'_, Side> {
        self.side
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn publication(&self) -> MutexGuard<'_, ()> {
        self.publication
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn connected(&self, generation: u64, outbox: Outbox, session: u64) -> Applied {
        let mut side = self.side();
        side.outbox = Some((generation, outbox));
        side.replica.connected(session)
    }

    fn person_waited_on(&self, generation: u64) -> bool {
        self.side()
            .person_waits_on
            .take_if(|waits_on| *waits_on == generation)
            .is_some()
    }

    fn stays_after_all(&self, why: RelaunchWhy) -> bool {
        if why == RelaunchWhy::PersonAsked {
            return false;
        }
        let is_asking = self.host.is_asking();
        let mut side = self.side();
        let stays = side.is_in_use || is_asking;
        if stays {
            side.wants_nessa_to_start_it = true;
            if let Some((_, outbox)) = side.outbox.as_ref() {
                let _ = outbox.send(ToNessa::Stays);
            }
        }
        stays
    }

    fn start_again_when_free(&self) {
        let is_asking = self.host.is_asking();
        let showing = self.host.is_showing();
        let mut side = self.side();
        if !side.wants_nessa_to_start_it || side.is_in_use || is_asking {
            return;
        }
        let why = RelaunchWhy::NessaDidNotStartIt;
        let is_told = side
            .outbox
            .as_ref()
            .is_some_and(|(_, outbox)| outbox.send(ToNessa::Relaunch { why, showing }).is_ok());
        if is_told {
            side.wants_nessa_to_start_it = false;
            tracing::info!(
                target: "nessa.launch",
                ?why,
                showing,
                "Nessa Panel asked Nessa to start it again"
            );
        }
    }

    fn state(&self, generation: u64, state: NessaState) -> Applied {
        let mut side = self.side();
        if !side
            .outbox
            .as_ref()
            .is_some_and(|(current, _)| *current == generation)
        {
            return Applied::default();
        }
        side.replica.state(state)
    }

    fn current(&self, generation: u64) -> bool {
        self.side()
            .outbox
            .as_ref()
            .is_some_and(|(current, _)| *current == generation)
    }

    fn disconnected(&self, generation: u64) -> Option<Applied> {
        let mut side = self.side();
        if !side
            .outbox
            .as_ref()
            .is_some_and(|(current, _)| *current == generation)
        {
            return None;
        }
        side.outbox = None;
        side.wants_nessa_to_start_it = false;
        Some(side.replica.disconnected())
    }

    fn install_lost(&self) -> bool {
        self.side().replica.install_lost()
    }

    fn received(&self, generation: u64, message: ToPanel) {
        let _turn = self.publication();
        if !self.current(generation) {
            return;
        }
        match message {
            ToPanel::State { state } => {
                let applied = self.state(generation, state);
                if applied.install_lost {
                    self.host.update_failed(INSTALL_ENDED_UNLINKED);
                }
                self.host.applied(applied);
            }
            ToPanel::Ask { id, ask } => self.host.asked(generation, id, ask),
            ToPanel::Leave { why } if self.stays_after_all(why) => {
                tracing::info!(
                    target: "nessa.launch",
                    ?why,
                    "Nessa Panel is in use again, and stays for now"
                );
                self.start_again_when_free();
            }
            ToPanel::Leave { why } => {
                tracing::info!(
                    target: "nessa.launch",
                    ?why,
                    "Nessa starts Nessa Panel again, and this one leaves"
                );
                self.side().person_waits_on = None;
                self.host.leave();
            }
            ToPanel::UpdateProgress { progress } => self.host.progress(progress),
            ToPanel::UpdateFailed { reason } => {
                self.side().replica.install_failed();
                self.host.update_failed(&reason);
            }
        }
    }

    async fn listen(
        self: Arc<Self>,
        own: Build,
        gateway_home: Option<Arc<str>>,
    ) -> std::io::Result<()> {
        let mut listener = self.ports.network.listen().await?;
        let token = socket::new_token()?;
        let link = LinkFile {
            port: listener.port(),
            token: token.clone(),
        };
        self.ports.files.publish(&link)?;
        *self
            .published
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(link);
        let mut pause = FIRST_PAUSE;
        loop {
            let stream = match listener.accept().await {
                Ok(stream) => {
                    pause = FIRST_PAUSE;
                    stream
                }
                Err(error) => {
                    if pause == FIRST_PAUSE {
                        host_log::warn(format!(
                            "Nessa Panel could not take a connection and keeps trying: {error}"
                        ));
                    }
                    nessa_timer::clock::sleep(pause).await;
                    pause = (pause * 2).min(LONGEST_PAUSE);
                    continue;
                }
            };
            let shared = self.clone();
            let token = token.clone();
            let gateway_home = gateway_home.clone();
            tauri::async_runtime::spawn(async move {
                shared
                    .serve(stream, &token, own, gateway_home.as_deref())
                    .await
            });
        }
    }

    async fn serve(
        self: Arc<Self>,
        stream: LinkStream,
        token: &str,
        own: Build,
        gateway_home: Option<&str>,
    ) {
        let mut reader = stream.reader;
        let mut writer = stream.writer;
        let Ok(hello) = socket::expect_line::<_, Hello>(&mut reader, HELLO_WAIT).await else {
            return;
        };
        let Ok(nonce) = socket::new_token() else {
            return;
        };
        let challenge = Challenge {
            proof: proof(token, Role::Panel, &hello.nonce),
            nonce: nonce.clone(),
        };
        if socket::write_line(&mut writer, &challenge).await.is_err() {
            return;
        }
        let Ok(offered) = socket::expect_line::<_, Proof>(&mut reader, HELLO_WAIT).await else {
            return;
        };
        if !proven(token, Role::Nessa, &nonce, &offered.proof) {
            return;
        }
        let greeting = greet(own, gateway_home, &hello);
        let welcome = match greeting {
            Greeting::Accept => Welcome::Accepted,
            Greeting::Leave(why) => Welcome::Leaving {
                why,
                showing: self.host.is_showing(),
            },
            Greeting::OtherVersion => Welcome::OtherVersion,
        };
        if socket::write_line(&mut writer, &welcome).await.is_err() {
            return;
        }
        if let Greeting::Leave(why) = greeting {
            tracing::info!(
                target: "nessa.launch",
                nessa = %hello.nessa.version,
                process = hello.nessa.process,
                ?why,
                "Nessa Panel leaves"
            );
            self.host.leave();
            return;
        }
        if greeting == Greeting::OtherVersion {
            tracing::warn!(
                target: "nessa.launch",
                nessa = %hello.nessa.version,
                "Nessa is another build than Nessa Panel; not linking"
            );
            return;
        }

        let (outbox, mut inbox) = mpsc::unbounded_channel::<ToNessa>();
        let generation = {
            let _turn = self.publication();
            let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
            let applied = self.connected(generation, outbox, hello.nessa.session);
            self.side().wants_nessa_to_start_it =
                hello.panel == own && self.host.started_by().is_other_than(hello.nessa.process);
            if applied.install_lost {
                self.host.update_failed(NESSA_RESTARTED);
            }
            generation
        };
        tauri::async_runtime::spawn(async move {
            while let Some(message) = inbox.recv().await {
                if socket::write_line(&mut writer, &message).await.is_err() {
                    break;
                }
            }
        });
        self.start_again_when_free();
        while let Ok(Some(message)) = socket::read_line::<_, ToPanel>(&mut reader).await {
            self.received(generation, message);
        }
        if self.person_waited_on(generation) {
            tracing::warn!(target: "nessa.launch", "Nessa went away before starting Nessa Panel again");
            self.host.start_itself_again();
        }
        {
            let _turn = self.publication();
            let Some(applied) = self.disconnected(generation) else {
                return;
            };
            self.host.applied(applied);
        }
        let shared = Arc::downgrade(&self);
        drop(self);
        tauri::async_runtime::spawn(async move {
            nessa_timer::clock::sleep(INSTALL_GRACE).await;
            if let Some(shared) = shared.upgrade() {
                let _turn = shared.publication();
                if shared.generation.load(Ordering::SeqCst) == generation && shared.install_lost() {
                    shared.host.update_failed(NESSA_CLOSED);
                }
            }
        });
    }
}
