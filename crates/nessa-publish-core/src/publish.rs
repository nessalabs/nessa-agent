#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot<Page, Id> {
    Empty,
    Making(Id),
    Page(Page),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Switch<Page, Release> {
    pub page: Page,
    pub revision: u64,
    pub release: Release,
    pub from_draft: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request<Page, Release> {
    New,
    Switching(Switch<Page, Release>),
    Published(Switch<Page, Release>),
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask<Page> {
    First,
    Again { page: Page, revision: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Begin<Page, Id, Release> {
    Make(Id),
    Look(Page),
    Send(Switch<Page, Release>),
    Published(Switch<Page, Release>),
    Refused,
    OtherPage,
}

pub fn begin<Page: Copy + Eq, Id: Copy, Release: Copy>(
    slot: Slot<Page, Id>,
    request: Request<Page, Release>,
    ask: Ask<Page>,
    own: Id,
) -> Begin<Page, Id, Release> {
    match (request, ask, slot) {
        (Request::Switching(switch), _, _) => Begin::Send(switch),
        (Request::Published(switch), _, _) => Begin::Published(switch),
        (Request::Refused, _, _) => Begin::Refused,
        (Request::New, Ask::First, Slot::Empty) => Begin::Make(own),
        (Request::New, Ask::First, Slot::Making(id)) => Begin::Make(id),
        (Request::New, Ask::First, Slot::Page(page)) => Begin::Look(page),
        (Request::New, Ask::Again { page, .. }, Slot::Page(held)) if held == page => {
            Begin::Look(page)
        }
        (Request::New, Ask::Again { .. }, _) => Begin::OtherPage,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageNow {
    pub revision: u64,
    pub was_live: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decided {
    At(u64),
    AlreadyPublished,
    Moved,
}

pub fn decide<Page>(ask: &Ask<Page>, now: PageNow) -> Decided {
    match ask {
        Ask::First if now.was_live => Decided::AlreadyPublished,
        Ask::First => Decided::At(now.revision),
        Ask::Again { revision, .. } if *revision == now.revision => Decided::At(*revision),
        Ask::Again { .. } => Decided::Moved,
    }
}

pub fn is_first(page: Option<PageNow>) -> bool {
    page.is_none_or(|now| matches!(decide(&Ask::<()>::First, now), Decided::At(_)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Published,
    Refused,
}

pub fn moved(went_live: bool) -> Verdict {
    if went_live {
        Verdict::Published
    } else {
        Verdict::Refused
    }
}
