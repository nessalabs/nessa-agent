#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Page {
    pub waits: bool,
    pub was_read: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Step {
    ReadOld,
    Fill,
    Open,
}

pub const fn next_step(page: Page) -> Step {
    match (page.waits, page.was_read) {
        (true, false) => Step::ReadOld,
        (true, true) => Step::Fill,
        (false, _) => Step::Open,
    }
}
