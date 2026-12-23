//! Every sequence of settles, observations, expiries and sign-ins up to a
//! bound, checked against the rules of the `gateway-agent-sign-in-evidence`
//! state page. The model there is AgentSignInEvidence.tla.

use super::*;
use crate::agents::application::ReadAgentReadiness;
use crate::agents::domain::Readiness;

const AGENT: AgentId = AgentId::CLAUDE;
const DEPTH: usize = 6;

struct Credential {
    installed: bool,
    version: Mutex<u32>,
}

impl Default for Credential {
    fn default() -> Self {
        Self {
            installed: true,
            version: Mutex::new(0),
        }
    }
}

impl AgentProbe for Credential {
    fn evidence(&self, _agent: AgentId) -> Option<AgentProbeEvidence> {
        Some(AgentProbeEvidence {
            installed: Ok(self.installed),
            authenticated: Some(Ok(true)),
        })
    }

    fn sign_in_version(&self, _agent: AgentId) -> Option<SignInVersion> {
        Some(SignInVersion::new(self.version.lock().unwrap().to_string()))
    }
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Settle,
    SettleSameMillisecond,
    ObserveOldest,
    ObserveNewest,
    Expire,
    SignIn,
}

const STEPS: [Step; 6] = [
    Step::Settle,
    Step::SettleSameMillisecond,
    Step::ObserveOldest,
    Step::ObserveNewest,
    Step::Expire,
    Step::SignIn,
];

#[derive(Clone, Copy, Debug, PartialEq)]
struct Seen {
    at: u64,
    refused: bool,
    version: u32,
}

#[derive(Clone, Debug, Default)]
struct World {
    version: u32,
    expired: bool,
    clock: u64,
    pending: Vec<(u64, TurnSignIn)>,
    newest: Option<Seen>,
}

fn readiness(store: &Arc<SignInEvidenceStore>, probe: &Arc<Credential>) -> Readiness {
    let corrected = RefusedSignIns::new(probe.clone(), store.clone());
    ReadAgentReadiness { probe: &corrected }.execute(AGENT)
}

fn run(steps: &[Step]) {
    let probe = Arc::new(Credential::default());
    let store = Arc::new(SignInEvidenceStore::default());
    let observer = SignInObserver::new(probe.clone(), store.clone());
    let mut world = World::default();
    for step in steps {
        match step {
            Step::Settle | Step::SettleSameMillisecond => {
                if matches!(step, Step::Settle) || world.clock == 0 {
                    world.clock += 1;
                }
                let outcome = if world.expired {
                    TurnSignIn::Refused
                } else {
                    TurnSignIn::Worked
                };
                world.pending.push((world.clock, outcome));
            }
            Step::ObserveOldest | Step::ObserveNewest => {
                if world.pending.is_empty() {
                    continue;
                }
                let index = match step {
                    Step::ObserveOldest => 0,
                    _ => world.pending.len() - 1,
                };
                let (at, outcome) = world.pending.remove(index);
                observer.observe_now(AGENT, at, outcome);
                let worked = outcome == TurnSignIn::Worked;
                if world
                    .newest
                    .is_none_or(|seen| (at, worked) > (seen.at, !seen.refused))
                {
                    world.newest = Some(Seen {
                        at,
                        refused: outcome == TurnSignIn::Refused,
                        version: world.version,
                    });
                }
            }
            Step::Expire => world.expired = true,
            Step::SignIn => {
                world.version += 1;
                world.expired = false;
                *probe.version.lock().unwrap() = world.version;
            }
        }
        let said = readiness(&store, &probe);
        let expected = match world.newest {
            Some(seen) if seen.refused && seen.version == world.version => {
                Readiness::NeedsAuthentication
            }
            _ => Readiness::Ready,
        };
        assert_eq!(said, expected, "after {steps:?}");
    }
}

fn every_sequence(prefix: &mut Vec<Step>, depth: usize) {
    run(prefix);
    if depth == 0 {
        return;
    }
    for step in STEPS {
        prefix.push(step);
        every_sequence(prefix, depth - 1);
        prefix.pop();
    }
}

#[test]
fn every_sequence_up_to_the_bound_follows_the_state_page() {
    every_sequence(&mut Vec::new(), DEPTH);
}

#[test]
fn an_older_report_arriving_late_does_not_replace_a_newer_one() {
    let store = SignInEvidenceStore::default();
    store.observe(AGENT, SignInEvidence::worked(5));
    store.observe(
        AGENT,
        SignInEvidence::refused(4, Some(SignInVersion::new("0".into()))),
    );
    assert_eq!(store.get(AGENT), Some(SignInEvidence::worked(5)));
}

#[test]
fn a_refusal_without_a_readable_version_leaves_the_probe_answer() {
    let store = Arc::new(SignInEvidenceStore::default());
    store.observe(AGENT, SignInEvidence::refused(1, None));
    assert_eq!(
        readiness(&store, &Arc::new(Credential::default())),
        Readiness::Ready
    );
}

#[test]
fn a_refusal_never_turns_a_missing_agent_into_sign_in() {
    let store = Arc::new(SignInEvidenceStore::default());
    let probe = Arc::new(Credential {
        installed: false,
        ..Credential::default()
    });
    store.observe(
        AGENT,
        SignInEvidence::refused(1, probe.sign_in_version(AGENT)),
    );
    assert_eq!(readiness(&store, &probe), Readiness::NotInstalled);
}

#[test]
fn a_turn_that_worked_outranks_a_refusal_settled_in_the_same_millisecond() {
    for order in [[true, false], [false, true]] {
        let store = SignInEvidenceStore::default();
        for worked in order {
            store.observe(
                AGENT,
                if worked {
                    SignInEvidence::worked(7)
                } else {
                    SignInEvidence::refused(7, Some(SignInVersion::new("0".into())))
                },
            );
        }
        assert_eq!(
            store.get(AGENT),
            Some(SignInEvidence::worked(7)),
            "{order:?}"
        );
    }
}

#[test]
fn spec_hostrt_009_only_kept_evidence_tells_its_followers() {
    let store = SignInEvidenceStore::default();
    let mut changes = store.changes();
    store.observe(AGENT, SignInEvidence::worked(5));
    assert!(changes.has_changed().unwrap());
    changes.mark_unchanged();
    store.observe(
        AGENT,
        SignInEvidence::refused(4, Some(SignInVersion::new("0".into()))),
    );
    assert!(!changes.has_changed().unwrap());
}
