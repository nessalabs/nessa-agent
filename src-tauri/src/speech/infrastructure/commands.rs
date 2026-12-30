use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Emitter, State, WebviewWindow};

use super::wire::{not_heard, ModelWire, NotHeardWire, WordsWire};
use super::SpeechDeps;
use crate::desktop_window::{only_desktop, DESKTOP_WINDOW};
use crate::speech::application::{ModelTold, ToldModel};
use crate::speech::domain::{samples, NotHeard};

const MODEL_CHANGED: &str = "nessa://speech-model";
const TOKEN_HEADER: &str = "x-nessa-speech-token";

pub struct WindowTold(pub AppHandle);

impl ModelTold for WindowTold {
    fn told(&self, told: ToldModel) {
        if let Err(error) = self
            .0
            .emit_to(DESKTOP_WINDOW, MODEL_CHANGED, ModelWire::from(told))
        {
            eprintln!("[nessa] the window was not told about the speech model: {error}");
        }
    }
}

#[tauri::command]
pub(crate) fn speech_model_read(
    window: WebviewWindow,
    deps: State<'_, SpeechDeps>,
) -> Result<ModelWire, String> {
    only_desktop(&window)?;
    Ok(deps.model.told().into())
}

#[tauri::command]
pub(crate) fn speech_model_get(
    window: WebviewWindow,
    deps: State<'_, SpeechDeps>,
) -> Result<ModelWire, String> {
    only_desktop(&window)?;
    let (told, download) = deps.model.begin();
    if let Some(download) = download {
        let model = deps.model.clone();
        tauri::async_runtime::spawn_blocking(move || model.fetch(download));
    }
    Ok(told.into())
}

#[tauri::command]
pub(crate) fn speech_model_cancel(
    window: WebviewWindow,
    deps: State<'_, SpeechDeps>,
) -> Result<(), String> {
    only_desktop(&window)?;
    deps.model.cancel();
    Ok(())
}

fn may_speak(window: &WebviewWindow) -> Result<(), NotHeardWire> {
    only_desktop(window).map_err(|_| not_heard(NotHeard::NotOpen))
}

#[tauri::command]
pub(crate) fn speech_open(
    window: WebviewWindow,
    deps: State<'_, SpeechDeps>,
    token: String,
) -> Result<(), NotHeardWire> {
    may_speak(&window)?;
    deps.hearing.open(token).map_err(not_heard)
}

#[tauri::command]
pub(crate) fn speech_stop(
    window: WebviewWindow,
    deps: State<'_, SpeechDeps>,
    token: String,
) -> Result<(), NotHeardWire> {
    may_speak(&window)?;
    deps.hearing.stop(&token);
    Ok(())
}

fn sound(request: &Request<'_>) -> Result<(String, Vec<f32>), NotHeard> {
    let token = request
        .headers()
        .get(TOKEN_HEADER)
        .and_then(|value| value.to_str().ok())
        .ok_or(NotHeard::Malformed)?;
    let samples = match request.body() {
        InvokeBody::Raw(bytes) => samples(bytes)?,
        InvokeBody::Json(json) => {
            let bytes: Vec<u8> =
                serde_json::from_value(json.clone()).map_err(|_| NotHeard::Malformed)?;
            samples(&bytes)?
        }
    };
    Ok((token.to_owned(), samples))
}

#[tauri::command]
pub(crate) async fn speech_hear(
    window: WebviewWindow,
    deps: State<'_, SpeechDeps>,
    request: Request<'_>,
) -> Result<WordsWire, NotHeardWire> {
    may_speak(&window)?;
    let (token, samples) = sound(&request).map_err(not_heard)?;
    let heard = deps.hearing.hear(&token, samples).await;
    heard.map(WordsWire::from).map_err(not_heard)
}

#[tauri::command]
pub(crate) async fn speech_finish(
    window: WebviewWindow,
    deps: State<'_, SpeechDeps>,
    request: Request<'_>,
) -> Result<WordsWire, NotHeardWire> {
    may_speak(&window)?;
    let (token, samples) = sound(&request).map_err(not_heard)?;
    let heard = deps.hearing.finish(&token, samples).await;
    heard.map(WordsWire::from).map_err(not_heard)
}
