use tauri::{State, WebviewWindow};

use super::wire::{AreaWire, CardWire, PlaceWire, PointWire, SizesWire};
use super::CARD_WINDOW;
use crate::ask::infrastructure::AskDeps;
use crate::card::application::{Drawn, StepTo};
use crate::panel::MAIN_WINDOW;

fn only(window: &WebviewWindow, label: &str) -> Result<(), String> {
    if window.label() == label {
        Ok(())
    } else {
        Err(format!("only the {label} window may call this"))
    }
}

#[tauri::command]
pub(crate) fn card_draw(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    card: Option<CardWire>,
) -> Result<Drawn, String> {
    only(&window, MAIN_WINDOW)?;
    Ok(match card {
        Some(card) => deps.cards.show(card.into()),
        None => {
            deps.cards.hide();
            Drawn::Shown
        }
    })
}

#[tauri::command]
pub(crate) fn screen_safe(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    turn: String,
    near: PointWire,
) -> Result<Option<AreaWire>, String> {
    only(&window, MAIN_WINDOW)?;
    Ok(deps.cards.safe(&turn, near.into()).map(Into::into))
}

#[tauri::command]
pub(crate) fn screen_is_one(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    one: PointWire,
    other: PointWire,
) -> Result<bool, String> {
    only(&window, MAIN_WINDOW)?;
    Ok(deps.cards.is_one_screen(one.into(), other.into()))
}

#[tauri::command]
pub(crate) fn card_takes_clicks(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
) -> Result<bool, String> {
    only(&window, MAIN_WINDOW)?;
    Ok(deps.cards.takes_clicks())
}

#[tauri::command]
pub(crate) fn card_now(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
) -> Result<Option<CardWire>, String> {
    only(&window, CARD_WINDOW)?;
    Ok(deps.cards.shown().map(Into::into))
}

#[tauri::command]
pub(crate) fn card_sized(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    number: u64,
    sizes: SizesWire,
) -> Result<Option<PlaceWire>, String> {
    only(&window, CARD_WINDOW)?;
    Ok(deps.cards.sized(number, &sizes.into()).map(Into::into))
}

#[tauri::command]
pub(crate) fn card_close(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    number: u64,
) -> Result<(), String> {
    only(&window, CARD_WINDOW)?;
    deps.cards.close(number);
    Ok(())
}

#[tauri::command]
pub(crate) fn card_pick(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    number: u64,
    label: String,
) -> Result<(), String> {
    only(&window, CARD_WINDOW)?;
    deps.cards.pick(number, label);
    Ok(())
}

#[tauri::command]
pub(crate) fn card_copy(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    number: u64,
) -> Result<(), String> {
    only(&window, CARD_WINDOW)?;
    deps.cards.copy(number)
}

#[tauri::command]
pub(crate) fn card_step(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    number: u64,
    to: StepTo,
) -> Result<(), String> {
    only(&window, CARD_WINDOW)?;
    deps.cards.step(number, to);
    Ok(())
}

#[tauri::command]
pub(crate) fn card_keys(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    number: u64,
) -> Result<bool, String> {
    only(&window, CARD_WINDOW)?;
    Ok(deps.cards.take_keys(number))
}

#[tauri::command]
pub(crate) fn card_reply(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    number: u64,
    text: String,
) -> Result<(), String> {
    only(&window, CARD_WINDOW)?;
    deps.cards.reply(number, text);
    Ok(())
}

#[tauri::command]
pub(crate) fn card_guess(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    number: u64,
    at: u32,
) -> Result<(), String> {
    only(&window, CARD_WINDOW)?;
    deps.cards.guess(number, at);
    Ok(())
}
