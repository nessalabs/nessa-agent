use super::metadata_shape::{
    resolve_shape, DamagedMetadata, ModelRequestState, RowPairFacts, SelectionShape, SwitchOrigin,
};

#[kani::proof]
fn proof_metadata_exact_four_shape_partition() {
    let facts = kani::any::<RowPairFacts>();
    let result = resolve_shape(facts);

    let is_absent = facts.model.is_none() && facts.switch.is_none();
    let is_native_only = matches!(
        (facts.model, facts.switch),
        (Some(m), None) if m.state != ModelRequestState::HandedOff
    );
    let is_direct_handoff = matches!(
        (facts.model, facts.switch),
        (None, Some(s)) if s.valid_target && s.origin == SwitchOrigin::SetModelDirect
    );
    let is_cross_agent = matches!(
        (facts.model, facts.switch),
        (None, Some(s)) if s.valid_target && s.origin == SwitchOrigin::SwitchAgent
    );
    let is_fallback_pair = matches!(
        (facts.model, facts.switch),
        (Some(m), Some(s))
            if m.state == ModelRequestState::HandedOff
                && s.origin == SwitchOrigin::SetModelFallback
                && s.valid_target
                && facts.fields_agree
    );

    // The five non-error outcomes are mutually exclusive.
    let valid_count = u8::from(is_absent)
        + u8::from(is_native_only)
        + u8::from(is_direct_handoff)
        + u8::from(is_cross_agent)
        + u8::from(is_fallback_pair);
    assert!(valid_count <= 1);

    let expected = if is_absent {
        Ok(None)
    } else if is_native_only {
        Ok(Some(SelectionShape::NativeOnly))
    } else if is_direct_handoff {
        Ok(Some(SelectionShape::DirectSameAgentHandoff))
    } else if is_cross_agent {
        Ok(Some(SelectionShape::CrossAgentHandoff))
    } else if is_fallback_pair {
        Ok(Some(SelectionShape::NativeFallbackPair))
    } else {
        Err(DamagedMetadata)
    };

    kani::cover!(result == Ok(None));
    kani::cover!(result == Ok(Some(SelectionShape::NativeOnly)));
    kani::cover!(result == Ok(Some(SelectionShape::DirectSameAgentHandoff)));
    kani::cover!(result == Ok(Some(SelectionShape::CrossAgentHandoff)));
    kani::cover!(result == Ok(Some(SelectionShape::NativeFallbackPair)));
    kani::cover!(result == Err(DamagedMetadata));

    assert_eq!(result, expected);
}

#[kani::proof]
fn proof_metadata_damaged_cases_never_succeed() {
    let facts = kani::any::<RowPairFacts>();
    let result = resolve_shape(facts);

    // HandedOff M without S is always damaged.
    if let (Some(m), None) = (facts.model, facts.switch) {
        if m.state == ModelRequestState::HandedOff {
            kani::cover!(true);
            assert_eq!(result, Err(DamagedMetadata));
        }
    }

    // Orphan fallback S without M is always damaged.
    if let (None, Some(s)) = (facts.model, facts.switch) {
        if s.origin == SwitchOrigin::SetModelFallback {
            kani::cover!(true);
            assert_eq!(result, Err(DamagedMetadata));
        }
    }

    // Any invalid switch target is always damaged.
    if let Some(s) = facts.switch {
        if !s.valid_target {
            kani::cover!(true);
            assert_eq!(result, Err(DamagedMetadata));
        }
    }

    // Disagreeing paired rows are always damaged.
    if facts.model.is_some() && facts.switch.is_some() && !facts.fields_agree {
        kani::cover!(true);
        assert_eq!(result, Err(DamagedMetadata));
    }
}
