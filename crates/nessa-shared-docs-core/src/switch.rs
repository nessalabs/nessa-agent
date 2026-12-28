#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Page {
    pub is_private: bool,
    pub has_key: bool,
    pub waits: bool,
    pub was_read: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Step {
    ReadOld,
    SetKey,
    Fill,
    Open,
}

pub const fn next_step(page: Page) -> Step {
    if page.waits && !page.was_read {
        Step::ReadOld
    } else if page.is_private && !page.has_key {
        Step::SetKey
    } else if page.waits {
        Step::Fill
    } else {
        Step::Open
    }
}
