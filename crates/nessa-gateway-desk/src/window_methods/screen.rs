use nessa_contract_desk::shapes::{
    ScreenArea, ScreenClickBy, ScreenClickKind, ScreenClicked, ScreenField, ScreenOutcome,
    WindowAnswerScreenParams,
};
use nessa_product_values::shapes::ScreenSpot;
use nessa_workspace_windows::{
    limits::{MAX_PICTURE_BYTES, SPOTS},
    ClickBy, ClickFound, ClickKind, ScreenAnswer, ScreenArea as Area, ScreenField as Field,
    ScreenPicture, ScreenSpot as Spot,
};

const PICTURE_TYPE: &str = "image/jpeg";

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

fn area(ScreenArea { from, to }: ScreenArea) -> Option<Area> {
    let part = |at| u32::try_from(at).ok().filter(|at| *at <= SPOTS);
    let spot = |ScreenSpot { x, y }| {
        Some(Spot {
            x: part(x)?,
            y: part(y)?,
        })
    };
    let (from, to) = (spot(from)?, spot(to)?);
    (from.x < to.x && from.y < to.y).then_some(Area { from, to })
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
    if let Some(picture) = params.picture {
        let is_alone = params.field.is_none() && params.code.is_none() && params.click.is_none();
        let is_looked = params.outcome == ScreenOutcome::Looked && is_alone;
        let fits = picture.media_type == PICTURE_TYPE && picture.size <= MAX_PICTURE_BYTES as u64;
        let safe = picture.safe.map(area);
        let is_area = safe.as_ref().is_none_or(Option::is_some);
        return (is_looked && fits && is_area).then_some(ScreenAnswer::Looked(ScreenPicture {
            digest: picture.digest,
            media_type: picture.media_type,
            size: picture.size,
            safe: safe.flatten(),
        }));
    }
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
