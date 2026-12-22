use super::project_rules::{
    can_open_rule_question, has_stale_rule_basis, next_rule_transition, rule_basis_status,
    validate_cited_bases, BasisValidation, RuleBasisRef, RuleBasisStatus, RuleMutationKind,
    RuleQuestionBlock, RuleSnapshot, RuleState, RuleWriteError,
};

fn any_rule_state() -> RuleState {
    match kani::any::<u8>() % 3 {
        0 => RuleState::Confirmed,
        1 => RuleState::Retired,
        _ => RuleState::Declined,
    }
}

fn any_mutation_kind() -> RuleMutationKind {
    match kani::any::<u8>() % 5 {
        0 => RuleMutationKind::ConfirmNew,
        1 => RuleMutationKind::AcceptProposal,
        2 => RuleMutationKind::Edit,
        3 => RuleMutationKind::Retire,
        _ => RuleMutationKind::Decline,
    }
}

#[kani::proof]
fn proof_cas_transition_rejects_stale_and_strictly_increments_rev() {
    let has_current: bool = kani::any();
    let current = if has_current {
        let state = any_rule_state();
        let rev = u64::from(kani::any::<u8>());
        kani::assume(rev >= 1 && rev <= 10);
        Some((state, rev))
    } else {
        None
    };
    let kind = any_mutation_kind();
    let has_base: bool = kani::any();
    let base_rev = if has_base {
        let base = u64::from(kani::any::<u8>());
        kani::assume(base <= 10);
        Some(base)
    } else {
        None
    };

    let result = next_rule_transition(current, kind, base_rev);

    match (current, result) {
        (None, Ok(tr)) => {
            assert_eq!(tr.next_rev, 1);
            assert!(matches!(base_rev, None | Some(0)));
            kani::cover!(tr.next_state == RuleState::Confirmed);
            kani::cover!(tr.next_state == RuleState::Declined);
        }
        (Some((state, rev)), Ok(tr)) => {
            assert_eq!(base_rev, Some(rev));
            assert_eq!(tr.next_rev, rev + 1);
            assert_ne!(state, RuleState::Declined);
            if matches!(
                kind,
                RuleMutationKind::Edit
                    | RuleMutationKind::Retire
                    | RuleMutationKind::AcceptProposal
            ) {
                assert_eq!(state, RuleState::Confirmed);
            }
            kani::cover!(tr.next_state == RuleState::Confirmed);
            kani::cover!(tr.next_state == RuleState::Retired);
            kani::cover!(tr.next_state == RuleState::Declined);
        }
        (Some((state, rev)), Err(err)) => {
            if matches!(err, RuleWriteError::StaleRevision { current_rev } if current_rev == rev) {
                assert!(kind == RuleMutationKind::ConfirmNew || base_rev != Some(rev));
                kani::cover!(true);
            }
            if matches!(err, RuleWriteError::AlreadyTerminal) {
                assert_ne!(state, RuleState::Confirmed);
                kani::cover!(true);
            }
        }
        (None, Err(_)) => {
            kani::cover!(true);
        }
    }
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_validate_cited_bases_matches_has_stale_rule_basis() {
    let rules = [
        RuleSnapshot {
            id: kani::any::<u8>() % 4,
            state: any_rule_state(),
            rev: u64::from(kani::any::<u8>() % 4) + 1,
        },
        RuleSnapshot {
            id: kani::any::<u8>() % 4,
            state: any_rule_state(),
            rev: u64::from(kani::any::<u8>() % 4) + 1,
        },
        RuleSnapshot {
            id: kani::any::<u8>() % 4,
            state: any_rule_state(),
            rev: u64::from(kani::any::<u8>() % 4) + 1,
        },
    ];
    kani::assume(rules[0].id != rules[1].id);
    kani::assume(rules[0].id != rules[2].id);
    kani::assume(rules[1].id != rules[2].id);

    let cited = [
        RuleBasisRef {
            id: kani::any::<u8>() % 4,
            rev: u64::from(kani::any::<u8>() % 4) + 1,
        },
        RuleBasisRef {
            id: kani::any::<u8>() % 4,
            rev: u64::from(kani::any::<u8>() % 4) + 1,
        },
    ];
    let cited_len: usize = kani::any();
    kani::assume(cited_len <= 2);
    let cited_slice = &cited[..cited_len];

    let validation = validate_cited_bases(&rules, cited_slice);
    let stale = has_stale_rule_basis(&rules, cited_slice);

    assert_eq!(matches!(validation, BasisValidation::Valid), !stale);
    if matches!(validation, BasisValidation::Valid) {
        let mut i = 0;
        while i < cited_slice.len() {
            assert_eq!(
                rule_basis_status(&rules, &cited_slice[i]),
                RuleBasisStatus::Current
            );
            i += 1;
        }
        kani::cover!(cited_len > 0);
    } else {
        kani::cover!(matches!(validation, BasisValidation::Stale { .. }));
        kani::cover!(matches!(validation, BasisValidation::NotConfirmed { .. }));
    }
}

#[kani::proof]
#[kani::unwind(4)]
fn proof_edit_or_retire_invalidates_prior_basis() {
    let id = kani::any::<u8>() % 4;
    let old_rev = u64::from(kani::any::<u8>() % 8) + 1;
    let is_retire: bool = kani::any();
    let kind = if is_retire {
        RuleMutationKind::Retire
    } else {
        RuleMutationKind::Edit
    };

    let tr = next_rule_transition(Some((RuleState::Confirmed, old_rev)), kind, Some(old_rev))
        .expect("confirmed rule at exact base_rev transitions cleanly");
    let updated = [RuleSnapshot {
        id,
        state: tr.next_state,
        rev: tr.next_rev,
    }];
    let old_citation = [RuleBasisRef { id, rev: old_rev }];

    let status = rule_basis_status(&updated, &old_citation[0]);
    assert_ne!(status, RuleBasisStatus::Current);
    assert!(has_stale_rule_basis(&updated, &old_citation));
    if is_retire {
        assert_eq!(status, RuleBasisStatus::Retired);
        kani::cover!(true);
    } else {
        assert_eq!(status, RuleBasisStatus::Changed);
        kani::cover!(true);
    }
}

#[kani::proof]
fn proof_rule_question_eligibility_enforces_all_five_guards() {
    let setting_enabled: bool = kani::any();
    let open_questions: usize = kani::any();
    kani::assume(open_questions <= 2);
    let settled_had_guess: bool = kani::any();
    let already_asked: bool = kani::any();
    let topic_state = match kani::any::<u8>() % 4 {
        0 => None,
        1 => Some(RuleState::Confirmed),
        2 => Some(RuleState::Retired),
        _ => Some(RuleState::Declined),
    };

    let res = can_open_rule_question(
        setting_enabled,
        open_questions,
        settled_had_guess,
        already_asked,
        topic_state,
    );

    let all_hold = setting_enabled
        && open_questions == 0
        && settled_had_guess
        && !already_asked
        && !matches!(topic_state, Some(RuleState::Declined));
    assert_eq!(res.is_ok(), all_hold);

    kani::cover!(res.is_ok());
    kani::cover!(res == Err(RuleQuestionBlock::SettingOff));
    kani::cover!(res == Err(RuleQuestionBlock::AlreadyOpen));
    kani::cover!(res == Err(RuleQuestionBlock::NoGuessBasis));
    kani::cover!(res == Err(RuleQuestionBlock::AlreadyAskedForDecision));
    kani::cover!(res == Err(RuleQuestionBlock::TopicDeclined));
}

#[kani::proof]
#[kani::unwind(4)]
fn proof_rule_question_target_capture_prevents_stale_decline() {
    let target_id = kani::any::<u8>() % 3;
    let initial_rev = u64::from(kani::any::<u8>() % 8) + 1;
    let initial_state = any_rule_state();
    let rules = [RuleSnapshot {
        id: target_id,
        state: initial_state,
        rev: initial_rev,
    }];
    let has_req_rev: bool = kani::any();
    let requested_base_rev = if has_req_rev {
        let rev = u64::from(kani::any::<u8>() % 10);
        Some(rev)
    } else {
        None
    };

    let captured = super::project_rules::resolve_rule_question_target(
        &rules,
        Some(&target_id),
        requested_base_rev,
    );

    match initial_state {
        RuleState::Declined => {
            assert_eq!(captured, Err(RuleWriteError::AlreadyTerminal));
            kani::cover!(true);
        }
        RuleState::Confirmed | RuleState::Retired => {
            if let Some(req) = requested_base_rev {
                if req != initial_rev {
                    assert_eq!(
                        captured,
                        Err(RuleWriteError::StaleRevision {
                            current_rev: initial_rev
                        })
                    );
                    kani::cover!(true);
                    return;
                }
            }
            assert_eq!(captured, Ok(Some(initial_rev)));
            if initial_state == RuleState::Confirmed {
                let edited = next_rule_transition(
                    Some((RuleState::Confirmed, initial_rev)),
                    RuleMutationKind::Edit,
                    Some(initial_rev),
                )
                .expect("confirmed rule edits cleanly at its current rev");
                let stale_decline = next_rule_transition(
                    Some((edited.next_state, edited.next_rev)),
                    RuleMutationKind::Decline,
                    captured.unwrap(),
                );
                assert_eq!(
                    stale_decline,
                    Err(RuleWriteError::StaleRevision {
                        current_rev: edited.next_rev
                    })
                );
                kani::cover!(true);
            }
        }
    }
}
