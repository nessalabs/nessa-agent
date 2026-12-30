mod rule;
mod sessions;

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tauri::async_runtime::{channel, spawn, spawn_blocking};
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::composition::SavingDeps;
pub(crate) use rule::suggested_name;
pub use rule::SaveDestination;
use rule::{Begun, Chosen, FileNotSaved, NotSavedReason, LARGEST_PART_BYTES};
pub use sessions::SaveSessions;

pub const TOKEN_HEADER: &str = "x-nessa-save-token";

const IDLE_CHECK: Duration = Duration::from_secs(15);

struct NativeDestination(AppHandle);

impl SaveDestination for NativeDestination {
    fn choose(&self, name: String) -> Pin<Box<dyn Future<Output = Chosen> + Send>> {
        let app = self.0.clone();
        Box::pin(async move {
            let (answered, mut answer) = channel(1);
            app.dialog()
                .file()
                .set_file_name(name)
                .save_file(move |chosen| {
                    let _ = answered.try_send(chosen);
                });
            let Some(chosen) = answer.recv().await else {
                return Chosen::Unavailable("the save dialog did not open".to_string());
            };
            let Some(chosen) = chosen else {
                return Chosen::Cancelled;
            };
            match chosen.into_path() {
                Ok(path) => Chosen::Path(path),
                Err(error) => Chosen::Unavailable(format!(
                    "the save dialog answered with something that is not a path on this \
                     machine: {error}"
                )),
            }
        })
    }
}

pub fn save_destination(app: &AppHandle) -> Arc<dyn SaveDestination> {
    Arc::new(NativeDestination(app.clone()))
}

pub fn save_sessions() -> Arc<SaveSessions> {
    Arc::new(SaveSessions::default())
}

fn new_token() -> Result<String, FileNotSaved> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|error| {
        FileNotSaved::new(
            NotSavedReason::NotWritten,
            format!("no randomness: {error}"),
        )
    })?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

async fn begun(
    destination: &dyn SaveDestination,
    sessions: &SaveSessions,
    name: &str,
    token: String,
    now: Instant,
) -> Result<Begun, FileNotSaved> {
    match destination.choose(suggested_name(name)).await {
        Chosen::Cancelled => Ok(Begun::Cancelled),
        Chosen::Unavailable(detail) => Err(FileNotSaved::new(NotSavedReason::NoDialog, detail)),
        Chosen::Path(target) => {
            sessions.open(target, &token, now)?;
            Ok(Begun::Open { token })
        }
    }
}

fn part_bytes(body: &InvokeBody, most: usize) -> Result<Vec<u8>, FileNotSaved> {
    let too_large = |size: usize| {
        FileNotSaved::new(
            NotSavedReason::TooLarge,
            format!("a part of {size} bytes is more than the {most} one part takes"),
        )
    };
    match body {
        InvokeBody::Raw(bytes) if bytes.len() > most => Err(too_large(bytes.len())),
        InvokeBody::Raw(bytes) => Ok(bytes.clone()),
        InvokeBody::Json(serde_json::Value::Array(items)) if items.len() > most => {
            Err(too_large(items.len()))
        }
        InvokeBody::Json(serde_json::Value::Array(items)) => items
            .iter()
            .map(|item| {
                item.as_u64()
                    .and_then(|byte| u8::try_from(byte).ok())
                    .ok_or_else(|| {
                        FileNotSaved::new(
                            NotSavedReason::Malformed,
                            "the part's bytes were not all bytes",
                        )
                    })
            })
            .collect(),
        InvokeBody::Json(_) => Err(FileNotSaved::new(
            NotSavedReason::Malformed,
            "the part was not sent as bytes",
        )),
    }
}

fn logged<T>(outcome: Result<T, FileNotSaved>) -> Result<T, FileNotSaved> {
    if let Err(refusal) = &outcome {
        eprintln!(
            "[nessa] a file was not saved ({:?}): {}",
            refusal.reason, refusal.detail
        );
    }
    outcome
}

async fn on_disk<T: Send + 'static>(
    step: impl FnOnce() -> Result<T, FileNotSaved> + Send + 'static,
) -> Result<T, FileNotSaved> {
    spawn_blocking(step).await.unwrap_or_else(|error| {
        Err(FileNotSaved::new(
            NotSavedReason::NotWritten,
            error.to_string(),
        ))
    })
}

fn let_go_when_idle(sessions: Arc<SaveSessions>, token: String) {
    spawn(async move {
        loop {
            nessa_timer::clock::sleep(IDLE_CHECK).await;
            if !sessions.sweep(nessa_timer::clock::os::now(), &token) {
                break;
            }
        }
    });
}

#[tauri::command]
pub async fn save_file_begin(
    window: tauri::WebviewWindow,
    name: String,
    deps: State<'_, SavingDeps>,
) -> Result<Begun, FileNotSaved> {
    crate::window_policy::require_window_label(
        &window,
        crate::window_policy::CONVERSATION_WINDOWS,
    )
    .map_err(|error| FileNotSaved::new(NotSavedReason::NoDialog, error))?;
    let token = new_token()?;
    let sessions = deps.save_sessions.clone();
    let outcome = begun(
        &*deps.save_destination,
        &sessions,
        &name,
        token,
        nessa_timer::clock::os::now(),
    )
    .await;
    if let Ok(Begun::Open { token }) = &outcome {
        let_go_when_idle(sessions, token.clone());
    }
    logged(outcome)
}

#[tauri::command]
pub async fn save_file_part(
    window: tauri::WebviewWindow,
    request: Request<'_>,
    deps: State<'_, SavingDeps>,
) -> Result<(), FileNotSaved> {
    crate::window_policy::require_window_label(
        &window,
        crate::window_policy::CONVERSATION_WINDOWS,
    )
    .map_err(|error| FileNotSaved::new(NotSavedReason::NotOpen, error))?;
    let outcome = async {
        let token = request
            .headers()
            .get(TOKEN_HEADER)
            .and_then(|value| value.to_str().ok())
            .map(str::to_string)
            .ok_or_else(|| FileNotSaved::new(NotSavedReason::Malformed, "no save token"))?;
        let bytes = part_bytes(request.body(), LARGEST_PART_BYTES)?;
        let sessions = deps.save_sessions.clone();
        on_disk(move || sessions.part(&token, &bytes, nessa_timer::clock::os::now())).await
    }
    .await;
    logged(outcome)
}

#[tauri::command]
pub async fn save_file_finish(
    window: tauri::WebviewWindow,
    token: String,
    deps: State<'_, SavingDeps>,
) -> Result<(), FileNotSaved> {
    crate::window_policy::require_window_label(
        &window,
        crate::window_policy::CONVERSATION_WINDOWS,
    )
    .map_err(|error| FileNotSaved::new(NotSavedReason::NotOpen, error))?;
    let sessions = deps.save_sessions.clone();
    logged(on_disk(move || sessions.finish(&token)).await)
}

#[tauri::command]
pub async fn save_file_abort(
    window: tauri::WebviewWindow,
    token: String,
    deps: State<'_, SavingDeps>,
) -> Result<(), FileNotSaved> {
    crate::window_policy::require_window_label(
        &window,
        crate::window_policy::CONVERSATION_WINDOWS,
    )
    .map_err(|error| FileNotSaved::new(NotSavedReason::NotOpen, error))?;
    let sessions = deps.save_sessions.clone();
    on_disk(move || {
        sessions.abort(&token);
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Answering {
        answer: Chosen,
        suggested: Mutex<Vec<String>>,
    }

    impl SaveDestination for Answering {
        fn choose(&self, name: String) -> Pin<Box<dyn Future<Output = Chosen> + Send>> {
            self.suggested.lock().unwrap().push(name);
            let answer = self.answer.clone();
            Box::pin(async move { answer })
        }
    }

    fn answering(answer: Chosen) -> Answering {
        Answering {
            answer,
            suggested: Mutex::new(Vec::new()),
        }
    }

    fn block_on<F: Future>(future: F) -> F::Output {
        use std::task::{Context, Poll, Waker};
        let mut future = std::pin::pin!(future);
        match future
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
        {
            Poll::Ready(output) => output,
            Poll::Pending => panic!("a substitute dialog waited"),
        }
    }

    #[test]
    fn begins_a_save_where_the_person_chose_under_the_cleaned_name() {
        let folder = tempfile::tempdir().unwrap();
        let target = folder.path().join("chosen.png");
        let dialog = answering(Chosen::Path(target.clone()));
        let sessions = SaveSessions::default();
        let now = Instant::now();
        let outcome = block_on(begun(
            &dialog,
            &sessions,
            "../../.ssh/chart.png",
            "t".into(),
            now,
        ));
        assert_eq!(outcome, Ok(Begun::Open { token: "t".into() }));
        assert_eq!(*dialog.suggested.lock().unwrap(), ["chart.png"]);
        sessions.part("t", b"\x89PNG", now).unwrap();
        sessions.finish("t").unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"\x89PNG");
    }

    #[test]
    fn opens_nothing_when_the_person_cancels_or_no_dialog_comes_up() {
        let folder = tempfile::tempdir().unwrap();
        let sessions = SaveSessions::default();
        let cancelled = block_on(begun(
            &answering(Chosen::Cancelled),
            &sessions,
            "a.txt",
            "t".into(),
            Instant::now(),
        ));
        assert_eq!(cancelled, Ok(Begun::Cancelled));
        let unavailable = block_on(begun(
            &answering(Chosen::Unavailable("no window".into())),
            &sessions,
            "a.txt",
            "u".into(),
            Instant::now(),
        ));
        assert_eq!(unavailable.unwrap_err().reason, NotSavedReason::NoDialog);
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
        assert_eq!(
            sessions.part("t", b"a", Instant::now()).unwrap_err().reason,
            NotSavedReason::NotOpen
        );
    }

    #[test]
    fn takes_a_part_raw_or_as_the_fallback_s_json_array() {
        assert_eq!(
            part_bytes(&InvokeBody::Raw(vec![1, 2, 255]), 10),
            Ok(vec![1, 2, 255])
        );
        assert_eq!(
            part_bytes(&InvokeBody::Json(serde_json::json!([1, 2, 255])), 10),
            Ok(vec![1, 2, 255])
        );
    }

    #[test]
    fn refuses_a_part_past_the_bound_however_it_came() {
        let raw = part_bytes(&InvokeBody::Raw(vec![0; 11]), 10).unwrap_err();
        assert_eq!(raw.reason, NotSavedReason::TooLarge);
        let json = part_bytes(&InvokeBody::Json(serde_json::json!(vec![0; 11])), 10).unwrap_err();
        assert_eq!(json.reason, NotSavedReason::TooLarge);
        let over =
            serde_json::Value::Array(vec![serde_json::Value::from(0u8); LARGEST_PART_BYTES + 1]);
        let refusal = part_bytes(&InvokeBody::Json(over), LARGEST_PART_BYTES).unwrap_err();
        assert_eq!(refusal.reason, NotSavedReason::TooLarge);
    }

    #[test]
    fn refuses_json_that_is_not_bytes() {
        for body in [
            serde_json::json!([1, 256]),
            serde_json::json!([1, -1]),
            serde_json::json!([1, "2"]),
            serde_json::json!({ "bytes": [1] }),
            serde_json::json!("AQI="),
        ] {
            let refusal = part_bytes(&InvokeBody::Json(body.clone()), 10).unwrap_err();
            assert_eq!(refusal.reason, NotSavedReason::Malformed, "for {body}");
        }
    }

    #[test]
    fn mints_a_fresh_token_each_time() {
        let one = new_token().unwrap();
        assert_eq!(one.len(), 32);
        assert!(one.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert_ne!(one, new_token().unwrap());
    }
}
