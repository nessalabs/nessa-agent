pub const LOOKS_A_BEAT: u32 = 12;
pub const LOST_AFTER_MISSES: u32 = 25;
pub const UNOPENED_AFTER_MISSES: u32 = 190;
pub const LET_GO_AFTER_LOOKS: u32 = 37;

pub struct Watch {
    awaits_settings: bool,
    looks: u32,
    misses: u32,
    looks_let_go: u32,
    followed: Option<u32>,
}

impl Default for Watch {
    fn default() -> Self {
        Self {
            awaits_settings: true,
            looks: 0,
            misses: 0,
            looks_let_go: 0,
            followed: None,
        }
    }
}

impl Watch {
    pub fn begins_beat(&mut self) -> bool {
        let is_beat = self.looks == 0;
        self.looks = (self.looks + 1) % LOOKS_A_BEAT;
        is_beat
    }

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
        self.awaits_settings = true;
    }

    pub fn followed(&self) -> Option<u32> {
        self.followed
    }

    pub fn follow(&mut self, window: Option<u32>) {
        self.followed = window;
    }

    pub fn searches(&self, is_beat: bool) -> bool {
        is_beat || self.followed.is_some() || self.awaits_settings
    }
}
