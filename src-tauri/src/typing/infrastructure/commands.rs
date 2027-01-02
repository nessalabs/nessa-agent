use std::sync::Arc;

use serde::Serialize;
use tauri::{State, WebviewWindow};

use crate::ask::infrastructure::AskDeps;
use crate::typing::application::{Fields, Reading, Request, Typed};
use crate::typing::domain::{around, Cannot, Lines};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadingWire {
    app: String,
    reading: u64,
    before: String,
    selected: String,
    after: String,
    is_cut: bool,
    lines: &'static str,
}

impl From<Reading> for ReadingWire {
    fn from(reading: Reading) -> Self {
        let near = around(&reading.look, crate::screen_limits::MAX_READ_CHARS);
        Self {
            reading: reading.number,
            before: near.before.into(),
            selected: near.selected.into(),
            after: near.after.into(),
            is_cut: near.is_cut,
            lines: match reading.look.lines {
                Lines::One => "one",
                Lines::Several => "several",
                Lines::Terminal => "terminal",
            },
            app: reading.app,
        }
    }
}

#[derive(Serialize)]
#[serde(tag = "outcome", rename_all = "camelCase")]
pub enum AnswerWire {
    Read { field: ReadingWire },
    Typed { field: ReadingWire },
    Refused { code: &'static str },
    Unsure,
}

impl From<Cannot> for AnswerWire {
    fn from(cannot: Cannot) -> Self {
        Self::Refused {
            code: cannot.code(),
        }
    }
}

async fn away_from_main<T: Send + 'static>(
    fields: Arc<Fields>,
    act: impl FnOnce(&Fields) -> T + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || act(&fields))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) fn screen_begin(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    ask: u64,
    turn: String,
) -> Result<(), String> {
    crate::window_policy::require_window_label(&window, crate::window_policy::MAIN_ONLY)?;
    deps.fields.begin(ask, &turn);
    Ok(())
}

#[tauri::command]
pub(crate) fn screen_carry(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    from: String,
    to: String,
) -> Result<(), String> {
    crate::window_policy::require_window_label(&window, crate::window_policy::MAIN_ONLY)?;
    deps.fields.carry(&from, &to);
    Ok(())
}

#[tauri::command]
pub(crate) fn screen_over(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    turn: String,
) -> Result<(), String> {
    crate::window_policy::require_window_label(&window, crate::window_policy::MAIN_ONLY)?;
    deps.fields.over(&turn);
    Ok(())
}

#[tauri::command]
pub(crate) async fn screen_read(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    turn: String,
) -> Result<AnswerWire, String> {
    crate::window_policy::require_window_label(&window, crate::window_policy::MAIN_ONLY)?;
    let read = away_from_main(deps.fields.clone(), move |fields| fields.read(&turn)).await?;
    Ok(match read {
        Ok(reading) => AnswerWire::Read {
            field: reading.into(),
        },
        Err(cannot) => cannot.into(),
    })
}

#[tauri::command]
pub(crate) async fn screen_type(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    turn: String,
    text: String,
    reading: u64,
    replace: Option<String>,
) -> Result<AnswerWire, String> {
    crate::window_policy::require_window_label(&window, crate::window_policy::MAIN_ONLY)?;
    let request = Request {
        text,
        reading,
        replace,
    };
    let typed = away_from_main(deps.fields.clone(), move |fields| {
        fields.type_in(&turn, &request)
    })
    .await?;
    Ok(match typed {
        Typed::Done(reading) => AnswerWire::Typed {
            field: reading.into(),
        },
        Typed::Refused(cannot) => cannot.into(),
        Typed::Unsure => AnswerWire::Unsure,
    })
}
