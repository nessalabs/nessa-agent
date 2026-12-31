use std::sync::Arc;

use serde::Serialize;
use tauri::ipc::Response;
use tauri::{AppHandle, Manager, State, WebviewWindow};

use super::{AskDeps, ASK_WINDOW};
use crate::ask::domain::{AskKeys, NoPicture};
use crate::card::infrastructure::wire::PointWire;
use crate::card::infrastructure::CARD_WINDOW;
use crate::composition::ShellDeps;
use crate::desktop_window::only_desktop;
use crate::panel::{self, MAIN_WINDOW};
use crate::roles::PanelLink;
use crate::screen_limits::MAX_PICTURE_BYTES;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AskedWire {
    id: u64,
    words: String,
    seen: bool,
    near: PointWire,
    screen: Option<ScreenWire>,
}

#[derive(Serialize)]
pub struct ScreenWire {
    app: String,
}

fn only(window: &WebviewWindow, label: &str) -> Result<(), String> {
    if window.label() == label {
        Ok(())
    } else {
        Err(format!("only the {label} window may call this"))
    }
}

#[tauri::command]
pub(crate) fn ask_said(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    id: u64,
    words: String,
) -> Result<bool, String> {
    only(&window, ASK_WINDOW)?;
    Ok(deps.asks.said(id, &words))
}

#[tauri::command]
pub(crate) fn ask_bar_done(window: WebviewWindow, deps: State<'_, AskDeps>) -> Result<(), String> {
    only(&window, ASK_WINDOW)?;
    deps.asks.bar_done();
    Ok(())
}

#[tauri::command]
pub(crate) fn ask_next(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
) -> Result<Option<AskedWire>, String> {
    only(&window, MAIN_WINDOW)?;
    Ok(deps.asks.next().map(|asked| AskedWire {
        id: asked.id,
        screen: deps.fields.of(asked.id).map(|app| ScreenWire { app }),
        words: asked.words,
        seen: asked.seen,
        near: asked.near.into(),
    }))
}

const FAILED: &str = "failed";

fn as_response(picture: Arc<[u8]>) -> Response {
    Response::new(picture.to_vec())
}

fn why_not(reason: NoPicture) -> &'static str {
    match reason {
        NoPicture::NotAllowed => "not-allowed",
        NoPicture::Failed => FAILED,
    }
}

#[tauri::command]
pub(crate) async fn ask_picture(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    id: u64,
) -> Result<Response, &'static str> {
    only(&window, MAIN_WINDOW).map_err(|_| FAILED)?;
    let picture = deps.asks.picture(id).await;
    picture.map(as_response).map_err(why_not)
}

#[derive(Serialize)]
pub struct OpenedWire {
    app: String,
    near: PointWire,
}

#[tauri::command]
pub(crate) fn screen_open(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    turn: String,
) -> Result<Option<OpenedWire>, String> {
    only(&window, MAIN_WINDOW)?;
    let near = deps.asks.pointer().into();
    Ok(deps.fields.open(&turn).map(|app| OpenedWire { app, near }))
}

#[tauri::command]
pub(crate) async fn screen_look(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    turn: String,
    near: PointWire,
) -> Result<Response, &'static str> {
    only(&window, MAIN_WINDOW).map_err(|_| FAILED)?;
    let seen = deps.fields.looks(&turn).map_err(|_| "over")?;
    let picture = deps.asks.look(near.into()).await.map_err(why_not)?;
    let is_same = deps.fields.looks(&turn).map_err(|_| "over")? == seen;
    if !is_same || picture.len() > MAX_PICTURE_BYTES {
        return Err(FAILED);
    }
    deps.fields.saw(&turn, seen);
    Ok(as_response(picture))
}

#[tauri::command]
pub(crate) fn ask_taken(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    link: State<'_, PanelLink>,
    id: u64,
) -> Result<(), String> {
    only(&window, MAIN_WINDOW)?;
    if deps.asks.is_waiting(id) {
        link.use_changed(true);
    }
    deps.asks.taken(id);
    deps.fields.forget(id);
    Ok(())
}

#[tauri::command]
pub(crate) fn ask_panel_open(window: WebviewWindow) -> Result<bool, String> {
    only(&window, MAIN_WINDOW)?;
    window.is_visible().map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) fn ask_not_sent(
    window: WebviewWindow,
    app: AppHandle,
    shell: State<'_, ShellDeps>,
) -> Result<(), String> {
    only(&window, MAIN_WINDOW)?;
    let Some(main) = app.get_webview_window(MAIN_WINDOW) else {
        return Ok(());
    };
    if main.is_visible().unwrap_or(false) {
        return Ok(());
    }
    panel::show(&main, &shell.settings.load()).map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) fn ask_keys(
    window: WebviewWindow,
    shell: State<'_, ShellDeps>,
) -> Result<Option<&'static str>, String> {
    if window.label() != CARD_WINDOW {
        only_desktop(&window)?;
    }
    if !super::CAN_WATCH_KEYS {
        return Ok(None);
    }
    let panel = shell.settings.load_panel();
    panel
        .map(|panel| Some(panel.asks_with().name()))
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub(crate) fn set_ask_keys(
    window: WebviewWindow,
    app: AppHandle,
    shell: State<'_, ShellDeps>,
    keys: String,
) -> Result<(), String> {
    only_desktop(&window)?;
    let keys = AskKeys::named(&keys).ok_or("these keys can't be held to ask")?;
    shell
        .settings
        .update(&mut |settings| settings.panel.ask_keys = Some(keys.name().into()))
        .map_err(|error| error.to_string())?;
    crate::roles::publish_state(&app);
    Ok(())
}
