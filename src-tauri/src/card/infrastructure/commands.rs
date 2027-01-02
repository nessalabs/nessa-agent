use tauri::{AppHandle, State, WebviewWindow};

use super::wire::{AreaWire, PlaceWire};
use super::CARD_WINDOW;
use crate::ask::infrastructure::{settings_may_have_changed, AskDeps, CAN_WATCH_KEYS};
use crate::card::application::{Card, Drawn, Sizes, StepTo};
use crate::card::domain::Point;
use crate::composition::ShellDeps;
use crate::desktop_window::{only, only_desktop};
use crate::panel::MAIN_WINDOW;

fn only_ours(window: &WebviewWindow) -> Result<(), String> {
    only(window, MAIN_WINDOW)
        .or_else(|_| only(window, CARD_WINDOW))
        .or_else(|_| only_desktop(window))
}

#[tauri::command(async)]
pub(crate) fn card_text_size(
    window: WebviewWindow,
    shell: State<'_, ShellDeps>,
) -> Result<Option<u32>, String> {
    only_ours(&window)?;
    let panel = shell
        .settings
        .load_panel()
        .map_err(|error| error.to_string())?;
    Ok(CAN_WATCH_KEYS.then_some(panel.card_text_size))
}

#[tauri::command(async)]
pub(crate) fn set_card_text_size(
    window: WebviewWindow,
    app: AppHandle,
    shell: State<'_, ShellDeps>,
    size: u32,
) -> Result<(), String> {
    only_ours(&window)?;
    shell
        .settings
        .update(&mut |settings| settings.panel.card_text_size = size)
        .map_err(|error| error.to_string())?;
    settings_may_have_changed(&app);
    crate::roles::publish_state(&app);
    Ok(())
}

#[tauri::command]
pub(crate) fn card_draw(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    card: Option<Card>,
) -> Result<Drawn, String> {
    only(&window, MAIN_WINDOW)?;
    Ok(match card {
        Some(card) => deps.cards.show(card),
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
    near: Point,
) -> Result<Option<AreaWire>, String> {
    only(&window, MAIN_WINDOW)?;
    Ok(deps.cards.safe(&turn, near).map(Into::into))
}

#[tauri::command]
pub(crate) fn screen_is_one(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    one: Point,
    other: Point,
) -> Result<bool, String> {
    only(&window, MAIN_WINDOW)?;
    Ok(deps.cards.is_one_screen(one, other))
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
) -> Result<Option<Card>, String> {
    only(&window, CARD_WINDOW)?;
    Ok(deps.cards.shown())
}

#[tauri::command]
pub(crate) fn card_sized(
    window: WebviewWindow,
    deps: State<'_, AskDeps>,
    number: u64,
    sizes: Sizes,
) -> Result<Option<PlaceWire>, String> {
    only(&window, CARD_WINDOW)?;
    Ok(deps.cards.sized(number, &sizes).map(Into::into))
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
