use super::*;
use nessa_deployment::application::LeaseExpiry;
use nessa_deployment::{Incarnation, ReplicaId};

#[test]
fn expired_lease_message_names_last_renewal_deadline_and_lateness() {
    let last_renewal = UNIX_EPOCH + Duration::from_secs(1_765_700_000);
    let deadline = last_renewal + Duration::from_secs(10);
    let late_seconds = format_lease_end(&LeadershipEnd::Expired(LeaseExpiry {
        last_renewal,
        deadline,
        overdue: Some(Duration::from_millis(42_500)),
    }))
    .expect("expired lease logs a message");
    assert!(
        late_seconds.contains("the lease expired before it was renewed"),
        "{late_seconds}"
    );
    assert!(
        late_seconds.contains("last renewal 2025-12-14T08:13:20Z"),
        "{late_seconds}"
    );
    assert!(
        late_seconds.contains("deadline 2025-12-14T08:13:30Z"),
        "{late_seconds}"
    );
    assert!(late_seconds.contains("42.5s late"), "{late_seconds}");
    assert!(!late_seconds.contains("another replica"), "{late_seconds}");

    let subsecond = format_lease_end(&LeadershipEnd::Expired(LeaseExpiry {
        last_renewal,
        deadline,
        overdue: Some(Duration::from_millis(500)),
    }))
    .unwrap();
    assert!(subsecond.contains("500ms late"), "{subsecond}");

    let exact_second = format_lease_end(&LeadershipEnd::Expired(LeaseExpiry {
        last_renewal,
        deadline,
        overdue: Some(Duration::from_secs(1)),
    }))
    .unwrap();
    assert!(exact_second.contains("1.0s late"), "{exact_second}");

    let proactive = format_lease_end(&LeadershipEnd::Expired(LeaseExpiry {
        last_renewal,
        deadline,
        overdue: None,
    }))
    .unwrap();
    assert_eq!(
        proactive,
        "the lease expired before it was renewed (last renewal 2025-12-14T08:13:20Z, deadline 2025-12-14T08:13:30Z); stopping"
    );
}

#[test]
fn superseded_lease_message_names_new_holder_slot_and_incarnation() {
    let holder = ReplicaId::new(SlotId::new("a").unwrap(), Incarnation::new(2).unwrap());
    let message = format_lease_end(&LeadershipEnd::Lost {
        holder: Some(holder),
    })
    .expect("superseded lease logs a message");
    assert_eq!(message, "replica a/2 now holds the lease; stopping");
    assert_eq!(
        format_lease_end(&LeadershipEnd::Lost { holder: None }).as_deref(),
        Some("the deployment lease is no longer held; stopping")
    );
    assert_eq!(format_lease_end(&LeadershipEnd::Released), None);
}
