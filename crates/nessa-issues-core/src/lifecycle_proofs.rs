use crate::lifecycle::{
    can_add_link, AgentMove, EndReason, IssueRefusal, IssueRosterCore, PersonMove, MAX_EXTERNAL,
};
use crate::values::Status;

#[derive(Clone, Copy, Debug, PartialEq, Eq, kani::Arbitrary)]
struct Id(u8);

fn any_valid_roster() -> IssueRosterCore<Id, 2> {
    let status: Status = kani::any();
    let version: u64 = kani::any();
    let updated_at: u64 = kani::any();

    if status.is_closed() {
        return IssueRosterCore::new(status, version, updated_at, None);
    }

    let lead: Option<Id> = kani::any();
    let helper_count: usize = kani::any();
    kani::assume(helper_count <= 2);

    let mut helpers = [Id(0); 2];
    let mut i = 0;
    while i < helper_count {
        let h: Id = kani::any();
        kani::assume(lead != Some(h));
        let mut j = 0;
        while j < i {
            kani::assume(helpers[j] != h);
            j += 1;
        }
        helpers[i] = h;
        i += 1;
    }

    let roster = IssueRosterCore::from_parts(
        status,
        version,
        updated_at,
        lead,
        helpers[..helper_count].iter().copied(),
    );
    assert!(roster.invariants_hold());
    roster
}

#[kani::proof]
#[kani::unwind(4)]
fn proof_hand_to_preserves_lead_helper_exclusion() {
    let roster = any_valid_roster();
    let thread: Id = kani::any();
    let now: u64 = kani::any();
    let base: u64 = roster.version;

    match roster.hand_to(base, thread, now) {
        Ok(tr) => {
            assert!(tr.next.invariants_hold());
            assert_eq!(tr.next.lead, Some(thread));
            assert!(!tr.next.has_helper(&thread));
            assert!(tr.next.version > roster.version);
            kani::cover!(roster.has_helper(&thread));
            kani::cover!(roster.lead.is_some() && !roster.has_helper(&thread));
        }
        Err(err) => {
            kani::cover!(err == IssueRefusal::Closed);
            kani::cover!(err == IssueRefusal::AlreadyThere);
            kani::cover!(err == IssueRefusal::Stale && roster.version == u64::MAX);
        }
    }
}

#[kani::proof]
#[kani::unwind(4)]
fn proof_add_helper_preserves_lead_helper_exclusion() {
    let roster = any_valid_roster();
    let thread: Id = kani::any();
    let now: u64 = kani::any();
    let base: u64 = roster.version;

    match roster.add_helper(base, thread, now) {
        Ok(tr) => {
            assert!(tr.next.invariants_hold());
            assert!(tr.next.has_helper(&thread));
            assert_ne!(tr.next.lead, Some(thread));
            assert!(tr.next.helper_len() <= 2);
            assert!(tr.next.version > roster.version);
            kani::cover!(tr.next.lead.is_some());
        }
        Err(err) => {
            kani::cover!(err == IssueRefusal::AlreadyThere && roster.lead == Some(thread));
            kani::cover!(err == IssueRefusal::AlreadyThere && roster.has_helper(&thread));
            kani::cover!(err == IssueRefusal::TooManyHelpers);
            kani::cover!(err == IssueRefusal::Closed);
        }
    }
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_closing_clears_lead_and_helpers() {
    let roster = any_valid_roster();
    let now: u64 = kani::any();
    let base: u64 = roster.version;

    let pm: PersonMove = kani::any();
    if let Ok(tr) = roster.person_move(base, pm, now) {
        assert!(tr.next.invariants_hold());
        if tr.next.status.is_closed() {
            assert!(tr.next.lead.is_none());
            assert_eq!(tr.next.helper_len(), 0);
            if let Some((_, reason)) = tr.ended_lead {
                assert_eq!(reason, EndReason::Closed);
            }
            for (_, reason) in tr.ended_helpers() {
                assert_eq!(*reason, EndReason::Closed);
            }
            kani::cover!(roster.lead.is_some() && roster.helper_len() > 0);
        } else {
            kani::cover!(roster.status.is_closed() && tr.next.status == Status::Todo);
        }
    }
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_agent_move_and_closed_issue_refusals() {
    let roster = any_valid_roster();
    let now: u64 = kani::any();
    let base: u64 = roster.version;
    let am: AgentMove = kani::any();

    if let Ok(tr) = roster.agent_move(base, am, now) {
        assert!(tr.next.invariants_hold());
        if tr.next.status.is_closed() {
            assert!(tr.next.lead.is_none());
            assert_eq!(tr.next.helper_len(), 0);
            kani::cover!(am == AgentMove::Finish && roster.lead.is_some());
        }
    }

    if roster.status.is_closed() && roster.version < u64::MAX {
        let t: Id = kani::any();
        assert_eq!(roster.hand_to(base, t, now), Err(IssueRefusal::Closed));
        assert_eq!(roster.add_helper(base, t, now), Err(IssueRefusal::Closed));
        assert_eq!(roster.remove_lead(base, now), Err(IssueRefusal::Closed));
        assert_eq!(roster.agent_move(base, am, now), Err(IssueRefusal::Closed));
        kani::cover!(true);
    }
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_remove_lead_and_remove_helper_preserve_invariants() {
    let roster = any_valid_roster();
    let thread: Id = kani::any();
    let now: u64 = kani::any();
    let base: u64 = roster.version;

    if let Ok(tr) = roster.remove_lead(base, now) {
        assert!(tr.next.invariants_hold());
        assert!(tr.next.lead.is_none());
        assert_eq!(tr.ended_count(), 1);
        assert!(matches!(tr.ended_lead, Some((_, EndReason::Removed))));
        kani::cover!(matches!(roster.status, Status::Working | Status::Review));
    }

    if let Ok(tr) = roster.remove_helper(base, &thread, now) {
        assert!(tr.next.invariants_hold());
        assert!(!tr.next.has_helper(&thread));
        assert_eq!(tr.ended_count(), 1);
        kani::cover!(true);
    }
}

#[kani::proof]
#[kani::unwind(18)]
fn proof_external_link_budget_and_uniqueness() {
    let len: usize = kani::any();
    kani::assume(len <= MAX_EXTERNAL);
    let mut existing = [Id(0); MAX_EXTERNAL];
    for slot in existing.iter_mut().take(len) {
        *slot = kani::any();
    }
    let slice = &existing[..len];
    let candidate: Id = kani::any();

    match can_add_link(slice, &candidate) {
        Ok(()) => {
            assert!(len < MAX_EXTERNAL);
            assert!(!slice.iter().any(|e| e == &candidate));
            kani::cover!(true);
        }
        Err(IssueRefusal::AlreadyThere) => {
            assert!(slice.iter().any(|e| e == &candidate));
            kani::cover!(true);
        }
        Err(IssueRefusal::TooManyLinks) => {
            assert_eq!(len, MAX_EXTERNAL);
            assert!(!slice.iter().any(|e| e == &candidate));
            kani::cover!(true);
        }
        Err(_) => unreachable!(),
    }
}
