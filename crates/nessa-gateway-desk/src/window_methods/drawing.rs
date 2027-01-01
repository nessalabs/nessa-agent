use nessa_contract_desk::shapes as wire;
use nessa_product_values::shapes as shared;
use nessa_workspace_windows::{
    Drawing, DrawingStep, DrawnColor, DrawnGuess, DrawnKind, DrawnPart, GuessWay, Mark, MarkKind,
    ScreenSpot,
};

fn mark_kind(kind: MarkKind) -> shared::ScreenMarkKind {
    match kind {
        MarkKind::Circle => shared::ScreenMarkKind::Circle,
        MarkKind::Box => shared::ScreenMarkKind::Box,
        MarkKind::Underline => shared::ScreenMarkKind::Underline,
        MarkKind::Arrow => shared::ScreenMarkKind::Arrow,
        MarkKind::Bracket => shared::ScreenMarkKind::Bracket,
    }
}

fn drawn_kind(kind: DrawnKind) -> wire::DrawnKind {
    match kind {
        DrawnKind::Line => wire::DrawnKind::Line,
        DrawnKind::Arrow => wire::DrawnKind::Arrow,
        DrawnKind::Box => wire::DrawnKind::Box,
        DrawnKind::Circle => wire::DrawnKind::Circle,
        DrawnKind::Shape => wire::DrawnKind::Shape,
        DrawnKind::Word => wire::DrawnKind::Word,
    }
}

fn drawn_color(kind: DrawnColor) -> wire::DrawnColor {
    match kind {
        DrawnColor::Ink => wire::DrawnColor::Ink,
        DrawnColor::Gray => wire::DrawnColor::Gray,
        DrawnColor::White => wire::DrawnColor::White,
        DrawnColor::Blue => wire::DrawnColor::Blue,
        DrawnColor::Green => wire::DrawnColor::Green,
        DrawnColor::Yellow => wire::DrawnColor::Yellow,
        DrawnColor::Red => wire::DrawnColor::Red,
        DrawnColor::Brown => wire::DrawnColor::Brown,
    }
}

pub(super) fn spot(at: ScreenSpot) -> shared::ScreenSpot {
    shared::ScreenSpot {
        x: at.x.into(),
        y: at.y.into(),
    }
}

fn some<T, W>(all: Vec<T>, wire: impl Fn(T) -> W) -> Option<Vec<W>> {
    (!all.is_empty()).then(|| all.into_iter().map(wire).collect())
}

pub(super) fn marks(marks: Vec<Mark>) -> Option<Vec<shared::ScreenMark>> {
    some(marks, |mark| shared::ScreenMark {
        kind: mark_kind(mark.kind),
        from: spot(mark.from),
        to: spot(mark.to),
        label: mark.label,
    })
}

fn part(part: DrawnPart) -> wire::DrawnPart {
    let points = part.points.into_iter().map(|at| wire::DrawnSpot {
        x: at.x.into(),
        y: at.y.into(),
    });
    wire::DrawnPart {
        name: part.name,
        kind: drawn_kind(part.kind),
        color: drawn_color(part.color),
        points: points.collect(),
        word: part.word,
        filled: part.is_filled.then_some(true),
    }
}

fn step(step: DrawingStep) -> wire::DrawingStep {
    wire::DrawingStep {
        text: step.text,
        hidden: some(step.hidden, |name| name),
        moved: some(step.moved, |each| wire::DrawnMove {
            names: each.names,
            x: each.x.into(),
            y: each.y.into(),
        }),
        heights: some(step.heights, |each| wire::DrawnHeight {
            name: each.name,
            height: each.height.into(),
        }),
    }
}

fn guess(guess: DrawnGuess) -> wire::DrawnGuess {
    wire::DrawnGuess {
        way: match guess.way {
            GuessWay::Height => wire::GuessWay::Height,
            GuessWay::Across => wire::GuessWay::Across,
        },
        answer: guess.answer.into(),
        within: guess.within.into(),
        right: guess.right,
        low: guess.low,
        high: guess.high,
    }
}

pub(super) fn drawing(drawing: Drawing) -> wire::ScreenDrawing {
    wire::ScreenDrawing {
        parts: drawing.parts.into_iter().map(part).collect(),
        steps: drawing.steps.into_iter().map(step).collect(),
        guess: drawing.guess.map(guess),
    }
}

#[cfg(test)]
#[path = "../../tests/window_methods/drawing.rs"]
mod tests;
