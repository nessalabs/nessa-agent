use nessa_contract_desk::shapes::{
    ScreenClickBy, ScreenClickKind, ScreenClicked, ScreenField, ScreenOutcome,
    WindowAnswerScreenParams,
};
use nessa_workspace_windows::{ClickBy, ClickFound, ClickKind, ScreenAnswer, ScreenField as Field};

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

fn found(clicked: ScreenClicked) -> ClickFound {
    ClickFound {
        name: clicked.name,
        kind: match clicked.kind {
            ScreenClickKind::Asked => ClickKind::Asked,
            ScreenClickKind::Unsure => ClickKind::Unsure,
            ScreenClickKind::Changes => ClickKind::Changes,
        },
        by: clicked.by.map(|by| match by {
            ScreenClickBy::Nessa => ClickBy::Nessa,
            ScreenClickBy::Time => ClickBy::Time,
            ScreenClickBy::Person => ClickBy::Person,
        }),
    }
}

pub(super) fn screen_answered(params: WindowAnswerScreenParams) -> Option<ScreenAnswer> {
    let found = params.click.map(found);
    match (params.outcome, params.field, params.code) {
        (ScreenOutcome::Read, Some(read), None) if found.is_none() => {
            Some(ScreenAnswer::Read(field(read)))
        }
        (ScreenOutcome::Typed, Some(read), None) if found.is_none() => {
            Some(ScreenAnswer::Typed(field(read)))
        }
        (ScreenOutcome::Shown, None, None) if found.is_none() => Some(ScreenAnswer::Shown),
        (ScreenOutcome::Clicked, None, None) => found
            .filter(|found| found.by.is_some())
            .map(ScreenAnswer::Clicked),
        (ScreenOutcome::Refused, None, Some(code)) => Some(ScreenAnswer::Refused {
            code: code.as_str(),
            found,
        }),
        (ScreenOutcome::Unsure, None, None) => Some(ScreenAnswer::Unsure { found }),
        _ => None,
    }
}
