use crate::run_entry::{
    Dropped, EndedCore, EntryKind, LaunchOutcome, LetGoOutcome, LostCore, OutputDeliver,
    OutputSeqCore, PhaseCore, Refused, RunEntryCore, StopAsk, StopOutcome, MAX_UNACKED_INPUT_BYTES,
};

type Entry = RunEntryCore<u8, bool, u8, u8>;
type Ended = EndedCore<bool, u8, u8>;

#[kani::proof]
fn proof_ended_is_terminal() {
    let mut entry: Entry = kani::any();
    let ended_reason: Ended = kani::any();
    entry.phase = PhaseCore::Ended(ended_reason);
    let epoch_before = entry.cmd_epoch;

    let frame_key: u8 = kani::any();
    let frame_epoch: u64 = kani::any();
    let now_ms: u64 = kani::any();
    let lost_after_ms: u64 = kani::any();
    let ask: StopAsk = kani::any();
    let other_ended: Ended = kani::any();
    let len: u64 = kani::any();

    assert!(entry.is_ended());
    assert!(!entry.launched());
    assert!(!entry.serves_channels());
    assert!(entry.gate_frame(&frame_key, frame_epoch).is_err());
    assert_eq!(entry.launch(kani::any(), kani::any(), now_ms), Err(Refused::NotOpen));
    assert!(!entry.mark_queued_launching());
    assert!(!entry.not_sent(now_ms));
    assert!(!entry.started());
    assert_eq!(entry.stop(ask, now_ms, lost_after_ms), StopOutcome::NoChange);
    assert_eq!(
        entry.let_go(now_ms, lost_after_ms),
        LetGoOutcome::ForgetImmediately
    );
    assert_eq!(entry.reserve_input_bytes(len), Err(Refused::Closed));
    assert_eq!(entry.tick_deadline(now_ms, lost_after_ms), None);
    assert_eq!(entry.end(other_ended), None);

    // Phase and epoch remain completely unchanged.
    assert_eq!(entry.phase, PhaseCore::Ended(ended_reason));
    assert_eq!(entry.cmd_epoch, epoch_before);
    kani::cover!(entry.let_go);
    kani::cover!(!entry.let_go);
}

#[kani::proof]
fn proof_cmd_epoch_is_invariant_across_all_transitions() {
    let mut entry: Entry = kani::any();
    let epoch_before = entry.cmd_epoch;
    let now_ms: u64 = kani::any();
    let lost_after_ms: u64 = kani::any();
    let op: u8 = kani::any();
    kani::assume(op < 9);

    match op {
        0 => {
            let _ = entry.launch(kani::any(), kani::any(), now_ms);
        }
        1 => {
            let _ = entry.mark_queued_launching();
        }
        2 => {
            let _ = entry.not_sent(now_ms);
        }
        3 => {
            let _ = entry.started();
        }
        4 => {
            let _ = entry.stop(kani::any(), now_ms, lost_after_ms);
        }
        5 => {
            let _ = entry.let_go(now_ms, lost_after_ms);
        }
        6 => {
            let _ = entry.reserve_input_bytes(kani::any());
        }
        7 => {
            entry.ack_input_bytes(kani::any());
        }
        _ => {
            let _ = entry.end(kani::any());
        }
    }

    assert_eq!(entry.cmd_epoch, epoch_before);
    kani::cover!(op == 0);
    kani::cover!(op == 4);
    kani::cover!(op == 5);
    kani::cover!(op == 8);
}

#[kani::proof]
fn proof_stop_tightening_and_deadlines_monotonic() {
    let mut entry: Entry = kani::any();
    let now_ms: u64 = kani::any();
    let lost_after_ms: u64 = kani::any();
    let ask: StopAsk = kani::any();

    // Enforce well-formed Stopping state (as produced by any prior stop()).
    if matches!(entry.phase, PhaseCore::Stopping) {
        kani::assume(entry.stop.is_some() && entry.stop_by_ms.is_some());
    } else if matches!(entry.phase, PhaseCore::Launching | PhaseCore::Live) {
        kani::assume(entry.stop.is_none() && entry.stop_by_ms.is_none());
    }

    let prev_stop = entry.stop;
    let prev_by = entry.stop_by_ms;
    let outcome = entry.stop(ask, now_ms, lost_after_ms);

    match outcome {
        StopOutcome::EndedNeverLaunched => {
            kani::cover!(true);
        }
        StopOutcome::Stopping(effective) => {
            kani::cover!(prev_stop.is_none());
            kani::cover!(prev_stop.is_some());
            assert!(matches!(entry.phase, PhaseCore::Stopping));
            assert_eq!(entry.stop, Some(effective));
            assert!(entry.stop_by_ms.is_some());
            if let Some(prev) = prev_stop {
                assert!(effective.grace_ms <= prev.grace_ms);
                assert!(effective.kill_ms <= prev.kill_ms);
                assert!(effective.grace_ms < prev.grace_ms || effective.kill_ms < prev.kill_ms);
            }
            if let (Some(prev_deadline), Some(new_deadline)) = (prev_by, entry.stop_by_ms) {
                assert!(new_deadline <= prev_deadline);
            }
        }
        StopOutcome::NoChange => {
            kani::cover!(true);
            assert_eq!(entry.stop, prev_stop);
            assert_eq!(entry.stop_by_ms, prev_by);
        }
    }
}

#[kani::proof]
fn proof_let_go_is_monotonic() {
    let mut entry: Entry = kani::any();
    let now_ms: u64 = kani::any();
    let lost_after_ms: u64 = kani::any();
    let was_let_go = entry.let_go;

    let outcome = entry.let_go(now_ms, lost_after_ms);
    if was_let_go {
        assert!(entry.let_go);
    }
    match outcome {
        LetGoOutcome::ForgetImmediately => {
            kani::cover!(true);
            assert!(entry.is_ended());
        }
        LetGoOutcome::Stop(StopOutcome::EndedNeverLaunched) => {
            kani::cover!(true);
            assert!(entry.let_go);
            assert!(matches!(
                entry.phase,
                PhaseCore::Unlaunched | PhaseCore::Queued
            ));
        }
        LetGoOutcome::Stop(StopOutcome::Stopping(ask)) => {
            kani::cover!(true);
            assert!(entry.let_go);
            assert_eq!(ask.grace_ms, 0);
            assert_eq!(ask.kill_ms, 0);
            assert!(matches!(entry.phase, PhaseCore::Stopping));
        }
        LetGoOutcome::Stop(StopOutcome::NoChange) => {
            kani::cover!(true);
            assert!(entry.let_go);
            assert!(matches!(entry.phase, PhaseCore::Stopping));
        }
    }
}

#[kani::proof]
fn proof_unacked_input_bytes_bounded_and_cleared_on_end() {
    let mut entry: Entry = kani::any();
    kani::assume(entry.unacked_input_bytes <= MAX_UNACKED_INPUT_BYTES);

    let write_len: u64 = kani::any();
    let res = entry.reserve_input_bytes(write_len);
    assert!(entry.unacked_input_bytes <= MAX_UNACKED_INPUT_BYTES);
    kani::cover!(res.is_ok());
    kani::cover!(res == Err(Refused::Full));
    kani::cover!(res == Err(Refused::Closed));

    let ack_len: u64 = kani::any();
    let before_ack = entry.unacked_input_bytes;
    entry.ack_input_bytes(ack_len);
    assert!(entry.unacked_input_bytes <= before_ack);
    assert!(entry.unacked_input_bytes <= MAX_UNACKED_INPUT_BYTES);

    let ended: Ended = kani::any();
    if entry.end(ended).is_some() {
        kani::cover!(true);
        assert_eq!(entry.unacked_input_bytes, 0);
    }
}

#[kani::proof]
fn proof_frame_gating_exact_partition() {
    let entry: Entry = kani::any();
    let frame_key: u8 = kani::any();
    let frame_epoch: u64 = kani::any();

    let res = entry.gate_frame(&frame_key, frame_epoch);
    if entry.key != frame_key {
        kani::cover!(true);
        assert_eq!(res, Err(Dropped::OtherKey));
    } else if entry.cmd_epoch != frame_epoch {
        kani::cover!(true);
        assert_eq!(res, Err(Dropped::OtherEpoch));
    } else if entry.is_ended() || matches!(entry.phase, PhaseCore::Unlaunched) {
        kani::cover!(true);
        assert_eq!(res, Err(Dropped::AfterEnd));
    } else {
        kani::cover!(true);
        assert_eq!(res, Ok(()));
    }
}

#[kani::proof]
fn proof_output_seq_monotonic_and_overflow_safe() {
    let mut seq: OutputSeqCore = kani::any();
    kani::assume(seq.read <= seq.next);

    let deliver_seq: u64 = kani::any();
    let prev_next = seq.next;
    let outcome = seq.deliver(deliver_seq);
    assert!(seq.read <= seq.next);
    assert!(seq.next >= prev_next);

    match outcome {
        OutputDeliver::AfterEnd => {
            kani::cover!(true);
            assert!(seq.closed);
        }
        OutputDeliver::Repeat { ack_to } => {
            kani::cover!(ack_to.is_some());
            kani::cover!(ack_to.is_none());
            if let Some(a) = ack_to {
                assert_eq!(a + 1, seq.read);
            }
        }
        OutputDeliver::Gap => {
            kani::cover!(deliver_seq > prev_next);
            kani::cover!(deliver_seq == u64::MAX && prev_next == u64::MAX);
        }
        OutputDeliver::Delivered => {
            kani::cover!(true);
            assert_eq!(seq.next, prev_next + 1);
        }
    }

    let read_seq: u64 = kani::any();
    let prev_read = seq.read;
    let advanced = seq.advance_read(read_seq);
    assert!(seq.read <= seq.next);
    assert!(seq.read >= prev_read);
    kani::cover!(advanced);
    kani::cover!(!advanced);
}

#[kani::proof]
fn proof_launch_transitions_are_valid() {
    let kind: EntryKind = kani::any();
    let key: u8 = kani::any();
    let epoch: u64 = kani::any();
    let mut entry: Entry = RunEntryCore::new(kind, key, epoch);
    let foreign: bool = kani::any();
    let sendable: bool = kani::any();
    let now_ms: u64 = kani::any();

    let res = entry.launch(foreign, sendable, now_ms);
    match res {
        Ok(LaunchOutcome::Superseded) => {
            kani::cover!(true);
            assert!(foreign);
        }
        Ok(LaunchOutcome::QueuedTask) => {
            kani::cover!(true);
            assert!(!foreign && kind == EntryKind::Task);
            assert!(matches!(entry.phase, PhaseCore::Queued));
            assert_eq!(entry.queued_since_ms, Some(now_ms));
        }
        Ok(LaunchOutcome::Launching) => {
            kani::cover!(true);
            assert!(!foreign && kind == EntryKind::Turn && sendable);
            assert!(matches!(entry.phase, PhaseCore::Launching));
        }
        Ok(LaunchOutcome::Queued) => {
            kani::cover!(true);
            assert!(!foreign && kind == EntryKind::Turn && !sendable);
            assert!(matches!(entry.phase, PhaseCore::Queued));
            assert_eq!(entry.queued_since_ms, Some(now_ms));
        }
        Err(_) => unreachable!("fresh Unlaunched entry always accepts launch"),
    }
    assert_eq!(entry.cmd_epoch, epoch);

    // Tick deadline on Queued/Stopping returns only NotSent/Unanswered.
    let tick = entry.tick_deadline(kani::any(), kani::any());
    assert!(matches!(
        tick,
        None | Some(LostCore::NotSent) | Some(LostCore::Unanswered)
    ));
}
