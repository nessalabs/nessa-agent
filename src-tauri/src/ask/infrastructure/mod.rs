pub(crate) mod commands;
#[cfg(target_os = "macos")]
pub(crate) mod macos;

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

use super::application::{AskScreen, Asks, BarTold, ScreenCamera};
#[cfg(not(target_os = "macos"))]
use super::application::{PictureOf, Takes};
#[cfg(not(target_os = "macos"))]
use super::domain::NoPicture;
use super::domain::{AskKeys, Modifiers};
use crate::card::application::Cards;
#[cfg(not(target_os = "macos"))]
use crate::card::domain::Point;
use crate::card::infrastructure::{cards, make_quiet};
use crate::clicking::application::Clicks;
use crate::clicking::infrastructure as clicking;
use crate::panel::{frame_on, opening_size, WorkArea, MAIN_WINDOW};
use crate::settings::SettingsStore;
use crate::typing::application::Fields;
use crate::typing::infrastructure::{fields, finder};
use crate::{host, host_log, platform};

pub const ASK_WINDOW: &str = "ask";
pub const CAN_WATCH_KEYS: bool = cfg!(target_os = "macos");
const TICK: Duration = Duration::from_millis(40);
const BAR_HEIGHT: f64 = 280.0;

#[derive(Clone)]
pub struct AskDeps {
    pub asks: Arc<Asks>,
    pub fields: Arc<Fields>,
    pub cards: Arc<Cards>,
    pub clicks: Arc<Clicks>,
    settings: Arc<dyn SettingsStore>,
}

#[derive(Clone, Copy, Serialize)]
#[serde(tag = "phase", rename_all = "kebab-case")]
enum HoldWire {
    Held { id: u64, seen: bool },
    LetGo { id: u64 },
    Cancelled { id: u64 },
}

impl From<BarTold> for HoldWire {
    fn from(told: BarTold) -> Self {
        match told {
            BarTold::Held { id, seen } => Self::Held { id, seen },
            BarTold::LetGo { id } => Self::LetGo { id },
            BarTold::Cancelled { id } => Self::Cancelled { id },
        }
    }
}

struct NativeAskScreen {
    app: AppHandle,
    settings: Arc<dyn SettingsStore>,
}

impl NativeAskScreen {
    fn place(&self, bar: &WebviewWindow) -> tauri::Result<()> {
        let pointed = self
            .app
            .cursor_position()
            .and_then(|at| self.app.monitor_from_point(at.x, at.y))
            .unwrap_or(None);
        let Some(monitor) = pointed.or(bar.primary_monitor()?) else {
            return Ok(());
        };
        let area = monitor.work_area();
        let scale = monitor.scale_factor();
        let width = opening_size(&self.settings.load().panel).width;
        let frame = frame_on(
            WorkArea {
                x: area.position.x,
                y: area.position.y,
                width: area.size.width,
                height: area.size.height,
            },
            PhysicalSize::new(
                (width * scale).round() as u32,
                (BAR_HEIGHT * scale).round() as u32,
            ),
            false,
            scale,
        );
        bar.set_size(PhysicalSize::new(frame.width, frame.height))?;
        bar.set_position(PhysicalPosition::new(frame.x, frame.y))
    }

    fn with_bar(&self, what: &str, act: impl FnOnce(&WebviewWindow) -> Result<(), String>) {
        let done = self
            .app
            .get_webview_window(ASK_WINDOW)
            .ok_or_else(|| "there is no such window".to_owned())
            .and_then(|bar| act(&bar));
        if let Err(error) = done {
            host_log::warn(format!("could not {what} the ask bar: {error}"));
        }
    }

    fn tell(&self, window: &str, event: &str, told: impl Serialize + Clone) {
        if let Err(error) = self.app.emit_to(window, event, told) {
            host_log::warn(format!("could not tell {window} about an ask: {error}"));
        }
    }
}

impl AskScreen for NativeAskScreen {
    fn show_bar(&self) {
        self.with_bar("place", |bar| {
            self.place(bar).map_err(|error| error.to_string())
        });
        self.with_bar("show", |bar| platform::current().show_quietly(bar));
    }

    fn hide_bar(&self) {
        self.with_bar("hide", |bar| bar.hide().map_err(|error| error.to_string()));
    }

    fn tell_bar(&self, told: BarTold) {
        self.tell(ASK_WINDOW, host::ASK_HOLD, HoldWire::from(told));
    }

    fn tell_panel(&self) {
        self.tell(MAIN_WINDOW, host::ASKED, ());
    }
}

#[cfg(target_os = "macos")]
fn camera() -> Arc<dyn ScreenCamera> {
    Arc::new(macos::ScreenCaptureKit)
}

#[cfg(not(target_os = "macos"))]
fn camera() -> Arc<dyn ScreenCamera> {
    struct NoCamera;
    impl ScreenCamera for NoCamera {
        fn may_take(&self) -> bool {
            false
        }
        fn pointer(&self) -> Option<Point> {
            None
        }
        fn take(&self, _: Option<Point>, _: PictureOf) -> Takes {
            Box::pin(async { Err(NoPicture::Failed) })
        }
    }
    Arc::new(NoCamera)
}

pub fn asks(app: &AppHandle, settings: Arc<dyn SettingsStore>) -> AskDeps {
    let screen = NativeAskScreen {
        app: app.clone(),
        settings: settings.clone(),
    };
    let fields = fields(app);
    let asks = Asks::new(
        Arc::new(screen),
        camera(),
        finder(fields.clone()),
        AskKeys::Off,
    );
    let cards = Arc::new(cards(app, fields.clone(), settings.clone()));
    let clicks = clicking::clicks(app, fields.clone(), cards.clone());
    AskDeps {
        settings,
        fields,
        cards,
        clicks,
        asks: Arc::new(asks),
    }
}

pub fn settings_may_have_changed(app: &AppHandle) {
    if let Some(deps) = app.try_state::<AskDeps>() {
        match deps.settings.load_panel() {
            Ok(panel) => {
                deps.asks.use_keys(panel.asks_with());
                deps.cards.text_resized();
            }
            Err(error) => host_log::warn(format!("the panel's settings stay as they are: {error}")),
        }
    }
}

struct HeldNow {
    down: Modifiers,
    presses: u32,
}

#[cfg(target_os = "macos")]
use macos::held;

#[cfg(not(target_os = "macos"))]
fn held(_: AskKeys) -> HeldNow {
    HeldNow {
        down: Modifiers::default(),
        presses: 0,
    }
}

fn tick_on_main(app: &AppHandle, cards: &Arc<Cards>, is_queued: &Arc<AtomicBool>) {
    if !cards.needs_ticks() || is_queued.swap(true, Ordering::SeqCst) {
        return;
    }
    let (cards, queued) = (cards.clone(), is_queued.clone());
    let sent = app.run_on_main_thread(move || {
        queued.store(false, Ordering::SeqCst);
        cards.tick();
    });
    if sent.is_err() {
        is_queued.store(false, Ordering::SeqCst);
    }
}

fn watch_keys(app: AppHandle, deps: AskDeps) -> io::Result<()> {
    let AskDeps {
        asks,
        cards,
        clicks,
        ..
    } = deps;
    std::thread::Builder::new()
        .name("held-keys".into())
        .spawn(move || {
            let is_queued = Arc::new(AtomicBool::new(false));
            let mut was_busy = false;
            loop {
                let HeldNow { down, presses } = held(asks.keys());
                asks.down(down, presses);
                cards.asking(asks.is_open());
                let is_busy = asks.is_busy();
                if was_busy && !is_busy {
                    crate::roles::ask_ended(&app);
                }
                was_busy = is_busy;
                tick_on_main(&app, &cards, &is_queued);
                clicking::tick(&clicks);
                nessa_timer::clock::os::sleep(TICK);
            }
        })
        .map(drop)
}

pub fn watch(app: &AppHandle, deps: AskDeps) {
    if !CAN_WATCH_KEYS {
        return;
    }
    if let Some(bar) = app.get_webview_window(ASK_WINDOW) {
        platform::current().float_beside_fullscreen(&bar);
        if let Err(error) = bar.set_ignore_cursor_events(true) {
            host_log::warn(format!("the ask bar takes clicks: {error}"));
        }
    }
    make_quiet(app, &deps.cards);
    settings_may_have_changed(app);
    if let Err(error) = watch_keys(app.clone(), deps) {
        host_log::warn(format!("holding keys to ask is off: {error}"));
    }
}
