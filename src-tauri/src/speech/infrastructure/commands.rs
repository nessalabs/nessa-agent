use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

use super::wire::{not_heard, ModelWire, NotHeardWire, WordsWire};
use super::SpeechDeps;
use crate::speech::application::{ModelTold, ToldModel};
use crate::speech::domain::{samples, NotHeard};

const MODEL_CHANGED: &str = "nessa://speech-model";
const LISTENS_ELSEWHERE: &str = "nessa://speech-elsewhere";
const TOKEN_HEADER: &str = "x-nessa-speech-token";

pub struct WindowTold {
    pub app: AppHandle,
    pub windows: &'static [&'static str],
}

impl ModelTold for WindowTold {
    fn told(&self, told: ToldModel) {
        let told = ModelWire::from(told);
        for window in self.windows {
            if let Err(error) = self.app.emit_to(*window, MODEL_CHANGED, told.clone()) {
                crate::host_log::warn(format!(
                    "{window} was not told about the speech model: {error}"
                ));
            }
        }
    }
}

#[tauri::command(async)]
pub(crate) fn speech_model_read(
    window: WebviewWindow,
    deps: State<'_, SpeechDeps>,
) -> Result<ModelWire, String> {
    may_use(&window, &deps)?;
    Ok(deps.model.told().into())
}

#[tauri::command]
pub(crate) fn speech_model_get(
    window: WebviewWindow,
    deps: State<'_, SpeechDeps>,
) -> Result<ModelWire, String> {
    may_use(&window, &deps)?;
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
    may_use(&window, &deps)?;
    deps.model.cancel();
    Ok(())
}

fn may_use(window: &WebviewWindow, deps: &SpeechDeps) -> Result<(), String> {
    crate::window_policy::allow_window_label(window.label(), deps.windows).map_err(|_| {
        format!(
            "only these windows may call this: {}",
            deps.windows.join(", ")
        )
    })
}

fn may_speak(window: &WebviewWindow, deps: &SpeechDeps) -> Result<(), NotHeardWire> {
    may_use(window, deps).map_err(|_| not_heard(NotHeard::NotOpen))
}

#[tauri::command]
pub(crate) fn speech_open(
    window: WebviewWindow,
    deps: State<'_, SpeechDeps>,
    token: String,
) -> Result<(), NotHeardWire> {
    may_speak(&window, &deps)?;
    let elsewhere = deps
        .hearing
        .open(window.label(), token)
        .map_err(not_heard)?;
    for other in elsewhere {
        if let Err(error) = window.app_handle().emit_to(&other, LISTENS_ELSEWHERE, ()) {
            crate::host_log::warn(format!(
                "{other} was not told that another window listens: {error}"
            ));
        }
    }
    Ok(())
}

#[tauri::command]
pub(crate) fn speech_stop(
    window: WebviewWindow,
    deps: State<'_, SpeechDeps>,
    token: String,
) -> Result<(), NotHeardWire> {
    may_speak(&window, &deps)?;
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
    may_speak(&window, &deps)?;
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
    may_speak(&window, &deps)?;
    let (token, samples) = sound(&request).map_err(not_heard)?;
    let heard = deps.hearing.finish(&token, samples).await;
    heard.map(WordsWire::from).map_err(not_heard)
}
