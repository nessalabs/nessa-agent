use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::card::domain::{Place, Point, PutMark, Size};

#[derive(Serialize, Deserialize)]
#[serde(remote = "Point")]
struct PointWire {
    x: f64,
    y: f64,
}

impl Serialize for Point {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        PointWire::serialize(self, to)
    }
}

impl<'de> Deserialize<'de> for Point {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        PointWire::deserialize(from)
    }
}

#[derive(Deserialize)]
#[serde(remote = "Size")]
struct SizeWire {
    width: f64,
    height: f64,
}

impl<'de> Deserialize<'de> for Size {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        SizeWire::deserialize(from)
    }
}

#[derive(Serialize)]
pub(crate) struct AreaWire {
    from: Point,
    to: Point,
}

impl From<(Point, Point)> for AreaWire {
    fn from((from, to): (Point, Point)) -> Self {
        Self { from, to }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PutMarkWire {
    from: Point,
    to: Point,
    label: Option<Point>,
    is_label_turned: bool,
}

impl From<PutMark> for PutMarkWire {
    fn from(mark: PutMark) -> Self {
        Self {
            from: mark.from,
            to: mark.to,
            label: mark.label,
            is_label_turned: mark.is_label_turned,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PlaceWire {
    corner: Point,
    tip: Option<Point>,
    mouse: Option<Point>,
    marks: Vec<PutMarkWire>,
    is_left: bool,
    is_above: bool,
    is_tip_left: bool,
    is_tip_above: bool,
}

impl From<Place> for PlaceWire {
    fn from(place: Place) -> Self {
        Self {
            corner: place.corner,
            tip: place.tip,
            mouse: place.mouse,
            marks: place.marks.into_iter().map(Into::into).collect(),
            is_left: place.is_left,
            is_above: place.is_above,
            is_tip_left: place.is_tip_left,
            is_tip_above: place.is_tip_above,
        }
    }
}
