use crate::switch::{next_step, Page, Step};

fn any_page() -> Page {
    Page {
        is_private: kani::any(),
        has_key: kani::any(),
        waits: kani::any(),
        was_read: kani::any(),
    }
}

#[kani::proof]
fn proof_shareddoc_002_content_goes_in_only_once_read_and_locked() {
    let page = any_page();
    match next_step(page) {
        Step::Fill => {
            kani::cover!(true);
            assert!(page.waits && page.was_read && (page.has_key || !page.is_private));
        }
        Step::Open => {
            kani::cover!(true);
            assert!(!page.waits && (page.has_key || !page.is_private));
        }
        Step::SetKey => assert!(page.is_private && !page.has_key),
        Step::ReadOld => assert!(page.waits && !page.was_read),
    }
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_shareddoc_002_a_switch_ends_after_three_steps() {
    let mut page = any_page();
    kani::cover!(next_step(page) == Step::ReadOld && page.is_private && !page.has_key);
    kani::cover!(next_step(page) == Step::Open);
    for _ in 0..3 {
        match next_step(page) {
            Step::ReadOld => page.was_read = true,
            Step::SetKey => page.has_key = true,
            Step::Fill => page.waits = false,
            Step::Open => {}
        }
    }
    assert_eq!(next_step(page), Step::Open);
}
