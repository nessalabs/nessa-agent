use super::selection::{next_step, Cause, Evidence, Facts, Reason, Step};

fn eligible(f: Facts) -> bool {
    (f.evidence == Evidence::RefusedBeforeEffect
        && matches!(
            f.cause,
            Cause::LiveChangeUnsupported | Cause::ProviderDeclined
        ))
        || (f.evidence == Evidence::PriorVerified && f.cause == Cause::ProviderAnswer)
}

fn recover(f: Facts) -> bool {
    f.evidence == Evidence::Unverified
        || (f.evidence == Evidence::RefusedBeforeEffect
            && matches!(
                f.cause,
                Cause::ProviderAnswer | Cause::Persistence | Cause::Interrupted
            ))
}

fn refusal(f: Facts) -> Reason {
    if !eligible(f) {
        Reason::Cause(f.cause)
    } else if f.idle {
        Reason::NoHistory
    } else {
        Reason::TurnRunning
    }
}

#[kani::proof]
fn proof_model_010() {
    let f = kani::any::<Facts>();
    let handoff = next_step(f) == Step::Handoff;
    kani::cover!(handoff && f.cause == Cause::ProviderDeclined);
    kani::cover!(handoff && f.cause == Cause::LiveChangeUnsupported);
    kani::cover!(handoff && f.cause == Cause::ProviderAnswer);
    assert_eq!(handoff, f.idle && f.history && eligible(f));
}

#[kani::proof]
fn proof_model_011() {
    let f = kani::any::<Facts>();
    kani::cover!(f.evidence == Evidence::Unverified);
    kani::cover!(recover(f) && f.evidence == Evidence::RefusedBeforeEffect);
    assert_eq!(next_step(f) == Step::Recover, recover(f));
}

#[kani::proof]
fn proof_model_012() {
    let f = kani::any::<Facts>();
    kani::cover!(f.evidence == Evidence::RequestedCommitted);
    assert_eq!(
        next_step(f) == Step::Applied,
        f.evidence == Evidence::RequestedCommitted
    );
}

#[kani::proof]
fn proof_model_013() {
    let f = kani::any::<Facts>();
    let denied = f.evidence != Evidence::RequestedCommitted
        && !recover(f)
        && !(eligible(f) && f.idle && f.history);
    kani::cover!(denied && !eligible(f));
    kani::cover!(denied && eligible(f) && !f.idle);
    kani::cover!(denied && eligible(f) && f.idle);
    assert_eq!(matches!(next_step(f), Step::NotApplied(_)), denied);
    if denied {
        assert_eq!(next_step(f), Step::NotApplied(refusal(f)));
    }
    if !eligible(f) {
        assert_ne!(next_step(f), Step::Handoff);
    }
}

#[kani::proof]
fn proof_model_014() {
    let f = kani::any::<Facts>();
    let expected = if f.evidence == Evidence::RequestedCommitted {
        Step::Applied
    } else if recover(f) {
        Step::Recover
    } else if eligible(f) && f.idle && f.history {
        Step::Handoff
    } else {
        Step::NotApplied(refusal(f))
    };
    kani::cover!(expected == Step::Applied);
    kani::cover!(f.evidence == Evidence::Unverified);
    kani::cover!(expected == Step::Handoff && f.evidence == Evidence::RefusedBeforeEffect);
    kani::cover!(expected == Step::Handoff && f.evidence == Evidence::PriorVerified);
    kani::cover!(eligible(f) && !(f.idle && f.history));
    kani::cover!(recover(f) && f.evidence == Evidence::RefusedBeforeEffect);
    kani::cover!(matches!(expected, Step::NotApplied(Reason::Cause(_))));
    assert_eq!(next_step(f), expected);
}
