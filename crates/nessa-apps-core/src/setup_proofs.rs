use crate::setup::{
    admitted, may_load, next_effect, recorded_after, SetupEffect, SetupFacts, SetupRefusal,
    SetupStep,
};

fn any_step() -> SetupStep {
    let code: u8 = kani::any();
    kani::assume((1..=3).contains(&code));
    SetupStep::from_code(code).unwrap_or(SetupStep::Row)
}

#[kani::proof]
fn proof_plugin_013_codes_round_trip() {
    let code: u8 = kani::any();
    match SetupStep::from_code(code) {
        Some(step) => {
            kani::cover!(true);
            assert_eq!(step.code(), code);
        }
        None => {
            kani::cover!(true);
            assert!(code == 0 || code > 3);
        }
    }
}

#[kani::proof]
fn proof_plugin_013_resume_never_goes_back_and_finishes() {
    let mut recorded = any_step();
    for _ in 0..3 {
        let facts = SetupFacts {
            recorded,
            blocked: false,
            ended: false,
        };
        let Ok(effect) = next_effect(facts) else {
            panic!("a live, unblocked setup is never refused");
        };
        kani::cover!(effect == SetupEffect::MakeProject);
        kani::cover!(effect == SetupEffect::GoLive);
        kani::cover!(effect == SetupEffect::Done);
        let after = recorded_after(effect);
        assert!(after >= recorded);
        if effect == SetupEffect::Done {
            assert!(recorded.is_live());
        }
        recorded = after;
    }
    assert!(recorded.is_live());
}

#[kani::proof]
fn proof_plugin_005_blocked_or_ended_makes_nothing() {
    let facts = SetupFacts {
        recorded: any_step(),
        blocked: kani::any(),
        ended: kani::any(),
    };
    kani::assume(facts.blocked || facts.ended);
    kani::cover!(facts.blocked && !facts.ended);
    kani::cover!(facts.ended && !facts.blocked);
    assert!(next_effect(facts).is_err());
}

#[kani::proof]
fn proof_plugin_001_nothing_loads_before_live_or_from_other_bytes() {
    let recorded = any_step();
    let ended: bool = kani::any();
    let matches: bool = kani::any();
    kani::cover!(may_load(recorded, ended, matches));
    kani::cover!(!may_load(recorded, ended, matches) && recorded.is_live());
    if may_load(recorded, ended, matches) {
        assert!(recorded.is_live());
        assert!(!ended);
        assert!(matches);
    }
}

#[kani::proof]
fn proof_plugin_006_a_blocked_or_half_removed_app_is_admitted_nothing() {
    let blocked: bool = kani::any();
    let ended: bool = kani::any();
    let answer = admitted(blocked, ended);
    kani::cover!(answer.is_ok());
    kani::cover!(answer == Err(SetupRefusal::Blocked));
    kani::cover!(answer == Err(SetupRefusal::Ended));
    assert_eq!(answer.is_ok(), !blocked && !ended);
    if blocked {
        assert_eq!(answer, Err(SetupRefusal::Blocked));
    }
}
