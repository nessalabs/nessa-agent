use super::step_agents::{must_leave, still_says, suggest, Candidate, Step};

const MOST: usize = 4;

fn among(available: &[Candidate<u8>], id: u8) -> bool {
    let mut at = 0;
    while at < available.len() {
        if available[at].id == id {
            return true;
        }
        at += 1;
    }
    false
}

fn distinct(agents: &[Candidate<u8>; MOST]) -> bool {
    agents[0].id != agents[1].id
        && agents[0].id != agents[2].id
        && agents[0].id != agents[3].id
        && agents[1].id != agents[2].id
        && agents[1].id != agents[3].id
        && agents[2].id != agents[3].id
}

fn another(available: &[Candidate<u8>], checked: Option<u8>, worker: Option<u8>) -> bool {
    let mut at = 0;
    while at < available.len() {
        if Some(available[at].id) != checked && Some(available[at].id) != worker {
            return true;
        }
        at += 1;
    }
    false
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_whodoes_001() {
    let agents: [Candidate<u8>; MOST] = kani::any();
    kani::assume(distinct(&agents));
    let count: usize = kani::any();
    kani::assume(count <= MOST);
    let available = &agents[..count];
    let step: Step = kani::any();
    let checked: Option<u8> = kani::any();
    let worker: Option<u8> = kani::any();
    let suggested = suggest(step, available, checked, worker);
    assert_eq!(suggested.is_none(), count == 0);
    let Some(id) = suggested else {
        return;
    };
    assert!(among(available, id));
    if step.checks().is_none() {
        let planner = step == Step::Planning && available.iter().any(|agent| agent.plans);
        kani::cover!(planner);
        kani::cover!(!planner);
        if planner {
            assert!(available.iter().any(|agent| agent.id == id && agent.plans));
        } else {
            assert_eq!(id, available[0].id);
        }
        return;
    }
    let neither = another(available, checked, worker);
    let other = another(available, checked, None);
    kani::cover!(neither);
    kani::cover!(!neither && other);
    kani::cover!(!other);
    if other {
        assert_ne!(Some(id), checked);
    }
    if neither {
        assert_ne!(Some(id), worker);
    }
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_whodoes_006() {
    let current: u8 = kani::any();
    let told: Option<u8> = kani::any();
    let notes: [u8; 3] = kani::any();
    let count: usize = kani::any();
    kani::assume(count <= 3);
    let waiting = &notes[..count];
    let leave = must_leave(&current, told.as_ref(), waiting);
    let kept = waiting
        .iter()
        .filter(|note| still_says(*note, &current, told.as_ref()))
        .count();
    kani::cover!(leave);
    kani::cover!(!leave && kept > 0);
    kani::cover!(!leave && told == Some(current));
    if told == Some(current) {
        assert!(!leave);
        assert_eq!(kept, 0);
    } else {
        assert_eq!(leave, kept == 0);
    }
}
