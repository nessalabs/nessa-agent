use nessa_contract_sessions::shapes::{
    DecisionAgentGuess, DecisionChangeNote, DecisionDayBucket, DecisionHelperAnswered,
    DecisionHelperFlags, DecisionHelperNote, DecisionHelperReturn, DecisionHelperSettingsState,
    DecisionLogRow, DecisionOverviewTotals, DecisionProjectSummary, DecisionRecentActor,
    DecisionRecentRow, DecisionRuleQuestion, DecisionsGetOverviewResult, OwnerDecision,
    OwnerDecisionOutcome, OwnerDecisionState,
};
use nessa_conversation::application::{
    self as app, DecisionLogEntry, HelperSettingsFlags, StoredDecisionLogRow, StoredHelperSettings,
};
use nessa_conversation::asks_wire::told_ask;
use nessa_session_view::view;

use crate::project_rules::answers::proposal;

const fn settler(actor: view::DecisionActor) -> &'static str {
    match actor {
        view::DecisionActor::Chat => "session",
        view::DecisionActor::Pill => "pill",
        view::DecisionActor::Voice => "voice",
        view::DecisionActor::AutoPick => "auto_pick",
        view::DecisionActor::Helper => "helper",
    }
}

fn outcome(outcome: view::OwnerDecisionOutcome) -> OwnerDecisionOutcome {
    use view::OwnerDecisionOutcome as Outcome;
    match outcome {
        Outcome::Decided {
            text,
            choice,
            at_ms,
            settled_by,
        } => OwnerDecisionOutcome {
            state: OwnerDecisionState::Decided,
            text: Some(text),
            reason: None,
            choice: choice.map(u64::from),
            by: None,
            settled_by: Some(settler(settled_by).to_owned()),
            at_ms,
        },
        Outcome::Returned {
            reason,
            at_ms,
            settled_by,
        } => OwnerDecisionOutcome {
            state: OwnerDecisionState::Returned,
            text: None,
            reason: Some(reason),
            choice: None,
            by: None,
            settled_by: Some(settler(settled_by).to_owned()),
            at_ms,
        },
        Outcome::Replaced { by, at_ms } => OwnerDecisionOutcome {
            state: OwnerDecisionState::Replaced,
            text: None,
            reason: None,
            choice: None,
            by: Some(by),
            settled_by: None,
            at_ms,
        },
        Outcome::Withdrawn { at_ms } => OwnerDecisionOutcome {
            state: OwnerDecisionState::Withdrawn,
            text: None,
            reason: None,
            choice: None,
            by: None,
            settled_by: None,
            at_ms,
        },
    }
}

pub(super) fn decision(decision: view::OwnerDecision) -> OwnerDecision {
    OwnerDecision {
        ask: told_ask(decision.ask),
        outcome: decision.outcome.map(outcome),
        auto_pick_paused: decision.auto_pick_paused.then_some(true),
        auto_pick_due_at_ms: decision.auto_pick_due_at_ms,
        can_show_anyway: decision.can_show_anyway.then_some(true),
    }
}

pub(super) fn log_row(entry: DecisionLogEntry) -> DecisionLogRow {
    let row = entry.row;
    let ask_id = row.ask.ask_id.clone();
    let helper_reason = row.helper_answer().map(|(_, reason)| reason.to_owned());
    DecisionLogRow {
        ask_id,
        project_id: row.project_id,
        session_id: Some(row.conversation_id.to_string()),
        ask: told_ask(row.ask),
        outcome: row.outcome.map(outcome),
        against_recommendation: entry.against_recommendation,
        reason: row.reason,
        explained_at_ms: row.explained_at_ms,
        helper_reason,
        changes: row
            .changes
            .into_iter()
            .map(|change| DecisionChangeNote {
                text: change.text,
                at_ms: change.at_ms,
            })
            .collect(),
        asked_at_ms: row.asked_at_ms,
        shown_at_ms: row.shown_at_ms,
        decided_at_ms: row.settled_at_ms,
    }
}

fn totals(totals: app::DecisionOverviewTotals) -> DecisionOverviewTotals {
    DecisionOverviewTotals {
        decided: totals.decided,
        by_you: totals.by_you,
        by_helper: totals.by_helper,
        against: totals.against,
        sent_back: totals.sent_back,
        guessed: totals.guessed,
        predicted: totals.predicted,
        rules: totals.rules,
    }
}

pub(super) fn overview(overview: app::DecisionOverview) -> DecisionsGetOverviewResult {
    use app::DecisionRecentActor as Actor;
    DecisionsGetOverviewResult {
        project_id: overview.project_id,
        days: overview
            .days
            .into_iter()
            .map(|day| DecisionDayBucket {
                day_ms: day.day_ms,
                by_you: day.by_you,
                by_helper: day.by_helper,
            })
            .collect(),
        totals: totals(overview.totals),
        projects: overview
            .projects
            .into_iter()
            .map(|project| DecisionProjectSummary {
                project_id: project.project_id,
                name: project.name,
                totals: totals(project.totals),
                vision: project.vision,
            })
            .collect(),
        recent: overview
            .recent
            .into_iter()
            .map(|item| DecisionRecentRow {
                ask_id: item.ask_id,
                question: item.question,
                answer: item.answer,
                by: match item.by {
                    Actor::You => DecisionRecentActor::You,
                    Actor::Helper => DecisionRecentActor::Helper,
                    Actor::SentBack => DecisionRecentActor::SentBack,
                },
                against: item.against,
                taught: item.taught,
                session_id: item.conversation_id.map(|id| id.to_string()),
                can_show_anyway: item.can_show_anyway,
            })
            .collect(),
        proposals: overview.proposals.into_iter().map(proposal).collect(),
        guesses: overview
            .guesses
            .into_iter()
            .map(|guess| DecisionAgentGuess {
                text: guess.text,
                count: guess.count,
            })
            .collect(),
        next_question: overview.next_question.map(|question| DecisionRuleQuestion {
            session_id: question.conversation_id.to_string(),
            ask_id: question.ask_id,
            question: question.question,
        }),
        helper: settings(overview.helper),
        notes: overview
            .notes
            .into_iter()
            .map(|note| DecisionHelperNote {
                note_id: note.note_id,
                text: note.text,
                source: note.source,
                project_id: Some(note.project_id),
                rule_id: note.rule_id,
                rule_rev: note.rule_rev,
            })
            .collect(),
        truncated: overview.truncated,
        notes_truncated: overview.notes_truncated,
    }
}

fn flags(flags: HelperSettingsFlags) -> DecisionHelperFlags {
    DecisionHelperFlags {
        screen: flags.screen,
        send_back: flags.send_back,
        easy_choices: flags.easy_choices.name().to_owned(),
        easy_after_seconds: u64::from(flags.easy_after_seconds),
        ask_why: flags.ask_why,
        rule_questions: flags.rule_questions,
        agent: flags.agent,
        model: flags.model,
    }
}

pub(super) fn settings(helper: StoredHelperSettings) -> DecisionHelperSettingsState {
    DecisionHelperSettingsState {
        defaults: flags(helper.defaults),
        own: helper.own.map(flags),
        revision: helper.rev,
    }
}

pub(super) fn returned(row: StoredDecisionLogRow) -> Option<DecisionHelperReturn> {
    let Some(view::OwnerDecisionOutcome::Returned { reason, at_ms, .. }) = row.outcome else {
        return None;
    };
    Some(DecisionHelperReturn {
        session_id: row.conversation_id.to_string(),
        ask_id: row.ask.ask_id,
        question: row.ask.question,
        why: reason,
        at_ms,
    })
}

pub(super) fn answered(row: StoredDecisionLogRow) -> Option<DecisionHelperAnswered> {
    let (choice, reason) = row.helper_answer()?;
    Some(DecisionHelperAnswered {
        choice: choice.to_owned(),
        reason: reason.to_owned(),
        session_id: row.conversation_id.to_string(),
        at_ms: row.settled_at_ms?,
        ask_id: row.ask.ask_id,
        question: row.ask.question,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_settler_is_named_in_the_contracts_words() {
        assert_eq!(
            view::DecisionActor::ALL.map(settler),
            ["session", "pill", "voice", "auto_pick", "helper"]
        );
    }
}
