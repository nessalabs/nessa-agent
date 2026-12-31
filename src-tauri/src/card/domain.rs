pub const REACH: f64 = 20.0;
pub const AROUND: f64 = 44.0;
const EDGE: f64 = 8.0;
const CROSS: f64 = 10.0;
const INK: f64 = 6.0;
const BESIDE: f64 = 4.0;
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

    fn shared(self, other: Self) -> f64 {
        let across = self.right().min(other.right()) - self.x.max(other.x);
        let down = self.bottom().min(other.bottom()) - self.y.max(other.y);
        across.max(0.0) * down.max(0.0)
    }

    fn spot(self, at: Point) -> Point {
        Point {
            x: self.x + self.width * at.x.clamp(0.0, PARTS) / PARTS,
            y: self.y + self.height * at.y.clamp(0.0, PARTS) / PARTS,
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
pub struct SeenWindow {
    pub id: u32,
    pub area: Rect,
    pub is_panel: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sight {
    pub windows: Vec<SeenWindow>,
    pub menus_of: Option<i32>,
    pub shows_panel: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Under {
    Window(SeenWindow),
    Menus(Option<i32>),
    Desktop,
}

impl Sight {
    fn under(&self, screen: Screen, at: Point, with_panel: bool) -> Under {
        let counts = |window: &&SeenWindow| with_panel || !window.is_panel;
        let mut windows = self.windows.iter().filter(counts);
        let top = windows.find(|window| window.area.holds(at));
        match top {
            Some(window) => Under::Window(*window),
            None if at.y < screen.free.y => Under::Menus(self.menus_of),
            None => Under::Desktop,
        }
    }
}

pub fn is_as_seen(seen: &[Sight], now: &Sight, screen: Screen, spots: &[Point]) -> bool {
    !seen.is_empty()
        && spots.iter().all(|spot| {
            let Point { x, y } = screen.all.spot(*spot);
            let at = Point {
                x: x.min(screen.all.right() - 1.0),
                y: y.min(screen.all.bottom() - 1.0),
            };
            seen.iter().all(|sight| {
                let with_panel = sight.shows_panel;
                sight.under(screen, at, with_panel) == now.under(screen, at, with_panel)
            })
        })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub window: Rect,
    pub card: Rect,
    pub corner: Point,
    pub tip: Option<Point>,
    pub marks: Vec<PutMark>,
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marked {
    pub from: Point,
    pub to: Point,
    pub is_underline: bool,
    pub label: Option<Size>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PutMark {
    pub from: Point,
    pub to: Point,
    pub label: Option<Point>,
    pub is_label_turned: bool,
}

struct OnScreen {
    from: Point,
    to: Point,
    label: Option<Rect>,
    is_label_turned: bool,
}

impl Marked {
    fn on(&self, screen: Rect, free: Rect) -> OnScreen {
        let (from, to) = (screen.spot(self.from), screen.spot(self.to));
        let ink = between(from, to).grown(INK);
        let (label, is_label_turned) = match self.label {
            Some(size) => {
                let (label, is_turned) = label_beside(ink, size, self.is_underline, free);
                (Some(label), is_turned)
            }
            None => (None, false),
        };
        OnScreen {
            from,
            to,
            label,
            is_label_turned,
        }
    }
}

impl OnScreen {
    fn takes(&self) -> Rect {
        let ink = between(self.from, self.to).grown(INK);
        self.label.map_or(ink, |label| ink.with(label))
    }
}

fn between(from: Point, to: Point) -> Rect {
    Rect {
        x: from.x.min(to.x),
        y: from.y.min(to.y),
        width: (from.x - to.x).abs(),
        height: (from.y - to.y).abs(),
    }
}

fn label_beside(ink: Rect, size: Size, is_underline: bool, free: Rect) -> (Rect, bool) {
    let Size { width, height } = size;
    let (x, y, is_turned) = if is_underline {
        let is_turned = ink.bottom() + height > free.bottom();
        let y = if is_turned {
            ink.y - height
        } else {
            ink.bottom()
        };
        (ink.x + INK, y, is_turned)
    } else {
        let is_turned = ink.right() + BESIDE + width > free.right();
        let x = if is_turned {
            ink.x - BESIDE - width
        } else {
            ink.right() + BESIDE
        };
        (x, ink.y + (ink.height - height) / 2.0, is_turned)
    };
    let label = Rect {
        x: inside(x, width, free.x, free.right()),
        y: inside(y, height, free.y, free.bottom()),
        width,
        height,
    };
    (label, is_turned)
}

fn inside(at: f64, length: f64, from: f64, to: f64) -> f64 {
    at.min(to - length).max(from)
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

fn sides(spot: f64, length: f64, from: f64, to: f64) -> Vec<f64> {
    let (first, is_before) = along(spot, length, from, to);
    let other = if is_before {
        spot + REACH
    } else {
        spot - REACH - length
    };
    let fits = other >= from && other + length <= to;
    std::iter::once(first)
        .chain(fits.then_some(other))
        .collect()
}

fn beside(mark: Rect, card: Size, free: Rect) -> [Point; 4] {
    let gap = CROSS + EDGE;
    let left = inside(mark.x, card.width, free.x, free.right());
    let top = inside(mark.y, card.height, free.y, free.bottom());
    let across = |x: f64| Point {
        x: inside(x, card.width, free.x, free.right()),
        y: top,
    };
    let down = |y: f64| Point {
        x: left,
        y: inside(y, card.height, free.y, free.bottom()),
    };
    [
        across(mark.right() + gap),
        across(mark.x - gap - card.width),
        down(mark.bottom() + gap),
        down(mark.y - gap - card.height),
    ]
}

fn put_card(spot: Point, marks: &[Rect], size: Size, free: Rect) -> Rect {
    let lefts = sides(spot.x, size.width, free.x, free.right());
    let tops = sides(spot.y, size.height, free.y, free.bottom());
    let by_the_spot = tops
        .iter()
        .flat_map(|y| lefts.iter().map(|x| Point { x: *x, y: *y }));
    let by_a_mark = marks.iter().flat_map(|mark| beside(*mark, size, free));
    let at_the_spot = Rect {
        x: spot.x,
        y: spot.y,
        width: 0.0,
        height: 0.0,
    }
    .grown(REACH);
    let covers = |card: Rect| -> f64 {
        let card = card.grown(CROSS);
        marks.iter().map(|mark| card.shared(*mark)).sum()
    };
    let first = Point {
        x: lefts[0],
        y: tops[0],
    };
    let card = |at: Point| Rect {
        x: at.x,
        y: at.y,
        width: size.width,
        height: size.height,
    };
    let mut best = card(first);
    let mut least = covers(best);
    for next in by_the_spot.chain(by_a_mark).map(card) {
        if least == 0.0 {
            break;
        }
        let covered = covers(next);
        if covered < least && next.shared(at_the_spot) == 0.0 {
            (best, least) = (next, covered);
        }
    }
    best
}

pub fn screen_of(screens: &[Screen], near: Point) -> Option<Screen> {
    screens
        .iter()
        .find(|screen| screen.all.holds(near))
        .copied()
}

pub fn spot_on(screens: &[Screen], near: Point, at: Point) -> Option<Point> {
    Some(screen_of(screens, near)?.all.spot(at))
}

pub fn place(
    screens: &[Screen],
    near: Point,
    at: Option<Point>,
    marks: &[Marked],
    card: Size,
) -> Option<Place> {
    let asked_on = screen_of(screens, near);
    let screen = asked_on.or(screens.first().copied())?;
    let all = screen.all;
    let tip = at.filter(|_| asked_on.is_some()).map(|at| all.spot(at));
    let spot = match (tip, asked_on) {
        (Some(tip), _) => tip,
        (None, Some(_)) => near,
        (None, None) => Point {
            x: all.x + all.width / 2.0,
            y: all.y + all.height / 3.0,
        },
    };
    let free = screen.free.grown(-EDGE);
    let marks: Vec<OnScreen> = marks
        .iter()
        .filter(|_| asked_on.is_some())
        .map(|mark| mark.on(all, free))
        .collect();
    let taken: Vec<Rect> = marks.iter().map(OnScreen::takes).collect();
    let card = put_card(spot, &taken, card, free);
    let tip_takes = tip.map(|tip| between(tip, tip).grown(AROUND));
    let window = taken
        .iter()
        .map(|mark| mark.grown(EDGE))
        .chain(tip_takes)
        .fold(card.grown(AROUND), Rect::with);
    let within = |at: Point| Point {
        x: at.x - window.x,
        y: at.y - window.y,
    };
    let put = |mark: &OnScreen| PutMark {
        from: within(mark.from),
        to: within(mark.to),
        label: mark.label.map(|Rect { x, y, .. }| within(Point { x, y })),
        is_label_turned: mark.is_label_turned,
    };
    Some(Place {
        window,
        card,
        corner: within(Point {
            x: card.x,
            y: card.y,
        }),
        tip: tip.map(within),
        marks: marks.iter().map(put).collect(),
        is_left: card.x < spot.x,
        is_above: card.y < spot.y,
    })
}
