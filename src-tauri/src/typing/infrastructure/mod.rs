pub(crate) mod commands;
#[cfg(target_os = "macos")]
pub(crate) mod element;
#[cfg(target_os = "macos")]
pub(crate) mod macos;
#[cfg(any(target_os = "macos", test))]
mod text;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use tauri::AppHandle;

use super::application::{FieldFinder, Fields};
use crate::host_log;

const NOTHING_HELD: u64 = 0;

struct Finder {
    fields: Arc<Fields>,
    holding: Arc<AtomicU64>,
}

impl FieldFinder for Finder {
    fn held(&self, ask: u64) {
        self.holding.store(ask, Ordering::SeqCst);
        let (fields, holding) = (self.fields.clone(), self.holding.clone());
        let presses = fields.presses();
        let finding = std::thread::Builder::new()
            .name("find-field".into())
            .spawn(move || fields.find(ask, presses, &|| holding.load(Ordering::SeqCst) == ask));
        if let Err(error) = finding {
            host_log::warn(format!("the field of an ask is not looked for: {error}"));
        }
    }

    fn let_go(&self) {
        self.holding.store(NOTHING_HELD, Ordering::SeqCst);
    }
}

pub fn finder(fields: Arc<Fields>) -> Arc<dyn FieldFinder> {
    Arc::new(Finder {
        fields,
        holding: Arc::new(AtomicU64::new(NOTHING_HELD)),
    })
}

#[cfg(target_os = "macos")]
pub fn fields(app: &AppHandle) -> Arc<Fields> {
    Arc::new(Fields::new(Arc::new(macos::ThisMac::new(app.clone()))))
}

#[cfg(not(target_os = "macos"))]
pub fn fields(_: &AppHandle) -> Arc<Fields> {
    Arc::new(Fields::new(Arc::new(elsewhere::NoMac)))
}

#[cfg(not(target_os = "macos"))]
mod elsewhere {
    use crate::card::domain::Sight;
    use crate::typing::application::{Copied, Front, Mac};
    use crate::typing::domain::Cannot;

    pub(super) struct NoMac;

    impl Mac for NoMac {
        fn front(&self) -> Option<Front> {
            None
        }
        fn seen_app(&self) -> Option<String> {
            None
        }
        fn sight(&self) -> Sight {
            Sight::default()
        }
        fn front_process(&self) -> Option<i32> {
            None
        }
        fn runs(&self, _: i32) -> bool {
            false
        }
        fn presses(&self) -> u32 {
            0
        }
        fn copies(&self) -> u64 {
            0
        }
        fn copied(&self) -> Result<Copied, Cannot> {
            Err(Cannot::ClipboardNotKept)
        }
        fn copy(&self, _: &str) -> u64 {
            0
        }
        fn put_back(&self, _: Copied) {}
        fn copy_for_person(&self, _: &str) -> bool {
            false
        }
        fn paste(&self) -> bool {
            false
        }
        fn tick(&self) {
            super::rest();
        }
        fn now_ms(&self) -> u64 {
            super::now_ms()
        }
    }
}

fn rest() {
    nessa_timer::clock::os::sleep(std::time::Duration::from_millis(40));
}

pub(crate) fn now_ms() -> u64 {
    static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let started = STARTED.get_or_init(nessa_timer::clock::os::now);
    let passed = nessa_timer::clock::os::now().saturating_duration_since(*started);
    u64::try_from(passed.as_millis()).unwrap_or(u64::MAX)
}
