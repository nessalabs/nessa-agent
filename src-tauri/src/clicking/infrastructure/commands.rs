use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{State, WebviewWindow};

use crate::ask::infrastructure::AskDeps;
use crate::card::infrastructure::{wire::PointWire, CARD_WINDOW};
use crate::clicking::application::{Answer, Ask, By, End, Ending, Found, Said};
use crate::clicking::domain::Kind;
use crate::panel::MAIN_WINDOW;

#[derive(Default)]
pub(crate) struct Endings(Mutex<Option<(u64, Ending)>>);

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum KindWire {
    Asked,
    Unsure,
    Changes,
}

impl From<KindWire> for Kind {
    fn from(kind: KindWire) -> Self {
        match kind {
            KindWire::Asked => Self::Asked,
            KindWire::Unsure => Self::Unsure,
            KindWire::Changes => Self::Changes,
        }
    }
}

impl From<Kind> for KindWire {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Asked => Self::Asked,
            Kind::Unsure => Self::Unsure,
            Kind::Changes => Self::Changes,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FoundWire {
    name: String,
    kind: KindWire,
}

#[derive(Serialize)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum ClickWire {
    Clicked { by: By },
    Refused { code: &'static str },
    Unsure { by: By },
    Waits { click: u64 },
}

#[derive(Serialize)]
pub(crate) struct AnswerWire {
    #[serde(flatten)]
    answer: ClickWire,
    found: Option<FoundWire>,
}

impl From<End> for ClickWire {
    fn from(end: End) -> Self {
        match end {
            End::Clicked(by) => Self::Clicked { by },
            End::Refused(cannot) => Self::Refused {
                code: cannot.code(),
            },
            End::Unsure(by) => Self::Unsure { by },
        }
    }
}

fn only(window: &WebviewWindow, label: &str) -> Result<(), String> {
    if window.label() == label {
        Ok(())
    } else {
        Err(format!("only the {label} window may click for the person"))
    }
}

#[derive(Deserialize)]
pub(crate) struct AskWire {
    near: PointWire,
    at: PointWire,
    name: String,
    kind: KindWire,
}

#[tauri::command]
pub(crate) async fn screen_click(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    endings: State<'_, Endings>,
    turn: String,
    ask: AskWire,
) -> Result<AnswerWire, String> {
    only(&window, MAIN_WINDOW)?;
    let AskDeps { cards, clicks, .. } = deps.inner().clone();
    let AskWire {
        near,
        at,
        name,
        kind,
    } = ask;
    let ask = Ask {
        turn,
        spot: cards.spot(near.into(), at.into()),
        name,
        kind: kind.into(),
    };
    let (answer, found) = tauri::async_runtime::spawn_blocking(move || clicks.ask(&ask))
        .await
        .map_err(|error| error.to_string())?;
    let answer = match answer {
        Answer::Ended(end) => end.into(),
        Answer::Waits { click, ending } => {
            let mut endings = endings.0.lock().unwrap_or_else(|held| held.into_inner());
            *endings = Some((click, ending));
            ClickWire::Waits { click }
        }
    };
    let found = found.map(|Found { name, kind }| FoundWire {
        name,
        kind: kind.into(),
    });
    Ok(AnswerWire { answer, found })
}

#[tauri::command]
pub(crate) async fn screen_click_ended(
    window: WebviewWindow,
    endings: State<'_, Endings>,
    click: u64,
) -> Result<ClickWire, String> {
    only(&window, MAIN_WINDOW)?;
    let ending = {
        let mut endings = endings.0.lock().unwrap_or_else(|held| held.into_inner());
        endings.take_if(|(waits, _)| *waits == click)
    };
    let (_, ending) = ending.ok_or("no such click waits")?;
    ending
        .await
        .map(Into::into)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) fn card_click(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    number: u64,
    is_yes: bool,
) -> Result<(), String> {
    only(&window, CARD_WINDOW)?;
    if let Some(click) = deps.cards.click_on(number) {
        let said = if is_yes { Said::Yes } else { Said::No };
        deps.clicks.says(Some(click), said);
    }
    Ok(())
}
