use crate::route::{turn, Ended, Turn, Way};

fn any_way() -> Way {
    match kani::any::<u8>() % 3 {
        0 => Way::Next,
        1 => Way::Yes,
        _ => Way::No,
    }
}

fn any_ended() -> Ended {
    if kani::any() {
        Ended::Took(any_way())
    } else {
        Ended::PassedBy
    }
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_workflow_001_a_step_runs_exactly_when_a_taken_link_leads_to_it() {
    let links: [(Way, Ended); 4] = std::array::from_fn(|_| (any_way(), any_ended()));
    let count: usize = kani::any();
    kani::assume(count <= links.len());
    let mut taken = false;
    let mut at = 0;
    while at < count {
        taken |= matches!(links[at], (link, Ended::Took(way)) if link == way);
        at += 1;
    }
    let decided = turn(links[..count].iter().copied());
    kani::cover!(decided == Turn::Run);
    kani::cover!(decided == Turn::PassBy && count > 0);
    assert_eq!(decided == Turn::Run, taken);
}
