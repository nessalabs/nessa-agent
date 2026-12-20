use nessa_enterprise::application::VisitorDecision;
use nessa_enterprise::domain::{VisitorAdmitFacts, VisitorCallFacts, VisitorVouchFacts};
use nessa_enterprise::infrastructure::cedar::CedarVisitorPolicy;

#[test]
fn prop_visit005_one_rule_fires() {
    let policy = CedarVisitorPolicy::new().unwrap();

    for mask in 0u32..(1 << 7) {
        let facts = VisitorVouchFacts {
            is_person_session: (mask & (1 << 0)) != 0,
            has_grant: (mask & (1 << 1)) != 0,
            view_fresh: (mask & (1 << 2)) != 0,
            target_joined: (mask & (1 << 3)) != 0,
            active_member_here: (mask & (1 << 4)) != 0,
            sharing_in_on: (mask & (1 << 5)) != 0,
            target_has_origin: (mask & (1 << 6)) != 0,
        };
        let expected = if !facts.is_person_session {
            VisitorDecision::Deny("not_person_session".to_owned())
        } else if !facts.has_grant {
            VisitorDecision::Deny("grant_missing".to_owned())
        } else if !facts.view_fresh {
            VisitorDecision::Deny("view_too_old".to_owned())
        } else if !facts.target_joined {
            VisitorDecision::Deny("target_not_joined".to_owned())
        } else if !facts.active_member_here {
            VisitorDecision::Deny("not_active_member".to_owned())
        } else if !facts.sharing_in_on {
            VisitorDecision::Deny("sharing_in_off".to_owned())
        } else if !facts.target_has_origin {
            VisitorDecision::Deny("target_has_no_origin".to_owned())
        } else {
            VisitorDecision::Allow
        };
        assert_eq!(policy.evaluate_vouch(&facts), expected, "vouch mask={mask}");
    }

    for mask in 0u32..(1 << 10) {
        let facts = VisitorCallFacts {
            same_enterprise: (mask & (1 << 0)) != 0,
            signer_joined: (mask & (1 << 1)) != 0,
            active_member_of_signer: (mask & (1 << 2)) != 0,
            current: (mask & (1 << 3)) != 0,
            view_fresh: (mask & (1 << 4)) != 0,
            signer_sharing_in: (mask & (1 << 5)) != 0,
            sharing_out: (mask & (1 << 6)) != 0,
            offer_live: (mask & (1 << 7)) != 0,
            not_withdrawn_since_dial: (mask & (1 << 8)) != 0,
            subject_reaches: (mask & (1 << 9)) != 0,
        };
        let expected = if !facts.same_enterprise {
            VisitorDecision::Deny("other_enterprise".to_owned())
        } else if !facts.signer_joined {
            VisitorDecision::Deny("not_sibling".to_owned())
        } else if !facts.active_member_of_signer {
            VisitorDecision::Deny("not_member_of_signer".to_owned())
        } else if !facts.current {
            VisitorDecision::Deny("expired".to_owned())
        } else if !facts.view_fresh {
            VisitorDecision::Deny("view_too_old".to_owned())
        } else if !facts.signer_sharing_in {
            VisitorDecision::Deny("signer_sharing_in_off".to_owned())
        } else if !facts.sharing_out {
            VisitorDecision::Deny("sharing_out_off".to_owned())
        } else if !facts.offer_live {
            VisitorDecision::Deny("no_offer".to_owned())
        } else if !facts.not_withdrawn_since_dial {
            VisitorDecision::Deny("withdrawn_since_dial".to_owned())
        } else if !facts.subject_reaches {
            VisitorDecision::Deny("subject_not_reaching".to_owned())
        } else {
            VisitorDecision::Allow
        };
        assert_eq!(policy.evaluate_call(&facts), expected, "call mask={mask}");
    }

    let admit_order = [
        "other_enterprise",
        "not_sibling",
        "not_member_of_signer",
        "not_toward_here",
        "expired",
        "view_too_old",
        "signer_sharing_in_off",
        "sharing_out_off",
        "no_offer",
        "withdrawn_since_dial",
        "dial_ahead",
        "subject_not_reaching",
        "older_statement",
        "roster_warming",
    ];
    for first_false in 0..=admit_order.len() {
        for tail_bits in [0u32, 0xFFFF, 0xAAAA, 0x5555] {
            let bit = |idx: usize| {
                if idx < first_false {
                    true
                } else if idx == first_false {
                    false
                } else {
                    (tail_bits & (1 << idx)) != 0
                }
            };
            let facts = VisitorAdmitFacts {
                same_enterprise: bit(0),
                signer_joined: bit(1),
                active_member_of_signer: bit(2),
                toward_here: bit(3),
                current: bit(4),
                view_fresh: bit(5),
                signer_sharing_in: bit(6),
                sharing_out: bit(7),
                offer_live: bit(8),
                not_withdrawn_since_dial: bit(9),
                not_dial_ahead: bit(10),
                subject_reaches: bit(11),
                not_older_statement: bit(12),
                roster_ready: bit(13),
                same_key: true,
                same_person: true,
                newer_in_window: true,
            };
            let fired = policy.fired_ids_for_admit(&facts);
            assert_eq!(
                fired.len(),
                1,
                "expected exactly 1 fired rule, got {fired:?}"
            );
            if first_false < admit_order.len() {
                assert_eq!(
                    policy.evaluate_admit(&facts),
                    VisitorDecision::Deny(admit_order[first_false].to_owned())
                );
            } else {
                assert_eq!(policy.evaluate_admit(&facts), VisitorDecision::Allow);
            }
        }
    }

    let refresh_all_true = VisitorAdmitFacts {
        same_enterprise: true,
        signer_joined: true,
        active_member_of_signer: true,
        toward_here: true,
        current: true,
        view_fresh: true,
        signer_sharing_in: true,
        sharing_out: true,
        offer_live: true,
        not_withdrawn_since_dial: true,
        not_dial_ahead: true,
        subject_reaches: true,
        not_older_statement: true,
        roster_ready: true,
        same_key: true,
        same_person: true,
        newer_in_window: true,
    };
    assert_eq!(
        policy.evaluate_refresh(&refresh_all_true),
        VisitorDecision::Allow
    );
    assert_eq!(
        policy.evaluate_refresh(&VisitorAdmitFacts {
            same_key: false,
            same_person: false,
            newer_in_window: false,
            ..refresh_all_true
        }),
        VisitorDecision::Deny("other_key".to_owned())
    );
    assert_eq!(
        policy.evaluate_refresh(&VisitorAdmitFacts {
            same_person: false,
            newer_in_window: false,
            ..refresh_all_true
        }),
        VisitorDecision::Deny("other_person".to_owned())
    );
    assert_eq!(
        policy.evaluate_refresh(&VisitorAdmitFacts {
            newer_in_window: false,
            ..refresh_all_true
        }),
        VisitorDecision::Deny("not_newer_in_window".to_owned())
    );

    for mask in 0u32..(1 << 5) {
        let facts = nessa_enterprise::domain::VisitorShareGrantFacts {
            view_fresh: (mask & (1 << 0)) != 0,
            sharing_out: (mask & (1 << 1)) != 0,
            sibling_joined: (mask & (1 << 2)) != 0,
            sibling_sharing_in: (mask & (1 << 3)) != 0,
            subject_present: (mask & (1 << 4)) != 0,
        };
        let expected = if !facts.view_fresh {
            VisitorDecision::Deny("view_too_old".to_owned())
        } else if !facts.sharing_out {
            VisitorDecision::Deny("sharing_out_off".to_owned())
        } else if !facts.sibling_joined {
            VisitorDecision::Deny("sibling_not_joined".to_owned())
        } else if !facts.sibling_sharing_in {
            VisitorDecision::Deny("sibling_sharing_in_off".to_owned())
        } else if !facts.subject_present {
            VisitorDecision::Deny("subject_not_present".to_owned())
        } else {
            VisitorDecision::Allow
        };
        assert_eq!(
            policy.evaluate_share_grant(&facts),
            expected,
            "share_grant mask={mask}"
        );
    }
}
