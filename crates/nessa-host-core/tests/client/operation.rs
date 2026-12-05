use super::*;

fn version(name: &str) -> VersionName {
    VersionName::parse(name).unwrap()
}

fn gid(text: &str) -> GatewayId {
    GatewayId::parse(text).unwrap()
}

fn target() -> VersionName {
    version("0.2.2-bbbbbbbb")
}

fn old() -> VersionName {
    version("0.2.1-aaaaaaaa")
}

fn probe(current: Option<VersionName>, gateway: Option<&str>) -> Event {
    Event::Probed(ProbeReading {
        locked: false,
        current,
        needs_repair: false,
        gateway_id: gateway.map(gid),
    })
}

fn status(gateway: &str, running: Option<VersionName>) -> Event {
    Event::StatusRead(StatusReading {
        gateway_id: Some(gid(gateway)),
        running,
        build_version: Some("0.2.2".into()),
    })
}

fn steps(operation: Operation, events: Vec<Event>) -> Operation {
    events.into_iter().fold(operation, |operation, event| {
        operation.apply(event).unwrap()
    })
}

#[test]
fn a_fresh_install_mints_on_the_gateway_status_named_and_registers_it() {
    let run = steps(
        Operation::start(target(), None),
        vec![
            probe(None, None),
            Event::Fetched,
            Event::Uploaded,
            Event::Staged,
            Event::Activated,
            status("g1", Some(target())),
        ],
    );
    assert_eq!(
        run.next(),
        Next::Claim {
            gateway_id: gid("g1")
        }
    );
    let run = run.apply(Event::Claimed).unwrap();
    assert_eq!(
        run.next(),
        Next::Mint {
            gateway_id: gid("g1")
        }
    );
    let run = run
        .apply(Event::Minted {
            gateway_id: gid("g1"),
            credential: "secret".into(),
        })
        .unwrap();
    assert_eq!(
        run.next(),
        Next::Ready {
            credential: "secret".into()
        }
    );
    let run = run
        .apply(Event::ReadyAnswered {
            gateway_id: gid("g1"),
            build_version: "0.2.2".into(),
        })
        .unwrap();
    let Next::Register(confirmed) = run.next() else {
        panic!("expected register, got {:?}", run.next());
    };
    assert_eq!(confirmed.gateway_id, gid("g1"));
    assert_eq!(confirmed.credential, "secret");
    let run = run.apply(Event::Registered).unwrap();
    assert_eq!(run.phase(), Phase::Done);
    assert!(run.seen_commit());
}

#[test]
fn an_update_keeps_its_credential_and_pins_the_registered_gateway() {
    let registered = Registered {
        gateway_id: gid("g1"),
        credential: "held".into(),
    };
    let run = steps(
        Operation::start(target(), Some(registered)),
        vec![
            probe(Some(old()), Some("g1")),
            Event::Fetched,
            Event::Uploaded,
            Event::Staged,
            Event::Activated,
            status("g1", Some(target())),
        ],
    );
    assert_eq!(run.phase(), Phase::ReadyChecking);
    assert_eq!(
        run.next(),
        Next::Ready {
            credential: "held".into()
        }
    );
    assert_eq!(run.minted(), None);
}

#[test]
fn a_target_already_current_skips_to_the_status_check() {
    let run = Operation::start(target(), None)
        .apply(probe(Some(target()), Some("g1")))
        .unwrap();
    assert_eq!(
        run.next(),
        Next::Claim {
            gateway_id: gid("g1")
        }
    );
    let run = run.apply(Event::Claimed).unwrap();
    assert_eq!(run.phase(), Phase::StatusChecking);
    assert!(run.seen_commit());
}

#[test]
fn a_held_flock_waits_and_a_wait_that_runs_out_is_locked() {
    let run = Operation::start(target(), None)
        .apply(Event::Probed(ProbeReading {
            locked: true,
            current: None,
            needs_repair: false,
            gateway_id: None,
        }))
        .unwrap();
    assert_eq!(run.next(), Next::Wait);
    assert_eq!(
        run.clone().apply(Event::FlockFree).unwrap().phase(),
        Phase::Probing
    );
    assert_eq!(
        run.apply(Event::WaitRanOut).unwrap().phase(),
        Phase::Refused(Cause::Locked)
    );
    let staging = steps(
        Operation::start(target(), None),
        vec![probe(None, None), Event::Fetched, Event::Uploaded],
    );
    assert_eq!(
        staging.apply(Event::Locked).unwrap().phase(),
        Phase::Waiting
    );
}

#[test]
fn a_service_off_its_committed_version_is_repaired_then_probed_again() {
    let run = Operation::start(target(), None)
        .apply(Event::Probed(ProbeReading {
            locked: false,
            current: Some(old()),
            needs_repair: true,
            gateway_id: Some(gid("g1")),
        }))
        .unwrap()
        .apply(Event::Claimed)
        .unwrap();
    assert_eq!(run.next(), Next::Repair);
    assert_eq!(run.apply(Event::Repaired).unwrap().phase(), Phase::Probing);
}

#[test]
fn activate_answers_busy_or_rolled_back() {
    let activating = steps(
        Operation::start(target(), None),
        vec![
            probe(None, None),
            Event::Fetched,
            Event::Uploaded,
            Event::Staged,
        ],
    );
    assert_eq!(
        activating.clone().apply(Event::Busy).unwrap().phase(),
        Phase::Refused(Cause::Busy)
    );
    assert_eq!(
        activating.apply(Event::RolledBack).unwrap().phase(),
        Phase::RolledBack
    );
}

#[test]
fn status_refuses_another_gateway_or_another_version_before_any_credential() {
    let checking = |registered: Option<Registered>| {
        steps(
            Operation::start(target(), registered),
            vec![probe(Some(target()), Some("g1")), Event::Claimed],
        )
    };
    assert_eq!(
        checking(None)
            .apply(status("g2", Some(target())))
            .unwrap()
            .phase(),
        Phase::Refused(Cause::WrongGateway)
    );
    assert_eq!(
        checking(None)
            .apply(status("g1", Some(old())))
            .unwrap()
            .phase(),
        Phase::Refused(Cause::HealthMismatch)
    );
    assert_eq!(
        checking(None).apply(status("g1", None)).unwrap().phase(),
        Phase::Refused(Cause::HealthMismatch)
    );
    let registered = Registered {
        gateway_id: gid("g1"),
        credential: "held".into(),
    };
    let moved = Operation::start(target(), Some(registered.clone()))
        .apply(probe(Some(target()), Some("g1")))
        .unwrap();
    assert_eq!(moved.pin(), Some(&gid("g1")));
    assert_eq!(
        moved.apply(status("g2", Some(target()))).unwrap().phase(),
        Phase::Refused(Cause::WrongGateway)
    );
    for reading in [probe(Some(old()), Some("g2")), probe(None, None)] {
        let refused = Operation::start(target(), Some(registered.clone()))
            .apply(reading)
            .unwrap();
        assert_eq!(refused.phase(), Phase::Refused(Cause::WrongGateway));
        assert_eq!(refused.next(), Next::Finished);
    }
}

#[test]
fn the_ready_reply_is_checked_after_the_credential_credential_first() {
    let ready = steps(
        Operation::start(target(), None),
        vec![
            probe(Some(target()), Some("g1")),
            Event::Claimed,
            status("g1", Some(target())),
            Event::Minted {
                gateway_id: gid("g1"),
                credential: "c".into(),
            },
        ],
    );
    assert_eq!(
        ready.clone().apply(Event::ReadyRefused).unwrap().phase(),
        Phase::Refused(Cause::AuthRefused)
    );
    assert_eq!(
        ready
            .clone()
            .apply(Event::ReadyAnswered {
                gateway_id: gid("g2"),
                build_version: "0.2.2".into(),
            })
            .unwrap()
            .phase(),
        Phase::Refused(Cause::WrongGateway)
    );
    assert_eq!(
        ready
            .apply(Event::ReadyAnswered {
                gateway_id: gid("g1"),
                build_version: "0.2.1".into(),
            })
            .unwrap()
            .phase(),
        Phase::Refused(Cause::HealthMismatch)
    );
}

#[test]
fn a_mint_for_another_gateway_is_never_held() {
    let registering = steps(
        Operation::start(target(), None),
        vec![
            probe(Some(target()), Some("g1")),
            Event::Claimed,
            status("g1", Some(target())),
        ],
    );
    let refused = registering
        .apply(Event::Minted {
            gateway_id: gid("g2"),
            credential: "c".into(),
        })
        .unwrap();
    assert_eq!(refused.phase(), Phase::Refused(Cause::WrongGateway));
    assert_eq!(refused.minted(), None);
}

#[test]
fn a_drop_ends_the_run_and_answers_out_of_place_are_faults() {
    let probing = Operation::start(target(), None);
    assert_eq!(
        probing
            .clone()
            .apply(Event::Dropped(Cause::SshFailed))
            .unwrap()
            .phase(),
        Phase::Refused(Cause::SshFailed)
    );
    assert!(probing.clone().apply(Event::Activated).is_err());
    assert!(probing.clone().apply(Event::Registered).is_err());
    let fetching = probing.apply(probe(None, None)).unwrap();
    assert!(fetching
        .clone()
        .apply(Event::Dropped(Cause::SshFailed))
        .is_err());
    let registering = steps(
        Operation::start(target(), None),
        vec![
            probe(Some(target()), Some("g1")),
            Event::Claimed,
            status("g1", Some(target())),
        ],
    );
    assert!(registering.apply(Event::Registered).is_err());
    let done = steps(
        Operation::start(target(), None),
        vec![
            probe(Some(target()), Some("g1")),
            Event::Claimed,
            status("g1", Some(target())),
            Event::Minted {
                gateway_id: gid("g1"),
                credential: "c".into(),
            },
            Event::ReadyAnswered {
                gateway_id: gid("g1"),
                build_version: "0.2.2".into(),
            },
            Event::Registered,
        ],
    );
    assert_eq!(done.next(), Next::Finished);
    assert!(done.apply(Event::Refused(Cause::Busy)).is_err());
}
#[test]
fn a_host_already_added_under_another_name_is_refused_before_any_change() {
    let claiming = Operation::start(target(), None)
        .apply(probe(Some(old()), Some("g1")))
        .unwrap();
    assert_eq!(claiming.phase(), Phase::Claiming);
    let refused = claiming.apply(Event::AlreadyAdded).unwrap();
    assert_eq!(refused.phase(), Phase::Refused(Cause::AlreadyAdded));
    assert_eq!(refused.next(), Next::Finished);
    let registered = Registered {
        gateway_id: gid("g1"),
        credential: "held".into(),
    };
    let update = Operation::start(target(), Some(registered))
        .apply(probe(Some(old()), Some("g1")))
        .unwrap();
    assert_eq!(update.phase(), Phase::Fetching);
}

#[test]
fn a_claim_holds_for_the_gateway_it_named_only() {
    let claimed = Operation::start(target(), None)
        .apply(Event::Probed(ProbeReading {
            locked: true,
            current: Some(old()),
            needs_repair: false,
            gateway_id: Some(gid("g1")),
        }))
        .unwrap()
        .apply(Event::Claimed)
        .unwrap();
    assert_eq!(claimed.phase(), Phase::Waiting);
    let probing = claimed.apply(Event::FlockFree).unwrap();
    assert_eq!(
        probing
            .clone()
            .apply(probe(Some(old()), Some("g1")))
            .unwrap()
            .phase(),
        Phase::Fetching
    );
    assert_eq!(
        probing
            .apply(probe(Some(old()), Some("g2")))
            .unwrap()
            .next(),
        Next::Claim {
            gateway_id: gid("g2")
        }
    );
}

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn chance(&mut self, out_of: u64) -> bool {
        self.next().is_multiple_of(out_of)
    }
    fn pick(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Call {
    Stage,
    Activate,
    Repair,
    Mint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Registration {
    gid: String,
    credential: String,
    hver: String,
    hgid: String,
}

struct World {
    random: Random,
    hcur: Option<VersionName>,
    hrun: Option<VersionName>,
    hpend: bool,
    hgid: String,
    hcreds: Vec<String>,
    mints: u32,
    hbusy: Option<Call>,
    faults: u32,
    others: u32,
    registration: Option<Registration>,
    first_gid: Option<String>,
    elsewhere: Option<(String, String)>,
    claimed: Option<String>,
    probed_gid: Option<String>,
}

fn build_of(version: &VersionName) -> String {
    version.version().to_owned()
}

impl World {
    fn effect(&mut self, call: Call) {
        match call {
            Call::Stage => self.hpend = true,
            Call::Activate => match self.random.pick(3) {
                0 => {
                    self.hcur = Some(target());
                    self.hrun = Some(target());
                    self.hpend = false;
                }
                1 => {}
                _ => self.hrun = Some(target()),
            },
            Call::Repair => self.hrun = self.hcur.clone(),
            Call::Mint => {
                self.mints += 1;
                self.hcreds = vec![format!("{}#{}", self.hgid, self.mints)];
            }
        }
    }

    fn finish(&mut self) {
        if let Some(call) = self.hbusy.take() {
            self.effect(call);
        }
    }

    fn other(&mut self, running: bool) {
        if self.others == 0 || self.hbusy.is_some() {
            return;
        }
        let held = running && self.claimed.as_deref() == Some(self.hgid.as_str());
        let added = self
            .registration
            .as_ref()
            .is_some_and(|registration| registration.gid == self.hgid);
        if self.elsewhere.is_none() && !held && !added && self.random.chance(3) {
            self.others -= 1;
            self.mints += 1;
            let credential = format!("{}#{}", self.hgid, self.mints);
            self.hcreds = vec![credential.clone()];
            self.elsewhere = Some((self.hgid.clone(), credential));
        } else if self.hgid == "g1" && self.random.chance(2) {
            self.others -= 1;
            self.hgid = "g2".into();
            self.hcreds.clear();
        } else if self.hcur == Some(target()) {
            self.others -= 1;
            self.hcur = Some(old());
            self.hrun = Some(old());
        }
    }

    fn fault(&mut self) -> bool {
        if self.faults > 0 && self.random.chance(4) {
            self.faults -= 1;
            true
        } else {
            false
        }
    }

    fn drop_call(&mut self, call: Call, pin: Option<&GatewayId>) -> Event {
        let reaches = call != Call::Mint || pin.is_some_and(|pin| pin.as_str() == self.hgid);
        if reaches && self.random.chance(2) {
            self.hbusy = Some(call);
        }
        Event::Dropped(Cause::SshFailed)
    }

    fn answer(&mut self, operation: &Operation) -> Option<Event> {
        let pin = operation.pin().cloned();
        let calling = matches!(
            operation.next(),
            Next::Repair | Next::Stage | Next::Activate | Next::Mint { .. }
        );
        let changing = matches!(
            operation.next(),
            Next::Repair | Next::Fetch | Next::Upload | Next::Stage | Next::Activate
        );
        if changing {
            if let Some(registration) = &self.registration {
                assert_eq!(
                    self.probed_gid.as_ref(),
                    Some(&registration.gid),
                    "ChangesOnlyRegistered"
                );
            }
        }
        if calling {
            assert_eq!(
                self.hbusy, None,
                "CallsNeverCollide: a call sent while one holds the flock"
            );
        }
        Some(match operation.next() {
            Next::Probe => {
                if self.fault() {
                    return Some(Event::Dropped(Cause::SshFailed));
                }
                self.probed_gid = self.hcur.as_ref().map(|_| self.hgid.clone());
                Event::Probed(ProbeReading {
                    locked: self.hbusy.is_some(),
                    current: self.hcur.clone(),
                    needs_repair: self.hrun != self.hcur,
                    gateway_id: self.hcur.as_ref().map(|_| gid(&self.hgid)),
                })
            }
            Next::Wait => {
                if self.hbusy.is_some() && self.fault() {
                    return Some(Event::WaitRanOut);
                }
                self.finish();
                Event::FlockFree
            }
            Next::Repair => {
                if self.fault() {
                    return Some(self.drop_call(Call::Repair, pin.as_ref()));
                }
                self.effect(Call::Repair);
                Event::Repaired
            }
            Next::Claim { gateway_id } => {
                if self
                    .elsewhere
                    .as_ref()
                    .is_some_and(|(gateway, _)| gateway == gateway_id.as_str())
                {
                    return Some(Event::AlreadyAdded);
                }
                self.claimed = Some(gateway_id.as_str().to_owned());
                Event::Claimed
            }
            Next::Fetch => Event::Fetched,
            Next::Upload => {
                if self.fault() {
                    return Some(Event::Dropped(Cause::SshFailed));
                }
                Event::Uploaded
            }
            Next::Stage => {
                if self.fault() {
                    return Some(self.drop_call(Call::Stage, pin.as_ref()));
                }
                self.effect(Call::Stage);
                Event::Staged
            }
            Next::Activate => {
                assert!(self.hpend, "activate sent with nothing staged");
                if self.fault() {
                    return Some(self.drop_call(Call::Activate, pin.as_ref()));
                }
                match self.random.pick(3) {
                    0 => {
                        self.hcur = Some(target());
                        self.hrun = Some(target());
                        self.hpend = false;
                        Event::Activated
                    }
                    1 => Event::Busy,
                    _ => Event::RolledBack,
                }
            }
            Next::Status => {
                if self.fault() {
                    return Some(Event::Dropped(Cause::SshFailed));
                }
                let serving = self.hrun == self.hcur;
                Event::StatusRead(StatusReading {
                    gateway_id: self.hcur.as_ref().map(|_| gid(&self.hgid)),
                    running: self.hcur.clone().filter(|_| serving),
                    build_version: self.hrun.as_ref().map(build_of),
                })
            }
            Next::Mint { gateway_id } => {
                if self.fault() {
                    return Some(self.drop_call(Call::Mint, Some(&gateway_id)));
                }
                if gateway_id.as_str() != self.hgid {
                    return Some(Event::Refused(Cause::WrongGateway));
                }
                self.effect(Call::Mint);
                Event::Minted {
                    gateway_id,
                    credential: self.hcreds[0].clone(),
                }
            }
            Next::Ready { credential } => {
                if self.fault() {
                    return Some(Event::Dropped(Cause::SshFailed));
                }
                if !self.hcreds.contains(&credential) {
                    return Some(Event::ReadyRefused);
                }
                Event::ReadyAnswered {
                    gateway_id: gid(&self.hgid),
                    build_version: self.hrun.as_ref().map(build_of).unwrap_or_default(),
                }
            }
            Next::Register(confirmed) => {
                let pinned = pin.expect("a registration has a pin");
                self.registration = Some(Registration {
                    gid: pinned.as_str().to_owned(),
                    credential: confirmed.credential.clone(),
                    hver: confirmed.build_version.clone(),
                    hgid: confirmed.gateway_id.as_str().to_owned(),
                });
                self.first_gid
                    .get_or_insert_with(|| pinned.as_str().to_owned());
                Event::Registered
            }
            Next::Finished => return None,
        })
    }

    fn check(&self, operation: &Operation, registered_this_run: u32) {
        let credential_gid = |credential: &str| credential.split('#').next().unwrap().to_owned();
        if let Some(registration) = &self.registration {
            assert_eq!(registration.hver, target().version(), "RegisterAfterHealth");
            assert_eq!(
                credential_gid(&registration.credential),
                registration.gid,
                "CredentialOfIdentity"
            );
            assert_eq!(registration.hgid, registration.gid, "CredentialOfIdentity");
            assert_eq!(
                Some(&registration.gid),
                self.first_gid.as_ref(),
                "IdentityKept"
            );
            if registration.gid == self.hgid {
                assert!(
                    self.hcreds.contains(&registration.credential),
                    "RegisteredCredentialLive"
                );
            }
        }
        if let Some(minted) = operation.minted() {
            assert_eq!(
                Some(credential_gid(minted).as_str()),
                operation.pin().map(GatewayId::as_str),
                "MintOnPinned"
            );
        }
        if let Some((gateway, credential)) = &self.elsewhere {
            if *gateway == self.hgid {
                assert!(self.hcreds.contains(credential), "OtherRegistrationLive");
            }
            assert!(
                self.registration
                    .as_ref()
                    .is_none_or(|registration| registration.gid != *gateway),
                "OneRegistrationPerGateway"
            );
        }
        assert!(registered_this_run <= 1, "OncePerRun");
        assert!(self.hcreds.len() <= 1, "OneLiveCredential");
        if operation.phase() == Phase::Done {
            assert!(operation.seen_commit(), "DoneAfterCommit");
            assert_eq!(
                operation.confirmed().map(|c| c.build_version).as_deref(),
                Some(target().version()),
                "DoneAfterCommit"
            );
        }
    }
}

const MAX_RUNS: u32 = 3;
const FAULTS: u32 = 2;

fn replay(seed: u64) -> Phase {
    let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let update = random.chance(2);
    let mut world = World {
        hcur: update.then(old),
        hrun: update.then(old),
        hpend: false,
        hgid: "g1".into(),
        hcreds: if update { vec!["g1#0".into()] } else { vec![] },
        mints: 0,
        hbusy: None,
        faults: FAULTS,
        others: 1,
        registration: update.then(|| Registration {
            gid: "g1".into(),
            credential: "g1#0".into(),
            hver: target().version().to_owned(),
            hgid: "g1".into(),
        }),
        first_gid: update.then(|| "g1".into()),
        elsewhere: None,
        claimed: None,
        probed_gid: None,
        random,
    };
    if let Some(registration) = world.registration.as_mut() {
        registration.hver = target().version().to_owned();
    }
    let mut run = 1;
    loop {
        let registered = world.registration.as_ref().map(|r| Registered {
            gateway_id: gid(&r.gid),
            credential: r.credential.clone(),
        });
        let mut operation = Operation::start(target(), registered);
        world.claimed = None;
        let mut registered_this_run = 0;
        for _ in 0..200 {
            if world.random.chance(5) {
                world.finish();
            }
            if world.random.chance(7) {
                world.other(!operation.finished());
            }
            let before = world.registration.clone();
            let Some(event) = world.answer(&operation) else {
                break;
            };
            if world.registration != before {
                registered_this_run += 1;
            }
            operation = operation
                .apply(event.clone())
                .unwrap_or_else(|unexpected| panic!("seed {seed}: {unexpected:?}"));
            world.check(&operation, registered_this_run);
        }
        assert!(operation.finished(), "seed {seed}: a run did not finish");
        let rerun = matches!(
            operation.phase(),
            Phase::Refused(Cause::SshFailed | Cause::Locked)
        );
        if rerun && run < MAX_RUNS {
            run += 1;
            continue;
        }
        return operation.phase();
    }
}

#[test]
fn the_models_host_in_random_order_never_breaks_its_rules_and_runs_converge() {
    let mut ends = std::collections::BTreeSet::new();
    for seed in 0..20_000 {
        let end = replay(seed);
        ends.insert(format!("{end:?}"));
        let converged = matches!(
            end,
            Phase::Done
                | Phase::RolledBack
                | Phase::Refused(
                    Cause::Busy
                        | Cause::HealthMismatch
                        | Cause::WrongGateway
                        | Cause::AuthRefused
                        | Cause::AlreadyAdded
                )
        );
        assert!(
            converged,
            "seed {seed}: ended {end:?} with fewer faults than runs"
        );
    }
    for reached in [
        "Done",
        "RolledBack",
        "Refused(Busy)",
        "Refused(HealthMismatch)",
        "Refused(WrongGateway)",
        "Refused(AuthRefused)",
        "Refused(AlreadyAdded)",
    ] {
        assert!(
            ends.contains(reached),
            "no replay ended {reached}: {ends:?}"
        );
    }
}

#[test]
fn spec_hostop_003_rebuilt_while_waiting() {
    let run = steps(
        Operation::start(target(), None),
        vec![
            probe(None, None),
            Event::Fetched,
            Event::Uploaded,
            Event::Staged,
            Event::Activated,
            status("g1", Some(target())),
            Event::Claimed,
            Event::Minted {
                gateway_id: gid("g1"),
                credential: "secret".into(),
            },
            Event::ReadyAnswered {
                gateway_id: gid("g1"),
                build_version: "0.2.2".into(),
            },
            Event::Locked,
            Event::FlockFree,
            probe(Some(target()), Some("g1")),
            Event::StatusRead(StatusReading {
                gateway_id: Some(gid("g1")),
                running: Some(target()),
                build_version: Some("0.2.3".into()),
            }),
        ],
    );
    assert_eq!(run.confirmed(), None);
    assert_eq!(run.minted(), Some("secret"));
    assert_eq!(
        run.next(),
        Next::Ready {
            credential: "secret".into()
        }
    );
}

#[test]
fn spec_hostop_003_reinstall_while_waiting() {
    let run = steps(
        Operation::start(target(), None),
        vec![
            probe(None, None),
            Event::Fetched,
            Event::Uploaded,
            Event::Staged,
            Event::Activated,
            status("g1", Some(target())),
            Event::Claimed,
            Event::Minted {
                gateway_id: gid("g1"),
                credential: "secret".into(),
            },
            Event::ReadyAnswered {
                gateway_id: gid("g1"),
                build_version: "0.2.2".into(),
            },
            Event::Locked,
            Event::FlockFree,
            probe(Some(target()), Some("g2")),
            Event::Claimed,
            status("g2", Some(target())),
        ],
    );
    assert_eq!(run.pin(), Some(&gid("g2")));
    assert_eq!(run.confirmed(), None);
    assert_eq!(run.minted(), None);
    assert_eq!(
        run.next(),
        Next::Mint {
            gateway_id: gid("g2")
        }
    );
}

fn every_phase() -> Vec<Phase> {
    let phases = vec![
        Phase::Probing,
        Phase::Claiming,
        Phase::Waiting,
        Phase::Repairing,
        Phase::Fetching,
        Phase::Uploading,
        Phase::Staging,
        Phase::Activating,
        Phase::StatusChecking,
        Phase::Registering,
        Phase::ReadyChecking,
        Phase::Done,
        Phase::Refused(Cause::Locked),
        Phase::RolledBack,
    ];
    for phase in &phases {
        match phase {
            Phase::Probing
            | Phase::Claiming
            | Phase::Waiting
            | Phase::Repairing
            | Phase::Fetching
            | Phase::Uploading
            | Phase::Staging
            | Phase::Activating
            | Phase::StatusChecking
            | Phase::Registering
            | Phase::ReadyChecking
            | Phase::Done
            | Phase::Refused(_)
            | Phase::RolledBack => {}
        }
    }
    phases
}

fn maybe<T: Clone>(values: &[T]) -> Vec<Option<T>> {
    std::iter::once(None)
        .chain(values.iter().cloned().map(Some))
        .collect()
}

fn every_event(gateways: &[GatewayId], versions: &[VersionName], builds: &[String]) -> Vec<Event> {
    let mut events = vec![
        Event::FlockFree,
        Event::WaitRanOut,
        Event::Locked,
        Event::Dropped(Cause::SshFailed),
        Event::Repaired,
        Event::Fetched,
        Event::Uploaded,
        Event::Staged,
        Event::Activated,
        Event::Busy,
        Event::RolledBack,
        Event::ReadyRefused,
        Event::Registered,
        Event::Claimed,
        Event::AlreadyAdded,
        Event::Refused(Cause::Busy),
    ];
    for locked in [false, true] {
        for needs_repair in [false, true] {
            for current in maybe(versions) {
                for gateway_id in maybe(gateways) {
                    events.push(Event::Probed(ProbeReading {
                        locked,
                        current: current.clone(),
                        needs_repair,
                        gateway_id,
                    }));
                }
            }
        }
    }
    for gateway_id in maybe(gateways) {
        for running in maybe(versions) {
            for build_version in maybe(builds) {
                events.push(Event::StatusRead(StatusReading {
                    gateway_id: gateway_id.clone(),
                    running: running.clone(),
                    build_version,
                }));
            }
        }
    }
    for gateway_id in gateways {
        events.push(Event::Minted {
            gateway_id: gateway_id.clone(),
            credential: "minted".into(),
        });
        for build_version in builds {
            events.push(Event::ReadyAnswered {
                gateway_id: gateway_id.clone(),
                build_version: build_version.clone(),
            });
        }
    }
    for event in &events {
        match event {
            Event::Probed(_)
            | Event::FlockFree
            | Event::WaitRanOut
            | Event::Locked
            | Event::Dropped(_)
            | Event::Repaired
            | Event::Fetched
            | Event::Uploaded
            | Event::Staged
            | Event::Activated
            | Event::Busy
            | Event::RolledBack
            | Event::StatusRead(_)
            | Event::Minted { .. }
            | Event::ReadyAnswered { .. }
            | Event::ReadyRefused
            | Event::Registered
            | Event::Claimed
            | Event::AlreadyAdded
            | Event::Refused(_) => {}
        }
    }
    events
}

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

fn holds(operation: &Operation) -> bool {
    let committed = !(after_commit(operation.phase) || operation.resume.is_some_and(after_commit))
        || operation.seen_commit;
    let done_confirmed = operation.phase != Phase::Done || operation.confirmed().is_some();
    committed && done_confirmed && operation.resume.is_none_or(resumable)
}

#[test]
fn prop_hostop_002() {
    let gateways = [gid("g1"), gid("g2")];
    let versions = [target(), old()];
    let builds = ["0.2.2".to_string(), "0.2.1".to_string()];
    let events = every_event(&gateways, &versions, &builds);
    let registrations = [
        None,
        Some(Registered {
            gateway_id: gid("g1"),
            credential: "kept".into(),
        }),
    ];
    let mut expectations = vec![None];
    for build_version in &builds {
        for confirmed_credential in [None, Some("minted".to_string())] {
            expectations.push(Some(Expected {
                build_version: build_version.clone(),
                confirmed_credential,
            }));
        }
    }
    let mut pins = vec![None];
    for gateway_id in &gateways {
        for minted in [None, Some("minted".to_string())] {
            for expected in &expectations {
                pins.push(Some(Pinned {
                    gateway_id: gateway_id.clone(),
                    minted: minted.clone(),
                    expected: expected.clone(),
                }));
            }
        }
    }
    assert!(holds(&Operation::start(target(), None)));
    let (mut consistent, mut steps, mut reached_done, mut moved_pin) = (0u64, 0u64, false, false);
    for registered in &registrations {
        for phase in every_phase() {
            for pinned in &pins {
                for seen_commit in [false, true] {
                    for claimed in maybe(&gateways) {
                        for resume in maybe(&every_phase()) {
                            let operation = Operation {
                                target: target(),
                                registered: registered.clone(),
                                phase,
                                pinned: pinned.clone(),
                                seen_commit,
                                claimed: claimed.clone(),
                                resume,
                            };
                            if !holds(&operation) {
                                continue;
                            }
                            consistent += 1;
                            for event in &events {
                                let Ok(next) = operation.clone().apply(event.clone()) else {
                                    continue;
                                };
                                steps += 1;
                                assert!(holds(&next), "{operation:?} --{event:?}--> {next:?}");
                                reached_done |= next.phase == Phase::Done;
                                moved_pin |=
                                    phase == Phase::Probing && next.pin() != operation.pin();
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(consistent > 0 && steps > 0 && reached_done && moved_pin);
}
