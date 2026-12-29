use crate::{begin, decide, Ask, Begin, Decided, PageNow, Request, Slot, Switch};

fn switch() -> Switch<u8, u8> {
    Switch {
        page: kani::any(),
        revision: kani::any(),
        release: kani::any(),
        from_draft: kani::any(),
    }
}

fn slot() -> Slot<u8, u8> {
    match kani::any::<u8>() % 3 {
        0 => Slot::Empty,
        1 => Slot::Making(kani::any()),
        _ => Slot::Page(kani::any()),
    }
}

fn ask() -> Ask<u8> {
    if kani::any() {
        Ask::First
    } else {
        Ask::Again {
            page: kani::any(),
            revision: kani::any(),
        }
    }
}

#[kani::proof]
fn proof_pagepub_001_a_saved_switch_is_the_only_one_ever_sent() {
    let saved = switch();
    let held = slot();
    let begun = begin(held, Request::Switching(saved), ask(), kani::any());
    kani::cover!(held == Slot::Empty);
    kani::cover!(matches!(held, Slot::Page(page) if page != saved.page));
    assert!(begun == Begin::Send(saved));
}

#[kani::proof]
fn proof_pagepub_001_nothing_is_sent_after_an_answer() {
    let saved = switch();
    let held = slot();
    let asked = ask();
    kani::cover!(held == Slot::Empty && asked == Ask::First);
    kani::cover!(matches!(held, Slot::Page(page) if page != saved.page));
    let done = begin(held, Request::Published(saved), asked, kani::any());
    assert!(done == Begin::Published(saved));
    let refused = begin(held, Request::<u8, u8>::Refused, asked, kani::any());
    assert!(refused == Begin::Refused);
}

#[kani::proof]
fn proof_pagepub_002_a_page_being_made_keeps_its_first_id() {
    let id: u8 = kani::any();
    let other: u8 = kani::any();
    let begun = begin(
        Slot::<u8, u8>::Making(id),
        Request::<u8, u8>::New,
        Ask::First,
        other,
    );
    kani::cover!(other != id);
    assert!(begun == Begin::Make(id));
}

#[kani::proof]
fn proof_pagepub_002_a_known_page_is_never_made_again() {
    let begun = begin(
        Slot::<u8, u8>::Page(kani::any()),
        Request::<u8, u8>::New,
        ask(),
        kani::any(),
    );
    kani::cover!(matches!(begun, Begin::Look(_)));
    kani::cover!(begun == Begin::OtherPage);
    assert!(!matches!(begun, Begin::Make(_)));
}

#[kani::proof]
fn proof_pagepub_003_an_update_is_decided_on_what_was_seen() {
    let revision: u64 = kani::any();
    let now = PageNow {
        revision: kani::any(),
        was_live: kani::any(),
    };
    let asked = Ask::Again {
        page: 0u8,
        revision,
    };
    let decided = decide(&asked, now);
    kani::cover!(decided == Decided::At(revision) && now.was_live);
    kani::cover!(decided == Decided::Moved);
    if now.revision == revision {
        assert!(decided == Decided::At(revision));
    } else {
        assert!(decided == Decided::Moved);
    }
}
