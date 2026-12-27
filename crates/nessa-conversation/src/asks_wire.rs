use nessa_product_values::shapes::{
    OwnerAsk, OwnerAskAccess, OwnerAskAssumption, OwnerAskChoice, OwnerAskRuleRef,
    SessionPlanProgress, SessionQuestionEntry,
};
use nessa_session_view::view;

pub fn wire_questions(
    questions: Vec<view::ConversationQuestionEntry>,
) -> Option<Vec<SessionQuestionEntry>> {
    (!questions.is_empty()).then(|| {
        questions
            .into_iter()
            .map(|entry| SessionQuestionEntry {
                question_set_id: entry.question,
                message: entry.message,
            })
            .collect()
    })
}

pub fn wire_plan(plan: view::ListedPlan) -> SessionPlanProgress {
    SessionPlanProgress {
        completed: plan.completed.into(),
        in_progress: plan.in_progress.into(),
        total: plan.total.into(),
    }
}

pub fn told_ask(ask: view::OwnerAsk) -> OwnerAsk {
    OwnerAsk {
        ask_id: ask.ask_id,
        question: ask.question,
        choices: ask
            .choices
            .into_iter()
            .map(|choice| OwnerAskChoice {
                label: choice.label,
                consequence: choice.consequence,
                undo: choice.undo.map(|word| word.as_str().to_owned()),
                effort: choice.effort.map(|word| word.as_str().to_owned()),
                pros: (!choice.pros.is_empty()).then_some(choice.pros),
                cons: (!choice.cons.is_empty()).then_some(choice.cons),
                detail: choice.detail,
                picks: choice.picks.map(|word| word.as_str().to_owned()),
            })
            .collect(),
        recommended: u64::from(ask.recommended),
        reason: ask.reason,
        asked_at_ms: ask.asked_at_ms,
        shown_at_ms: ask.shown_at_ms,
        call_pause_ended_at_ms: ask.call_pause_ended_at_ms,
        access: ask.access.map(|access| OwnerAskAccess {
            mode: access.mode().as_str().to_owned(),
            grants: access.grants().map(str::to_owned).to_vec(),
        }),
        summary: ask.summary,
        auto_pick: ask.auto_pick.map(|word| word.as_str().to_owned()),
        background: ask.background,
        steps: (!ask.steps.is_empty()).then_some(ask.steps),
        assumptions: (!ask.assumptions.is_empty()).then(|| {
            ask.assumptions
                .into_iter()
                .map(|assumption| OwnerAskAssumption {
                    text: assumption.text,
                    basis: assumption.basis.as_str().to_owned(),
                    rule: assumption
                        .basis
                        .rule_ref()
                        .map(|(id, rev)| OwnerAskRuleRef {
                            id: id.to_owned(),
                            revision: rev,
                        }),
                })
                .collect()
        }),
        asked_of: ask.asked_of,
        kind: (ask.kind == view::OwnerAskKind::Rule).then(|| "rule".to_owned()),
        screening_deadline_ms: ask.screening_deadline_ms,
        stakes: ask.stakes,
        why_you: ask.why_you,
    }
}
