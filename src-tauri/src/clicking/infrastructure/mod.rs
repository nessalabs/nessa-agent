pub(crate) mod commands;
#[cfg(target_os = "macos")]
mod macos;

use std::sync::{Arc, OnceLock, Weak};

use tauri::AppHandle;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Shortcut, ShortcutState};

use super::application::{Clicks, Said, Thing, Things};
use crate::card::application::Cards;
use crate::card::domain::Point;
use crate::host_log;
use crate::typing::application::Fields;
use crate::typing::domain::Cannot;
use crate::typing::infrastructure::now_ms;

type Heard = Arc<OnceLock<Weak<Clicks>>>;

struct ThisMac {
    app: AppHandle,
    heard: Heard,
}

fn answers() -> [(Shortcut, Said); 2] {
    [
        (Shortcut::new(None, Code::Escape), Said::No),
        (Shortcut::new(None, Code::Tab), Said::Yes),
    ]
}

impl ThisMac {
    fn hear(&self, shortcut: Shortcut, said: Said) -> bool {
        let heard = self.heard.clone();
        let taken = self
            .app
            .global_shortcut()
            .on_shortcut(shortcut, move |_, _, event| {
                if event.state() == ShortcutState::Pressed {
                    if let Some(clicks) = heard.get().and_then(Weak::upgrade) {
                        clicks.says(None, said);
                    }
                }
            });
        if let Err(error) = &taken {
            host_log::warn(format!("a click can't be answered by key: {error}"));
        }
        taken.is_ok()
    }
}

impl Things for ThisMac {
    fn at(&self, process: i32, spot: Point) -> Result<Arc<dyn Thing>, Cannot> {
        #[cfg(target_os = "macos")]
        return macos::thing_at(process, spot);
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (process, spot);
            Err(Cannot::NotAllowed)
        }
    }

    fn keys_held(&self) -> bool {
        #[cfg(target_os = "macos")]
        return macos::keys_held();
        #[cfg(not(target_os = "macos"))]
        false
    }

    fn presses(&self) -> u32 {
        #[cfg(target_os = "macos")]
        return macos::all_presses();
        #[cfg(not(target_os = "macos"))]
        0
    }

    fn take_answer_keys(&self) -> bool {
        let is_taken = answers()
            .into_iter()
            .all(|(shortcut, said)| self.hear(shortcut, said));
        if !is_taken {
            self.give_back_answer_keys();
        }
        is_taken
    }

    fn give_back_answer_keys(&self) {
        let keys = self.app.global_shortcut();
        for (shortcut, _) in answers() {
            if keys.is_registered(shortcut) {
                if let Err(error) = keys.unregister(shortcut) {
                    host_log::warn(format!("a key was not given back: {error}"));
                }
            }
        }
    }

    fn now_ms(&self) -> u64 {
        now_ms()
    }
}

pub fn clicks(app: &AppHandle, fields: Arc<Fields>, cards: Arc<Cards>) -> Arc<Clicks> {
    let heard = Heard::default();
    let things = ThisMac {
        app: app.clone(),
        heard: heard.clone(),
    };
    let clicks = Arc::new(Clicks::new(Arc::new(things), fields, cards));
    let _ = heard.set(Arc::downgrade(&clicks));
    clicks
}

pub fn tick(clicks: &Arc<Clicks>) {
    if !clicks.tick() {
        return;
    }
    let clicks = clicks.clone();
    let pressing = std::thread::Builder::new()
        .name("click".into())
        .spawn(move || clicks.press());
    if let Err(error) = pressing {
        host_log::warn(format!("a click was not made: {error}"));
    }
}
