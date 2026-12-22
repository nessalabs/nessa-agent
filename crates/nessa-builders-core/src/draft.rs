#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum ReleaseDecision {
    Go,
    Behind,
}

pub fn built_over<R>(live: Option<R>, has_live: bool) -> Option<R> {
    live.filter(|_| has_live)
}

pub fn decide_release<R: PartialEq>(
    release: &R,
    draft: Option<(&R, Option<&R>)>,
    live: Option<&R>,
) -> ReleaseDecision {
    match draft {
        Some((current, over)) if current == release && over != live => ReleaseDecision::Behind,
        _ => ReleaseDecision::Go,
    }
}
