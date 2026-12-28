use crate::enablement::{
    classify_model_offer, decide_enablement, decide_model_offer, enablement_view,
    EnablementDecisionRefusal, EnablementRequestCore, ModelOfferStatus, OfferRefusal,
};

#[kani::proof]
fn proof_unoffered_agent_always_refused_for_enablement() {
    let current_digest: Option<u8> = kani::any();
    let stored_digest: Option<u8> = kani::any();
    let request: EnablementRequestCore<u8> = kani::any();

    let decision = decide_enablement(current_digest.as_ref(), stored_digest.as_ref(), &request);

    match &request {
        EnablementRequestCore::Enable { launch_digest } => match current_digest {
            None => assert_eq!(decision, Err(EnablementDecisionRefusal::NotCatalogAgent)),
            Some(cur) if cur != *launch_digest => {
                assert_eq!(
                    decision,
                    Err(EnablementDecisionRefusal::LaunchChanged { current: cur })
                );
            }
            Some(cur) => {
                let ok = decision.as_ref().expect("matching catalog digest enables");
                assert!(ok.enabled);
                assert_eq!(ok.launch_digest, cur);
            }
        },
        EnablementRequestCore::Disable => match (stored_digest, current_digest) {
            (None, None) => assert_eq!(decision, Err(EnablementDecisionRefusal::NotCatalogAgent)),
            (Some(stored), _) => {
                let ok = decision.as_ref().expect("stored digest disables");
                assert!(!ok.enabled);
                assert_eq!(ok.launch_digest, stored);
            }
            (None, Some(cur)) => {
                let ok = decision.as_ref().expect("catalog digest disables");
                assert!(!ok.enabled);
                assert_eq!(ok.launch_digest, cur);
            }
        },
    }

    let view = enablement_view(current_digest, stored_digest);
    assert_eq!(
        view.is_some(),
        current_digest.is_some() || stored_digest.is_some()
    );

    kani::cover!(matches!(
        decision,
        Err(EnablementDecisionRefusal::NotCatalogAgent)
    ));
    kani::cover!(matches!(
        decision,
        Err(EnablementDecisionRefusal::LaunchChanged { .. })
    ));
    kani::cover!(matches!(decision, Ok(ref d) if d.enabled));
    kani::cover!(matches!(decision, Ok(ref d) if !d.enabled));
}

#[kani::proof]
fn proof_unoffered_model_always_refused() {
    let model_in_catalog: bool = kani::any();
    let listed_directly: bool = kani::any();
    let matched_alias: Option<u8> = kani::any();
    let is_whole_list: bool = kani::any();
    let is_lineup: bool = kani::any();
    let added_by_override: bool = kani::any();

    let status = classify_model_offer(
        listed_directly,
        matched_alias,
        is_whole_list,
        is_lineup,
        added_by_override,
    );
    let model_offer = decide_model_offer(model_in_catalog, status.is_unoffered());

    if !model_in_catalog {
        assert_eq!(model_offer, Err(OfferRefusal::ModelNotInCatalog));
    } else if status == ModelOfferStatus::Unoffered {
        assert_eq!(model_offer, Err(OfferRefusal::ModelUnoffered));
    } else {
        assert_eq!(model_offer, Ok(()));
    }

    if !listed_directly && matched_alias.is_none() && is_whole_list && !added_by_override {
        assert_eq!(status, ModelOfferStatus::Unoffered);
        assert!(model_offer.is_err());
    }
    if model_in_catalog && !is_whole_list {
        assert_eq!(model_offer, Ok(()));
    }

    kani::cover!(model_offer == Ok(()) && status == ModelOfferStatus::OfferedDirectly);
    kani::cover!(model_offer == Ok(()) && matches!(status, ModelOfferStatus::OfferedByAlias(_)));
    kani::cover!(model_offer == Ok(()) && status == ModelOfferStatus::AssumedOffered);
    kani::cover!(model_offer == Ok(()) && status == ModelOfferStatus::Unlisted);
    kani::cover!(model_offer == Err(OfferRefusal::ModelNotInCatalog));
    kani::cover!(model_offer == Err(OfferRefusal::ModelUnoffered));
}
