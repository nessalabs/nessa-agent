use crate::{Beat, Heartbeat, ANSWERS_A_PING_WITHIN_MS, PINGS_EVERY_MS};

#[kani::proof]
fn proof_cloudcall_009_a_ping_is_never_late() {
    let pinged_ms: u64 = kani::any();
    let now_ms: u64 = kani::any();
    let more_ms: u64 = kani::any();
    kani::assume(pinged_ms <= now_ms);
    let beat = Heartbeat::any().pinged(pinged_ms).answered();
    match beat.at(now_ms, more_ms) {
        Beat::Listen { ms } => assert!(ms > 0 && now_ms - pinged_ms == PINGS_EVERY_MS - ms),
        Beat::Ping => assert!(now_ms - pinged_ms >= PINGS_EVERY_MS),
        Beat::Gone => unreachable!(),
    }
    kani::cover!(beat.at(now_ms, more_ms) == Beat::Ping);
    kani::cover!(matches!(beat.at(now_ms, more_ms), Beat::Listen { .. }));
}

#[kani::proof]
fn proof_cloudcall_009_only_silence_ends_a_socket_and_it_always_does() {
    let pinged_ms: u64 = kani::any();
    let heard_ms: u64 = kani::any();
    let now_ms: u64 = kani::any();
    let more_ms: u64 = kani::any();
    kani::assume(pinged_ms <= heard_ms && heard_ms <= now_ms);
    let waits = Heartbeat::any().pinged(pinged_ms);
    let allowed_ms = ANSWERS_A_PING_WITHIN_MS.saturating_add(more_ms);
    for (beat, since_ms) in [(waits, pinged_ms), (waits.heard(heard_ms), heard_ms)] {
        match beat.at(now_ms, more_ms) {
            Beat::Gone => assert!(now_ms - since_ms >= allowed_ms),
            Beat::Listen { ms } => assert!(ms > 0 && now_ms - since_ms == allowed_ms - ms),
            Beat::Ping => unreachable!(),
        }
    }
    assert!(waits.answered().at(now_ms, more_ms) != Beat::Gone);
    kani::cover!(waits.at(now_ms, more_ms) == Beat::Gone);
    kani::cover!(waits.heard(heard_ms).at(now_ms, more_ms) != Beat::Gone);
}
