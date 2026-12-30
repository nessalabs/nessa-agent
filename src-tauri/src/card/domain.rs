pub const REACH: f64 = 20.0;
pub const AROUND: f64 = 44.0;
const EDGE: f64 = 8.0;
const CROSS: f64 = 10.0;
pub const PARTS: f64 = 1_000.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub fn right(self) -> f64 {
        self.x + self.width
    }

    pub fn bottom(self) -> f64 {
        self.y + self.height
    }

    pub fn holds(self, at: Point) -> bool {
        at.x >= self.x && at.y >= self.y && at.x < self.right() && at.y < self.bottom()
    }

    fn grown(self, by: f64) -> Self {
        Self {
            x: self.x - by,
            y: self.y - by,
            width: self.width + 2.0 * by,
            height: self.height + 2.0 * by,
        }
    }

    fn with(self, other: Self) -> Self {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Self {
            x,
            y,
            width: self.right().max(other.right()) - x,
            height: self.bottom().max(other.bottom()) - y,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub all: Rect,
    pub free: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub window: Rect,
    pub card: Rect,
    pub corner: Point,
    pub tip: Option<Point>,
    pub is_left: bool,
    pub is_above: bool,
}

impl Place {
    pub fn is_over(&self, mouse: Point) -> bool {
        self.card.grown(CROSS).holds(mouse)
    }

    pub fn within(&self, mouse: Point) -> Point {
        Point {
            x: mouse.x - self.window.x,
            y: mouse.y - self.window.y,
        }
    }
}

fn along(spot: f64, length: f64, from: f64, to: f64) -> (f64, bool) {
    let after = spot + REACH;
    let before = spot - REACH - length;
    let last = (to - length).max(from);
    if after <= last {
        (after.max(from), false)
    } else if before >= from {
        (before.min(last), true)
    } else {
        let is_before = spot - from > to - spot;
        (if is_before { from } else { last }, is_before)
    }
}

pub fn place(screens: &[Screen], near: Point, at: Option<Point>, card: Size) -> Option<Place> {
    let asked_on = screens.iter().find(|screen| screen.all.holds(near));
    let screen = asked_on.or(screens.first())?;
    let Rect {
        x,
        y,
        width,
        height,
    } = screen.all;
    let tip = at.filter(|_| asked_on.is_some()).map(|at| Point {
        x: x + width * at.x.clamp(0.0, PARTS) / PARTS,
        y: y + height * at.y.clamp(0.0, PARTS) / PARTS,
    });
    let spot = match (tip, asked_on) {
        (Some(tip), _) => tip,
        (None, Some(_)) => near,
        (None, None) => Point {
            x: x + width / 2.0,
            y: y + height / 3.0,
        },
    };
    let free = screen.free.grown(-EDGE);
    let (left, is_left) = along(spot.x, card.width, free.x, free.right());
    let (top, is_above) = along(spot.y, card.height, free.y, free.bottom());
    let card = Rect {
        x: left,
        y: top,
        width: card.width,
        height: card.height,
    };
    let around = card.grown(AROUND);
    let window = tip.map_or(around, |tip| {
        around.with(
            Rect {
                x: tip.x,
                y: tip.y,
                width: 0.0,
                height: 0.0,
            }
            .grown(AROUND),
        )
    });
    let inside = |at: Point| Point {
        x: at.x - window.x,
        y: at.y - window.y,
    };
    Some(Place {
        window,
        card,
        corner: inside(Point { x: left, y: top }),
        tip: tip.map(inside),
        is_left,
        is_above,
    })
}
