use super::*;

struct Values {
    gateways: [GatewayId; 2],
    versions: [VersionName; 2],
}

impl Values {
    fn new() -> Self {
        Self {
            gateways: [
                GatewayId::parse("g1").unwrap(),
                GatewayId::parse("g2").unwrap(),
            ],
            versions: [
                VersionName::parse("0.2.2-bbbbbbbb").unwrap(),
                VersionName::parse("0.2.1-aaaaaaaa").unwrap(),
            ],
        }
    }

    fn gateway(&self) -> GatewayId {
        self.gateways[usize::from(kani::any::<bool>())].clone()
    }

    fn version(&self) -> VersionName {
        self.versions[usize::from(kani::any::<bool>())].clone()
    }

    fn maybe_gateway(&self) -> Option<GatewayId> {
        kani::any::<bool>().then(|| self.gateway())
    }

    fn maybe_version(&self) -> Option<VersionName> {
        kani::any::<bool>().then(|| self.version())
    }
}

fn build() -> String {
    if kani::any() { "0.2.2" } else { "0.2.1" }.to_owned()
}

fn any_event(values: &Values) -> Event {
    match kani::any::<u8>() % 15 {
        0 => Event::Probed(ProbeReading {
            locked: kani::any(),
            current: values.maybe_version(),
            needs_repair: kani::any(),
            gateway_id: values.maybe_gateway(),
        }),
        1 => Event::FlockFree,
        2 => Event::Locked,
        3 => Event::Dropped(Cause::SshFailed),
        4 => Event::Repaired,
        5 => Event::Fetched,
        6 => Event::Uploaded,
        7 => Event::Staged,
        8 => Event::Activated,
        9 => Event::StatusRead(StatusReading {
            gateway_id: values.maybe_gateway(),
            running: values.maybe_version(),
            build_version: kani::any::<bool>().then(build),
        }),
        10 => Event::Minted {
            gateway_id: values.gateway(),
            credential: "minted".to_owned(),
        },
        11 => Event::ReadyAnswered {
            gateway_id: values.gateway(),
            build_version: build(),
        },
        12 => Event::Registered,
        13 => Event::Claimed,
        _ => Event::RolledBack,
    }
}

fn any_phase() -> Phase {
    match kani::any::<u8>() % 14 {
        0 => Phase::Probing,
        1 => Phase::Claiming,
        2 => Phase::Waiting,
        3 => Phase::Repairing,
        4 => Phase::Fetching,
        5 => Phase::Uploading,
        6 => Phase::Staging,
        7 => Phase::Activating,
        8 => Phase::StatusChecking,
        9 => Phase::Registering,
        10 => Phase::ReadyChecking,
        11 => Phase::Done,
        12 => Phase::Refused(Cause::Locked),
        _ => Phase::RolledBack,
    }
}

fn any_operation(values: &Values) -> Operation {
    Operation {
        target: values.versions[0].clone(),
        registered: kani::any::<bool>().then(|| Registered {
            gateway_id: values.gateways[0].clone(),
            credential: "kept".to_owned(),
        }),
        phase: any_phase(),
        pin: values.maybe_gateway(),
        seen_commit: kani::any(),
        minted: kani::any::<bool>().then(|| "minted".to_owned()),
        expected_build: kani::any::<bool>().then(build),
        confirmed: kani::any::<bool>().then(|| Confirmed {
            gateway_id: values.gateway(),
            build_version: build(),
            credential: "minted".to_owned(),
        }),
        claimed: values.maybe_gateway(),
        resume: kani::any::<bool>().then(any_phase),
    }
}

fn after_commit(phase: Phase) -> bool {
    matches!(
        phase,
        Phase::StatusChecking | Phase::ReadyChecking | Phase::Registering | Phase::Done
    )
}

fn holds(operation: &Operation) -> bool {
    let confirmed_here = operation
        .confirmed
        .as_ref()
        .is_none_or(|confirmed| Some(&confirmed.gateway_id) == operation.pin.as_ref());
    let committed = !(after_commit(operation.phase) || operation.resume.is_some_and(after_commit))
        || operation.seen_commit;
    let done_confirmed = operation.phase != Phase::Done || operation.confirmed.is_some();
    let resumable = operation.resume.is_none_or(|phase| {
        matches!(
            phase,
            Phase::Waiting
                | Phase::Repairing
                | Phase::StatusChecking
                | Phase::Fetching
                | Phase::Registering
                | Phase::ReadyChecking
        )
    });
    confirmed_here && committed && done_confirmed && resumable
}

#[kani::proof]
#[kani::unwind(16)]
#[kani::solver(cadical)]
fn proof_hostop_002() {
    let values = Values::new();
    assert!(holds(&Operation::start(values.versions[0].clone(), None)));
    let operation = any_operation(&values);
    kani::assume(holds(&operation));
    let before = operation.phase();
    let pin_before = operation.pin.clone();
    let Ok(next) = operation.apply(any_event(&values)) else {
        return;
    };
    assert!(holds(&next));
    if next.phase() == Phase::Done {
        assert!(next.seen_commit());
        let confirmed = next
            .confirmed()
            .expect("Done carries a confirmed ready reply");
        assert_eq!(Some(&confirmed.gateway_id), next.pin());
    }
    kani::cover!(next.phase() == Phase::Done, "a registered run reaches Done");
    kani::cover!(
        before == Phase::ReadyChecking && next.confirmed().is_some(),
        "the ready reply confirms the pinned gateway"
    );
    kani::cover!(
        before == Phase::Probing && next.pin() != pin_before.as_ref(),
        "a probe moves the pin"
    );
}
