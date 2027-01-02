use std::io;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder,
};

use crate::composition::ShellDeps;
use crate::host;
use crate::platform;
use crate::settings::{Onboarding, Panel, Settings, SettingsStore};
use nessa_panel_watch_core::Place;

pub const MAIN_WINDOW: &str = "main";
pub const MIN_PANEL_HEIGHT: f64 = 320.0;
pub const EDGE_PADDING: f64 = 20.0;

fn settings(app: &AppHandle) -> Settings {
    app.try_state::<ShellDeps>()
        .map(|deps| deps.settings.load())
        .unwrap_or_default()
}

pub fn toggle(app: &AppHandle) -> Option<bool> {
    if let Some(shown) = crate::panel_watch::toggled(app) {
        return Some(shown);
    }
    let window = app.get_webview_window(MAIN_WINDOW)?;

    if window.is_visible().unwrap_or(false) {
        let _ = window.hide();
        return Some(false);
    }

    if let Err(error) = show(&window, &settings(app)) {
        crate::host_log::warn(format!("could not summon the panel: {error}"));
        return None;
    }
    Some(true)
}

pub fn refocus_setup(app: &AppHandle) {
    if let Some(setup) = app.get_webview_window(SETUP_WINDOW) {
        if setup.is_visible().unwrap_or(false) {
            platform::current().reveal_overlay(&setup);
        }
    }
}

pub fn setup_window_focused(app: &AppHandle) {
    if let Some(setup) = app.get_webview_window(SETUP_WINDOW) {
        platform::current().settle_overlay(&setup);
    }
}

pub const SETUP_WINDOW: &str = "setup";

const SETUP_WIDTH: f64 = 860.0;
const SETUP_HEIGHT: f64 = 600.0;

fn build_setup_window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    WebviewWindowBuilder::new(
        app,
        SETUP_WINDOW,
        WebviewUrl::App("index.html?surface=setup".into()),
    )
    .title("Welcome to Nessa")
    .inner_size(SETUP_WIDTH, SETUP_HEIGHT)
    .resizable(false)
    .transparent(true)
    .decorations(false)
    .shadow(false)
    .skip_taskbar(true)
    .visible(false)
    .build()
}

pub fn open_setup_window(app: &AppHandle) {
    match build_setup_window(app) {
        Ok(window) => {
            platform::current().place_overlay(&window);
            crate::roles::ensure_panel(app);
        }
        Err(error) => crate::host_log::warn(format!("could not open setup: {error}")),
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupHandoff {
    pub setup_closed: bool,
    pub close_error: Option<String>,
    pub record_error: Option<String>,
}

#[tauri::command]
pub async fn finish_setup(
    window: WebviewWindow,
    app: AppHandle,
    deps: State<'_, ShellDeps>,
    completed: bool,
    agent: Option<String>,
) -> Result<SetupHandoff, String> {
    crate::window_policy::require_window_label(&window, crate::window_policy::SETUP_ONLY)?;
    let settings_store = deps.settings.clone();
    let left_replay = REPLAYING.load(Ordering::SeqCst) && !completed;
    let shown = if left_replay {
        Ok(())
    } else {
        crate::roles::show_panel_for_setup(&app)
            .await
            .map_err(|error| format!("could not summon Nessa Panel: {error}"))
    };
    hand_over(
        completed,
        || shown,
        || record_and_announce(&app, &*settings_store, agent.clone()),
        || close_setup_window(&app),
    )
}

fn record_and_announce(
    app: &AppHandle,
    settings: &dyn SettingsStore,
    agent: Option<String>,
) -> Result<(), String> {
    record_completion(settings, agent)?;
    let _ = app.emit(host::SETUP_RECORDED, ());
    crate::roles::setup_recorded(app);
    Ok(())
}

#[tauri::command(async)]
pub fn retry_setup_record(
    window: WebviewWindow,
    app: AppHandle,
    deps: State<'_, ShellDeps>,
    agent: Option<String>,
) -> Result<SetupHandoff, String> {
    crate::window_policy::require_window_label(&window, crate::window_policy::SETUP_ONLY)?;
    tracing::info!(target: "nessa.retry", command = "retry_setup_record", "attempt");
    let settings_store = deps.settings.clone();
    let handoff = settle(
        || record_and_announce(&app, &*settings_store, agent),
        || close_setup_window(&app),
    );
    tracing::info!(
        target: "nessa.retry",
        command = "retry_setup_record",
        outcome = if handoff.record_error.is_none() && handoff.setup_closed {
            "succeeded"
        } else {
            "failed"
        },
        setup_closed = handoff.setup_closed,
        record_error = handoff.record_error.as_deref().unwrap_or(""),
        close_error = handoff.close_error.as_deref().unwrap_or(""),
        "outcome"
    );
    Ok(handoff)
}

fn close_setup_window(app: &AppHandle) -> Result<(), String> {
    match app.get_webview_window(SETUP_WINDOW) {
        Some(setup) => setup
            .close()
            .map_err(|error| format!("could not close setup: {error}")),
        None => Ok(()),
    }
}

fn hand_over(
    completed: bool,
    show_panel: impl FnOnce() -> Result<(), String>,
    record: impl FnOnce() -> Result<(), String>,
    close_setup: impl FnOnce() -> Result<(), String>,
) -> Result<SetupHandoff, String> {
    show_panel()?;

    if !completed {
        return Ok(close_only(close_setup));
    }
    Ok(settle(record, close_setup))
}

fn settle(
    record: impl FnOnce() -> Result<(), String>,
    close_setup: impl FnOnce() -> Result<(), String>,
) -> SetupHandoff {
    if let Some(error) = record().err() {
        crate::host_log::warn(&error);
        return SetupHandoff {
            setup_closed: false,
            close_error: None,
            record_error: Some(error),
        };
    }
    close_only(close_setup)
}

fn close_only(close_setup: impl FnOnce() -> Result<(), String>) -> SetupHandoff {
    let close_error = close_setup().err();
    if let Some(error) = &close_error {
        crate::host_log::warn(error);
    }
    SetupHandoff {
        setup_closed: close_error.is_none(),
        close_error,
        record_error: None,
    }
}

#[tauri::command]
pub fn reveal_setup_window(window: WebviewWindow) -> Result<(), String> {
    crate::window_policy::require_window_label(&window, crate::window_policy::SETUP_ONLY)?;
    match window.show() {
        Ok(()) => {
            crate::host_log::window_shown(SETUP_WINDOW);
            crate::roles::setup_on_screen(window.app_handle(), true);
        }
        Err(error) => crate::host_log::warn(format!("could not show setup: {error}")),
    }
    platform::current().reveal_overlay(&window);
    Ok(())
}

fn record_completion(settings: &dyn SettingsStore, agent: Option<String>) -> Result<(), String> {
    set_onboarding(
        settings,
        Onboarding {
            completed: true,
            agent,
        },
    )
    .map_err(|error| format!("could not record that setup finished: {error}"))
}

fn set_onboarding(settings: &dyn SettingsStore, onboarding: Onboarding) -> io::Result<()> {
    settings
        .update(&mut |chosen| chosen.onboarding = onboarding.clone())
        .map(|_| ())
}

#[tauri::command(async)]
pub fn chosen_agent(
    window: WebviewWindow,
    deps: State<'_, ShellDeps>,
) -> Result<Option<String>, String> {
    crate::window_policy::require_window_label(
        &window,
        crate::window_policy::CONVERSATION_WINDOWS,
    )?;
    Ok(deps.settings.load().onboarding.agent)
}

#[cfg(debug_assertions)]
pub fn restart_onboarding(app: &AppHandle, settings: &dyn SettingsStore) {
    if let Err(error) = set_onboarding(settings, Onboarding::default()) {
        crate::host_log::warn(format!(
            "could not reopen setup for the next launch: {error}"
        ));
    }

    REPLAYING.store(false, Ordering::SeqCst);
    show_setup_from_start(app);
}

static REPLAYING: AtomicBool = AtomicBool::new(false);

pub fn setup_window_gone() {
    REPLAYING.store(false, Ordering::SeqCst);
}

#[tauri::command]
pub fn replay_onboarding(window: WebviewWindow, app: AppHandle) -> Result<(), String> {
    crate::window_policy::require_window_label(&window, crate::window_policy::DESKTOP_ONLY)?;
    REPLAYING.store(true, Ordering::SeqCst);
    show_setup_from_start(&app);
    Ok(())
}

fn show_setup_from_start(app: &AppHandle) {
    let Some(window) = app.get_webview_window(SETUP_WINDOW) else {
        open_setup_window(app);
        return;
    };

    crate::roles::setup_on_screen(app, true);
    crate::roles::ensure_panel(app);
    let _ = window.eval("window.location.reload()");
    let _ = window.show();
    let host = platform::current();
    host.place_overlay(&window);
    host.reveal_overlay(&window);
}

#[tauri::command]
pub(crate) fn reveal_panel(
    window: WebviewWindow,
    shell: tauri::State<'_, crate::composition::ShellDeps>,
) -> Result<(), String> {
    if window.label() != MAIN_WINDOW {
        return Err("only the panel shows itself".into());
    }
    if window.is_visible().unwrap_or(false) {
        return Ok(());
    }
    show(&window, &shell.settings.load()).map_err(|error| error.to_string())
}

pub fn show(window: &WebviewWindow, settings: &Settings) -> tauri::Result<()> {
    let _ = anchor_to_edge(window, settings);
    ready_to_show(window);
    window.show()?;
    crate::host_log::window_shown(window.label());
    window.set_focus()?;
    let _ = window.emit(host::FOCUS_COMPOSER, ());
    Ok(())
}

pub fn put(window: &WebviewWindow, place: Place) -> tauri::Result<()> {
    window.set_size(PhysicalSize::new(place.width, place.height))?;
    window.set_position(PhysicalPosition::new(place.x, place.y))
}

pub fn show_again(window: &WebviewWindow, takes_keys: bool) -> tauri::Result<()> {
    ready_to_show(window);
    if takes_keys {
        window.show()?;
        window.set_focus()?;
    } else if let Err(error) = platform::current().show_quietly(window) {
        crate::host_log::warn(format!("could not show the panel: {error}"));
    }
    crate::host_log::window_shown(window.label());
    Ok(())
}

fn ready_to_show(window: &WebviewWindow) {
    if let Err(error) = platform::current().fit_viewport(window) {
        crate::host_log::warn(format!("could not fit the panel's viewport: {error}"));
    }
    let over_setup = crate::roles::panel_above_setup(window.app_handle());
    platform::current().set_above_overlay(window, over_setup);
}

pub fn apply_configured_size(window: &WebviewWindow, settings: &Settings) -> tauri::Result<()> {
    let opening = opening_size(&settings.panel);

    window.set_min_size(Some(LogicalSize::new(opening.min_width, MIN_PANEL_HEIGHT)))?;

    if let Some(height) = opening.height {
        window.set_size(LogicalSize::new(opening.width, height))?;
    } else if let Some(size) =
        width_only_physical(opening.width, window.outer_size()?, window.scale_factor()?)
    {
        window.set_size(size)?;
    }

    Ok(())
}

pub struct OpeningSize {
    pub width: f64,
    pub min_width: f64,
    pub height: Option<f64>,
}

pub fn width_only_physical(
    opening_width: f64,
    current: PhysicalSize<u32>,
    scale: f64,
) -> Option<PhysicalSize<u32>> {
    (current.height > 0)
        .then(|| PhysicalSize::new((opening_width * scale).round() as u32, current.height))
}

pub fn realized_outer(
    current: PhysicalSize<u32>,
    opening_width: f64,
    scale: f64,
) -> PhysicalSize<u32> {
    let width = if current.width == 0 {
        (opening_width * scale).round() as u32
    } else {
        current.width
    };
    PhysicalSize::new(width.max(1), current.height)
}

pub fn opening_size(panel: &Panel) -> OpeningSize {
    let min_width = panel.min_width.max(1.0);
    OpeningSize {
        width: panel.width.max(min_width),
        min_width,
        height: panel.height.map(|height| height.max(MIN_PANEL_HEIGHT)),
    }
}

#[derive(Clone, Copy, Debug)]
pub struct WorkArea {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

pub fn frame_on(
    area: WorkArea,
    current: PhysicalSize<u32>,
    fill_height: bool,
    scale: f64,
) -> Frame {
    let padding = (EDGE_PADDING * scale).round() as i32;

    let available_height = area
        .height
        .saturating_sub(padding.unsigned_abs() * 2)
        .max(1);
    let available_width = area.width.saturating_sub(padding.unsigned_abs() * 2).max(1);

    let height = if fill_height {
        available_height
    } else {
        current.height.min(available_height).max(1)
    };
    let width = current.width.min(available_width).max(1);

    Frame {
        width,
        height,
        x: area.x + area.width as i32 - width as i32 - padding,
        y: area.y + area.height as i32 - height as i32 - padding,
    }
}

fn anchor_to_edge(window: &WebviewWindow, settings: &Settings) -> tauri::Result<()> {
    let Some(monitor) = window.current_monitor()?.or(window.primary_monitor()?) else {
        return Ok(());
    };

    let area = monitor.work_area();
    let scale = monitor.scale_factor();
    let opening = opening_size(&settings.panel);
    let frame = frame_on(
        WorkArea {
            x: area.position.x,
            y: area.position.y,
            width: area.size.width,
            height: area.size.height,
        },
        realized_outer(window.outer_size()?, opening.width, scale),
        settings.panel.height.is_none(),
        scale,
    );

    window.set_size(PhysicalSize::new(frame.width, frame.height))?;
    window.set_position(PhysicalPosition::new(frame.x, frame.y))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    #[derive(Default)]
    struct Steps(RefCell<Vec<&'static str>>);

    impl Steps {
        fn took(&self, step: &'static str) {
            self.0.borrow_mut().push(step);
        }

        fn order(&self) -> Vec<&'static str> {
            self.0.borrow().clone()
        }
    }

    #[test]
    fn shows_the_panel_then_records_then_closes_setup() {
        let steps = Steps::default();
        let handoff = hand_over(
            true,
            || {
                steps.took("show");
                Ok(())
            },
            || {
                steps.took("record");
                Ok(())
            },
            || {
                steps.took("close");
                Ok(())
            },
        )
        .expect("the panel came up");

        assert_eq!(steps.order(), ["show", "record", "close"]);
        assert!(handoff.setup_closed);
        assert!(handoff.close_error.is_none());
        assert!(handoff.record_error.is_none());
    }

    #[test]
    fn a_panel_that_will_not_show_records_nothing_and_leaves_setup_up() {
        let steps = Steps::default();
        let refused = hand_over(
            true,
            || Err("there is no panel to summon".to_string()),
            || {
                steps.took("record");
                Ok(())
            },
            || {
                steps.took("close");
                Ok(())
            },
        );

        assert_eq!(
            refused.err().as_deref(),
            Some("there is no panel to summon")
        );
        assert_eq!(steps.order(), Vec::<&str>::new());
    }

    #[test]
    fn a_refused_write_keeps_the_setup_window_on_screen() {
        let steps = Steps::default();
        let handoff = hand_over(
            true,
            || {
                steps.took("show");
                Ok(())
            },
            || Err("could not record that setup finished: disk full".to_string()),
            || {
                steps.took("close");
                Ok(())
            },
        )
        .expect("the panel came up");

        assert_eq!(steps.order(), ["show"], "the window was closed anyway");
        assert!(!handoff.setup_closed);
        assert!(
            handoff.close_error.is_none(),
            "nothing tried to close it, so nothing refused"
        );
        assert_eq!(
            handoff.record_error.as_deref(),
            Some("could not record that setup finished: disk full")
        );
    }

    #[test]
    fn saving_again_writes_and_then_closes_the_window() {
        let steps = Steps::default();
        let handoff = settle(
            || {
                steps.took("record");
                Ok(())
            },
            || {
                steps.took("close");
                Ok(())
            },
        );

        assert_eq!(steps.order(), ["record", "close"]);
        assert!(handoff.setup_closed);
        assert!(handoff.record_error.is_none());
    }

    #[test]
    fn saving_again_and_being_refused_again_keeps_the_window() {
        let steps = Steps::default();
        let handoff = settle(
            || Err("could not record that setup finished: disk full".to_string()),
            || {
                steps.took("close");
                Ok(())
            },
        );

        assert_eq!(steps.order(), Vec::<&str>::new());
        assert!(!handoff.setup_closed);
        assert_eq!(
            handoff.record_error.as_deref(),
            Some("could not record that setup finished: disk full")
        );
    }

    #[test]
    fn a_settings_file_that_will_not_take_the_flag_still_hands_the_panel_over() {
        let steps = Steps::default();
        let refusal = format!(
            "could not record that setup finished: {}",
            io::Error::new(
                io::ErrorKind::InvalidData,
                "settings.json is not valid settings: expected value at line 1 column 2",
            )
        );
        let handoff = hand_over(
            true,
            || {
                steps.took("show");
                Ok(())
            },
            || Err(refusal.clone()),
            || {
                steps.took("close");
                Ok(())
            },
        )
        .expect("a file this build cannot read is not a reason to withhold the panel");

        assert_eq!(steps.order(), ["show"]);
        assert!(!handoff.setup_closed);
        assert!(handoff.close_error.is_none());
        assert_eq!(handoff.record_error.as_deref(), Some(refusal.as_str()));
    }

    #[test]
    fn leaving_setup_records_nothing_and_still_hands_over() {
        let steps = Steps::default();
        let handoff = hand_over(
            false,
            || {
                steps.took("show");
                Ok(())
            },
            || {
                steps.took("record");
                Ok(())
            },
            || {
                steps.took("close");
                Ok(())
            },
        )
        .expect("the panel came up");

        assert_eq!(steps.order(), ["show", "close"]);
        assert!(handoff.record_error.is_none());
    }

    #[test]
    fn the_handoff_records_completion_through_the_settings_store() {
        let settings = crate::settings::testing::in_memory();
        settings.storage.put(
            &settings.path,
            br#"{"panel":{"width":640},"stopAgentsOnQuit":true}"#,
        );
        let steps = Steps::default();

        let handoff = hand_over(
            true,
            || {
                steps.took("show");
                Ok(())
            },
            || record_completion(&settings.store, None),
            || {
                steps.took("close");
                Ok(())
            },
        )
        .expect("the panel came up");

        assert_eq!(steps.order(), ["show", "close"]);
        assert!(handoff.record_error.is_none());
        let saved = settings.store.load();
        assert!(saved.onboarding.completed);
        assert_eq!(saved.panel.width, 640.0);
        assert!(saved.stop_agents_on_quit);
    }

    #[test]
    fn the_agent_setup_finished_on_is_recorded_with_the_completion() {
        let settings = crate::settings::testing::in_memory();

        record_completion(&settings.store, Some("codex".to_owned()))
            .expect("an absent file takes the change");

        let saved = settings.store.load();
        assert!(saved.onboarding.completed);
        assert_eq!(saved.onboarding.agent.as_deref(), Some("codex"));

        let settings = crate::settings::testing::in_memory();
        record_completion(&settings.store, None).expect("an absent file takes the change");
        assert_eq!(settings.store.load().onboarding.agent, None);
    }

    #[test]
    fn leaving_setup_writes_nothing_to_the_settings_file() {
        let settings = crate::settings::testing::in_memory();

        hand_over(
            false,
            || Ok(()),
            || record_completion(&settings.store, None),
            || Ok(()),
        )
        .expect("the panel came up");

        assert_eq!(settings.storage.get(&settings.path), None);
    }

    #[test]
    fn a_settings_file_that_will_not_parse_refuses_the_flag_and_keeps_its_bytes() {
        let settings = crate::settings::testing::in_memory();
        let original = br#"{ "panel": { "width": 640 }, "#.to_vec();
        settings.storage.put(&settings.path, &original);

        let handoff = hand_over(
            true,
            || Ok(()),
            || record_completion(&settings.store, None),
            || Ok(()),
        )
        .expect("a file this build cannot read is not a reason to withhold the panel");

        assert!(!handoff.setup_closed);
        assert!(handoff
            .record_error
            .as_deref()
            .is_some_and(|error| error.starts_with("could not record that setup finished:")));
        assert_eq!(settings.storage.get(&settings.path), Some(original));
    }

    #[test]
    fn clearing_the_first_run_flag_un_finishes_setup() {
        let settings = crate::settings::testing::in_memory();
        record_completion(&settings.store, None).expect("an absent file takes the change");
        assert!(settings.store.load().onboarding.completed);

        set_onboarding(&settings.store, Onboarding::default()).expect("the file takes the change");

        assert!(!settings.store.load().onboarding.completed);
    }

    #[test]
    fn a_window_that_will_not_close_is_reported_rather_than_failing_the_handoff() {
        let handoff = hand_over(
            true,
            || Ok(()),
            || Ok(()),
            || Err("could not close setup: the window server said no".to_string()),
        )
        .expect("the panel is up, whatever this window does");

        assert!(!handoff.setup_closed);
        assert_eq!(
            handoff.close_error.as_deref(),
            Some("could not close setup: the window server said no")
        );
        assert!(handoff.record_error.is_none());
    }

    fn area(width: u32, height: u32) -> WorkArea {
        WorkArea {
            x: 0,
            y: 0,
            width,
            height,
        }
    }

    #[test]
    fn fills_the_work_area_when_height_is_not_configured() {
        let frame = frame_on(area(1920, 1080), PhysicalSize::new(420, 900), true, 1.0);
        assert_eq!(frame.width, 420);
        assert_eq!(frame.height, 1080 - 40);
        assert_eq!(frame.x, 1920 - 420 - 20);
        assert_eq!(frame.y, 20);
    }

    #[test]
    fn keeps_the_current_height_when_height_is_configured() {
        let frame = frame_on(area(1920, 1080), PhysicalSize::new(500, 640), false, 1.0);
        assert_eq!(frame.width, 500);
        assert_eq!(frame.height, 640);
        assert_eq!(frame.y, 1080 - 640 - 20);
    }

    #[test]
    fn a_display_smaller_than_the_padding_does_not_underflow() {
        let frame = frame_on(area(30, 30), PhysicalSize::new(420, 900), true, 1.0);
        assert_eq!(frame.width, 1);
        assert_eq!(frame.height, 1);
    }

    #[test]
    fn a_width_below_the_minimum_opens_at_the_minimum() {
        let panel = Panel {
            width: 200.0,
            height: None,
            min_width: 420.0,
            ..Panel::default()
        };
        let opening = opening_size(&panel);
        assert_eq!(opening.width, 420.0);
        assert_eq!(opening.min_width, 420.0);
        assert!(opening.height.is_none());
    }

    #[test]
    fn a_height_below_the_transcript_floor_opens_at_the_floor() {
        let panel = Panel {
            width: 420.0,
            height: Some(100.0),
            min_width: 420.0,
            ..Panel::default()
        };
        assert_eq!(opening_size(&panel).height, Some(MIN_PANEL_HEIGHT));
    }

    #[test]
    fn an_unrealized_window_opens_at_the_configured_width() {
        let size = realized_outer(PhysicalSize::new(0, 0), 420.0, 1.0);
        let frame = frame_on(area(1920, 1080), size, true, 1.0);
        assert_eq!(frame.width, 420);
        assert_eq!(frame.height, 1080 - 40);
    }

    #[test]
    fn a_zero_height_window_is_not_resized_width_only() {
        assert_eq!(
            width_only_physical(420.0, PhysicalSize::new(420, 0), 1.0),
            None
        );
    }

    #[test]
    fn a_realized_window_keeps_its_height_on_a_width_only_fit() {
        assert_eq!(
            width_only_physical(420.0, PhysicalSize::new(800, 900), 2.0),
            Some(PhysicalSize::new(840, 900))
        );
    }

    #[test]
    fn window_min_height_is_the_transcript_floor() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../panel/tauri.conf.json")).unwrap();
        let min_height = conf["app"]["windows"][0]["minHeight"].as_f64().unwrap();
        assert_eq!(min_height, MIN_PANEL_HEIGHT);
    }
}
