use super::{
    Cause, EventCore as Event, Expected, NextCore as Next, OperationCore as Operation, Phase,
    Pinned, ProbeReadingCore as ProbeReading, RegisteredCore as Registered,
    StatusReadingCore as StatusReading,
};

type Op = Operation<u8, u8, u8, u8>;
type Ev = Event<u8, u8, u8, u8>;

fn after_commit(phase: Phase) -> bool {
    matches!(
        phase,
        Phase::StatusChecking | Phase::ReadyChecking | Phase::Registering | Phase::Done
    )
}

fn resumable(phase: Phase) -> bool {
    matches!(
        phase,
        Phase::Waiting
            | Phase::Repairing
            | Phase::StatusChecking
            | Phase::Fetching
            | Phase::Registering
            | Phase::ReadyChecking
    )
}

fn holds(op: &Op) -> bool {
    let committed =
        !(after_commit(op.phase) || op.resume.is_some_and(after_commit)) || op.seen_commit;
    let done_confirmed = op.phase != Phase::Done || op.confirmed().is_some();
    let valid_resume = op.resume.is_none_or(resumable)
        && (op.finished() || op.phase == Phase::Claiming || op.resume.is_none());
    let registered_ok = match &op.registered {
        None => true,
        Some(reg) => {
            reg.credential == reg.gateway_id
                && (op.finished()
                    || (op
                        .pinned
                        .as_ref()
                        .is_none_or(|p| p.gateway_id == reg.gateway_id)
                        && (op.phase == Phase::Probing || op.pinned.is_some())))
        }
    };
    let ready_has_cred = op.finished()
        || !(op.phase == Phase::ReadyChecking || op.resume == Some(Phase::ReadyChecking))
        || (op.pinned.is_some()
            && (op.registered.is_some() || op.pinned.as_ref().is_some_and(|p| p.minted.is_some())));
    let pin_creds_ok = match &op.pinned {
        None => true,
        Some(pinned) => {
            pinned.minted.is_none_or(|c| c == pinned.gateway_id)
                && pinned
                    .expected
                    .as_ref()
                    .and_then(|e| e.confirmed_credential)
                    .is_none_or(|c| c == pinned.gateway_id)
        }
    };
    committed && done_confirmed && valid_resume && registered_ok && ready_has_cred && pin_creds_ok
}

fn valid_event(event: &Ev) -> bool {
    match event {
        Event::Minted {
            gateway_id,
            credential,
        } => credential == gateway_id,
        _ => true,
    }
}

#[kani::proof]
fn proof_hostop_002_start() {
    let target: u8 = kani::any();
    let initial_reg: Option<Registered<u8, u8>> = kani::any();
    if let Some(ref reg) = initial_reg {
        kani::assume(reg.credential == reg.gateway_id);
    }
    let start = Op::start(target, initial_reg);
    assert!(holds(&start));
    kani::cover!(start.registered.is_some());
    kani::cover!(start.registered.is_none());
}

#[kani::proof]
fn proof_hostop_002() {
    let op: Op = kani::any();
    kani::assume(holds(&op));
    let event: Ev = kani::any();
    kani::assume(valid_event(&event));

    let prev_phase = op.phase();
    let prev_pin = op.pin().copied();
    let prev_confirmed = op.confirmed();
    let ev_minted = matches!(event, Event::Minted { .. });
    let ev_ready_answered = matches!(event, Event::ReadyAnswered { .. });
    let ev_locked = matches!(event, Event::Locked);

    let Ok(next) = op.apply(event) else {
        return;
    };

    assert!(holds(&next));
    if let Next::Register(confirmed) = next.next() {
        assert_eq!(confirmed.credential, confirmed.gateway_id);
        assert_eq!(Some(&confirmed.gateway_id), next.pin());
    }

    kani::cover!(next.phase() == Phase::Done);
    kani::cover!(prev_phase == Phase::Probing && next.pin().copied() != prev_pin);
    kani::cover!(
        prev_phase == Phase::Registering
            && ev_minted
            && next.phase() == Phase::Refused(Cause::WrongGateway)
    );
    kani::cover!(
        prev_phase == Phase::ReadyChecking
            && ev_ready_answered
            && next.phase() == Phase::Refused(Cause::WrongGateway)
    );
    kani::cover!(prev_phase == Phase::Registering && ev_locked && next.phase() == Phase::Waiting);
    kani::cover!(
        prev_phase == Phase::StatusChecking
            && prev_confirmed.is_some()
            && next.confirmed().is_none()
            && !next.finished()
    );
    kani::cover!(
        prev_phase == Phase::StatusChecking
            && prev_confirmed.is_some()
            && next.confirmed() == prev_confirmed
            && !next.finished()
    );
    kani::cover!(matches!(next.next(), Next::Register(_)));
}

#[kani::proof]
fn proof_hostop_002_repin_drops_old_gateway_state() {
    let g1: u8 = kani::any();
    let g2: u8 = kani::any();
    kani::assume(g1 != g2);

    let target: u8 = kani::any();
    let old_build: u8 = kani::any();
    let op = Op {
        target,
        registered: None,
        phase: Phase::Probing,
        pinned: Some(Pinned {
            gateway_id: g1,
            minted: Some(g1),
            expected: Some(Expected {
                build_version: old_build,
                confirmed_credential: Some(g1),
            }),
        }),
        seen_commit: kani::any(),
        claimed: kani::any(),
        resume: None,
    };
    let reading = ProbeReading {
        locked: kani::any(),
        current: kani::any(),
        needs_repair: kani::any(),
        gateway_id: Some(g2),
    };

    let next = op.apply(Event::Probed(reading)).unwrap();
    assert_eq!(next.pin(), Some(&g2));
    assert!(next.confirmed().is_none());
    assert!(next.pinned.as_ref().and_then(|p| p.minted).is_none());
    kani::cover!(next.phase() == Phase::Claiming);
    kani::cover!(next.phase() == Phase::StatusChecking);
}

#[kani::proof]
fn proof_hostop_002_build_change_and_preservation() {
    let g1: u8 = kani::any();
    let target: u8 = kani::any();
    let b1: u8 = kani::any();
    let b2: u8 = kani::any();
    let had_minted: bool = kani::any();
    let minted = had_minted.then_some(g1);
    let registered = (!had_minted).then_some(Registered {
        gateway_id: g1,
        credential: g1,
    });

    let op = Op {
        target,
        registered,
        phase: Phase::StatusChecking,
        pinned: Some(Pinned {
            gateway_id: g1,
            minted,
            expected: Some(Expected {
                build_version: b1,
                confirmed_credential: Some(g1),
            }),
        }),
        seen_commit: true,
        claimed: Some(g1),
        resume: None,
    };
    let prev_confirmed = op.confirmed();
    let reading = StatusReading {
        gateway_id: Some(g1),
        running: Some(target),
        build_version: Some(b2),
    };

    let next = op.apply(Event::StatusRead(reading)).unwrap();
    assert_eq!(next.pin(), Some(&g1));
    assert_eq!(next.pinned.as_ref().and_then(|p| p.minted), minted);
    if b2 != b1 {
        assert!(next.confirmed().is_none());
        assert_eq!(next.phase(), Phase::ReadyChecking);
        kani::cover!(had_minted);
        kani::cover!(!had_minted);
    } else {
        assert_eq!(next.confirmed(), prev_confirmed);
        kani::cover!(true);
    }
}

#[kani::proof]
fn proof_hostop_002_no_cross_gateway_mint() {
    let op: Op = kani::any();
    kani::assume(holds(&op));
    let Some(g1) = op.pin().copied() else {
        return;
    };
    let g2: u8 = kani::any();
    kani::assume(g2 != g1);

    let Ok(next) = op.apply(Event::Minted {
        gateway_id: g2,
        credential: g2,
    }) else {
        return;
    };
    assert_eq!(next.phase(), Phase::Refused(Cause::WrongGateway));
    assert_ne!(next.pinned.as_ref().and_then(|p| p.minted), Some(g2));
    assert_ne!(next.confirmed().map(|c| c.credential), Some(g2));
    kani::cover!(true);
}
