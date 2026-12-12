use super::{BrowserHostLifecycle, FakeViewHost, TabResidency};
use crate::identity::{PolicyRevision, TabId};

fn host_with(
    tab: TabId,
    residency: TabResidency,
) -> (FakeViewHost, crate::identity::DocumentToken) {
    let mut host = FakeViewHost::new();
    let token = host.insert(tab, residency);
    (host, token)
}

#[test]
fn spec_bcon_002_push_state_keeps_token() {
    let tab = TabId::from_number(1);
    let (mut host, token) = host_with(tab, TabResidency::Live);
    assert_eq!(host.push_state(tab), Some(token));
    assert_eq!(host.document_token(tab), Some(token));
    let committed = host.commit_document(tab).expect("live tab");
    assert_ne!(committed, token);
    assert_eq!(host.push_state(tab), Some(committed));
    assert_eq!(host.document_token(tab), Some(committed));
}

#[test]
fn spec_bcon_002_reopen_mints_token() {
    let tab = TabId::from_number(1);
    let (mut host, token) = host_with(tab, TabResidency::Live);
    host.close_all_views();
    assert_eq!(host.tab_state(tab), Some(TabResidency::Closed));
    assert_eq!(host.document_token(tab), Some(token));
    host.reopen_all_views();
    assert_eq!(host.tab_state(tab), Some(TabResidency::Live));
    assert_ne!(host.document_token(tab), Some(token));
}

#[test]
fn spec_bcon_003_close_reopen_applied_revision() {
    let mut host = FakeViewHost::new();
    let live = TabId::from_number(1);
    let parked = TabId::from_number(2);
    let closed = TabId::from_number(3);
    let live_token = host.insert(live, TabResidency::Live);
    let parked_token = host.insert(parked, TabResidency::Parked);
    let closed_token = host.insert(closed, TabResidency::Closed);
    assert_eq!(host.applied_policy_revision(), PolicyRevision::new(0));

    host.apply_policy_revision(PolicyRevision::new(4));
    host.close_all_views();
    host.reopen_all_views();

    assert_eq!(host.applied_policy_revision(), PolicyRevision::new(4));
    assert_eq!(host.tab_state(live), Some(TabResidency::Live));
    assert_eq!(host.tab_state(parked), Some(TabResidency::Live));
    assert_eq!(host.tab_state(closed), Some(TabResidency::Closed));
    assert_ne!(host.document_token(live), Some(live_token));
    assert_ne!(host.document_token(parked), Some(parked_token));
    assert_eq!(host.document_token(closed), Some(closed_token));

    host.apply_policy_revision(PolicyRevision::new(4));
    assert_eq!(host.applied_policy_revision(), PolicyRevision::new(4));
    host.close_all_views();
    assert_eq!(host.applied_policy_revision(), PolicyRevision::new(4));
    host.apply_policy_revision(PolicyRevision::new(5));
    assert_eq!(host.applied_policy_revision(), PolicyRevision::new(5));
}
