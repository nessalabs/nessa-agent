use super::*;

fn admits(method: &str, active: bool) -> bool {
    CedarGuestCallPolicy::new()
        .unwrap()
        .admits(&GuestCallFacts {
            guest: "org:acme/kai",
            method,
            active,
        })
        .unwrap()
}

#[test]
fn a_current_guest_calls_only_the_guest_methods() {
    for method in [
        "conversation.read",
        "conversation.send",
        "conversation.permissionReview",
        "conversation.questionReview",
        "guest.refresh",
        "share.received",
        "artifact.read",
    ] {
        assert!(admits(method, true), "{method}");
    }
    for method in [
        "conversation.create",
        "conversation.delete",
        "share.grant",
        "artifact.unpublish",
        "attachment.begin",
        "org.unlink",
        "credential.issue",
        "server.health",
    ] {
        assert!(!admits(method, true), "{method}");
    }
}

#[test]
fn an_ended_guest_calls_nothing() {
    assert!(!admits("conversation.read", false));
    assert!(!admits("guest.refresh", false));
}
