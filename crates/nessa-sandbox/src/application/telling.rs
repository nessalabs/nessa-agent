use std::{
    collections::{BTreeMap, HashSet},
    sync::{Arc, Mutex, PoisonError},
};

use nessa_telemetry::{Fact, Run};

use super::{
    ControllerError, EffectKind, EffectOutcome, EgressConnectionEvent, EgressDecisionEvent,
    SandboxAction, SandboxAudit, SandboxAuditError, SandboxAuditEvent, Swept, UploadEndedEvent,
};
use crate::domain::SandboxState;

const MOST_LEFT: usize = 1_024;

fn fact(event: &SandboxAuditEvent) -> Option<Fact> {
    let about = |name| {
        Fact::new(name)
            .id("conversation", event.sandbox.conversation())
            .number("machine", event.instance.generation.get())
    };
    if let Some(effect) = &event.effect {
        let named = match (&effect.kind, &effect.outcome) {
            (EffectKind::DestroyInstance, EffectOutcome::Asked) => return None,
            (EffectKind::DestroyInstance, EffectOutcome::Confirmed) => "sandbox.machine_destroyed",
            (EffectKind::DestroyInstance, EffectOutcome::NotFound) => "sandbox.machine_not_found",
            (EffectKind::DestroyInstance, EffectOutcome::Uncertain | EffectOutcome::Failed(_)) => {
                "sandbox.machine_not_destroyed"
            }
            (
                EffectKind::DeleteSnapshot(_),
                EffectOutcome::Asked
                | EffectOutcome::Confirmed
                | EffectOutcome::NotFound
                | EffectOutcome::Uncertain,
            ) => "sandbox.save_delete_asked",
            (EffectKind::DeleteSnapshot(_), EffectOutcome::Failed(_)) => "sandbox.save_not_deleted",
        };
        return Some(about(named).word("cause", cause(event.action)));
    }
    let from_save = event
        .after
        .as_ref()
        .is_some_and(|record| record.snapshot.is_some());
    let last_save = |fact: Fact| fact.word("last_save", if from_save { "kept" } else { "none" });
    let was_awake = event
        .before
        .as_ref()
        .is_some_and(|record| matches!(record.state, SandboxState::Awake { .. }));
    Some(match event.action {
        SandboxAction::Wake => last_save(about("sandbox.wake_requested")),
        SandboxAction::Admit if was_awake => about("sandbox.reconnected"),
        SandboxAction::Admit => about("sandbox.awake"),
        SandboxAction::WakeRefusedByProvider => {
            about("sandbox.wake_failed").word("failure", "refused")
        }
        SandboxAction::WakeTimedOut => about("sandbox.wake_failed").word("failure", "timed_out"),
        SandboxAction::Sleep | SandboxAction::RunnerLost => {
            about("sandbox.work_saved").word("cause", cause(event.action))
        }
        SandboxAction::RunnerGivenUp => {
            last_save(about("sandbox.work_lost").word("cause", "runner_lost"))
        }
        SandboxAction::Settled if was_awake => {
            last_save(about("sandbox.work_lost").word("cause", "machine_gone"))
        }
        SandboxAction::Settled => about("sandbox.asleep"),
        SandboxAction::RollForward => last_save(about("sandbox.taken_over")),
        SandboxAction::Reset => about("sandbox.reset"),
        SandboxAction::Destroy => about("sandbox.destroying"),
        SandboxAction::SweepOrphan => return None,
    })
}

fn cause(action: SandboxAction) -> &'static str {
    match action {
        SandboxAction::RollForward => "taken_over",
        SandboxAction::Wake | SandboxAction::WakeRefusedByProvider => "wake",
        SandboxAction::Admit => "awake",
        SandboxAction::Sleep => "sleep",
        SandboxAction::Reset => "reset",
        SandboxAction::Destroy => "destroy",
        SandboxAction::WakeTimedOut => "timed_out",
        SandboxAction::Settled => "settled",
        SandboxAction::RunnerLost | SandboxAction::RunnerGivenUp => "runner_lost",
        SandboxAction::SweepOrphan => "left_over",
    }
}

pub struct TellingAudit {
    inner: Arc<dyn SandboxAudit>,
    left: LeftRunning,
}

impl TellingAudit {
    pub fn new(inner: Arc<dyn SandboxAudit>) -> Self {
        Self {
            inner,
            left: LeftRunning::default(),
        }
    }
}

impl SandboxAudit for TellingAudit {
    fn record(&self, event: SandboxAuditEvent) -> Result<(), SandboxAuditError> {
        self.inner.record(event.clone())?;
        if self.left.is_news(&event) {
            if let Some(fact) = fact(&event) {
                Run::here().raise(fact);
            }
        }
        Ok(())
    }

    fn upload_ended(&self, event: UploadEndedEvent) -> Result<(), SandboxAuditError> {
        self.inner.upload_ended(event)
    }

    fn egress(&self, event: EgressDecisionEvent) -> Result<(), SandboxAuditError> {
        self.inner.egress(event)
    }

    fn connection(&self, event: EgressConnectionEvent) -> Result<(), SandboxAuditError> {
        self.inner.connection(event)
    }
}

#[derive(Default)]
struct LeftRunning(Mutex<HashSet<String>>);

impl LeftRunning {
    fn is_news(&self, event: &SandboxAuditEvent) -> bool {
        let Some(effect) = &event.effect else {
            return true;
        };
        if effect.kind != EffectKind::DestroyInstance {
            return true;
        }
        let mut left = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let machine = event.instance.name();
        match effect.outcome {
            EffectOutcome::Asked => true,
            EffectOutcome::Confirmed | EffectOutcome::NotFound => {
                left.remove(&machine);
                true
            }
            EffectOutcome::Uncertain | EffectOutcome::Failed(_) => {
                if left.len() >= MOST_LEFT {
                    left.clear();
                }
                left.insert(machine)
            }
        }
    }
}

#[derive(Default)]
pub struct SweepChecks {
    failing: BTreeMap<Option<String>, &'static str>,
}

impl SweepChecks {
    pub fn after(&mut self, swept: &Result<Swept, ControllerError>) -> Vec<Fact> {
        let failing: BTreeMap<Option<String>, &'static str> = match swept {
            Ok(swept) => swept
                .failed
                .iter()
                .filter_map(|(sandbox, error)| {
                    Some((
                        Some(sandbox.conversation().to_owned()),
                        error.left_undone()?,
                    ))
                })
                .chain(swept.uploads_unread.iter().map(|_| (None, "saves_unread")))
                .collect(),
            Err(error) => {
                let Some(why) = error.left_undone() else {
                    return Vec::new();
                };
                let mut failing = self.failing.clone();
                failing.insert(None, why);
                failing
            }
        };
        let told = |name, conversation: &Option<String>| {
            Fact::new(name).id_some("conversation", conversation.as_deref())
        };
        let facts = failing
            .iter()
            .filter(|(conversation, _)| !self.failing.contains_key(*conversation))
            .map(|(conversation, why)| {
                told("sandbox.check_failed", conversation).word("cause", why)
            })
            .chain(
                self.failing
                    .keys()
                    .filter(|conversation| !failing.contains_key(*conversation))
                    .map(|conversation| told("sandbox.check_works_again", conversation)),
            )
            .collect();
        self.failing = failing;
        facts
    }
}
