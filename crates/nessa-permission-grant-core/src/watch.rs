use super::guide::SettingsWindow;

pub const LOST_AFTER_MISSES: u32 = 8;
pub const UNOPENED_AFTER_MISSES: u32 = 60;
pub const LET_GO_AFTER_LOOKS: u32 = 12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoundWindow {
    pub id: u32,
    pub window: SettingsWindow,
}

pub struct Watch {
    awaits_settings: bool,
    misses: u32,
    looks_let_go: u32,
}

impl Default for Watch {
    fn default() -> Self {
        Self {
            awaits_settings: true,
            misses: 0,
            looks_let_go: 0,
        }
    }
}

impl Watch {
    pub fn is_let_go(&mut self, is_held_up: bool) -> bool {
        self.looks_let_go = if is_held_up { self.looks_let_go + 1 } else { 0 };
        self.looks_let_go >= LET_GO_AFTER_LOOKS
    }

    pub fn reports(&mut self, is_missing: bool) -> bool {
        self.misses = if is_missing {
            self.misses.saturating_add(1)
        } else {
            0
        };
        let enough = if self.awaits_settings {
            UNOPENED_AFTER_MISSES
        } else {
            LOST_AFTER_MISSES
        };
        let reports = !is_missing || self.misses >= enough;
        self.awaits_settings &= !reports;
        reports
    }

    pub fn await_settings(&mut self) {
        if !self.awaits_settings {
            self.misses = 0;
        }
        self.awaits_settings = true;
    }
}
