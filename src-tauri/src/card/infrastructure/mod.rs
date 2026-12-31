pub(crate) mod commands;
pub(crate) mod wire;

use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewWindow};

use self::wire::{CardWire, PointWire};
use super::application::{Card, Cards, Surface, Told};
use super::domain::{Point, Rect, Screen, Sight};

use crate::panel::MAIN_WINDOW;
use crate::typing::application::Fields;
use crate::{host, host_log, platform};

pub const CARD_WINDOW: &str = "card";

struct NativeCard {
    app: AppHandle,
    fields: Arc<Fields>,
}

impl NativeCard {
    fn with(&self, what: &str, act: impl FnOnce(&WebviewWindow) -> Result<(), String>) {
        let done = self
            .app
            .get_webview_window(CARD_WINDOW)
            .ok_or_else(|| "there is no such window".to_owned())
            .and_then(|window| act(&window));
        if let Err(error) = done {
            host_log::warn(format!("could not {what} the card: {error}"));
        }
    }

    fn tell(&self, window: &str, event: &str, told: impl Serialize + Clone) {
        if let Err(error) = self.app.emit_to(window, event, told) {
            host_log::warn(format!("could not tell {window} about a card: {error}"));
        }
    }
}

fn in_points(
    position: tauri::PhysicalPosition<i32>,
    size: tauri::PhysicalSize<u32>,
    scale: f64,
) -> Rect {
    let LogicalPosition { x, y } = position.to_logical(scale);
    let LogicalSize { width, height } = size.to_logical(scale);
    Rect {
        x,
        y,
        width,
        height,
    }
}

impl Surface for NativeCard {
    fn screens(&self) -> Vec<Screen> {
        let main = self.app.primary_monitor().ok().flatten();
        let all = self.app.available_monitors().unwrap_or_default();
        main.into_iter()
            .chain(all)
            .map(|monitor| {
                let scale = monitor.scale_factor();
                let free = monitor.work_area();
                Screen {
                    all: in_points(*monitor.position(), *monitor.size(), scale),
                    free: in_points(free.position, free.size, scale),
                }
            })
            .collect()
    }

    fn mouse(&self) -> Option<Point> {
        #[cfg(target_os = "macos")]
        return crate::ask::infrastructure::macos::pointer();
        #[cfg(not(target_os = "macos"))]
        None
    }

    fn is_pressed(&self) -> bool {
        #[cfg(target_os = "macos")]
        return crate::ask::infrastructure::macos::is_pressed();
        #[cfg(not(target_os = "macos"))]
        false
    }

    fn pictured(&self, turn: &str) -> Vec<Sight> {
        self.fields.pictured(turn)
    }

    fn sight(&self) -> Sight {
        self.fields.sight()
    }

    fn draw(&self, card: Option<&Card>) {
        self.tell(CARD_WINDOW, host::CARD, card.cloned().map(CardWire::from));
    }

    fn put(&self, window: Rect) {
        self.with("place", |card| {
            card.set_size(LogicalSize::new(window.width, window.height))
                .and_then(|()| card.set_position(LogicalPosition::new(window.x, window.y)))
                .map_err(|error| error.to_string())
        });
    }

    fn show(&self) {
        self.with("show", |card| platform::current().show_quietly(card));
    }

    fn hide(&self) {
        self.with("hide", |card| {
            card.hide().map_err(|error| error.to_string())
        });
    }

    fn take_clicks(&self, takes: bool) {
        self.with("change who gets clicks on", |card| {
            card.set_ignore_cursor_events(!takes)
                .map_err(|error| error.to_string())
        });
    }

    fn take_keys(&self) {
        self.with("type on", |card| platform::current().take_keys(card));
    }

    fn has_keys(&self) -> bool {
        self.app
            .get_webview_window(CARD_WINDOW)
            .is_some_and(|card| platform::current().has_keys(&card))
    }

    fn give_back_keys(&self) {
        self.with("stop typing on", |card| {
            platform::current().give_back_keys(card)
        });
    }

    fn mouse_at(&self, at: Option<Point>) {
        self.tell(CARD_WINDOW, host::CARD_MOUSE, at.map(PointWire::from));
    }

    fn tell_panel(&self, told: Told) {
        if let Told::MovedOn { number } = told {
            host_log::warn(format!(
                "the marks of card {number} are not shown: what is under them is not what the picture showed"
            ));
        }
        self.tell(MAIN_WINDOW, host::CARD_TOLD, told);
    }

    fn copy(&self, words: &str) -> bool {
        self.fields.person_copies(words)
    }
}

pub fn cards(app: &AppHandle, fields: Arc<Fields>) -> Cards {
    let app = app.clone();
    Cards::new(Arc::new(NativeCard { app, fields }))
}

pub fn make_quiet(app: &AppHandle, cards: &Cards) {
    let Some(window) = app.get_webview_window(CARD_WINDOW) else {
        return;
    };
    platform::current().float_beside_fullscreen(&window);
    if let Err(error) = window.set_ignore_cursor_events(true) {
        host_log::warn(format!("the card takes clicks at all times: {error}"));
    }
    match platform::current().take_clicks_quietly(&window) {
        Ok(()) => cards.may_take_clicks(),
        Err(error) => host_log::warn(format!("the card only shows lines: {error}")),
    }
}
