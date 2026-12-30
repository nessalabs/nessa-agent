use nessa_contract_desk::shapes::{ScreenField, ScreenOutcome, WindowAnswerScreenParams};
use nessa_workspace_windows::{ScreenAnswer, ScreenField as Field};

fn field(field: ScreenField) -> Field {
    Field {
        app: field.app,
        reading: field.reading,
        before: field.before,
        selected: field.selected,
        after: field.after,
        is_cut: field.is_cut,
        lines: field.lines.as_str(),
    }
}

pub(super) fn screen_answered(params: WindowAnswerScreenParams) -> Option<ScreenAnswer> {
    match (params.outcome, params.field, params.code) {
        (ScreenOutcome::Read, Some(read), None) => Some(ScreenAnswer::Read(field(read))),
        (ScreenOutcome::Typed, Some(read), None) => Some(ScreenAnswer::Typed(field(read))),
        (ScreenOutcome::Shown, None, None) => Some(ScreenAnswer::Shown),
        (ScreenOutcome::Refused, None, Some(code)) => Some(ScreenAnswer::Refused {
            code: code.as_str(),
        }),
        (ScreenOutcome::Unsure, None, None) => Some(ScreenAnswer::Unsure),
        _ => None,
    }
}
