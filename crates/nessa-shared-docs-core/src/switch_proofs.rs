use crate::switch::{next_step, Page, Step};

fn any_page() -> Page {
    Page {
        waits: kani::any(),
        was_read: kani::any(),
    }
}

#[kani::proof]
fn proof_shareddoc_002_content_goes_in_only_once_read() {
    let page = any_page();
    match next_step(page) {
        Step::Fill => {
            kani::cover!(true);
            assert!(page.waits && page.was_read);
        }
        Step::Open => {
            kani::cover!(true);
            assert!(!page.waits);
        }
        Step::ReadOld => assert!(page.waits && !page.was_read),
    }
}

#[kani::proof]
#[kani::unwind(4)]
fn proof_shareddoc_002_a_switch_ends_after_two_steps() {
    let mut page = any_page();
    kani::cover!(next_step(page) == Step::ReadOld);
    kani::cover!(next_step(page) == Step::Open);
    for _ in 0..2 {
        match next_step(page) {
            Step::ReadOld => page.was_read = true,
            Step::Fill => page.waits = false,
            Step::Open => {}
        }
    }
    assert_eq!(next_step(page), Step::Open);
}
