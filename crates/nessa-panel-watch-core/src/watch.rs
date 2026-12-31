use std::collections::BTreeSet;

pub const MOST_COPY_BYTES: usize = 4 * 1024 * 1024;
pub const MOST_PAGE_NAME_BYTES: usize = 256;
pub const UNANSWERED_ASKS: u8 = 3;
pub const LATEST_ASKS: u32 = 15;
pub const LATE_OF_LATEST: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ask {
    pub window: u64,
    pub number: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawRefusal {
    Stopped,
    Replaced,
    TooLarge,
    Invalid,
}

impl DrawRefusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::Stopped => "stopped",
            Self::Replaced => "replaced",
            Self::TooLarge => "too_large",
            Self::Invalid => "invalid",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Handoff {
    pub window: u64,
    pub copy: Option<String>,
    pub stopped: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Drawn {
    mount: u64,
    name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Copy {
    number: u64,
    text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Watch {
    window: u64,
    replacing: bool,
    page: Option<Drawn>,
    copy: Option<Copy>,
    is_handed: bool,
    past: u64,
    asked: u64,
    answered: u64,
    missed: u8,
    late: u32,
    stopped: BTreeSet<String>,
}

impl Watch {
    pub fn begin(&mut self) -> Handoff {
        self.reloading();
        self.window += 1;
        self.replacing = false;
        self.past = 0;
        self.is_handed = self.copy.is_some();
        Handoff {
            window: self.window,
            copy: self.copy.as_ref().map(|copy| copy.text.clone()),
            stopped: self.stopped.iter().cloned().collect(),
        }
    }

    pub fn put_back(&mut self, window: u64) {
        if self.is_here(window) && self.is_handed {
            self.copy = None;
            self.is_handed = false;
        }
    }

    pub fn reloading(&mut self) {
        if let Some(page) = self.page.take() {
            self.stopped.insert(page.name);
        }
        self.look_away();
    }

    pub fn draw(
        &mut self,
        window: u64,
        mount: u64,
        name: &str,
        number: u64,
        copy: String,
    ) -> Result<(), DrawRefusal> {
        if !self.is_here(window) {
            return Err(DrawRefusal::Replaced);
        }
        if name.is_empty() || name.len() > MOST_PAGE_NAME_BYTES {
            return Err(DrawRefusal::Invalid);
        }
        if self.stopped.contains(name) {
            return Err(DrawRefusal::Stopped);
        }
        if self.page.as_ref().is_some_and(|page| page.mount > mount) {
            return Err(DrawRefusal::Replaced);
        }
        self.keep(window, number, copy)?;
        self.page = Some(Drawn {
            mount,
            name: name.to_owned(),
        });
        self.answered = self.asked;
        self.missed = 0;
        self.late = 0;
        Ok(())
    }

    pub fn gone(&mut self, window: u64, mount: u64, number: u64) {
        let is_over = self.page.as_ref().is_some_and(|page| page.mount > mount);
        if self.is_here(window) && !is_over {
            self.look_away();
            self.copy = None;
            self.is_handed = false;
            self.past = self.past.max(number);
        }
    }

    pub fn keep(&mut self, window: u64, number: u64, text: String) -> Result<(), DrawRefusal> {
        let is_newer = number > self.past
            && (self.is_handed || self.copy.as_ref().is_none_or(|copy| copy.number < number));
        if !self.is_here(window) || !is_newer {
            return Ok(());
        }
        if text.len() > MOST_COPY_BYTES {
            return Err(DrawRefusal::TooLarge);
        }
        self.copy = Some(Copy { number, text });
        self.is_handed = false;
        Ok(())
    }

    pub fn ask(&mut self) -> Option<Ask> {
        if self.replacing || self.page.is_none() {
            return None;
        }
        self.asked += 1;
        Some(Ask {
            window: self.window,
            number: self.asked,
        })
    }

    pub fn answer(&mut self, ask: Ask) {
        if self.is_here(ask.window) && ask.number <= self.asked && ask.number > self.answered {
            self.answered = ask.number;
            self.missed = 0;
        }
    }

    pub fn unanswered(&mut self, ask: Ask) -> bool {
        if !self.is_here(ask.window) || self.page.is_none() {
            return false;
        }
        let is_late = ask.number > self.answered;
        self.late = (self.late << 1 | u32::from(is_late)) & ((1 << LATEST_ASKS) - 1);
        if !is_late {
            return false;
        }
        self.missed += 1;
        if self.missed < UNANSWERED_ASKS && self.late.count_ones() < LATE_OF_LATEST {
            return false;
        }
        self.stop();
        true
    }

    pub fn try_again(&mut self, window: u64, name: &str) {
        if self.is_here(window) {
            self.stopped.remove(name);
        }
    }

    pub fn is_replacing(&self) -> bool {
        self.replacing
    }

    fn stop(&mut self) {
        self.reloading();
        self.replacing = true;
    }

    fn look_away(&mut self) {
        self.page = None;
        self.missed = 0;
        self.late = 0;
        self.answered = self.asked;
    }

    fn is_here(&self, window: u64) -> bool {
        !self.replacing && window == self.window
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Standing {
    pub shown: bool,
    pub focused: bool,
    pub summoned: bool,
    pub place: Option<Place>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Standing {
    pub fn toggled(self) -> Self {
        Self {
            shown: !self.shown,
            focused: !self.shown,
            summoned: !self.shown,
            ..self
        }
    }

    pub fn summoned(self) -> Self {
        Self {
            shown: true,
            focused: true,
            summoned: true,
            ..self
        }
    }

    pub fn take(self, stage: &impl Stage) {
        if self.summoned {
            return stage.open();
        }
        if let Some(place) = self.place {
            stage.put(place);
        }
        match (self.shown, self.focused) {
            (false, _) => {}
            (true, true) => stage.show(),
            (true, false) => stage.show_quietly(),
        }
    }
}

pub trait Stage {
    fn open(&self);
    fn put(&self, place: Place);
    fn show(&self);
    fn show_quietly(&self);
}

pub trait Panel {
    fn tell(&self, ask: Ask);
    fn wait(&self);
    fn is_stuck(&self, ask: Ask) -> Option<bool>;
}

pub fn ask_once(panel: &impl Panel, ask: Ask) -> Option<bool> {
    panel.tell(ask);
    panel.wait();
    panel.is_stuck(ask)
}

#[cfg(test)]
#[path = "../tests/watch.rs"]
mod tests;
