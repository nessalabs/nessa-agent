use std::sync::mpsc;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::{self, Thread};
use std::time::Duration;

use serde::Serialize;
use tauri::webview::WebviewWindowBuilder;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

use crate::host::PANEL_ASK;
use crate::host_log;
use crate::panel::{self, MAIN_WINDOW};
use nessa_panel_watch_core::{ask_once, Ask, Handoff, Panel, Place, Stage, Standing, Watch};

const ASK_EVERY: Duration = Duration::from_secs(2);
const LONGEST_REPLACEMENT: Duration = Duration::from_secs(20);

#[derive(Default)]
pub struct PanelWatch {
    watch: Mutex<Watch>,
    away: Mutex<Option<Standing>>,
    asker: OnceLock<Thread>,
}

impl PanelWatch {
    fn watch(&self) -> MutexGuard<'_, Watch> {
        self.watch.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn away(&self) -> MutexGuard<'_, Option<Standing>> {
        self.away.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, to: impl FnOnce(Standing) -> Standing) -> Option<bool> {
        let mut away = self.away();
        *away = away.map(to);
        away.map(|standing| standing.shown)
    }
}

pub fn start(app: &AppHandle) {
    let asked = app.clone();
    let asker = thread::spawn(move || ask_on(&asked));
    if let Some(state) = app.try_state::<PanelWatch>() {
        let _ = state.asker.set(asker.thread().clone());
    }
}

pub fn page_reloading(app: &AppHandle) {
    if let Some(state) = app.try_state::<PanelWatch>() {
        state.watch().reloading();
    }
}

pub fn toggled(app: &AppHandle) -> Option<bool> {
    app.try_state::<PanelWatch>()?.change(Standing::toggled)
}

pub fn will_show(app: &AppHandle) -> Option<bool> {
    app.try_state::<PanelWatch>()?.change(|standing| standing)
}

pub fn summoned(app: &AppHandle) -> bool {
    app.try_state::<PanelWatch>()
        .is_some_and(|state| state.change(Standing::summoned).is_some())
}

pub fn window_gone(app: &AppHandle) {
    let is_replaced = app
        .try_state::<PanelWatch>()
        .is_some_and(|state| state.away().is_some());
    if !is_replaced {
        return;
    }
    let app = app.clone();
    thread::spawn(move || {
        on_main(&app, build_again);
    });
}

fn ask_on(app: &AppHandle) {
    let Some(state) = app.try_state::<PanelWatch>() else {
        return;
    };
    loop {
        let Some(ask) = state.watch().ask() else {
            thread::park();
            continue;
        };
        match ask_once(&PanelWindow(app), ask) {
            None => return,
            Some(false) => {}
            Some(true) => wait_for_the_new_window(app, &state),
        }
    }
}

struct PanelWindow<'a>(&'a AppHandle);

impl Panel for PanelWindow<'_> {
    fn tell(&self, ask: Ask) {
        on_main(self.0, move |app| tell(app, ask));
    }

    fn wait(&self) {
        nessa_timer::clock::os::sleep(ASK_EVERY);
    }

    fn is_stuck(&self, ask: Ask) -> Option<bool> {
        on_main(self.0, move |app| {
            let is_stuck = app.state::<PanelWatch>().watch().unanswered(ask);
            if is_stuck {
                take_down(app);
            }
            is_stuck
        })
    }
}

struct NewWindow<'a>(&'a WebviewWindow);

fn told(what: &str, done: tauri::Result<()>) {
    if let Err(error) = done {
        host_log::warn(format!("could not {what} the new panel window: {error}"));
    }
}

impl Stage for NewWindow<'_> {
    fn open(&self) {
        let _ = crate::roles::show_panel(self.0.app_handle());
    }

    fn put(&self, place: Place) {
        told("place", panel::put(self.0, place));
    }

    fn show(&self) {
        told("show", panel::show_again(self.0, true));
    }

    fn show_quietly(&self) {
        told("show", panel::show_again(self.0, false));
    }
}

fn wait_for_the_new_window(app: &AppHandle, state: &PanelWatch) {
    let deadline = nessa_timer::clock::os::now() + LONGEST_REPLACEMENT;
    while state.watch().is_replacing() {
        if nessa_timer::clock::os::now() > deadline {
            host_log::warn("the new panel window did not start; starting the panel again");
            crate::restart_with_teardown(app, "panel_watch");
            return;
        }
        nessa_timer::clock::os::sleep(Duration::from_millis(100));
    }
}

fn on_main<T: Send + 'static>(
    app: &AppHandle,
    act: impl FnOnce(&AppHandle) -> T + Send + 'static,
) -> Option<T> {
    let (done, waiting) = mpsc::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let _ = done.send(act(&handle));
    })
    .ok()?;
    waiting.recv().ok()
}

#[derive(Clone, Serialize)]
struct AskWire {
    window: u64,
    number: u64,
}

fn tell(app: &AppHandle, ask: Ask) {
    let wire = AskWire {
        window: ask.window,
        number: ask.number,
    };
    if let Err(error) = app.emit_to(MAIN_WINDOW, PANEL_ASK, wire) {
        host_log::warn(format!("could not ask the panel window: {error}"));
    }
}

fn take_down(app: &AppHandle) {
    host_log::warn("the panel stopped answering with an agent's page on screen; replacing it");
    let Some(window) = app.get_webview_window(MAIN_WINDOW) else {
        return;
    };
    *app.state::<PanelWatch>().away() = Some(standing_of(&window));
    if let Err(error) = window.destroy() {
        host_log::warn(format!("could not take the stuck panel down: {error}"));
    }
}

fn standing_of(window: &WebviewWindow) -> Standing {
    let place = window
        .outer_position()
        .ok()
        .zip(window.outer_size().ok())
        .map(|(at, size)| Place {
            x: at.x,
            y: at.y,
            width: size.width,
            height: size.height,
        });
    Standing {
        shown: window.is_visible().unwrap_or(true),
        focused: window.is_focused().unwrap_or(false),
        summoned: false,
        place,
    }
}

fn build_again(app: &AppHandle) {
    let state = app.state::<PanelWatch>();
    let config = app.config();
    let Some(config) = config
        .app
        .windows
        .iter()
        .find(|window| window.label == MAIN_WINDOW)
    else {
        return;
    };
    let built = WebviewWindowBuilder::from_config(app, config).and_then(|window| window.build());
    let window = match built {
        Ok(window) => window,
        Err(error) => {
            host_log::warn(format!("could not open the new panel window: {error}"));
            return;
        }
    };
    crate::roles::bind_panel(app, &window);
    let standing = state.away().take();
    if let Some(standing) = standing {
        standing.take(&NewWindow(&window));
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct HandoffWire {
    window: u64,
    copy: Option<String>,
    stopped: Vec<String>,
}

impl From<Handoff> for HandoffWire {
    fn from(given: Handoff) -> Self {
        Self {
            window: given.window,
            copy: given.copy,
            stopped: given.stopped,
        }
    }
}

fn only_panel(window: &WebviewWindow) -> Result<(), String> {
    if window.label() == MAIN_WINDOW {
        Ok(())
    } else {
        Err("only the panel may call this".into())
    }
}

#[tauri::command]
pub(crate) fn panel_watch_begin(
    window: WebviewWindow,
    state: State<'_, PanelWatch>,
) -> Result<HandoffWire, String> {
    only_panel(&window)?;
    Ok(state.watch().begin().into())
}

#[tauri::command]
pub(crate) fn panel_watch_put_back(
    window: WebviewWindow,
    state: State<'_, PanelWatch>,
    from: u64,
) -> Result<(), String> {
    only_panel(&window)?;
    state.watch().put_back(from);
    Ok(())
}

#[tauri::command]
pub(crate) fn panel_page_draw(
    window: WebviewWindow,
    state: State<'_, PanelWatch>,
    from: u64,
    mount: u64,
    name: String,
    number: u64,
    copy: String,
) -> Result<(), String> {
    only_panel(&window)?;
    state
        .watch()
        .draw(from, mount, &name, number, copy)
        .map_err(|refusal| refusal.code().to_owned())?;
    if let Some(asker) = state.asker.get() {
        asker.unpark();
    }
    Ok(())
}

#[tauri::command]
pub(crate) fn panel_page_gone(
    window: WebviewWindow,
    state: State<'_, PanelWatch>,
    from: u64,
    mount: u64,
    number: u64,
) -> Result<(), String> {
    only_panel(&window)?;
    state.watch().gone(from, mount, number);
    Ok(())
}

#[tauri::command]
pub(crate) fn panel_page_keep(
    window: WebviewWindow,
    state: State<'_, PanelWatch>,
    from: u64,
    number: u64,
    copy: String,
) -> Result<(), String> {
    only_panel(&window)?;
    state
        .watch()
        .keep(from, number, copy)
        .map_err(|refusal| refusal.code().to_owned())
}

#[tauri::command]
pub(crate) fn panel_page_answer(
    window: WebviewWindow,
    state: State<'_, PanelWatch>,
    from: u64,
    number: u64,
) -> Result<(), String> {
    only_panel(&window)?;
    state.watch().answer(Ask {
        window: from,
        number,
    });
    Ok(())
}

#[tauri::command]
pub(crate) fn panel_page_try(
    window: WebviewWindow,
    state: State<'_, PanelWatch>,
    from: u64,
    name: String,
) -> Result<(), String> {
    only_panel(&window)?;
    state.watch().try_again(from, &name);
    Ok(())
}
