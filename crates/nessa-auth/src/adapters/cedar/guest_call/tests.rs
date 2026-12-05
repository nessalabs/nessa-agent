use super::*;

fn admits(method: &str, guest_method: bool, active: bool) -> bool {
    CedarGuestCallPolicy::new()
        .unwrap()
        .admits(&GuestCallFacts {
            guest: "org:acme/kai",
            method,
            guest_method,
            active,
        })
        .unwrap()
}

#[test]
fn a_current_guest_calls_only_methods_marked_for_guests() {
    assert!(admits("conversation.read", true, true));
    assert!(admits("issue.comment", true, true));
    assert!(!admits("conversation.create", false, true));
    assert!(!admits("share.grant", false, true));
}

#[test]
fn an_ended_guest_calls_nothing() {
    assert!(!admits("conversation.read", true, false));
    assert!(!admits("guest.refresh", true, false));
}
