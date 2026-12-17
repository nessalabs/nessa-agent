use super::keys::{signed_by_from, verifies, VIEW_DOMAIN};
use crate::application::{Received, SignedView, SignedViewCheck};
use crate::domain::{
    apply_view, AuthorityRotation, CheckedChain, Dropped, EnterpriseView, PinnedKeys, ViewApplied,
};
use crate::infrastructure::wire::view_bytes;

pub fn receive(
    held: Option<&EnterpriseView>,
    signed: &SignedView,
    pinned: &PinnedKeys,
) -> Received {
    let checked: Vec<(AuthorityRotation, bool)> = signed
        .rotations
        .iter()
        .map(|kept| (kept.rotation, signed_by_from(kept)))
        .collect();
    let mut pinned = pinned.clone();
    let mut rotated = Vec::new();
    for (rotation, _) in checked.iter().filter(|(_, checks)| *checks) {
        if let Some(next) = pinned.rotated(rotation) {
            pinned = next;
            rotated.push(*rotation);
        }
    }
    let body = view_bytes(&signed.view);
    let signer = pinned
        .keys()
        .find(|key| verifies(key, VIEW_DOMAIN, &body, &signed.signature))
        .copied();
    let chain = CheckedChain {
        rotations: &checked,
        last_signed_view: checked
            .last()
            .is_some_and(|(last, _)| verifies(&last.to, VIEW_DOMAIN, &body, &signed.signature)),
    };
    let view = match signer {
        Some(signer) => apply_view(held, &signed.view, &signer, &pinned),
        None if pinned.behind(&chain) => ViewApplied::Dropped(Dropped::BehindRotations),
        None => ViewApplied::Dropped(Dropped::UnknownKey),
    };
    Received {
        pinned,
        rotated,
        view,
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Ed25519ViewCheck;

impl SignedViewCheck for Ed25519ViewCheck {
    fn receive(
        &self,
        held: Option<&EnterpriseView>,
        signed: &SignedView,
        pinned: &PinnedKeys,
    ) -> Received {
        receive(held, signed, pinned)
    }
}
