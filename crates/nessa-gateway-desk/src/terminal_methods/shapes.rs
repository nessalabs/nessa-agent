use nessa_contract_desk::{
    limits::MAX_SAVED_TERMINAL_PROGRAMS,
    shapes::{
        TerminalProgramStatus, TerminalResumeRule, TerminalResumeState, TerminalSavedProgram,
        TerminalSummary, TerminalsSetResumeSettingsParams,
    },
};
use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;

use crate::terminal::{
    GridSize, ResumeRule, ResumeSettings, RuleAction, SavedProgram, TerminalEntry, TerminalKind,
};

pub(super) fn size<E>(cols: u64, rows: u64) -> Result<GridSize, Refused<E>> {
    GridSize::new(cols, rows).ok_or(Refused::Shared(SharedRefusal::InvalidRequest))
}

pub(super) fn resume_state(
    settings: &ResumeSettings,
    programs: Vec<SavedProgram>,
) -> TerminalResumeState {
    let omitted = programs.len().saturating_sub(MAX_SAVED_TERMINAL_PROGRAMS);
    TerminalResumeState {
        settings: settings_to_wire(settings),
        more: omitted > 0,
        saved: programs
            .into_iter()
            .skip(omitted)
            .map(|program| TerminalSavedProgram {
                terminal_id: program.terminal_id,
                title: program.title,
                command: program.command,
                folder: program.folder,
                saved_at_ms: program.saved_at_ms,
                comes_back: program.comes_back,
                open: program.open,
            })
            .collect(),
    }
}

pub(super) fn settings_from_wire(wire: TerminalsSetResumeSettingsParams) -> ResumeSettings {
    ResumeSettings {
        enabled: wire.enabled,
        rules: wire
            .rules
            .into_iter()
            .map(|rule| ResumeRule {
                program: rule.program,
                folder: rule.folder,
                args: rule.args.unwrap_or_default(),
                action: if rule.action == "never" {
                    RuleAction::Never
                } else {
                    RuleAction::Allow
                },
            })
            .collect(),
    }
}

fn settings_to_wire(settings: &ResumeSettings) -> TerminalsSetResumeSettingsParams {
    TerminalsSetResumeSettingsParams {
        enabled: settings.enabled,
        rules: settings
            .rules
            .iter()
            .map(|rule| TerminalResumeRule {
                program: rule.program.clone(),
                folder: rule.folder.clone(),
                args: (!rule.args.is_empty()).then(|| rule.args.clone()),
                action: match rule.action {
                    RuleAction::Allow => "allow".into(),
                    RuleAction::Never => "never".into(),
                },
            })
            .collect(),
    }
}

pub(super) fn summary(entry: &TerminalEntry) -> TerminalSummary {
    TerminalSummary {
        terminal_id: entry.id.clone(),
        title: entry.title.clone(),
        kind: match entry.kind {
            TerminalKind::Shell => "shell".into(),
            TerminalKind::Run { .. } => "run".into(),
        },
        project_id: entry.channel_id.clone(),
        session_id: entry.conversation_id.clone(),
        of_request_id: entry.request_id.clone(),
        folder: entry.folder.clone(),
        shell: entry.shell.clone(),
        runs_on: entry.runs_on.clone(),
        started_at_ms: entry.started_at_ms,
        state: if entry.ended.is_some() {
            "exited".into()
        } else {
            "running".into()
        },
        exit_status: entry.ended.and_then(|end| end.status).map(i64::from),
        ended_at_ms: entry.ended.map(|end| end.at_ms),
        resume_command: entry.resume_command.clone(),
        resumed_at_ms: entry.resumed_at_ms,
        program_status: entry
            .program_status
            .as_ref()
            .map(|stamped| TerminalProgramStatus {
                state: stamped.status.state.as_str().into(),
                kind: stamped.status.kind.map(|kind| kind.as_str().into()),
                progress: stamped.status.progress.map(u64::from),
                app: stamped.status.app.clone(),
                title: stamped.status.title.clone(),
                msg: stamped.status.msg.clone(),
                updated_at_ms: stamped.updated_at_ms,
            }),
    }
}

#[cfg(test)]
mod tests {
    use super::{resume_state, ResumeSettings, SavedProgram, MAX_SAVED_TERMINAL_PROGRAMS};

    #[test]
    fn resume_answer_marks_only_overflow_and_keeps_the_newest_programs_in_order() {
        for count in [
            0,
            MAX_SAVED_TERMINAL_PROGRAMS,
            MAX_SAVED_TERMINAL_PROGRAMS + 1,
        ] {
            let programs = (0..count)
                .map(|index| SavedProgram {
                    terminal_id: format!("t_{index}"),
                    title: String::new(),
                    command: String::new(),
                    folder: None,
                    saved_at_ms: index as u64,
                    comes_back: false,
                    open: false,
                })
                .collect();
            let answer = resume_state(&ResumeSettings::default(), programs);
            let first = count.saturating_sub(MAX_SAVED_TERMINAL_PROGRAMS);
            assert_eq!(answer.more, first > 0);
            assert!(answer
                .saved
                .into_iter()
                .map(|row| row.saved_at_ms)
                .eq((first..count).map(|index| index as u64)));
        }
    }
}
