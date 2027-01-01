use serde::{Deserialize, Serialize};

use crate::card::application::{Card, Face, Mark, MarkKind, Sizes};
use crate::card::domain::{Place, Point, PutMark, Size};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct PointWire {
    x: f64,
    y: f64,
}

impl From<Point> for PointWire {
    fn from(Point { x, y }: Point) -> Self {
        Self { x, y }
    }
}

impl From<PointWire> for Point {
    fn from(PointWire { x, y }: PointWire) -> Self {
        Self { x, y }
    }
}

#[derive(Serialize)]
pub(crate) struct AreaWire {
    from: PointWire,
    to: PointWire,
}

impl From<(Point, Point)> for AreaWire {
    fn from((from, to): (Point, Point)) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
        }
    }
}

#[derive(Deserialize)]
pub(crate) struct SizeWire {
    width: f64,
    height: f64,
}

impl From<SizeWire> for Size {
    fn from(SizeWire { width, height }: SizeWire) -> Self {
        Self { width, height }
    }
}

#[derive(Deserialize)]
pub(crate) struct SizesWire {
    card: SizeWire,
    labels: Vec<Option<SizeWire>>,
}

impl From<SizesWire> for Sizes {
    fn from(SizesWire { card, labels }: SizesWire) -> Self {
        Self {
            card: card.into(),
            labels: labels
                .into_iter()
                .map(|size| size.map(Into::into))
                .collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct MarkWire {
    kind: MarkKind,
    from: PointWire,
    to: PointWire,
    label: Option<String>,
}

impl From<Mark> for MarkWire {
    fn from(mark: Mark) -> Self {
        Self {
            kind: mark.kind,
            from: mark.from.into(),
            to: mark.to.into(),
            label: mark.label,
        }
    }
}

impl From<MarkWire> for Mark {
    fn from(mark: MarkWire) -> Self {
        Self {
            kind: mark.kind,
            from: mark.from.into(),
            to: mark.to.into(),
            label: mark.label,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct CardWire {
    number: u64,
    turn: String,
    near: PointWire,
    at: Option<PointWire>,
    marks: Vec<MarkWire>,
    face: Face,
}

impl From<Card> for CardWire {
    fn from(card: Card) -> Self {
        Self {
            number: card.number,
            turn: card.turn,
            near: card.near.into(),
            at: card.at.map(Into::into),
            marks: card.marks.into_iter().map(Into::into).collect(),
            face: card.face,
        }
    }
}

impl From<CardWire> for Card {
    fn from(card: CardWire) -> Self {
        Self {
            number: card.number,
            turn: card.turn,
            near: card.near.into(),
            at: card.at.map(Into::into),
            marks: card.marks.into_iter().map(Into::into).collect(),
            face: card.face,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PutMarkWire {
    from: PointWire,
    to: PointWire,
    label: Option<PointWire>,
    is_label_turned: bool,
}

impl From<PutMark> for PutMarkWire {
    fn from(mark: PutMark) -> Self {
        Self {
            from: mark.from.into(),
            to: mark.to.into(),
            label: mark.label.map(Into::into),
            is_label_turned: mark.is_label_turned,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PlaceWire {
    corner: PointWire,
    tip: Option<PointWire>,
    marks: Vec<PutMarkWire>,
    is_left: bool,
    is_above: bool,
    is_tip_left: bool,
    is_tip_above: bool,
}

impl From<Place> for PlaceWire {
    fn from(place: Place) -> Self {
        Self {
            corner: place.corner.into(),
            tip: place.tip.map(Into::into),
            marks: place.marks.into_iter().map(Into::into).collect(),
            is_left: place.is_left,
            is_above: place.is_above,
            is_tip_left: place.is_tip_left,
            is_tip_above: place.is_tip_above,
        }
    }
}
