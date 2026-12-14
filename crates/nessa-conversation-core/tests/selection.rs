use nessa_conversation_core::selection::{next_step, Cause, Evidence, Facts, Reason, Step};

#[test]
fn selection_table_covers_all_160_inputs() {
    let mut cases = 0;
    for cause in [
        Cause::LiveChangeUnsupported,
        Cause::ProviderDeclined,
        Cause::ProviderAnswer,
        Cause::Audit,
        Cause::UnstartedWork,
        Cause::InvalidConfiguration,
        Cause::OtherContext,
        Cause::ToolsUnsupported,
        Cause::Persistence,
        Cause::Interrupted,
    ] {
        for evidence in [
            Evidence::RequestedCommitted,
            Evidence::Unverified,
            Evidence::PriorVerified,
            Evidence::RefusedBeforeEffect,
        ] {
            for idle in [false, true] {
                for history in [false, true] {
                    let facts = Facts {
                        cause,
                        evidence,
                        idle,
                        history,
                    };
                    let eligible = match evidence {
                        Evidence::PriorVerified => cause == Cause::ProviderAnswer,
                        Evidence::RefusedBeforeEffect => matches!(
                            cause,
                            Cause::LiveChangeUnsupported | Cause::ProviderDeclined
                        ),
                        _ => false,
                    };
                    let expected = if evidence == Evidence::RequestedCommitted {
                        Step::Applied
                    } else if evidence == Evidence::Unverified
                        || (evidence == Evidence::RefusedBeforeEffect
                            && matches!(
                                cause,
                                Cause::ProviderAnswer | Cause::Persistence | Cause::Interrupted
                            ))
                    {
                        Step::Recover
                    } else if !eligible {
                        Step::NotApplied(Reason::Cause(cause))
                    } else if !idle {
                        Step::NotApplied(Reason::TurnRunning)
                    } else if !history {
                        Step::NotApplied(Reason::NoHistory)
                    } else {
                        Step::Handoff
                    };
                    assert_eq!(next_step(facts), expected, "{facts:?}");
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 160);
}
