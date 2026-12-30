use serde::{Deserialize, Serialize};

use crate::card::application::{Card, Face};
use crate::card::domain::{Place, Point, Size};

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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct CardWire {
    number: u64,
    near: PointWire,
    at: Option<PointWire>,
    face: Face,
}

impl From<Card> for CardWire {
    fn from(card: Card) -> Self {
        Self {
            number: card.number,
            near: card.near.into(),
            at: card.at.map(Into::into),
            face: card.face,
        }
    }
}

impl From<CardWire> for Card {
    fn from(card: CardWire) -> Self {
        Self {
            number: card.number,
            near: card.near.into(),
            at: card.at.map(Into::into),
            face: card.face,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PlaceWire {
    corner: PointWire,
    tip: Option<PointWire>,
    is_left: bool,
    is_above: bool,
}

impl From<Place> for PlaceWire {
    fn from(place: Place) -> Self {
        Self {
            corner: place.corner.into(),
            tip: place.tip.map(Into::into),
            is_left: place.is_left,
            is_above: place.is_above,
        }
    }
}
