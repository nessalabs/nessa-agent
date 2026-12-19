use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use tauri::{AppHandle, Manager};
use tokio::io::BufReader;
use tokio::net::TcpStream;
use tokio::sync::mpsc;

use crate::app_link::infrastructure::socket;
use crate::app_link::{
    greet, AppLauncher, Applied, Build, Hello, LinkFile, NessaState, Replica, Role, ToNessa,
    ToPanel, Welcome,
};
use crate::host::GatewayStartup;
use crate::host_log;
use crate::updater::Release;

const HELLO_WAIT: Duration = Duration::from_secs(5);
const NESSA_RESTARTED: &str = "Nessa restarted before the update was installed. Try again.";
const NESSA_CLOSED: &str =
    "Nessa closed before the update was installed. Open Nessa and try again.";

const INSTALL_GRACE: Duration = Duration::from_secs(30);

type Outbox = mpsc::UnboundedSender<ToNessa>;

#[derive(Default)]
struct Side {
    outbox: Option<(u64, Outbox)>,
    replica: Replica,
}

pub struct PanelLink {
    launcher: Arc<dyn AppLauncher>,
    side: Mutex<Side>,
    generation: AtomicU64,
    link_file: Mutex<Option<(PathBuf, LinkFile)>>,
}

impl PanelLink {
    pub fn new(launcher: Arc<dyn AppLauncher>) -> Self {
        Self {
            launcher,
            side: Mutex::new(Side::default()),
            generation: AtomicU64::new(0),
            link_file: Mutex::new(None),
        }
    }

    fn side(&self) -> MutexGuard<'_, Side> {
        self.side
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn tell(&self, message: ToNessa) -> bool {
        self.side()
            .outbox
            .as_ref()
            .is_some_and(|(_, outbox)| outbox.send(message).is_ok())
    }

    pub fn tell_on(&self, generation: u64, message: ToNessa) -> bool {
        self.side()
            .outbox
            .as_ref()
            .filter(|(current, _)| *current == generation)
            .is_some_and(|(_, outbox)| outbox.send(message).is_ok())
    }

    pub fn above_setup(&self) -> bool {
        self.side().replica.above_setup()
    }

    pub fn update(&self) -> Option<Release> {
        self.side().replica.update()
    }

    pub fn gateway(&self) -> GatewayStartup {
        self.side().replica.gateway()
    }

    pub fn install(&self) -> bool {
        let mut side = self.side();
        let asked = side
            .outbox
            .as_ref()
            .is_some_and(|(_, outbox)| outbox.send(ToNessa::InstallUpdate).is_ok());
        if asked {
            side.replica.install_asked();
        }
        asked
    }

    pub(super) fn install_failed(&self) {
        self.side().replica.install_failed();
    }

    pub fn open_nessa(&self) {
        if self.tell(ToNessa::OpenWindow) {
            return;
        }
        self.launch_nessa();
    }

    pub fn launch_nessa(&self) {
        if let Err(error) = self.launcher.launch(Role::Nessa) {
            host_log::warn(format!("could not open Nessa: {error}"));
        }
    }

    pub fn forget_link_file(&self) {
        let link_file = self
            .link_file
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some((path, ours)) = link_file {
            if socket::read_link_file(&path).is_ok_and(|current| current == ours) {
                let _ = std::fs::remove_file(path);
            }
        }
    }

    fn published(&self, path: PathBuf, link: LinkFile) {
        *self
            .link_file
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some((path, link));
    }

    fn connected(&self, generation: u64, outbox: Outbox, session: u64) -> Applied {
        let mut side = self.side();
        side.outbox = Some((generation, outbox));
        side.replica.connected(session)
    }

    pub(super) fn state(&self, generation: u64, state: NessaState) -> Applied {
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
        Some(side.replica.disconnected())
    }

    fn install_lost(&self) -> bool {
        self.side().replica.install_lost()
    }
}

pub fn listen(app: &AppHandle, link_file: Option<PathBuf>, own: Option<Build>, version: String) {
    let (Some(link_file), Some(own)) = (link_file, own) else {
        host_log::warn("Nessa Panel cannot listen for Nessa: no link folder or executable");
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let listener = match socket::bind_loopback().await {
            Ok(listener) => listener,
            Err(error) => {
                host_log::warn(format!("Nessa Panel cannot listen for Nessa: {error}"));
                return;
            }
        };
        let token = match socket::new_token() {
            Ok(token) => token,
            Err(error) => {
                host_log::warn(format!("Nessa Panel has no token for Nessa: {error}"));
                return;
            }
        };
        let port = match listener.local_addr() {
            Ok(address) => address.port(),
            Err(error) => {
                host_log::warn(format!("Nessa Panel has no port for Nessa: {error}"));
                return;
            }
        };
        let link = LinkFile {
            port,
            token: token.clone(),
        };
        if let Err(error) = socket::write_link_file(&link_file, &link) {
            host_log::warn(format!("Nessa Panel could not publish its link: {error}"));
            return;
        }
        if let Some(panel_link) = app.try_state::<PanelLink>() {
            panel_link.published(link_file, link);
        }
        while let Ok((stream, _)) = listener.accept().await {
            let app = app.clone();
            let token = token.clone();
            let version = version.clone();
            tauri::async_runtime::spawn(
                async move { serve(app, stream, token, own, version).await },
            );
        }
    });
}

async fn serve(app: AppHandle, stream: TcpStream, token: String, own: Build, version: String) {
    let (reader, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader);
    let Ok(Ok(Some(hello))) =
        nessa_timer::clock::timeout(HELLO_WAIT, socket::read_line::<_, Hello>(&mut reader)).await
    else {
        return;
    };
    let Some(welcome) = greet(&token, own, &version, &hello) else {
        return;
    };
    if socket::write_line(&mut writer, &welcome).await.is_err() {
        return;
    }
    if welcome == Welcome::Leaving {
        tracing::info!(
            target: "nessa.launch",
            "Nessa Panel is not the build Nessa holds and leaves"
        );
        app.exit(0);
        return;
    }
    if welcome == Welcome::OtherVersion {
        tracing::warn!(
            target: "nessa.launch",
            "Nessa is another version than Nessa Panel; not linking"
        );
        return;
    }

    let Some(link) = app.try_state::<PanelLink>() else {
        return;
    };
    let generation = link.generation.fetch_add(1, Ordering::SeqCst) + 1;
    let (outbox, mut inbox) = mpsc::unbounded_channel::<ToNessa>();
    let applied = link.connected(generation, outbox, hello.nessa.session);
    if applied.install_lost {
        super::update_failed(&app, NESSA_RESTARTED);
    }
    tauri::async_runtime::spawn(async move {
        while let Some(message) = inbox.recv().await {
            if socket::write_line(&mut writer, &message).await.is_err() {
                break;
            }
        }
    });
    while let Ok(Some(message)) = socket::read_line::<_, ToPanel>(&mut reader).await {
        if link.current(generation) {
            super::handle_to_panel(&app, &link, generation, message);
        }
    }
    let Some(applied) = link.disconnected(generation) else {
        return;
    };
    super::apply(&app, applied);
    tauri::async_runtime::spawn(async move {
        nessa_timer::clock::sleep(INSTALL_GRACE).await;
        if let Some(link) = app.try_state::<PanelLink>() {
            if link.generation.load(Ordering::SeqCst) == generation && link.install_lost() {
                super::update_failed(&app, NESSA_CLOSED);
            }
        }
    });
}
