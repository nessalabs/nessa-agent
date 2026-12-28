#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnablementViewCore<D> {
    pub launch_digest: Option<D>,
    pub enabled_digest: Option<D>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum EnablementRequestCore<D> {
    Enable { launch_digest: D },
    Disable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnablementDecision<D> {
    pub enabled: bool,
    pub launch_digest: D,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EnablementDecisionRefusal<D> {
    NotCatalogAgent,
    LaunchChanged { current: D },
}

pub fn enablement_view<D>(
    launch_digest: Option<D>,
    enabled_digest: Option<D>,
) -> Option<EnablementViewCore<D>> {
    (launch_digest.is_some() || enabled_digest.is_some()).then_some(EnablementViewCore {
        launch_digest,
        enabled_digest,
    })
}

pub fn decide_enablement<D: PartialEq + Clone>(
    current_launch_digest: Option<&D>,
    stored_launch_digest: Option<&D>,
    request: &EnablementRequestCore<D>,
) -> Result<EnablementDecision<D>, EnablementDecisionRefusal<D>> {
    match request {
        EnablementRequestCore::Enable { launch_digest } => {
            let current =
                current_launch_digest.ok_or(EnablementDecisionRefusal::NotCatalogAgent)?;
            if current != launch_digest {
                return Err(EnablementDecisionRefusal::LaunchChanged {
                    current: current.clone(),
                });
            }
            Ok(EnablementDecision {
                enabled: true,
                launch_digest: current.clone(),
            })
        }
        EnablementRequestCore::Disable => {
            let digest = match (stored_launch_digest, current_launch_digest) {
                (Some(stored), _) => stored.clone(),
                (None, Some(current)) => current.clone(),
                (None, None) => return Err(EnablementDecisionRefusal::NotCatalogAgent),
            };
            Ok(EnablementDecision {
                enabled: false,
                launch_digest: digest,
            })
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelOfferStatus<A> {
    OfferedDirectly,
    OfferedByAlias(A),
    Unoffered,
    Unlisted,
    AssumedOffered,
}

impl<A> ModelOfferStatus<A> {
    pub const fn is_unoffered(&self) -> bool {
        matches!(self, Self::Unoffered)
    }
}

pub fn classify_model_offer<A>(
    listed_directly: bool,
    matched_alias: Option<A>,
    is_whole_list: bool,
    is_lineup: bool,
    added_by_override: bool,
) -> ModelOfferStatus<A> {
    if listed_directly {
        ModelOfferStatus::OfferedDirectly
    } else if let Some(alias) = matched_alias {
        ModelOfferStatus::OfferedByAlias(alias)
    } else if is_whole_list && !added_by_override {
        ModelOfferStatus::Unoffered
    } else if is_lineup && !added_by_override {
        ModelOfferStatus::Unlisted
    } else {
        ModelOfferStatus::AssumedOffered
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfferRefusal {
    ModelNotInCatalog,
    ModelUnoffered,
}

pub const fn decide_model_offer(in_catalog: bool, is_unoffered: bool) -> Result<(), OfferRefusal> {
    if !in_catalog {
        return Err(OfferRefusal::ModelNotInCatalog);
    }
    if is_unoffered {
        return Err(OfferRefusal::ModelUnoffered);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enablement_refuses_unknown_agent_and_mismatched_digest() {
        let req = EnablementRequestCore::Enable { launch_digest: 7u8 };
        assert_eq!(
            decide_enablement::<u8>(None, None, &req),
            Err(EnablementDecisionRefusal::NotCatalogAgent)
        );
        assert_eq!(
            decide_enablement(Some(&9u8), None, &req),
            Err(EnablementDecisionRefusal::LaunchChanged { current: 9 })
        );
        assert_eq!(
            decide_enablement(Some(&7u8), None, &req),
            Ok(EnablementDecision {
                enabled: true,
                launch_digest: 7,
            })
        );
    }

    #[test]
    fn classify_model_offer_marks_unoffered_only_on_whole_list_without_override() {
        assert_eq!(
            classify_model_offer::<u8>(true, None, true, false, false),
            ModelOfferStatus::OfferedDirectly
        );
        assert_eq!(
            classify_model_offer(false, Some(3u8), true, false, false),
            ModelOfferStatus::OfferedByAlias(3)
        );
        assert_eq!(
            classify_model_offer::<u8>(false, None, true, false, false),
            ModelOfferStatus::Unoffered
        );
        assert_eq!(
            classify_model_offer::<u8>(false, None, true, false, true),
            ModelOfferStatus::AssumedOffered
        );
        assert_eq!(
            classify_model_offer::<u8>(false, None, false, false, false),
            ModelOfferStatus::AssumedOffered
        );
    }

    #[test]
    fn a_model_outside_the_lineup_is_unlisted_and_still_offered() {
        let status = classify_model_offer::<u8>(false, None, false, true, false);
        assert_eq!(status, ModelOfferStatus::Unlisted);
        assert_eq!(decide_model_offer(true, status.is_unoffered()), Ok(()));
        assert_eq!(
            classify_model_offer::<u8>(true, None, false, true, false),
            ModelOfferStatus::OfferedDirectly
        );
        assert_eq!(
            classify_model_offer::<u8>(false, None, false, true, true),
            ModelOfferStatus::AssumedOffered
        );
    }

    #[test]
    fn unoffered_models_are_refused() {
        assert_eq!(
            decide_model_offer(false, false),
            Err(OfferRefusal::ModelNotInCatalog)
        );
        assert_eq!(
            decide_model_offer(true, true),
            Err(OfferRefusal::ModelUnoffered)
        );
        assert_eq!(decide_model_offer(true, false), Ok(()));
    }
}
