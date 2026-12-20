//! Pure 4-shape metadata resolver for `(model_requests, agent_switches)` rows.
//!
//! A selection request lives in `model_requests` (`M`) and/or `agent_switches` (`S`)
//! in exactly four valid shapes:
//! 1. Native `M` only (`M.state != HandedOff`, no `S`)
//! 2. Direct same-agent handoff (`S.origin == SetModelDirect`, valid target, no `M`)
//! 3. Cross-agent handoff (`S.origin == SwitchAgent`, valid target, no `M`)
//! 4. Native fallback pair (`M.state == HandedOff` + `S.origin == SetModelFallback`,
//!    valid target, and agreeing fields)
//!
//! Absence of both rows yields `Ok(None)`. Every other combination is damaged metadata.

/// Persisted lifecycle state of a `model_requests` (`M`) row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum ModelRequestState {
    /// Admitted and not yet settled.
    Pending,
    /// Native change succeeded and committed.
    Applied,
    /// Native change settled without applying.
    NotApplied,
    /// Native change fell back to a paired `agent_switches` row.
    HandedOff,
}

/// How an `agent_switches` (`S`) row was initiated.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum SwitchOrigin {
    /// Cross-agent switch requested via `conversation.switchAgent`.
    SwitchAgent,
    /// Direct same-agent handoff requested via `conversation.setModel`.
    SetModelDirect,
    /// Same-agent fallback handoff paired with a `HandedOff` `model_requests` row.
    SetModelFallback,
}

/// Pure facts extracted from a `model_requests` (`M`) row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct ModelRowFacts {
    /// Persisted state of the `M` row.
    pub state: ModelRequestState,
}

/// Pure facts extracted from an `agent_switches` (`S`) row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct SwitchRowFacts {
    /// Initiation origin of the `S` row.
    pub origin: SwitchOrigin,
    /// Whether `S`'s own target, identity, and approval-mode invariants hold.
    pub valid_target: bool,
}

/// Observations of the `(M, S)` rows stored for one `(conversation_id, request_id)`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct RowPairFacts {
    /// Facts from the `model_requests` row, if present.
    pub model: Option<ModelRowFacts>,
    /// Facts from the `agent_switches` row, if present.
    pub switch: Option<SwitchRowFacts>,
    /// Whether the paired `M` and `S` fields agree (identities, initiator, prior/requested
    /// agent and model, approval mode, timestamp, and `M.application == Refused`).
    pub fields_agree: bool,
}

/// The four valid persisted shapes of a selection request across `M` and `S`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SelectionShape {
    /// Native `M` row only (`M.state != HandedOff`).
    NativeOnly,
    /// Direct same-agent handoff (`S.origin == SetModelDirect`, no `M`).
    DirectSameAgentHandoff,
    /// Cross-agent handoff (`S.origin == SwitchAgent`, no `M`).
    CrossAgentHandoff,
    /// Native fallback pair (`M.state == HandedOff` + `S.origin == SetModelFallback`
    /// with agreeing fields).
    NativeFallbackPair,
}

/// The `(M, S)` rows do not match any valid selection shape.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DamagedMetadata;

/// Classify a persisted `(M, S)` row pair into `Ok(None)` (absent), one of the four
/// valid [`SelectionShape`]s, or `Err(DamagedMetadata)`.
pub fn resolve_shape(facts: RowPairFacts) -> Result<Option<SelectionShape>, DamagedMetadata> {
    match (facts.model, facts.switch) {
        (None, None) => Ok(None),
        (Some(m), None) if m.state != ModelRequestState::HandedOff => {
            Ok(Some(SelectionShape::NativeOnly))
        }
        (None, Some(s)) if s.valid_target => match s.origin {
            SwitchOrigin::SetModelDirect => Ok(Some(SelectionShape::DirectSameAgentHandoff)),
            SwitchOrigin::SwitchAgent => Ok(Some(SelectionShape::CrossAgentHandoff)),
            SwitchOrigin::SetModelFallback => Err(DamagedMetadata),
        },
        (Some(m), Some(s))
            if m.state == ModelRequestState::HandedOff
                && s.origin == SwitchOrigin::SetModelFallback
                && s.valid_target
                && facts.fields_agree =>
        {
            Ok(Some(SelectionShape::NativeFallbackPair))
        }
        _ => Err(DamagedMetadata),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absent_pair_returns_none() {
        let facts = RowPairFacts {
            model: None,
            switch: None,
            fields_agree: false,
        };
        assert_eq!(resolve_shape(facts), Ok(None));
    }

    #[test]
    fn native_only_accepts_non_handed_off_states() {
        for state in [
            ModelRequestState::Pending,
            ModelRequestState::Applied,
            ModelRequestState::NotApplied,
        ] {
            let facts = RowPairFacts {
                model: Some(ModelRowFacts { state }),
                switch: None,
                fields_agree: false,
            };
            assert_eq!(resolve_shape(facts), Ok(Some(SelectionShape::NativeOnly)));
        }
        let handed_off = RowPairFacts {
            model: Some(ModelRowFacts {
                state: ModelRequestState::HandedOff,
            }),
            switch: None,
            fields_agree: true,
        };
        assert_eq!(resolve_shape(handed_off), Err(DamagedMetadata));
    }

    #[test]
    fn single_switch_shapes_and_damaged_cases() {
        assert_eq!(
            resolve_shape(RowPairFacts {
                model: None,
                switch: Some(SwitchRowFacts {
                    origin: SwitchOrigin::SetModelDirect,
                    valid_target: true,
                }),
                fields_agree: false,
            }),
            Ok(Some(SelectionShape::DirectSameAgentHandoff))
        );
        assert_eq!(
            resolve_shape(RowPairFacts {
                model: None,
                switch: Some(SwitchRowFacts {
                    origin: SwitchOrigin::SwitchAgent,
                    valid_target: true,
                }),
                fields_agree: false,
            }),
            Ok(Some(SelectionShape::CrossAgentHandoff))
        );
        assert_eq!(
            resolve_shape(RowPairFacts {
                model: None,
                switch: Some(SwitchRowFacts {
                    origin: SwitchOrigin::SetModelFallback,
                    valid_target: true,
                }),
                fields_agree: true,
            }),
            Err(DamagedMetadata)
        );
        assert_eq!(
            resolve_shape(RowPairFacts {
                model: None,
                switch: Some(SwitchRowFacts {
                    origin: SwitchOrigin::SwitchAgent,
                    valid_target: false,
                }),
                fields_agree: true,
            }),
            Err(DamagedMetadata)
        );
    }

    #[test]
    fn fallback_pair_requires_handed_off_fallback_valid_and_agreeing() {
        let valid = RowPairFacts {
            model: Some(ModelRowFacts {
                state: ModelRequestState::HandedOff,
            }),
            switch: Some(SwitchRowFacts {
                origin: SwitchOrigin::SetModelFallback,
                valid_target: true,
            }),
            fields_agree: true,
        };
        assert_eq!(
            resolve_shape(valid),
            Ok(Some(SelectionShape::NativeFallbackPair))
        );
        assert_eq!(
            resolve_shape(RowPairFacts {
                fields_agree: false,
                ..valid
            }),
            Err(DamagedMetadata)
        );
        assert_eq!(
            resolve_shape(RowPairFacts {
                model: Some(ModelRowFacts {
                    state: ModelRequestState::Pending,
                }),
                ..valid
            }),
            Err(DamagedMetadata)
        );
        assert_eq!(
            resolve_shape(RowPairFacts {
                switch: Some(SwitchRowFacts {
                    origin: SwitchOrigin::SetModelDirect,
                    valid_target: true,
                }),
                ..valid
            }),
            Err(DamagedMetadata)
        );
    }
}
