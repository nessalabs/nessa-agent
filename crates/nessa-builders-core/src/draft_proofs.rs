use crate::{built_over, decide_release, ReleaseDecision};

#[kani::proof]
fn proof_pagebuild_004_a_draft_goes_live_only_over_the_version_it_has() {
    let release: u8 = kani::any();
    let draft: Option<(u8, Option<u8>)> = kani::any();
    let live: Option<u8> = kani::any();
    let was_live: bool = kani::any();
    let decision = decide_release(
        &release,
        draft
            .as_ref()
            .map(|(current, over)| (current, over.as_ref())),
        live.as_ref(),
        was_live,
    );
    let is_the_draft = draft.is_some_and(|(current, _)| current == release);
    match decision {
        ReleaseDecision::Go if !was_live => assert_eq!(draft, Some((release, live))),
        ReleaseDecision::Go => assert!(!is_the_draft || draft == Some((release, live))),
        ReleaseDecision::Behind => assert!(is_the_draft && draft != Some((release, live))),
        ReleaseDecision::NotTheDraft => assert!(!is_the_draft && !was_live),
    }
    kani::cover!(decision == ReleaseDecision::Behind);
    kani::cover!(decision == ReleaseDecision::NotTheDraft && draft.is_none());
    kani::cover!(decision == ReleaseDecision::NotTheDraft && draft.is_some());
    kani::cover!(decision == ReleaseDecision::Go && !was_live);
    kani::cover!(decision == ReleaseDecision::Go && was_live && !is_the_draft);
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
