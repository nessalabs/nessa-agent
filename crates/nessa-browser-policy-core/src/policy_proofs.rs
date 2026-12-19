use crate::access::BrowserAccess;
use crate::policy::{
    finalize_decision, judge_surface, Cause, GatePosture, PolicyDiff, Surface,
};
use crate::revision::PolicyRevision;

#[kani::proof]
fn proof_policy_diff_shrink_and_reopen_invariants() {
    let diff: PolicyDiff = kani::any();

    assert_eq!(diff.close_and_reopen(), diff.allowlist_shrunk());
    assert_eq!(
        diff.close_apply_reopen(),
        diff.proxy_changed() || diff.ca_bundle_changed()
    );

    kani::cover!(diff.close_and_reopen() && !diff.close_apply_reopen());
    kani::cover!(!diff.close_and_reopen() && diff.close_apply_reopen());
    kani::cover!(diff.close_and_reopen() && diff.close_apply_reopen());
    kani::cover!(!diff.close_and_reopen() && !diff.close_apply_reopen());
}

#[kani::proof]
fn proof_enforcement_mode_precedence_and_fail_closed() {
    let posture: GatePosture = kani::any();
    let surface: Surface = kani::any();
    let url_ok: bool = kani::any();
    let allowlist_matches: bool = kani::any();
    let url_err_cause: Cause = kani::any();
    let audit_has_room: bool = kani::any();

    let target_match = if url_ok {
        Ok(allowlist_matches)
    } else {
        Err(url_err_cause)
    };

    let verdict = judge_surface(posture, surface, target_match);
    let decision = finalize_decision(surface, verdict, audit_has_room);

    // Closed gate never allows any surface.
    if matches!(posture, GatePosture::Closed) {
        assert!(!verdict.allowed);
        assert_eq!(verdict.cause, Cause::Closed);
        assert!(!decision.allowed());
    }

    // Published policy invariants.
    if let GatePosture::Published {
        browser_access,
        revision,
    } = posture
    {
        assert_eq!(verdict.revision, revision.get());
        assert!(verdict.needs_record);

        // BrowserAccess::Off never allows any surface.
        if browser_access == BrowserAccess::Off {
            assert!(!verdict.allowed);
            assert!(!decision.allowed());
        }
        // BrowserAccess::ReadOnly never allows Download.
        if browser_access == BrowserAccess::ReadOnly && surface == Surface::Download {
            assert!(!verdict.allowed);
            assert!(!decision.allowed());
        }
        // Unmatched host never allows under a published policy.
        if !allowlist_matches {
            assert!(!verdict.allowed);
            assert!(!decision.allowed());
        }
    }

    // Fail-closed audit cap: whenever a record is required and there is no room,
    // the final decision MUST deny.
    if verdict.needs_record && !audit_has_room {
        assert!(!decision.allowed());
        assert!(!decision.recorded());
        assert!(!decision.message().is_empty());
    }

    // Denied decisions always carry a non-empty message; allowed decisions carry empty message.
    assert_eq!(decision.allowed(), decision.message().is_empty());

    kani::cover!(decision.allowed() && decision.recorded());
    kani::cover!(decision.allowed() && !decision.recorded());
    kani::cover!(!decision.allowed() && decision.recorded());
    kani::cover!(!decision.allowed() && !decision.recorded());
}

#[kani::proof]
fn proof_restricting_browser_access_never_loosens_enforcement() {
    let m1: BrowserAccess = kani::any();
    let m2: BrowserAccess = kani::any();
    let revision: PolicyRevision = kani::any();
    let surface: Surface = kani::any();
    let allowlist_matches: bool = kani::any();
    let audit_has_room: bool = kani::any();

    let combined = m1.most_restrictive(m2);

    let d_combined = finalize_decision(
        surface,
        judge_surface(
            GatePosture::Published {
                browser_access: combined,
                revision,
            },
            surface,
            Ok(allowlist_matches),
        ),
        audit_has_room,
    );
    let d1 = finalize_decision(
        surface,
        judge_surface(
            GatePosture::Published {
                browser_access: m1,
                revision,
            },
            surface,
            Ok(allowlist_matches),
        ),
        audit_has_room,
    );
    let d2 = finalize_decision(
        surface,
        judge_surface(
            GatePosture::Published {
                browser_access: m2,
                revision,
            },
            surface,
            Ok(allowlist_matches),
        ),
        audit_has_room,
    );

    // If the more-restrictive combined mode allows a surface, both constituent modes must allow it.
    if d_combined.allowed() {
        assert!(d1.allowed());
        assert!(d2.allowed());
    }

    kani::cover!(d_combined.allowed());
    kani::cover!(!d_combined.allowed() && d1.allowed());
    kani::cover!(!d_combined.allowed() && d2.allowed());
}
