use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use nessa_browser_contracts::everyday::{
    Ask, Fingers, GestureDesk, Hold, PageAnswer, Stroke, SwipeWay, Told,
};
use tauri::{Emitter, WebviewWindow};

use super::{Browser, BrowserCommands, Request};
use crate::host::BROWSER_SWIPE;

#[cfg(target_os = "macos")]
#[path = "swipe/macos.rs"]
mod native;
#[cfg(not(target_os = "macos"))]
#[path = "swipe/none.rs"]
mod native;

#[derive(Clone)]
pub(super) struct Swipes(Rc<Shared>);

struct Shared {
    commands: BrowserCommands,
    desk: RefCell<GestureDesk>,
    panes: RefCell<HashMap<String, Pane>>,
    trackpad: RefCell<Option<native::Trackpad>>,
}

struct Pane {
    window: WebviewWindow,
    place: native::Place,
}

impl Swipes {
    pub(super) fn new(commands: BrowserCommands) -> Self {
        Self(Rc::new(Shared {
            commands,
            desk: RefCell::default(),
            panes: RefCell::default(),
            trackpad: RefCell::default(),
        }))
    }

    pub(super) fn opened(&self, key: &str, window: &WebviewWindow, view: &Browser) {
        self.0.panes.borrow_mut().insert(
            key.to_owned(),
            Pane {
                window: window.clone(),
                place: native::Place::of(view),
            },
        );
        self.0
            .trackpad
            .borrow_mut()
            .get_or_insert_with(|| native::Trackpad::listen(Rc::downgrade(&self.0)));
    }

    pub(super) fn closed(&self, key: &str) {
        let ended = self.0.desk.borrow_mut().closed(key);
        if let Some(told) = ended {
            self.0.tell(&told);
        }
        let mut panes = self.0.panes.borrow_mut();
        panes.remove(key);
        if panes.is_empty() {
            self.0.trackpad.take();
        }
    }

    pub(super) fn hold(&self, key: &str, hold: Option<Hold>) {
        self.0.desk.borrow_mut().hold(key, hold);
    }

    pub(super) fn answered(&self, gesture: u64, raw: &str) {
        let told = self.0.desk.borrow_mut().answered(gesture, answer_of(raw));
        for one in told {
            self.0.tell(&one);
        }
    }
}

impl Shared {
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    fn moved(&self, stroke: Stroke, over: impl Fn(&native::Place, bool) -> bool) -> bool {
        let key = matches!(stroke.fingers, Fingers::Resting | Fingers::Began)
            .then(|| {
                let desk = self.desk.borrow();
                self.panes
                    .borrow()
                    .iter()
                    .find(|(key, pane)| over(&pane.place, desk.hold_on(key).is_some()))
                    .map(|(key, _)| key.clone())
            })
            .flatten();
        let judged = self.desk.borrow_mut().stroke(key.as_deref(), stroke);
        if let Some(ask) = judged.ask {
            self.commands.enqueue(Request::SwipeAsk(ask));
        }
        if let Some(told) = &judged.tell {
            self.tell(told);
        }
        judged.swallow
    }

    fn tell(&self, told: &Told) {
        let Some(window) = self
            .panes
            .borrow()
            .get(&told.key)
            .map(|pane| pane.window.clone())
        else {
            return;
        };
        let _ = window.emit(
            BROWSER_SWIPE,
            serde_json::json!({
                "key": told.key,
                "fingers": fingers_name(told.fingers),
                "dx": told.dx,
                "dy": told.dy,
            }),
        );
    }
}

fn fingers_name(fingers: Fingers) -> &'static str {
    match fingers {
        Fingers::Resting => "resting",
        Fingers::Began => "began",
        Fingers::Moved => "moved",
        Fingers::Lifted => "lifted",
        Fingers::Cancelled => "cancelled",
        Fingers::Gliding => "gliding",
    }
}

pub(super) fn page_script() -> &'static str {
    include_str!("../browser-swipe.js")
}

pub(super) fn ask_script(ask: &Ask) -> String {
    format!(
        "globalThis.nessaSwipe?.({}, {}) ?? \"unheard\"",
        ask.way == SwipeWay::Back,
        ask.since.ceil(),
    )
}

fn answer_of(raw: &str) -> PageAnswer {
    match raw.trim_matches('"') {
        "free" => PageAnswer::Free,
        "taken" => PageAnswer::Taken,
        _ => PageAnswer::Unheard,
    }
}

#[cfg(test)]
mod tests {
    use super::{answer_of, ask_script};
    use nessa_browser_contracts::everyday::{Ask, PageAnswer, SwipeWay};

    #[test]
    fn spec_pageswipe_001_only_a_page_that_says_free_gives_up_its_gesture() {
        assert_eq!(answer_of("\"free\""), PageAnswer::Free);
        assert_eq!(answer_of("\"taken\""), PageAnswer::Taken);
        for raw in ["", "null", "\"unheard\"", "\"FREE\"", "{}"] {
            assert_eq!(answer_of(raw), PageAnswer::Unheard);
        }
    }

    #[test]
    fn spec_pageswipe_001_the_question_carries_the_way_and_the_gestures_age() {
        let ask = |way| {
            ask_script(&Ask {
                gesture: 1,
                key: "page".to_owned(),
                way,
                since: 12.3,
            })
        };
        assert!(ask(SwipeWay::Back).contains("(true, 13)"));
        assert!(ask(SwipeWay::Forward).contains("(false, 13)"));
    }
}
