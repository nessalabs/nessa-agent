use crate::record::{
    agrees, step, Ack, Ask, Effect, FileState, RecordEvent, RecordState, ResumeCause, ResumeFact,
    ResumePending, Retention, RowState, Step,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FaultProfile {
    pub aborted_commit_pct: u8,
    pub late_ack_pct: u8,
    pub disconnect_pct: u8,
    pub reorder_ack_pct: u8,
}

impl Default for FaultProfile {
    fn default() -> Self {
        Self {
            aborted_commit_pct: 12,
            late_ack_pct: 25,
            disconnect_pct: 15,
            reorder_ack_pct: 20,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FaultCounts {
    pub aborted_commits: usize,
    pub late_acks: usize,
    pub disconnects: usize,
    pub reordered_acks: usize,
    pub closing_refusals: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditEntry {
    pub fact: ResumeFact,
    pub cause: ResumeCause,
    pub initiator: String,
    pub before: String,
    pub after: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SimFailure {
    pub seed: u64,
    pub step_index: usize,
    pub steps_executed: usize,
    pub event: RecordEvent,
    pub violation: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SimOutcome {
    pub seed: u64,
    pub steps_executed: usize,
    pub final_state: RecordState,
    pub disk_file: Option<FileState>,
    pub disk_pending: Option<ResumePending>,
    pub audit_log: Vec<AuditEntry>,
    pub faults: FaultCounts,
}

struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn chance(&mut self, pct: u8) -> bool {
        (self.next_u64() % 100) < u64::from(pct)
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        let idx = (self.next_u64() as usize) % items.len();
        &items[idx]
    }
}

struct SimWorld {
    state: RecordState,
    disk_file: Option<FileState>,
    disk_pending: Option<ResumePending>,
    helper_title: Option<String>,
    in_flight_renames: Vec<(String, String)>,
    in_flight_closes: Vec<String>,
    audit_log: Vec<AuditEntry>,
    faults: FaultCounts,
}

impl SimWorld {
    fn initial(rng: &mut SplitMix64) -> Self {
        let retention = Retention {
            stores_saves: true,
            retained: true,
            frozen: false,
        };
        let (state, disk_file, disk_pending, helper_title) = match rng.next_u64() % 4 {
            0 => (RecordState::empty(retention), None, None, None),
            1 => (
                RecordState::try_new(
                    Some(RowState {
                        title: "shell".to_owned(),
                        ended: false,
                        saved_memory: false,
                    }),
                    None,
                    None,
                    retention,
                )
                .expect("valid initial state"),
                None,
                None,
                Some("shell".to_owned()),
            ),
            2 => {
                let file = FileState {
                    generation: 1,
                    title: "shell".to_owned(),
                };
                (
                    RecordState::try_new(
                        Some(RowState {
                            title: "shell".to_owned(),
                            ended: false,
                            saved_memory: true,
                        }),
                        Some(file.clone()),
                        None,
                        retention,
                    )
                    .expect("valid initial state"),
                    Some(file),
                    None,
                    Some("shell".to_owned()),
                )
            }
            _ => {
                let file = FileState {
                    generation: 1,
                    title: "shell".to_owned(),
                };
                let pending = ResumePending::Forget {
                    generation: 1,
                    cause: ResumeCause::Person,
                    initiator: "org:ana".to_owned(),
                };
                (
                    RecordState::try_new(
                        Some(RowState {
                            title: "shell".to_owned(),
                            ended: false,
                            saved_memory: true,
                        }),
                        Some(file.clone()),
                        Some(pending.clone()),
                        retention,
                    )
                    .expect("valid initial state"),
                    Some(file),
                    Some(pending),
                    Some("shell".to_owned()),
                )
            }
        };
        Self {
            state,
            disk_file,
            disk_pending,
            helper_title,
            in_flight_renames: Vec::new(),
            in_flight_closes: Vec::new(),
            audit_log: Vec::new(),
            faults: FaultCounts::default(),
        }
    }

    fn next_event(&mut self, rng: &mut SplitMix64, profile: FaultProfile) -> RecordEvent {
        const TITLES: [&str; 4] = ["shell", "build", "logs", "tests"];
        const ACTORS: [&str; 3] = ["org:ana", "org:ben", "org:carol"];

        if !self.in_flight_renames.is_empty() && rng.chance(profile.late_ack_pct) {
            let idx = if self.in_flight_renames.len() > 1 && rng.chance(profile.reorder_ack_pct) {
                self.faults.reordered_acks += 1;
                (rng.next_u64() as usize) % self.in_flight_renames.len()
            } else {
                0
            };
            let (title, initiator) = self.in_flight_renames.remove(idx);
            self.faults.late_acks += 1;
            if rng.chance(50) {
                return RecordEvent::RenameAccepted { title, initiator };
            }
            return RecordEvent::TitleReconciled { title };
        }

        if !self.in_flight_closes.is_empty() && rng.chance(profile.late_ack_pct) {
            let idx = if self.in_flight_closes.len() > 1 && rng.chance(profile.reorder_ack_pct) {
                self.faults.reordered_acks += 1;
                (rng.next_u64() as usize) % self.in_flight_closes.len()
            } else {
                0
            };
            let initiator = self.in_flight_closes.remove(idx);
            self.faults.late_acks += 1;
            let outcome = match rng.next_u64() % 3 {
                0 => Ack::Ok,
                1 => Ack::Refused,
                _ => Ack::Unknown,
            };
            return RecordEvent::CloseAck { outcome, initiator };
        }

        if rng.chance(profile.disconnect_pct) {
            self.faults.disconnects += 1;
            return match rng.next_u64() % 5 {
                0 => RecordEvent::Reconnect {
                    bring_back: rng.chance(50),
                },
                1 => RecordEvent::RestoreFailed,
                2 => RecordEvent::InventoryDropped,
                3 => RecordEvent::InventoryExited,
                _ => RecordEvent::InventoryRunning {
                    helper_title: self
                        .helper_title
                        .clone()
                        .unwrap_or_else(|| (*rng.pick(&TITLES)).to_owned()),
                },
            };
        }

        match rng.next_u64() % 14 {
            0 => RecordEvent::Open {
                title: (*rng.pick(&TITLES)).to_owned(),
            },
            1 => RecordEvent::Adopt {
                helper_title: (*rng.pick(&TITLES)).to_owned(),
            },
            2 => RecordEvent::RenameRequest {
                title: (*rng.pick(&TITLES)).to_owned(),
                initiator: (*rng.pick(&ACTORS)).to_owned(),
            },
            3 => RecordEvent::RenameAccepted {
                title: (*rng.pick(&TITLES)).to_owned(),
                initiator: (*rng.pick(&ACTORS)).to_owned(),
            },
            4 => RecordEvent::TitleReconciled {
                title: (*rng.pick(&TITLES)).to_owned(),
            },
            5 => RecordEvent::CloseRequest {
                initiator: (*rng.pick(&ACTORS)).to_owned(),
            },
            6 => RecordEvent::CloseAck {
                outcome: match rng.next_u64() % 3 {
                    0 => Ack::Ok,
                    1 => Ack::Refused,
                    _ => Ack::Unknown,
                },
                initiator: (*rng.pick(&ACTORS)).to_owned(),
            },
            7 => RecordEvent::SaveReport,
            8 => RecordEvent::ResumeClear,
            9 => RecordEvent::ResumeOff {
                initiator: (*rng.pick(&ACTORS)).to_owned(),
                cause: ResumeCause::Person,
            },
            10 => RecordEvent::ResumeOn,
            11 => RecordEvent::ForgetSaved {
                initiator: (*rng.pick(&ACTORS)).to_owned(),
            },
            12 => {
                if rng.chance(50) {
                    RecordEvent::Exited
                } else {
                    RecordEvent::ThreadEnded
                }
            }
            _ => {
                if rng.chance(30) {
                    RecordEvent::DeferTermination
                } else {
                    RecordEvent::Reconcile
                }
            }
        }
    }

    fn apply_step(
        &mut self,
        event: &RecordEvent,
        rng: &mut SplitMix64,
        profile: FaultProfile,
    ) -> Result<(), String> {
        let before = self.state.clone();
        match step(&before, event) {
            Step::Closing => {
                self.faults.closing_refusals += 1;
                if !matches!(event, RecordEvent::RenameRequest { .. }) {
                    return Err(format!("Step::Closing returned on non-rename {event:?}"));
                }
                if !matches!(before.pending(), Some(ResumePending::Forget { .. })) {
                    return Err(format!(
                        "Step::Closing returned without pending forget: {before:?}"
                    ));
                }
                Ok(())
            }
            Step::Next {
                state: after,
                effects,
            } => {
                check_step_invariants(&before, event, &after, &effects)?;
                let has_persistence = effects.iter().any(|effect| {
                    matches!(
                        effect,
                        Effect::Pending(_)
                            | Effect::RemoveFile
                            | Effect::WriteTitle(_)
                            | Effect::SaveFile { .. }
                            | Effect::Audit { .. }
                    )
                });
                if has_persistence && rng.chance(profile.aborted_commit_pct) {
                    self.faults.aborted_commits += 1;
                    return Ok(());
                }
                self.commit_effects(&effects, event);
                self.state = after;
                if self.disk_file.as_ref() != self.state.file() {
                    return Err(format!(
                        "disk_file diverged from state.file on {event:?}: disk={:?} state={:?}",
                        self.disk_file,
                        self.state.file()
                    ));
                }
                if self.disk_pending.as_ref() != self.state.pending() {
                    return Err(format!(
                        "disk_pending diverged from state.pending on {event:?}: disk={:?} state={:?}",
                        self.disk_pending,
                        self.state.pending()
                    ));
                }
                Ok(())
            }
        }
    }

    fn commit_effects(&mut self, effects: &[Effect], event: &RecordEvent) {
        let close_initiator = match event {
            RecordEvent::CloseRequest { initiator } => Some(initiator.clone()),
            _ => None,
        };
        let rename_initiator = match event {
            RecordEvent::RenameRequest { initiator, .. } => Some(initiator.clone()),
            _ => None,
        };
        for effect in effects {
            match effect {
                Effect::Pending(pending) => {
                    self.disk_pending = pending.clone();
                }
                Effect::RemoveFile => {
                    self.disk_file = None;
                }
                Effect::WriteTitle(title) => {
                    if let Some(file) = self.disk_file.as_mut() {
                        file.title = title.clone();
                    }
                }
                Effect::SaveFile {
                    title, generation, ..
                } => {
                    self.disk_file = Some(FileState {
                        generation: *generation,
                        title: title.clone(),
                    });
                }
                Effect::Audit {
                    fact,
                    cause,
                    initiator,
                    before,
                    after,
                } => {
                    self.audit_log.push(AuditEntry {
                        fact: *fact,
                        cause: *cause,
                        initiator: initiator.clone(),
                        before: before.clone(),
                        after: after.clone(),
                    });
                }
                Effect::ShowTitle(title) => {
                    self.helper_title = Some(title.clone());
                }
                Effect::DropSavedMemory => {}
                Effect::Ask(Ask::Rename { title }) => {
                    let initiator = rename_initiator
                        .clone()
                        .unwrap_or_else(|| "gateway".to_owned());
                    self.in_flight_renames.push((title.clone(), initiator));
                }
                Effect::Ask(Ask::Close) => {
                    if let Some(initiator) = &close_initiator {
                        self.in_flight_closes.push(initiator.clone());
                    }
                }
                Effect::RetryClose => {
                    if let Some(ResumePending::Forget { initiator, .. }) = self.state.pending() {
                        self.in_flight_closes.push(initiator.clone());
                    }
                }
            }
        }
    }
}

pub fn check_step_invariants(
    before: &RecordState,
    event: &RecordEvent,
    after: &RecordState,
    effects: &[Effect],
) -> Result<(), String> {
    if agrees(before) && !agrees(after) {
        return Err(format!(
            "state agreement broken on {event:?}: before={before:?} after={after:?}"
        ));
    }
    check_close_survives(before, event, after, effects)?;
    check_title_follows_evidence(before, event, after, effects)?;
    check_nothing_returns_while_off(before, event, after, effects)?;
    check_audit_completeness(effects)?;
    check_monotonic_save_generation(before, event, after)?;
    Ok(())
}

fn check_close_survives(
    before: &RecordState,
    event: &RecordEvent,
    after: &RecordState,
    effects: &[Effect],
) -> Result<(), String> {
    let Some(ResumePending::Forget {
        cause: ResumeCause::Person,
        initiator,
        ..
    }) = before.pending()
    else {
        return Ok(());
    };
    if let Some(ResumePending::Forget {
        cause: ResumeCause::Person,
        initiator: kept,
        ..
    }) = after.pending()
    {
        if kept != initiator {
            return Err(format!(
                "person close initiator changed from {initiator} to {kept} on {event:?}"
            ));
        }
        return Ok(());
    }
    let lawful = match event {
        RecordEvent::Exited
        | RecordEvent::ThreadEnded
        | RecordEvent::InventoryExited
        | RecordEvent::InventoryDropped
        | RecordEvent::CloseAck {
            outcome: Ack::Ok, ..
        } => true,
        RecordEvent::CloseAck {
            outcome: Ack::Refused,
            initiator: ack_init,
        } => ack_init == initiator,
        RecordEvent::Reconcile => before.row().is_none_or(|row| row.ended),
        _ => false,
    };
    if !lawful {
        return Err(format!(
            "person close by {initiator} lost unlawfully on {event:?}"
        ));
    }
    let is_term = matches!(
        event,
        RecordEvent::Exited
            | RecordEvent::ThreadEnded
            | RecordEvent::InventoryExited
            | RecordEvent::InventoryDropped
            | RecordEvent::CloseAck {
                outcome: Ack::Ok,
                ..
            }
    );
    if is_term {
        let audited = effects.iter().any(|effect| {
            matches!(
                effect,
                Effect::Audit {
                    cause: ResumeCause::Person,
                    initiator: who,
                    ..
                } if who == initiator
            )
        });
        if !audited {
            return Err(format!(
                "termination {event:?} dropped person audit for {initiator}"
            ));
        }
    }
    Ok(())
}

fn check_title_follows_evidence(
    before: &RecordState,
    event: &RecordEvent,
    after: &RecordState,
    effects: &[Effect],
) -> Result<(), String> {
    let prev = before.row().map(|row| row.title.as_str());
    let next = after.row().map(|row| row.title.as_str());
    if prev == next || after.row().is_none() {
        return Ok(());
    }
    if before.file().is_none() {
        if !matches!(
            event,
            RecordEvent::RenameAccepted { .. }
                | RecordEvent::InventoryRunning { .. }
                | RecordEvent::Open { .. }
        ) {
            return Err(format!("unsaved title changed on {event:?}"));
        }
        return Ok(());
    }
    match event {
        RecordEvent::RenameRequest { .. } => {
            if !effects
                .iter()
                .any(|effect| matches!(effect, Effect::WriteTitle(_) | Effect::ShowTitle(_)))
            {
                return Err(format!(
                    "saved rename changed row title without effect on {event:?}"
                ));
            }
        }
        RecordEvent::RenameAccepted { .. }
        | RecordEvent::InventoryRunning { .. }
        | RecordEvent::Open { .. } => {}
        other => return Err(format!("saved title changed unexpectedly on {other:?}")),
    }
    Ok(())
}

fn check_nothing_returns_while_off(
    before: &RecordState,
    event: &RecordEvent,
    after: &RecordState,
    effects: &[Effect],
) -> Result<(), String> {
    if before.retention().retained || before.retention().stores_saves {
        return Ok(());
    }
    if matches!(event, RecordEvent::ResumeOn) {
        return Ok(());
    }
    if before.file().is_none() && after.file().is_some() {
        return Err(format!("file returned while retention off on {event:?}"));
    }
    if effects
        .iter()
        .any(|effect| matches!(effect, Effect::SaveFile { .. } | Effect::WriteTitle(_)))
    {
        return Err(format!(
            "save or write-title effect emitted while retention off on {event:?}"
        ));
    }
    Ok(())
}

fn check_audit_completeness(effects: &[Effect]) -> Result<(), String> {
    let has_remove = effects
        .iter()
        .any(|effect| matches!(effect, Effect::RemoveFile));
    if has_remove
        && !effects.iter().any(|effect| {
            matches!(
                effect,
                Effect::Audit {
                    fact: ResumeFact::Forget,
                    ..
                }
            )
        })
    {
        return Err("RemoveFile emitted without Forget audit".to_owned());
    }
    let has_write_title = effects
        .iter()
        .any(|effect| matches!(effect, Effect::WriteTitle(_)));
    if has_write_title
        && !effects.iter().any(|effect| {
            matches!(
                effect,
                Effect::Audit {
                    fact: ResumeFact::Title,
                    ..
                }
            )
        })
    {
        return Err("WriteTitle emitted without Title audit".to_owned());
    }
    let has_save = effects
        .iter()
        .any(|effect| matches!(effect, Effect::SaveFile { .. }));
    if has_save
        && !effects.iter().any(|effect| {
            matches!(
                effect,
                Effect::Audit {
                    fact: ResumeFact::Saved,
                    ..
                }
            )
        })
    {
        return Err("SaveFile emitted without Saved audit".to_owned());
    }
    Ok(())
}

fn check_monotonic_save_generation(
    before: &RecordState,
    event: &RecordEvent,
    after: &RecordState,
) -> Result<(), String> {
    if !matches!(event, RecordEvent::SaveReport) {
        return Ok(());
    }
    if let (Some(prev), Some(next)) = (before.file(), after.file()) {
        if next.generation < prev.generation {
            return Err(format!(
                "SaveReport regressed generation from {} to {}",
                prev.generation, next.generation
            ));
        }
    }
    Ok(())
}

pub fn run_seed(seed: u64, steps: usize, profile: FaultProfile) -> Result<SimOutcome, SimFailure> {
    let mut rng = SplitMix64::new(seed);
    let mut world = SimWorld::initial(&mut rng);
    for step_index in 0..steps {
        let event = world.next_event(&mut rng, profile);
        if let Err(violation) = world.apply_step(&event, &mut rng, profile) {
            return Err(SimFailure {
                seed,
                step_index,
                steps_executed: step_index + 1,
                event,
                violation,
            });
        }
    }
    Ok(SimOutcome {
        seed,
        steps_executed: steps,
        final_state: world.state,
        disk_file: world.disk_file,
        disk_pending: world.disk_pending,
        audit_log: world.audit_log,
        faults: world.faults,
    })
}

pub fn run_seed_batch(
    start_seed: u64,
    count: u64,
    steps_per_seed: usize,
    profile: FaultProfile,
) -> Result<FaultCounts, SimFailure> {
    let mut totals = FaultCounts::default();
    for offset in 0..count {
        let seed = start_seed.wrapping_add(offset);
        let outcome = run_seed(seed, steps_per_seed, profile)?;
        if outcome.steps_executed != steps_per_seed {
            return Err(SimFailure {
                seed,
                step_index: outcome.steps_executed,
                steps_executed: outcome.steps_executed,
                event: RecordEvent::Reconcile,
                violation: format!(
                    "expected {steps_per_seed} steps executed, got {}",
                    outcome.steps_executed
                ),
            });
        }
        if outcome.disk_file.as_ref() != outcome.final_state.file()
            || outcome.disk_pending.as_ref() != outcome.final_state.pending()
        {
            return Err(SimFailure {
                seed,
                step_index: outcome.steps_executed,
                steps_executed: outcome.steps_executed,
                event: RecordEvent::Reconcile,
                violation: format!(
                    "final disk state diverged from final_state: disk=({:?}, {:?}) state=({:?}, {:?})",
                    outcome.disk_file,
                    outcome.disk_pending,
                    outcome.final_state.file(),
                    outcome.final_state.pending()
                ),
            });
        }
        totals.aborted_commits += outcome.faults.aborted_commits;
        totals.late_acks += outcome.faults.late_acks;
        totals.disconnects += outcome.faults.disconnects;
        totals.reordered_acks += outcome.faults.reordered_acks;
        totals.closing_refusals += outcome.faults.closing_refusals;
    }
    Ok(totals)
}

#[cfg(test)]
#[path = "simulation_tests.rs"]
mod tests;
