use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Emitter, State};

use super::wire::{not_heard, ModelWire, NotHeardWire, WordsWire};
use super::SpeechDeps;
use crate::desktop_window::DESKTOP_WINDOW;
use crate::speech::application::ModelTold;
use crate::speech::domain::{samples, NotHeard, SpeechModelState};

const MODEL_CHANGED: &str = "nessa://speech-model";
const TOKEN_HEADER: &str = "x-nessa-speech-token";

pub struct WindowTold(pub AppHandle);

impl ModelTold for WindowTold {
    fn told(&self, state: SpeechModelState) {
        if let Err(error) = self
            .0
            .emit_to(DESKTOP_WINDOW, MODEL_CHANGED, ModelWire::from(state))
        {
            eprintln!("[nessa] the window was not told about the speech model: {error}");
        }
    }
}

#[tauri::command]
pub(crate) fn speech_model_read(deps: State<'_, SpeechDeps>) -> ModelWire {
    deps.model.state().into()
}

#[tauri::command]
pub(crate) fn speech_model_get(deps: State<'_, SpeechDeps>) -> ModelWire {
    let (state, download) = deps.model.begin();
    if let Some(download) = download {
        let model = deps.model.clone();
        tauri::async_runtime::spawn_blocking(move || {
            tauri::async_runtime::block_on(model.fetch(download));
        });
    }
    state.into()
}

#[tauri::command]
pub(crate) fn speech_model_cancel(deps: State<'_, SpeechDeps>) {
    deps.model.cancel();
}

#[tauri::command]
pub(crate) fn speech_open(deps: State<'_, SpeechDeps>, token: String) -> Result<(), NotHeardWire> {
    deps.hearing.open(token).map_err(not_heard)
}

#[tauri::command]
pub(crate) fn speech_stop(deps: State<'_, SpeechDeps>, token: String) {
    deps.hearing.stop(&token);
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
    deps: State<'_, SpeechDeps>,
    request: Request<'_>,
) -> Result<WordsWire, NotHeardWire> {
    let (token, samples) = sound(&request).map_err(not_heard)?;
    let heard = deps.hearing.hear(&token, samples).await;
    heard.map(WordsWire::from).map_err(not_heard)
}

#[tauri::command]
pub(crate) async fn speech_finish(
    deps: State<'_, SpeechDeps>,
    request: Request<'_>,
) -> Result<WordsWire, NotHeardWire> {
    let (token, samples) = sound(&request).map_err(not_heard)?;
    let heard = deps.hearing.finish(&token, samples).await;
    heard.map(WordsWire::from).map_err(not_heard)
}
