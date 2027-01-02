use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::BufReader;
use tokio::sync::mpsc;

use super::nessa_side::{NessaHost, NessaLink, Reach, Replacing};
use super::panel_side::{PanelHost, PanelLink};
use crate::app_link::infrastructure::socket::{read_line, write_line};
use crate::app_link::{
    proof, proven, AppLauncher, Applied, Build, Challenge, EndingTeller, Hello, How, Launch,
    LaunchedApp, LinkFile, LinkFiles, LinkListener, LinkNetwork, LinkPorts, LinkStream, NessaState,
    PanelAnswer, PanelAsk, Peer, Proof, RelaunchWhy, Role, StartedBy, ToNessa, ToPanel, TrayRect,
    Welcome,
};
use crate::updater::Downloaded;

const PORT: u16 = 41;
const WAIT: Duration = Duration::from_secs(3);

const ON_DISK: Build = Build {
    length: 10,
    modified_seconds: 20,
    modified_nanos: 0,
};

const REPLACED: Build = Build {
    length: 11,
    modified_seconds: 21,
    modified_nanos: 0,
};

#[derive(Default)]
struct Files {
    link: Mutex<Option<LinkFile>>,
    no_folder: AtomicBool,
    before_update: AtomicBool,
}

impl LinkFiles for Files {
    fn has_folder(&self) -> bool {
        !self.no_folder.load(Ordering::SeqCst)
    }

    fn read(&self) -> io::Result<LinkFile> {
        self.link
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    }

    fn publish(&self, link: &LinkFile) -> io::Result<()> {
        *self.link.lock().unwrap() = Some(link.clone());
        Ok(())
    }

    fn withdraw(&self, ours: &LinkFile) {
        let mut link = self.link.lock().unwrap();
        if link.as_ref() == Some(ours) {
            *link = None;
        }
    }

    fn build_of(&self, _executable: &Path) -> io::Result<Build> {
        Ok(if self.before_update.load(Ordering::SeqCst) {
            REPLACED
        } else {
            ON_DISK
        })
    }
}

#[derive(Default)]
struct Network {
    listener: Mutex<Option<mpsc::UnboundedSender<LinkStream>>>,
    dials: AtomicU32,
    refuses: Arc<AtomicU32>,
}

fn pair() -> (LinkStream, LinkStream) {
    let (near_reader, far_writer) = tokio::io::duplex(64 * 1024);
    let (far_reader, near_writer) = tokio::io::duplex(64 * 1024);
    (
        LinkStream {
            reader: Box::new(BufReader::new(near_reader)),
            writer: Box::new(near_writer),
        },
        LinkStream {
            reader: Box::new(BufReader::new(far_reader)),
            writer: Box::new(far_writer),
        },
    )
}

impl LinkNetwork for Network {
    fn dial(&self, port: u16) -> crate::app_link::Pending<'_, LinkStream> {
        self.dials.fetch_add(1, Ordering::SeqCst);
        let listener = self.listener.lock().unwrap().clone();
        Box::pin(async move {
            let refused = || io::Error::from(io::ErrorKind::ConnectionRefused);
            let listener = listener.filter(|_| port == PORT).ok_or_else(refused)?;
            let (near, far) = pair();
            listener.send(far).map_err(|_| refused())?;
            Ok(near)
        })
    }

    fn listen(&self) -> crate::app_link::Pending<'_, Box<dyn LinkListener>> {
        let (sender, receiver) = mpsc::unbounded_channel();
        *self.listener.lock().unwrap() = Some(sender);
        let listener = Listener {
            streams: receiver,
            refuses: self.refuses.clone(),
        };
        Box::pin(async move { Ok(Box::new(listener) as Box<dyn LinkListener>) })
    }
}

struct Listener {
    streams: mpsc::UnboundedReceiver<LinkStream>,
    refuses: Arc<AtomicU32>,
}

impl LinkListener for Listener {
    fn port(&self) -> u16 {
        PORT
    }

    fn accept(&mut self) -> crate::app_link::Pending<'_, LinkStream> {
        Box::pin(async move {
            #[allow(deprecated, reason = "Rust 1.89 MSRV; try_update requires Rust 1.95")]
            let refused = self
                .refuses
                .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
                    left.checked_sub(1)
                })
                .is_ok();
            if refused {
                return Err(io::Error::other("too many open files"));
            }
            match self.streams.recv().await {
                Some(stream) => Ok(stream),
                None => std::future::pending().await,
            }
        })
    }
}

type LaunchHook = Box<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct Launcher {
    launches: AtomicU32,
    last: Mutex<Option<Launch>>,
    ends_at_once: Mutex<Option<How>>,
    running: Mutex<Vec<EndingTeller>>,
    on_launch: Mutex<Option<LaunchHook>>,
}

impl Launcher {
    fn launches(&self) -> u32 {
        self.launches.load(Ordering::SeqCst)
    }

    fn end(&self, how: How) {
        for running in self.running.lock().unwrap().drain(..) {
            running.ended(how);
        }
    }
}

impl AppLauncher for Launcher {
    fn executable(&self, _to: Role) -> Option<PathBuf> {
        Some(PathBuf::from("/Nessa Panel"))
    }

    fn launch(&self, _to: Role, launch: Launch) -> io::Result<LaunchedApp> {
        self.launches.fetch_add(1, Ordering::SeqCst);
        *self.last.lock().unwrap() = Some(launch);
        if let Some(hook) = self.on_launch.lock().unwrap().as_ref() {
            hook();
        }
        let (teller, launched) = LaunchedApp::followed();
        match *self.ends_at_once.lock().unwrap() {
            Some(how) => teller.ended(how),
            None => self.running.lock().unwrap().push(teller),
        }
        Ok(launched)
    }
}

struct Nessa {
    state: Mutex<NessaState>,
    received: Mutex<Vec<ToNessa>>,
}

impl NessaHost for Nessa {
    fn state(&self) -> NessaState {
        self.state.lock().unwrap().clone()
    }

    fn received(&self, message: ToNessa) {
        self.received.lock().unwrap().push(message);
    }
}

#[derive(Default)]
struct Panel {
    applied: Mutex<Vec<Applied>>,
    asked: Mutex<Vec<(u64, u64, PanelAsk)>>,
    failed: Mutex<Vec<String>>,
    left: AtomicBool,
    restarted: AtomicBool,
    showing: AtomicBool,
    started_by: AtomicU32,
    asking: AtomicBool,
    asks_once: AtomicBool,
    shows: AtomicU32,
}

impl PanelHost for Panel {
    fn applied(&self, applied: Applied) {
        self.applied.lock().unwrap().push(applied);
    }

    fn asked(&self, generation: u64, id: u64, ask: PanelAsk) {
        if ask == PanelAsk::Show {
            self.shows.fetch_add(1, Ordering::SeqCst);
        }
        self.asked.lock().unwrap().push((generation, id, ask));
    }

    fn progress(&self, _progress: Downloaded) {}

    fn update_failed(&self, reason: &str) {
        self.failed.lock().unwrap().push(reason.to_owned());
    }

    fn leave(&self) {
        self.left.store(true, Ordering::SeqCst);
    }

    fn start_itself_again(&self) {
        self.restarted.store(true, Ordering::SeqCst);
    }

    fn is_showing(&self) -> bool {
        self.showing.load(Ordering::SeqCst)
    }

    fn is_asking(&self) -> bool {
        self.asks_once.swap(false, Ordering::SeqCst) || self.asking.load(Ordering::SeqCst)
    }

    fn started_by(&self) -> StartedBy {
        match self.started_by.load(Ordering::SeqCst) {
            0 => StartedBy::Anyone,
            process => StartedBy::Process(process),
        }
    }
}

const REOPEN: ToNessa = ToNessa::Relaunch {
    why: RelaunchWhy::PersonAsked,
    showing: false,
};
const NESSA: u32 = 5;
const HOME: &str = "main";

struct World {
    files: Arc<Files>,
    network: Arc<Network>,
    launcher: Arc<Launcher>,
}

impl World {
    fn new() -> Self {
        Self {
            files: Arc::new(Files::default()),
            network: Arc::new(Network::default()),
            launcher: Arc::new(Launcher::default()),
        }
    }

    fn ports(&self) -> LinkPorts {
        LinkPorts {
            launcher: self.launcher.clone(),
            files: self.files.clone(),
            network: self.network.clone(),
        }
    }

    fn nessa(&self, version: &str, setups_recorded: u64) -> (NessaLink, Arc<Nessa>) {
        let host = Arc::new(Nessa {
            state: Mutex::new(NessaState {
                setups_recorded,
                ..NessaState::unconnected()
            }),
            received: Mutex::new(Vec::new()),
        });
        let link = NessaLink::new(
            self.ports(),
            host.clone(),
            Peer {
                version: version.to_owned(),
                gateway_home: Some(HOME.to_owned()),
                session: 1,
                process: NESSA,
            },
        );
        (link, host)
    }

    fn panel(&self, own: Build) -> (Arc<PanelLink>, Arc<Panel>) {
        self.panel_of(own, HOME)
    }

    fn panel_of(&self, own: Build, home: &str) -> (Arc<PanelLink>, Arc<Panel>) {
        let host = Arc::new(Panel::default());
        let link = Arc::new(PanelLink::new(self.ports(), host.clone()));
        link.listen(Some(own), Some(home.into()));
        (link, host)
    }

    async fn listening(&self) {
        eventually(|| self.files.read().is_ok()).await;
    }

    fn listen_raw(&self) -> mpsc::UnboundedReceiver<LinkStream> {
        let (sender, receiver) = mpsc::unbounded_channel();
        *self.network.listener.lock().unwrap() = Some(sender);
        self.files
            .publish(&LinkFile {
                port: PORT,
                token: "raw".to_owned(),
            })
            .unwrap();
        receiver
    }
}

async fn eventually(condition: impl Fn() -> bool) {
    nessa_timer::clock::timeout(WAIT, async {
        while !condition() {
            nessa_timer::clock::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the condition did not come true in time");
}

fn answer_tray_asks(panel: Arc<PanelLink>, host: Arc<Panel>) {
    tauri::async_runtime::spawn(async move {
        let mut answered = 0;
        loop {
            let asked: Vec<_> = host.asked.lock().unwrap().drain(..).collect();
            for (generation, id, _) in asked {
                answered += 1;
                panel.tell_on(
                    generation,
                    ToNessa::Answer {
                        id,
                        answer: PanelAnswer::TrayRect {
                            rect: Some(TrayRect {
                                x: answered as f64,
                                y: 0.0,
                                width: 1.0,
                                height: 1.0,
                            }),
                        },
                    },
                );
            }
            nessa_timer::clock::sleep(Duration::from_millis(10)).await;
        }
    });
}

type Launched = Arc<Mutex<Vec<(Arc<PanelLink>, Arc<Panel>)>>>;

fn launch_answering_panels(world: &Arc<World>) -> Launched {
    let launched = Launched::default();
    let world_for_hook = Arc::downgrade(world);
    let kept = launched.clone();
    *world.launcher.on_launch.lock().unwrap() = Some(Box::new(move || {
        if let Some(world) = world_for_hook.upgrade() {
            let (panel, host) = world.panel(ON_DISK);
            answer_tray_asks(panel.clone(), host.clone());
            kept.lock().unwrap().push((panel, host));
        }
    }));
    launched
}

#[tokio::test]
async fn a_running_panel_links_receives_state_first_and_answers() {
    let world = World::new();
    let (panel, panel_host) = world.panel(ON_DISK);
    world.listening().await;
    answer_tray_asks(panel.clone(), panel_host.clone());
    let (nessa, _) = world.nessa("1.0.0", 3);

    let answer = nessa
        .ask(Reach::IfRunning, PanelAsk::TrayRect, WAIT)
        .await
        .unwrap();

    assert!(matches!(answer, PanelAnswer::TrayRect { rect: Some(_) }));
    assert_eq!(world.launcher.launches.load(Ordering::SeqCst), 0);
    let applied = panel_host.applied.lock().unwrap().clone();
    assert!(applied.first().is_some_and(|first| first.recorded));
}

#[tokio::test]
async fn if_running_never_launches_a_panel_that_is_not_there() {
    let world = World::new();
    let (nessa, _) = world.nessa("1.0.0", 0);

    let outcome = nessa.ask(Reach::IfRunning, PanelAsk::TrayRect, WAIT).await;

    assert!(outcome.is_err());
    assert_eq!(world.launcher.launches.load(Ordering::SeqCst), 0);
    assert_eq!(world.network.dials.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn start_launches_the_panel_and_retries_until_it_listens() {
    let world = Arc::new(World::new());
    let _launched = launch_answering_panels(&world);
    let (nessa, _) = world.nessa("1.0.0", 0);

    let answer = nessa.ask(Reach::Start, PanelAsk::TrayRect, WAIT).await;

    assert!(answer.is_ok(), "{answer:?}");
    assert_eq!(world.launcher.launches.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn a_panel_that_is_slow_to_start_is_launched_once() {
    let world = Arc::new(World::new());
    let (nessa, _) = world.nessa("1.0.0", 0);

    let first = nessa.ask(Reach::Start, PanelAsk::TrayRect, WAIT).await;
    let second = nessa.ask(Reach::Start, PanelAsk::TrayRect, WAIT).await;

    assert_eq!(first, Err("Nessa Panel did not start".to_owned()));
    assert_eq!(second, first);
    assert_eq!(world.launcher.launches.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn a_launched_panel_that_ended_is_launched_again() {
    let world = Arc::new(World::new());
    *world.launcher.ends_at_once.lock().unwrap() = Some(How::Code(0));
    let (nessa, _) = world.nessa("1.0.0", 0);

    let outcome = nessa.ask(Reach::Start, PanelAsk::TrayRect, WAIT).await;

    assert!(outcome.is_err());
    assert_eq!(world.launcher.launches.load(Ordering::SeqCst), 6);
}

#[tokio::test]
async fn spec_panelapp_015_a_crashed_panel_is_started_again_and_links() {
    let world = Arc::new(World::new());
    let (nessa, _) = world.nessa("1.0.0", 0);
    nessa.ensure();
    eventually(|| world.launcher.launches() == 1).await;
    let _launched = launch_answering_panels(&world);

    world.launcher.end(How::Signal(6));

    eventually(|| world.launcher.launches() == 2).await;
    assert_eq!(
        *world.launcher.last.lock().unwrap(),
        Some(Launch::AfterACrash)
    );
    let answer = nessa.ask(Reach::IfRunning, PanelAsk::TrayRect, WAIT).await;
    assert!(answer.is_ok(), "{answer:?}");
}

#[tokio::test(start_paused = true)]
async fn spec_panelapp_015_a_panel_that_was_quit_stays_away() {
    let world = Arc::new(World::new());
    let (nessa, _) = world.nessa("1.0.0", 0);

    for (how, launches) in [(How::Code(0), 1), (How::Signal(15), 2), (How::Signal(9), 3)] {
        let _ = nessa.ask(Reach::Start, PanelAsk::TrayRect, WAIT).await;
        world.launcher.end(how);
        nessa_timer::clock::sleep(Duration::from_secs(120)).await;
        assert_eq!(world.launcher.launches(), launches);
    }
}

#[tokio::test(start_paused = true)]
async fn spec_panelapp_015_a_panel_quit_while_a_restart_waits_stays_away() {
    let world = Arc::new(World::new());
    let (nessa, _) = world.nessa("1.0.0", 0);
    let ask = || nessa.ask(Reach::Start, PanelAsk::TrayRect, WAIT);
    *world.launcher.ends_at_once.lock().unwrap() = Some(How::Signal(6));
    let _ = ask().await;

    *world.launcher.ends_at_once.lock().unwrap() = None;
    let _ = ask().await;
    world.launcher.end(How::Code(0));
    nessa_timer::clock::sleep(Duration::from_secs(120)).await;

    assert_eq!(world.launcher.launches(), 2);
}

#[tokio::test]
async fn spec_panelapp_015_a_panel_that_linked_and_left_while_a_restart_waits_stays_away() {
    let world = Arc::new(World::new());
    let (nessa, _) = world.nessa("1.0.0", 0);
    nessa.ensure();
    eventually(|| world.launcher.launches() == 1).await;
    world.launcher.end(How::Signal(6));
    nessa_timer::clock::sleep(Duration::from_millis(300)).await;

    let mut accepted = world.listen_raw();
    let opened_by_the_person = async {
        let mut panel = accepted.recv().await.unwrap();
        act_as_panel(&mut panel).await;
        let told = read_line::<_, ToPanel>(&mut panel.reader).await;
        told.unwrap().expect("the panel is told Nessa's state");
    };
    let (asked, ()) = tokio::join!(
        nessa.ask(Reach::IfRunning, PanelAsk::TrayRect, WAIT),
        opened_by_the_person
    );
    assert!(asked.is_err(), "it was quit before it answered");
    drop(accepted);
    nessa_timer::clock::sleep(Duration::from_millis(1500)).await;

    assert_eq!(world.launcher.launches(), 1);
}

#[tokio::test(start_paused = true)]
async fn spec_panelapp_015_a_panel_replaced_on_disk_is_not_started_after_a_crash() {
    let world = Arc::new(World::new());
    let (nessa, _) = world.nessa("1.0.0", 0);
    let _ = nessa.ask(Reach::Start, PanelAsk::TrayRect, WAIT).await;

    world.files.before_update.store(true, Ordering::SeqCst);
    world.launcher.end(How::Signal(6));
    nessa_timer::clock::sleep(Duration::from_secs(120)).await;

    assert_eq!(world.launcher.launches(), 1);
}

#[tokio::test(start_paused = true)]
async fn spec_panelapp_015_a_panel_that_always_crashes_is_started_three_more_times() {
    let world = Arc::new(World::new());
    *world.launcher.ends_at_once.lock().unwrap() = Some(How::Signal(11));
    let (nessa, _) = world.nessa("1.0.0", 0);

    let asked = nessa.ask(Reach::Start, PanelAsk::TrayRect, WAIT).await;
    nessa_timer::clock::sleep(Duration::from_secs(600)).await;

    assert_eq!(
        asked,
        Err("Nessa Panel crashed while it started".to_owned())
    );
    assert_eq!(world.launcher.launches(), 4);
}

#[tokio::test]
async fn spec_panelapp_016_a_panel_that_could_not_take_a_connection_takes_the_next() {
    let world = World::new();
    world.network.refuses.store(3, Ordering::SeqCst);
    let (panel, panel_host) = world.panel(ON_DISK);
    world.listening().await;
    answer_tray_asks(panel.clone(), panel_host.clone());
    let (nessa, _) = world.nessa("1.0.0", 0);

    let answer = nessa.ask(Reach::IfRunning, PanelAsk::TrayRect, WAIT).await;

    assert!(answer.is_ok(), "{answer:?}");
}

#[tokio::test]
async fn a_panel_replaced_on_disk_leaves_and_the_new_build_links() {
    let world = Arc::new(World::new());
    let (_old, old_host) = world.panel(REPLACED);
    world.listening().await;
    let _launched = launch_answering_panels(&world);
    let (nessa, _) = world.nessa("1.0.0", 0);

    let answer = nessa.ask(Reach::Start, PanelAsk::TrayRect, WAIT).await;

    assert!(answer.is_ok(), "{answer:?}");
    assert!(old_host.left.load(Ordering::SeqCst));
    assert_eq!(world.launcher.launches.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn spec_panelapp_012_a_replaced_panel_that_was_showing_is_shown_again() {
    let world = Arc::new(World::new());
    let mut accepted = world.listen_raw();
    let (nessa, _) = world.nessa("1.0.0", 0);
    nessa.watch();
    let mut stream = accepted.recv().await.unwrap();
    act_as_panel(&mut stream).await;
    let launched = launch_answering_panels(&world);

    let showing = ToNessa::Relaunch {
        why: RelaunchWhy::NessaDidNotStartIt,
        showing: true,
    };
    write_line(&mut stream.writer, &showing).await.unwrap();
    let _: ToPanel = read_line(&mut stream.reader).await.unwrap().unwrap();
    let told: ToPanel = read_line(&mut stream.reader).await.unwrap().unwrap();
    assert!(matches!(told, ToPanel::Leave { .. }));
    drop(accepted);
    drop(stream);

    eventually(|| world.launcher.launches.load(Ordering::SeqCst) == 1).await;
    let shown = launched.lock().unwrap()[0].1.clone();
    eventually(|| shown.shows.load(Ordering::SeqCst) == 1).await;
}

#[tokio::test]
async fn spec_panelapp_012_a_panel_in_use_stays_linked_until_it_is_free() {
    let world = World::new();
    let (panel, host) = world.panel(ON_DISK);
    host.started_by.store(1, Ordering::SeqCst);
    host.asking.store(true, Ordering::SeqCst);
    panel.use_changed(true);
    world.listening().await;
    answer_tray_asks(panel.clone(), host.clone());
    let (nessa, _) = world.nessa("1.0.0", 0);

    let answer = nessa.ask(Reach::IfRunning, PanelAsk::TrayRect, WAIT).await;
    assert!(answer.is_ok(), "{answer:?}");
    panel.use_changed(false);
    nessa_timer::clock::sleep(Duration::from_millis(50)).await;
    assert!(!host.left.load(Ordering::SeqCst), "keys are still held");

    host.asking.store(false, Ordering::SeqCst);
    panel.start_again_when_free();
    eventually(|| host.left.load(Ordering::SeqCst)).await;
}

#[tokio::test]
async fn spec_panelapp_012_an_older_link_does_not_replace_the_panel_on_a_newer_one() {
    let world = World::new();
    let mut accepted = world.listen_raw();
    let (nessa, _) = world.nessa("1.0.0", 0);
    nessa.watch();
    let mut older = accepted.recv().await.unwrap();
    act_as_panel(&mut older).await;
    let LinkStream { reader, mut writer } = older;
    drop(reader);
    let mut newer = nessa_timer::clock::timeout(WAIT, async {
        loop {
            nessa.publish();
            nessa_timer::clock::sleep(Duration::from_millis(10)).await;
            if let Ok(stream) = accepted.try_recv() {
                return stream;
            }
        }
    })
    .await
    .unwrap();
    act_as_panel(&mut newer).await;
    let _: ToPanel = read_line(&mut newer.reader).await.unwrap().unwrap();

    write_line(&mut writer, &REOPEN).await.unwrap();
    nessa_timer::clock::sleep(Duration::from_millis(100)).await;
    nessa.publish();
    let told: ToPanel = read_line(&mut newer.reader).await.unwrap().unwrap();
    assert!(matches!(told, ToPanel::State { .. }), "{told:?}");
    drop((newer, writer, accepted));
    nessa_timer::clock::sleep(Duration::from_millis(100)).await;
    assert_eq!(world.launcher.launches.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn spec_panelapp_012_a_replacement_asked_for_while_linking_is_not_forgotten() {
    let world = World::new();
    let mut accepted = world.listen_raw();
    let (nessa, _) = world.nessa("1.0.0", 0);
    nessa.watch();
    let mut stream = accepted.recv().await.unwrap();
    act_as_panel(&mut stream).await;
    write_line(&mut stream.writer, &REOPEN).await.unwrap();
    drop(accepted);
    drop(stream);

    eventually(|| world.launcher.launches.load(Ordering::SeqCst) == 1).await;
}

#[tokio::test]
async fn spec_panelapp_012_a_reopen_nessa_never_answers_is_done_by_the_panel() {
    let world = World::new();
    let (panel, host) = world.panel(ON_DISK);
    world.listening().await;
    let token = world.files.read().unwrap().token;
    let mut nessa = raw_hello(&world, &token, 1).await;
    let _: Welcome = read_line(&mut nessa.reader).await.unwrap().unwrap();
    eventually(|| panel.relaunch()).await;
    assert!(!host.restarted.load(Ordering::SeqCst));

    drop(nessa);
    eventually(|| host.restarted.load(Ordering::SeqCst)).await;
    assert!(!host.left.load(Ordering::SeqCst));
}

#[tokio::test]
async fn spec_panelapp_012_an_older_link_that_ends_leaves_a_reopen_to_nessa() {
    let world = World::new();
    let (panel, host) = world.panel(ON_DISK);
    world.listening().await;
    let token = world.files.read().unwrap().token;
    let mut older = raw_hello(&world, &token, 1).await;
    let _: Welcome = read_line(&mut older.reader).await.unwrap().unwrap();
    eventually(|| panel.tell(ToNessa::Stays)).await;
    let mut newer = raw_hello(&world, &token, 1).await;
    let _: Welcome = read_line(&mut newer.reader).await.unwrap().unwrap();
    nessa_timer::clock::sleep(Duration::from_millis(50)).await;
    assert!(panel.relaunch());
    let asked: ToNessa = read_line(&mut newer.reader).await.unwrap().unwrap();
    assert_eq!(asked, REOPEN);

    drop(older);
    nessa_timer::clock::sleep(Duration::from_millis(50)).await;
    assert!(!host.restarted.load(Ordering::SeqCst));
    drop(newer);
    eventually(|| host.restarted.load(Ordering::SeqCst)).await;
}

#[tokio::test]
async fn spec_panelapp_012_a_panel_free_again_while_it_is_told_to_leave_asks_again() {
    let world = World::new();
    let (panel, host) = world.panel(ON_DISK);
    host.started_by.store(1, Ordering::SeqCst);
    world.listening().await;
    let token = world.files.read().unwrap().token;
    let mut nessa = raw_hello(&world, &token, 1).await;
    let _: Welcome = read_line(&mut nessa.reader).await.unwrap().unwrap();
    let _: ToNessa = read_line(&mut nessa.reader).await.unwrap().unwrap();

    host.asks_once.store(true, Ordering::SeqCst);
    let leave = ToPanel::Leave {
        why: RelaunchWhy::NessaDidNotStartIt,
    };
    write_line(&mut nessa.writer, &leave).await.unwrap();
    let told: ToNessa = read_line(&mut nessa.reader).await.unwrap().unwrap();
    assert_eq!(told, ToNessa::Stays);
    let asked: ToNessa = read_line(&mut nessa.reader).await.unwrap().unwrap();
    assert!(matches!(asked, ToNessa::Relaunch { .. }));
    drop(panel);
}

#[tokio::test]
async fn spec_panelapp_012_a_panel_used_again_before_it_leaves_stays_and_asks_later() {
    let world = World::new();
    let (panel, host) = world.panel(ON_DISK);
    host.started_by.store(1, Ordering::SeqCst);
    world.listening().await;
    let token = world.files.read().unwrap().token;
    let mut nessa = raw_hello(&world, &token, 1).await;
    let _: Welcome = read_line(&mut nessa.reader).await.unwrap().unwrap();
    let leave = ToPanel::Leave {
        why: RelaunchWhy::NessaDidNotStartIt,
    };
    let asked: ToNessa = read_line(&mut nessa.reader).await.unwrap().unwrap();
    assert!(matches!(asked, ToNessa::Relaunch { .. }));

    panel.use_changed(true);
    write_line(&mut nessa.writer, &leave).await.unwrap();
    let told: ToNessa = read_line(&mut nessa.reader).await.unwrap().unwrap();
    assert_eq!(told, ToNessa::Stays);
    assert!(!host.left.load(Ordering::SeqCst));

    panel.use_changed(false);
    let asked: ToNessa = read_line(&mut nessa.reader).await.unwrap().unwrap();
    assert!(matches!(asked, ToNessa::Relaunch { .. }));
    write_line(&mut nessa.writer, &leave).await.unwrap();
    eventually(|| host.left.load(Ordering::SeqCst)).await;
}

#[tokio::test]
async fn spec_panelapp_012_a_panel_stays_when_the_app_on_disk_was_replaced() {
    let world = World::new();
    let (panel, host) = world.panel(ON_DISK);
    host.started_by.store(1, Ordering::SeqCst);
    panel.use_changed(true);
    world.listening().await;
    answer_tray_asks(panel.clone(), host.clone());
    let (nessa, _) = world.nessa("1.0.0", 0);
    let ask = || nessa.ask(Reach::IfRunning, PanelAsk::TrayRect, WAIT);
    assert!(ask().await.is_ok());

    world.files.before_update.store(true, Ordering::SeqCst);
    panel.use_changed(false);

    assert!(ask().await.is_ok());
    assert!(!host.left.load(Ordering::SeqCst));
}

#[test]
fn spec_panelapp_012_a_replacement_that_does_not_start_is_tried_a_few_times_and_still_shows() {
    let mut replacing = Some(Replacing::asked(None, true));
    replacing = Some(Replacing::asked(replacing, false));
    let mut tries = 0;
    while let Some(now) = replacing {
        assert!(now.was_showing);
        tries += 1;
        replacing = now.after_a_failed_try();
    }
    assert_eq!(tries, 3);
}

#[tokio::test]
async fn spec_panelapp_012_a_panel_quit_after_a_replacement_that_did_not_link_stays_quit() {
    let world = World::new();
    let mut accepted = world.listen_raw();
    let (nessa, _) = world.nessa("1.0.0", 0);
    nessa.watch();
    let mut stream = accepted.recv().await.unwrap();
    act_as_panel(&mut stream).await;
    write_line(&mut stream.writer, &REOPEN).await.unwrap();
    drop(stream);

    let mut other = accepted.recv().await.unwrap();
    welcome_as_panel(&mut other, Welcome::OtherVersion).await;
    drop(other);
    world.files.link.lock().unwrap().take();
    nessa_timer::clock::sleep(Duration::from_millis(2_500)).await;

    assert_eq!(world.launcher.launches.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn spec_panelapp_012_a_panel_that_asks_to_reopen_is_started_by_nessa() {
    let world = World::new();
    let mut accepted = world.listen_raw();
    let (nessa, _) = world.nessa("1.0.0", 0);
    nessa.watch();
    let mut stream = accepted.recv().await.unwrap();
    act_as_panel(&mut stream).await;
    let first: ToPanel = read_line(&mut stream.reader).await.unwrap().unwrap();
    assert!(matches!(first, ToPanel::State { .. }));

    write_line(&mut stream.writer, &REOPEN).await.unwrap();
    let told: ToPanel = read_line(&mut stream.reader).await.unwrap().unwrap();
    assert!(matches!(told, ToPanel::Leave { .. }));
    assert_eq!(world.launcher.launches.load(Ordering::SeqCst), 0);
    drop(accepted);
    drop(stream);

    eventually(|| world.launcher.launches.load(Ordering::SeqCst) == 1).await;
}

#[tokio::test]
async fn spec_gwhome_005_a_panel_left_by_a_run_of_another_home_is_replaced() {
    let world = Arc::new(World::new());
    let (_old, old_host) = world.panel_of(ON_DISK, "other");
    world.listening().await;
    let _launched = launch_answering_panels(&world);
    let (nessa, _) = world.nessa("1.0.0", 0);

    let answer = nessa.ask(Reach::Start, PanelAsk::TrayRect, WAIT).await;

    assert!(answer.is_ok(), "{answer:?}");
    assert!(old_host.left.load(Ordering::SeqCst));
    assert_eq!(world.launcher.launches.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_panel_of_the_build_on_disk_is_not_linked_or_relaunched_by_a_nessa_from_before_the_update(
) {
    let world = World::new();
    let (_panel, panel_host) = world.panel(ON_DISK);
    world.listening().await;
    world.files.before_update.store(true, Ordering::SeqCst);
    let (nessa, _) = world.nessa("1.0.0", 0);
    world.files.before_update.store(false, Ordering::SeqCst);

    let outcome = nessa.ask(Reach::Start, PanelAsk::TrayRect, WAIT).await;

    assert!(outcome.is_err_and(|reason| reason.contains("another build")));
    assert_eq!(world.launcher.launches.load(Ordering::SeqCst), 0);
    assert!(!panel_host.left.load(Ordering::SeqCst));
}

#[tokio::test]
async fn a_failed_handshake_is_retried_and_a_dropped_link_fails_its_ask_then_relinks() {
    let world = World::new();
    let mut accepted = world.listen_raw();
    let (nessa, nessa_host) = world.nessa("1.0.0", 0);
    let nessa = Arc::new(nessa);

    let asking = {
        let nessa = nessa.clone();
        tauri::async_runtime::spawn(async move {
            nessa.ask(Reach::Start, PanelAsk::TrayRect, WAIT).await
        })
    };
    drop(accepted.recv().await.unwrap());
    let mut stream = accepted.recv().await.unwrap();
    let hello = act_as_panel(&mut stream).await;
    assert_eq!(hello.panel, ON_DISK);
    let first: ToPanel = read_line(&mut stream.reader).await.unwrap().unwrap();
    assert!(matches!(first, ToPanel::State { .. }));
    let ask: ToPanel = read_line(&mut stream.reader).await.unwrap().unwrap();
    assert!(matches!(ask, ToPanel::Ask { .. }));
    write_line(&mut stream.writer, &ToNessa::OpenWindow)
        .await
        .unwrap();
    eventually(|| nessa_host.received.lock().unwrap().len() == 1).await;
    drop(stream);

    let outcome = asking.await.unwrap();
    assert_eq!(
        outcome,
        Err("Nessa Panel went away before it answered".to_owned())
    );
    assert_eq!(world.launcher.launches.load(Ordering::SeqCst), 1);

    let again = {
        let nessa = nessa.clone();
        tauri::async_runtime::spawn(async move {
            nessa.ask(Reach::IfRunning, PanelAsk::TrayRect, WAIT).await
        })
    };
    let mut stream = accepted.recv().await.unwrap();
    act_as_panel(&mut stream).await;
    let _: ToPanel = read_line(&mut stream.reader).await.unwrap().unwrap();
    let Some(ToPanel::Ask { id, .. }) = read_line(&mut stream.reader).await.unwrap() else {
        panic!("Nessa did not ask again");
    };
    write_line(
        &mut stream.writer,
        &ToNessa::Answer {
            id,
            answer: PanelAnswer::TrayRect { rect: None },
        },
    )
    .await
    .unwrap();
    assert_eq!(
        again.await.unwrap(),
        Ok(PanelAnswer::TrayRect { rect: None })
    );
    assert!(nessa_host
        .received
        .lock()
        .unwrap()
        .iter()
        .all(|message| !matches!(message, ToNessa::Answer { .. })));
}

async fn act_as_panel(stream: &mut LinkStream) -> Hello {
    welcome_as_panel(stream, Welcome::Accepted).await
}

async fn welcome_as_panel(stream: &mut LinkStream, welcome: Welcome) -> Hello {
    let hello: Hello = read_line(&mut stream.reader).await.unwrap().unwrap();
    write_line(
        &mut stream.writer,
        &Challenge {
            proof: proof("raw", Role::Panel, &hello.nonce),
            nonce: "panel-nonce".to_owned(),
        },
    )
    .await
    .unwrap();
    let offered: Proof = read_line(&mut stream.reader).await.unwrap().unwrap();
    assert!(proven("raw", Role::Nessa, "panel-nonce", &offered.proof));
    write_line(&mut stream.writer, &welcome).await.unwrap();
    hello
}

async fn raw_hello(world: &World, token: &str, session: u64) -> LinkStream {
    let mut stream = world.network.dial(PORT).await.unwrap();
    write_line(
        &mut stream.writer,
        &Hello {
            nonce: "nessa-nonce".to_owned(),
            panel: ON_DISK,
            came_with: Some(ON_DISK),
            nessa: Peer {
                version: "1.0.0".to_owned(),
                gateway_home: Some(HOME.to_owned()),
                session,
                process: NESSA,
            },
        },
    )
    .await
    .unwrap();
    let challenge: Challenge = read_line(&mut stream.reader).await.unwrap().unwrap();
    write_line(
        &mut stream.writer,
        &Proof {
            proof: proof(token, Role::Nessa, &challenge.nonce),
        },
    )
    .await
    .unwrap();
    stream
}

#[tokio::test]
async fn the_panel_does_not_answer_a_hello_with_the_wrong_token() {
    let world = World::new();
    let (panel, _) = world.panel(ON_DISK);
    world.listening().await;

    let mut stream = raw_hello(&world, "wrong", 1).await;

    assert_eq!(
        read_line::<_, Welcome>(&mut stream.reader).await.unwrap(),
        None
    );
    assert!(!panel.tell(ToNessa::OpenWindow));
}

#[tokio::test]
async fn an_install_is_reported_lost_when_another_nessa_session_links() {
    let world = World::new();
    let (panel, panel_host) = world.panel(ON_DISK);
    world.listening().await;
    let token = world.files.read().unwrap().token;

    let mut first = raw_hello(&world, &token, 1).await;
    assert_eq!(
        read_line::<_, Welcome>(&mut first.reader).await.unwrap(),
        Some(Welcome::Accepted)
    );
    eventually(|| panel.install("1.2.0".into())).await;
    assert_eq!(
        read_line::<_, ToNessa>(&mut first.reader).await.unwrap(),
        Some(ToNessa::InstallUpdate {
            version: "1.2.0".into()
        })
    );
    drop(first);
    eventually(|| !panel.tell(ToNessa::OpenWindow)).await;

    let mut second = raw_hello(&world, &token, 2).await;
    assert_eq!(
        read_line::<_, Welcome>(&mut second.reader).await.unwrap(),
        Some(Welcome::Accepted)
    );
    eventually(|| !panel_host.failed.lock().unwrap().is_empty()).await;
    assert!(panel_host.failed.lock().unwrap()[0].contains("restarted"));
}

#[tokio::test]
async fn the_panel_withdraws_only_its_own_link_file() {
    let world = World::new();
    let (panel, _) = world.panel(ON_DISK);
    world.listening().await;
    let theirs = LinkFile {
        port: 7,
        token: "theirs".to_owned(),
    };
    world.files.publish(&theirs).unwrap();

    panel.forget_link_file();
    assert_eq!(world.files.read().unwrap(), theirs);

    let (again, _) = world.panel(ON_DISK);
    eventually(|| world.files.read().is_ok_and(|link| link != theirs)).await;
    again.forget_link_file();
    assert!(world.files.read().is_err());
}

#[tokio::test]
async fn without_a_link_folder_nessa_neither_launches_nor_dials() {
    let world = World::new();
    world.files.no_folder.store(true, Ordering::SeqCst);
    let (nessa, _) = world.nessa("1.0.0", 0);

    let outcome = nessa.ask(Reach::Start, PanelAsk::TrayRect, WAIT).await;

    assert!(outcome.is_err_and(|reason| reason.contains("no folder")));
    assert_eq!(world.launcher.launches.load(Ordering::SeqCst), 0);
    assert_eq!(world.network.dials.load(Ordering::SeqCst), 0);
}

async fn accepted(world: &World, token: &str, session: u64) -> LinkStream {
    let mut stream = raw_hello(world, token, session).await;
    assert_eq!(
        read_line::<_, Welcome>(&mut stream.reader).await.unwrap(),
        Some(Welcome::Accepted)
    );
    stream
}

#[tokio::test]
async fn an_answer_for_an_earlier_connection_is_not_sent_on_the_next() {
    let world = World::new();
    let (panel, _) = world.panel(ON_DISK);
    world.listening().await;
    let token = world.files.read().unwrap().token;

    let first = accepted(&world, &token, 1).await;
    eventually(|| panel.tell_on(1, ToNessa::OpenWindow)).await;
    drop(first);
    eventually(|| !panel.tell(ToNessa::OpenWindow)).await;
    let mut second = accepted(&world, &token, 1).await;
    eventually(|| {
        panel.tell_on(
            2,
            ToNessa::InstallUpdate {
                version: "1.2.0".into(),
            },
        )
    })
    .await;

    assert!(!panel.tell_on(1, ToNessa::OpenWindow));
    assert_eq!(
        read_line::<_, ToNessa>(&mut second.reader).await.unwrap(),
        Some(ToNessa::InstallUpdate {
            version: "1.2.0".into()
        })
    );
}

#[tokio::test]
async fn a_failed_install_is_shown_and_not_reported_lost_later() {
    let world = World::new();
    let (panel, panel_host) = world.panel(ON_DISK);
    world.listening().await;
    let token = world.files.read().unwrap().token;

    let mut first = accepted(&world, &token, 1).await;
    eventually(|| panel.install("1.2.0".into())).await;
    write_line(
        &mut first.writer,
        &ToPanel::UpdateFailed {
            reason: "disk full".to_owned(),
        },
    )
    .await
    .unwrap();
    eventually(|| !panel_host.failed.lock().unwrap().is_empty()).await;
    drop(first);
    eventually(|| !panel.tell(ToNessa::OpenWindow)).await;
    let _second = accepted(&world, &token, 2).await;
    eventually(|| panel.tell(ToNessa::OpenWindow)).await;

    assert_eq!(
        *panel_host.failed.lock().unwrap(),
        vec!["disk full".to_owned()]
    );
}

#[tokio::test]
async fn watching_stops_once_the_link_is_dropped() {
    let world = World::new();
    let _accepted = world.listen_raw();
    let (nessa, _) = world.nessa("1.0.0", 0);
    nessa.watch();
    eventually(|| world.network.dials.load(Ordering::SeqCst) == 1).await;

    drop(nessa);
    nessa_timer::clock::sleep(Duration::from_millis(2500)).await;

    assert_eq!(world.network.dials.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn nessa_gives_no_proof_or_state_to_a_listener_that_cannot_prove_it_is_the_panel() {
    let world = World::new();
    let mut accepted = world.listen_raw();
    let (nessa, _) = world.nessa("1.0.0", 0);
    let nessa = Arc::new(nessa);
    let asking = {
        let nessa = nessa.clone();
        tauri::async_runtime::spawn(async move {
            nessa.ask(Reach::IfRunning, PanelAsk::TrayRect, WAIT).await
        })
    };

    let mut stream = accepted.recv().await.unwrap();
    let hello: Hello = read_line(&mut stream.reader).await.unwrap().unwrap();
    write_line(
        &mut stream.writer,
        &Challenge {
            proof: proof("guessed", Role::Panel, &hello.nonce),
            nonce: "squatter".to_owned(),
        },
    )
    .await
    .unwrap();

    assert_eq!(
        read_line::<_, Proof>(&mut stream.reader).await.unwrap(),
        None
    );
    assert!(asking.await.unwrap().is_err());
}

#[tokio::test]
async fn the_panel_proves_itself_for_the_nonce_it_was_given() {
    let world = World::new();
    let (_panel, _) = world.panel(ON_DISK);
    world.listening().await;
    let token = world.files.read().unwrap().token;
    let mut stream = world.network.dial(PORT).await.unwrap();
    write_line(
        &mut stream.writer,
        &Hello {
            nonce: "fresh".to_owned(),
            panel: ON_DISK,
            came_with: Some(ON_DISK),
            nessa: Peer {
                version: "1.0.0".to_owned(),
                gateway_home: Some(HOME.to_owned()),
                session: 1,
                process: NESSA,
            },
        },
    )
    .await
    .unwrap();

    let challenge: Challenge = read_line(&mut stream.reader).await.unwrap().unwrap();

    assert!(proven(&token, Role::Panel, "fresh", &challenge.proof));
    assert!(!proven(&token, Role::Panel, "stale", &challenge.proof));
}

#[tokio::test]
async fn a_lookup_of_a_running_panel_keeps_its_deadline_through_the_handshake() {
    let world = World::new();
    let _silent = world.listen_raw();
    let (nessa, _) = world.nessa("1.0.0", 0);
    let started = std::time::Instant::now();

    let outcome = nessa
        .ask(
            Reach::IfRunning,
            PanelAsk::TrayRect,
            Duration::from_millis(200),
        )
        .await;

    assert_eq!(
        outcome,
        Err("Nessa Panel did not answer in time".to_owned())
    );
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[tokio::test]
async fn an_install_that_ended_while_unlinked_is_reported_when_the_same_nessa_returns() {
    let world = World::new();
    let (panel, panel_host) = world.panel(ON_DISK);
    world.listening().await;
    let token = world.files.read().unwrap().token;
    let idle = ToPanel::State {
        state: NessaState::unconnected(),
    };

    let mut first = accepted(&world, &token, 1).await;
    write_line(&mut first.writer, &idle).await.unwrap();
    eventually(|| panel.install("1.2.0".into())).await;
    drop(first);
    eventually(|| !panel.tell(ToNessa::OpenWindow)).await;
    let mut second = accepted(&world, &token, 1).await;
    write_line(&mut second.writer, &idle).await.unwrap();

    eventually(|| !panel_host.failed.lock().unwrap().is_empty()).await;
    assert!(panel_host.failed.lock().unwrap()[0].contains("stopped"));
}

#[tokio::test]
async fn nessa_sends_an_offer_whose_notes_are_too_long_without_them() {
    let world = World::new();
    let (_panel, panel_host) = world.panel(ON_DISK);
    world.listening().await;
    let (nessa, nessa_host) = world.nessa("1.0.0", 0);
    nessa_host.state.lock().unwrap().update = Some(
        serde_json::from_value(serde_json::json!({
            "from": "1.0.0",
            "version": "1.1.0",
            "notes": "n".repeat(crate::app_link::MAX_LINE as usize),
        }))
        .unwrap(),
    );

    nessa.ensure();

    eventually(|| {
        panel_host
            .applied
            .lock()
            .unwrap()
            .iter()
            .any(|applied| applied.offered.is_some())
    })
    .await;
    let offered = panel_host
        .applied
        .lock()
        .unwrap()
        .iter()
        .find_map(|applied| applied.offered.clone())
        .unwrap();
    assert_eq!(offered.version, "1.1.0");
    assert_eq!(offered.notes, None);
}
