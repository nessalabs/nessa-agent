#[path = "packaged_dictation_close/native/dispatch/admission.rs"]
mod dispatch_admission;
#[path = "packaged_dictation_close/gate.rs"]
mod gate;

use std::cell::Cell;
use std::time::Duration;

use dispatch_admission::Admission as DispatchAdmission;
use gate::{Admission, Gate, Sender, Settlement};
use nessa_timer::clock;

#[test]
fn dispatch_deadline_refuses_even_without_worker_cancellation() {
    let deadline = clock::os::now();
    let admission = DispatchAdmission::new(deadline);
    assert_eq!(admission.enter(|| admission.deadline()), Ok(false));
    assert!(admission.cancel_wait());
}

#[test]
fn dispatch_cancellation_and_main_admission_each_win_only_while_queued() {
    let now = clock::os::now();
    let deadline = now + Duration::from_secs(1);

    let cancelled = DispatchAdmission::new(deadline);
    assert!(cancelled.cancel_wait());
    assert_eq!(cancelled.enter(|| now), Ok(false));

    let admitted = DispatchAdmission::new(deadline);
    assert_eq!(admitted.enter(|| now), Ok(true));
    assert!(!admitted.cancel_wait());
    assert_eq!(admitted.enter(|| now), Ok(false));
}

#[test]
fn late_old_sender_and_wrong_handle_cannot_consume_current_flight() {
    let now = clock::os::now();
    let mut gate = Gate::new(Duration::from_secs(1));
    gate.start_show();
    gate.confirm_show();
    assert!(gate.bind(Sender(1)));
    let Admission::Waiting(old) = gate.request(now) else {
        panic!("old flight")
    };
    gate.revoke();
    assert!(gate.bind(Sender(2)));
    assert!(gate.permission(4));
    let Admission::Waiting(current) = gate.request(now) else {
        panic!("current flight")
    };
    assert!(!gate.prepared(Sender(1), current));
    assert!(gate.prepared(Sender(2), current));
    assert_eq!(
        gate.ack(Sender(1), old, now, || panic!("hide")),
        Settlement::Ignored
    );
    assert_eq!(
        gate.ack(Sender(1), current, now, || panic!("hide")),
        Settlement::Ignored
    );
    assert!(!gate.no_grant(3));
    assert!(gate.late_grant(4, 5));
    assert!(!gate.stopped(6));
    assert_eq!(
        gate.ack(Sender(2), current, now, || panic!("hide")),
        Settlement::Unconfirmed
    );
    assert!(gate.stopped(5));
    let called_in_ack = Cell::new(false);
    assert_eq!(
        gate.ack(Sender(2), current, now, || {
            called_in_ack.set(true);
            true
        }),
        Settlement::Hidden
    );
    assert!(called_in_ack.get());
    assert_eq!(
        gate.ack(Sender(2), current, now, || panic!("hide")),
        Settlement::Ignored
    );
}

#[test]
fn expiry_preserves_the_obligation_and_hide_failure_consumes_the_flight() {
    let now = clock::os::now();
    let delay = Duration::from_secs(1);
    let mut gate = Gate::new(delay);
    gate.start_show();
    gate.confirm_show();
    assert!(gate.bind(Sender(1)));
    assert!(gate.permission(1));
    let Admission::Waiting(first) = gate.request(now) else {
        panic!("first flight")
    };
    assert_eq!(gate.request(now), Admission::Duplicate);
    assert_eq!(
        gate.ack(Sender(1), first, now + delay, || panic!("hide")),
        Settlement::Expired
    );
    gate.revoke();
    assert!(!gate.bind(Sender(2)));
    assert!(gate.no_grant(1));
    assert!(gate.bind(Sender(2)));
    let Admission::Waiting(next) = gate.request(now + delay) else {
        panic!("next flight")
    };
    assert!(!gate.expire(first, now + delay + delay));
    assert_eq!(
        gate.ack(Sender(2), next, now + delay, || panic!("hide")),
        Settlement::Unconfirmed
    );
    assert!(gate.prepared(Sender(2), next));
    assert_eq!(
        gate.ack(Sender(2), next, now + delay, || false),
        Settlement::HideFailed
    );
    assert_eq!(
        gate.ack(Sender(2), next, now + delay, || panic!("hide")),
        Settlement::Ignored
    );
}

#[test]
fn reopened_window_needs_a_native_show_confirmation_for_a_new_flight() {
    let now = clock::os::now();
    let mut gate = Gate::new(Duration::from_secs(1));
    assert!(gate.bind(Sender(1)));
    gate.start_show();
    assert_eq!(gate.request(now), Admission::Refused);
    gate.confirm_show();
    let Admission::Waiting(original) = gate.request(now) else {
        panic!("first visible flight")
    };
    assert!(gate.prepared(Sender(1), original));
    gate.start_show();
    assert_eq!(gate.request(now), Admission::Refused);
    assert_eq!(
        gate.ack(Sender(1), original, now, || panic!("hide")),
        Settlement::Ignored
    );
    gate.confirm_show();
    let Admission::Waiting(replacement) = gate.request(now) else {
        panic!("reopened visible flight")
    };
    assert_eq!(replacement.opened, original.opened + 1);
}
