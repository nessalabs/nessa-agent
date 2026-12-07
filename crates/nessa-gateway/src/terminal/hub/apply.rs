//! The one writer for a terminal's title, saved file, and pending intent.
//! It reads the record, calls [`step`](crate::terminal::record::step), commits
//! the durable effects in one transaction, drops the resume lock, then
//! announces and returns any helper ask. The ask is not run here.

use super::super::record::{Ask, Effect, RecordEvent, Step};
use super::super::{
    ResumeAudit, ResumePhase, ResumeSettings, ResumeWrite, SavedRecord, SavedTerminal,
};
use super::{Resume, TerminalError, TerminalHub};

pub(super) struct RecordItem {
    pub id: String,
    pub event: RecordEvent,
    pub stage: Option<SavedRecord>,
    pub base: Option<SavedTerminal>,
}

#[derive(Default)]
pub(super) struct RecordAttach {
    pub settings: Option<ResumeSettings>,
    pub phase: Option<ResumePhase>,
    pub audits: Vec<ResumeAudit>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct RecordOutcome {
    pub ask: Option<Ask>,
    pub wrote_file: bool,
    pub launch: bool,
}

struct Staged {
    id: String,
    previous: Option<SavedRecord>,
    previous_command: Option<String>,
}

impl TerminalHub {
    pub(super) fn apply_record(
        &self,
        id: &str,
        event: RecordEvent,
    ) -> Result<RecordOutcome, TerminalError> {
        self.apply_with(id, event, None, None)
    }

    pub(super) fn apply_with(
        &self,
        id: &str,
        event: RecordEvent,
        stage: Option<SavedRecord>,
        base: Option<SavedTerminal>,
    ) -> Result<RecordOutcome, TerminalError> {
        let mut outcomes = self.apply_items(
            vec![RecordItem {
                id: id.to_owned(),
                event,
                stage,
                base,
            }],
            RecordAttach::default(),
        )?;
        Ok(outcomes.pop().unwrap_or_default())
    }

    pub(super) fn apply_retention_off(
        &self,
        settings: ResumeSettings,
        phase: ResumePhase,
        audit: ResumeAudit,
        cause: super::super::ResumeCause,
        initiator: &str,
    ) -> Result<(), String> {
        let items = self
            .record_ids()
            .into_iter()
            .map(|id| RecordItem {
                id,
                event: super::super::record::RecordEvent::ResumeOff {
                    initiator: initiator.to_owned(),
                    cause,
                },
                stage: None,
                base: None,
            })
            .collect();
        self.apply_items(
            items,
            RecordAttach {
                settings: Some(settings),
                phase: Some(phase),
                audits: vec![audit],
            },
        )
        .map(|_| ())
        .map_err(|error| match error {
            TerminalError::Storage(error) => error,
            TerminalError::Closing => "closing".to_owned(),
            TerminalError::NotFound => "not found".to_owned(),
            TerminalError::Unavailable => "unavailable".to_owned(),
            TerminalError::Limit => "limit".to_owned(),
            TerminalError::Invalid => "invalid".to_owned(),
            TerminalError::Spawn(error) => error,
            TerminalError::Refused => "refused".to_owned(),
            TerminalError::Unknown => "unknown".to_owned(),
        })
    }

    fn record_ids(&self) -> Vec<String> {
        let Some(resume) = &self.resume else {
            return Vec::new();
        };
        let mut ids: Vec<String> = resume
            .store
            .saved()
            .into_iter()
            .map(|saved| saved.id)
            .collect();
        let hub = self.lock();
        for live in &hub.terminals {
            if (live.saved.is_some() || live.entry.resume_command.is_some())
                && !ids.iter().any(|id| id == &live.entry.id)
            {
                ids.push(live.entry.id.clone());
            }
        }
        drop(hub);
        for (id, _) in resume.pending_entries() {
            if !ids.iter().any(|held| held == &id) {
                ids.push(id);
            }
        }
        ids
    }

    pub(super) fn apply_items(
        &self,
        items: Vec<RecordItem>,
        attach: RecordAttach,
    ) -> Result<Vec<RecordOutcome>, TerminalError> {
        let _hold = self.resume.as_ref().map(|resume| resume.hold());
        let mut planned = Vec::with_capacity(items.len());
        for item in &items {
            match super::super::record::step(&self.read_record(&item.id), &item.event) {
                Step::Closing => return Err(TerminalError::Closing),
                Step::Next { effects, .. } => planned.push(effects),
            }
        }
        if let Some(resume) = &self.resume {
            self.persist_record(resume, &items, &planned, attach)?;
        }
        drop(_hold);
        for (item, effects) in items.iter().zip(planned.iter()) {
            self.dispatch_record(&item.id, effects);
        }
        Ok(planned.iter().map(|effects| outcome(effects)).collect())
    }

    fn read_record(&self, id: &str) -> super::super::record::RecordState {
        let row = {
            let hub = self.lock();
            hub.terminals
                .iter()
                .find(|live| live.entry.id == id)
                .map(|live| super::super::record::RowState {
                    title: live.entry.title.clone(),
                    ended: live.entry.ended.is_some(),
                    saved_memory: live.saved.is_some(),
                })
        };
        let Some(resume) = &self.resume else {
            return super::super::record::RecordState {
                row,
                file: None,
                pending: None,
                retention: super::super::record::Retention::off(),
            };
        };
        let saved = resume
            .store
            .saved()
            .into_iter()
            .find(|saved| saved.id == id);
        let phase = resume.phase();
        let settings = resume.settings();
        super::super::record::RecordState {
            row,
            file: saved.map(|saved| super::super::record::FileState {
                generation: saved.generation,
                title: saved.title,
            }),
            pending: resume.pending_of(id),
            retention: super::super::record::Retention {
                stores_saves: matches!(phase, ResumePhase::On),
                retained: settings.enabled && !matches!(phase, ResumePhase::Off),
                frozen: resume.frozen(),
            },
        }
    }

    fn persist_record(
        &self,
        resume: &Resume,
        items: &[RecordItem],
        planned: &[Vec<Effect>],
        attach: RecordAttach,
    ) -> Result<(), TerminalError> {
        let mut pending = resume.pending_map();
        let original = pending.clone();
        let mut save = Vec::new();
        let mut remove = Vec::new();
        let mut audits = attach.audits;
        let at_ms = self.clock.now_ms();
        let mut staged = Vec::new();
        for (item, effects) in items.iter().zip(planned.iter()) {
            let writes_file = effects
                .iter()
                .any(|effect| matches!(effect, Effect::SaveFile { .. }));
            if writes_file {
                if let Some(record) = &item.stage {
                    staged.push(self.stage_saved(&item.id, record.clone()));
                }
            }
            for effect in effects {
                match effect {
                    Effect::Pending(next) => match next {
                        Some(value) => {
                            pending.insert(item.id.clone(), value.clone());
                        }
                        None => {
                            pending.remove(&item.id);
                        }
                    },
                    Effect::RemoveFile => remove.push(item.id.clone()),
                    Effect::SaveFile {
                        title,
                        generation,
                        resumed,
                    } => {
                        let mut saved = if let Some(base) = &item.base {
                            base.clone()
                        } else {
                            self.saved_terminal(&item.id, Some(*generation))
                                .ok_or_else(|| {
                                    TerminalError::Storage(
                                        "saved record is not in memory".to_owned(),
                                    )
                                })?
                        };
                        saved.title = title.clone();
                        saved.generation = *generation;
                        if *resumed {
                            saved.record.resumed = true;
                        }
                        save.push(saved);
                    }
                    Effect::Audit {
                        fact,
                        cause,
                        initiator,
                        before,
                        after,
                    } => audits.push(ResumeAudit {
                        at_ms,
                        fact: *fact,
                        target: item.id.clone(),
                        before: before.clone(),
                        after: after.clone(),
                        cause: *cause,
                        initiator: initiator.clone(),
                    }),
                    Effect::ShowTitle(_)
                    | Effect::DropSavedMemory
                    | Effect::Ask(_)
                    | Effect::RetryClose => {}
                }
            }
        }
        let pending_changed = pending != original;
        let durable = pending_changed
            || !save.is_empty()
            || !remove.is_empty()
            || !audits.is_empty()
            || attach.settings.is_some()
            || attach.phase.is_some();
        if !durable {
            return Ok(());
        }
        let committed = resume.commit(ResumeWrite {
            settings: attach.settings,
            phase: attach.phase,
            pending: pending_changed.then(|| Resume::pending_list(&pending)),
            save,
            remove,
            audits,
        });
        if let Err(error) = committed {
            for staged in staged.iter().rev() {
                self.unstage_saved(staged);
            }
            return Err(TerminalError::Storage(error));
        }
        Ok(())
    }

    fn stage_saved(&self, id: &str, record: SavedRecord) -> Staged {
        let mut hub = self.lock();
        let Some(live) = hub.terminals.iter_mut().find(|live| live.entry.id == id) else {
            return Staged {
                id: id.to_owned(),
                previous: None,
                previous_command: None,
            };
        };
        let previous = live.saved.clone();
        let previous_command = live.entry.resume_command.clone();
        live.saved = Some(record.clone());
        let command = Some(super::super::display_command(&record.argv));
        let announce = live.entry.resume_command != command;
        if announce {
            live.entry.resume_command = command;
        }
        let owner = live.owner.clone();
        if announce {
            self.announce(&mut hub, &owner);
        }
        Staged {
            id: id.to_owned(),
            previous,
            previous_command,
        }
    }

    fn unstage_saved(&self, staged: &Staged) {
        let mut hub = self.lock();
        let Some(live) = hub
            .terminals
            .iter_mut()
            .find(|live| live.entry.id == staged.id)
        else {
            return;
        };
        live.saved = staged.previous.clone();
        let announce = live.entry.resume_command != staged.previous_command;
        if announce {
            live.entry.resume_command = staged.previous_command.clone();
        }
        let owner = live.owner.clone();
        if announce {
            self.announce(&mut hub, &owner);
        }
    }

    fn dispatch_record(&self, id: &str, effects: &[Effect]) {
        for effect in effects {
            match effect {
                Effect::ShowTitle(title) => self.show_title(id, title.clone()),
                Effect::DropSavedMemory => self.drop_saved_memory(id),
                Effect::RetryClose => {
                    if let Some(facts) = &self.facts {
                        facts.retry_close(id);
                    }
                }
                Effect::Pending(_)
                | Effect::RemoveFile
                | Effect::SaveFile { .. }
                | Effect::Audit { .. }
                | Effect::Ask(_) => {}
            }
        }
    }
}

fn outcome(effects: &[Effect]) -> RecordOutcome {
    RecordOutcome {
        ask: effects.iter().find_map(|effect| match effect {
            Effect::Ask(ask) => Some(ask.clone()),
            _ => None,
        }),
        wrote_file: effects
            .iter()
            .any(|effect| matches!(effect, Effect::SaveFile { .. })),
        launch: effects
            .iter()
            .any(|effect| matches!(effect, Effect::SaveFile { resumed: true, .. })),
    }
}
