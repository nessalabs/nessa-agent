use crate::{built_over, decide_release, ReleaseDecision};

#[kani::proof]
fn proof_pagebuild_004_a_draft_goes_live_only_over_the_version_it_has() {
    let release: u8 = kani::any();
    let draft: Option<(u8, Option<u8>)> = kani::any();
    let live: Option<u8> = kani::any();
    let decision = decide_release(
        &release,
        draft
            .as_ref()
            .map(|(current, over)| (current, over.as_ref())),
        live.as_ref(),
    );
    let outdated = draft.is_some_and(|(current, over)| current == release && over != live);
    assert_eq!(decision == ReleaseDecision::Behind, outdated);
    kani::cover!(decision == ReleaseDecision::Behind);
    kani::cover!(decision == ReleaseDecision::Go && draft.is_some());
}

#[kani::proof]
fn proof_pagebuild_004_a_draft_names_the_live_release_only_when_it_has_it() {
    let live: Option<u8> = kani::any();
    let has_live: bool = kani::any();
    let over = built_over(live, has_live);
    assert_eq!(over, if has_live { live } else { None });
    kani::cover!(over.is_some());
    kani::cover!(live.is_some() && over.is_none());
}
