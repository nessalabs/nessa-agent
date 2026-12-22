use crate::{decide_take, merging, Here, TakeAsk, TakeDecision};

#[kani::proof]
fn proof_pagebuild_002_unpublished_work_is_only_covered_when_named() {
    let here: Option<Here<u8>> = kani::any();
    let ask: TakeAsk<u8> = kani::any();
    let decision = decide_take(here, ask);
    match (decision, here) {
        (TakeDecision::Create, None) => {}
        (TakeDecision::Create, Some(_)) | (_, None) => unreachable!(),
        (TakeDecision::Add { over, merge }, Some(here)) => {
            assert_eq!(over, here.newest);
            assert!(!here.has_live);
            if here.was_live {
                assert_eq!(merge, here.waiting);
            } else {
                assert_eq!(merge, Some(here.newest));
                assert_eq!(ask, TakeAsk::Over(here.newest));
            }
        }
        (TakeDecision::AlreadyIn(version), Some(here)) => {
            assert!(here.has_live && version == here.newest);
        }
        (TakeDecision::Unpublished, Some(here)) => {
            assert!(!here.has_live && !here.was_live && ask == TakeAsk::Unasked);
        }
        (TakeDecision::Stale(version), Some(here)) => {
            assert_eq!(version, here.newest);
            assert!(!here.has_live);
            assert!(matches!(ask, TakeAsk::Over(named) if named != here.newest));
        }
    }
    kani::cover!(matches!(decision, TakeDecision::Create));
    kani::cover!(matches!(decision, TakeDecision::AlreadyIn(_)));
    kani::cover!(matches!(decision, TakeDecision::Add { merge: None, .. }));
    kani::cover!(
        here.is_some_and(|here| here.was_live && here.waiting.is_some())
            && matches!(decision, TakeDecision::Add { .. })
    );
    kani::cover!(
        here.is_some_and(|here| !here.was_live) && matches!(decision, TakeDecision::Add { .. })
    );
    kani::cover!(matches!(decision, TakeDecision::Unpublished));
    kani::cover!(matches!(decision, TakeDecision::Stale(_)));
}

#[kani::proof]
fn proof_pagebuild_003_a_merge_waits_until_a_version_follows() {
    let newest: u8 = kani::any();
    let taken: Option<(u8, u8)> = kani::any();
    let waiting = merging(
        &newest,
        taken.as_ref().map(|(digest, version)| (digest, *version)),
    );
    assert_eq!(
        waiting,
        taken.and_then(|(digest, version)| (digest == newest).then_some(version))
    );
    kani::cover!(waiting.is_some());
    kani::cover!(taken.is_some() && waiting.is_none());
}
