use super::{Quiet, Silence, DIRECT, STANDARD};

fn told(silence: &mut Silence, now_ms: u64, undelivered: u64) -> Quiet {
    let (next, quiet) = silence.at(now_ms, undelivered);
    *silence = next;
    quiet
}

fn asked_at(now_ms: u64) -> Silence {
    let mut silence = Silence::new(now_ms - 4 * STANDARD.step_ms, STANDARD);
    for step in 1..4 {
        let at = now_ms - (4 - step) * STANDARD.step_ms;
        assert_eq!(told(&mut silence, at, 0), Quiet::Wait);
    }
    assert_eq!(told(&mut silence, now_ms, 0), Quiet::Ask);
    silence
}

#[test]
fn spec_call_012_gone_gateway_is_asked_first() {
    let mut silence = asked_at(20_000);
    let answers =
        [25_000, 29_999, 30_000, 34_999, 35_000].map(|now_ms| told(&mut silence, now_ms, 0));
    assert_eq!(
        answers,
        [
            Quiet::Wait,
            Quiet::Wait,
            Quiet::Wait,
            Quiet::Wait,
            Quiet::Gone
        ]
    );
}

#[test]
fn spec_call_012_slept() {
    let mut silence = asked_at(20_000);
    let woke = 3_600_000;
    assert_eq!(told(&mut silence, woke, 0), Quiet::Wait);
    assert_eq!(told(&mut silence, woke + 5_000, 0), Quiet::Wait);
    assert_eq!(told(&mut silence, woke + 9_999, 0), Quiet::Wait);
    assert_eq!(told(&mut silence, woke + 10_000, 0), Quiet::Gone);
}

#[test]
fn spec_call_012_long_upload() {
    let mut silence = asked_at(20_000);
    let upload = 400_000;
    for step in 1..13 {
        assert_eq!(
            told(&mut silence, 20_000 + step * STANDARD.step_ms, upload),
            Quiet::Wait
        );
    }
    assert_eq!(told(&mut silence, 85_000, upload), Quiet::Gone);
}

#[test]
fn fast_direct_heartbeat() {
    let mut silent = Silence::new(0, DIRECT);
    for now in [200, 400] {
        assert_eq!(told(&mut silent, now, 0), Quiet::Wait);
    }
    assert_eq!(told(&mut silent, 600, 0), Quiet::Ask);
    let mut upload = silent;
    for now in (800..1600).step_by(200) {
        silent.path_changed(now);
        assert_eq!(told(&mut silent, now, 0), Quiet::Wait);
        assert_eq!(told(&mut upload, now, 8_000), Quiet::Wait);
    }
    assert_eq!(told(&mut silent, 1600, 0), Quiet::Gone);
    for now in (1600..2600).step_by(200) {
        assert_eq!(told(&mut upload, now, 8_000), Quiet::Wait);
    }
    assert_eq!(told(&mut upload, 2600, 8_000), Quiet::Gone);

    let mut changed = Silence::new(0, DIRECT);
    changed.path_changed(1);
    assert_eq!(told(&mut changed, 1, 0), Quiet::Ask);
    assert_eq!(told(&mut changed, 60_000, 0), Quiet::Wait);
}

#[test]
fn spec_call_012_a_wait_never_passes_the_end_of_its_step() {
    const SLACK_MS: u64 = 20;
    let mut silent = Silence::new(0, DIRECT);
    let mut now_ms = 0;
    loop {
        match told(&mut silent, now_ms, 0) {
            Quiet::Gone => break,
            Quiet::Wait | Quiet::Ask => now_ms += silent.wait_ms(now_ms, 100) + SLACK_MS,
        }
    }
    let steps = DIRECT.before_ask + DIRECT.for_answer;
    assert_eq!(now_ms, steps * (DIRECT.step_ms + SLACK_MS));

    let step = Silence::new(0, DIRECT);
    assert_eq!(
        [0, 150, 200, 900].map(|now_ms| step.wait_ms(now_ms, 100)),
        [100, 50, 1, 1]
    );
}
