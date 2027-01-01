pub const REACH: f64 = 20.0;
const EDGE: f64 = 8.0;
const CROSS: f64 = 12.0;
const STAYS: f64 = 16.0;
const INK: f64 = 6.0;
const INK_REACH: f64 = 9.0;
const BESIDE: f64 = 4.0;
const BEND: f64 = 0.22;
const MOST_OUTSIDE: f64 = 12.0;
const HEAD: f64 = 16.0;
const HEAD_ANGLE: f64 = 0.5;
const ARROW_PIECES: u32 = 16;
const BRACKET_ENDS: f64 = 10.0;
const LOOP_INSIDE: f64 = 0.8;
const LOOP_OUTSIDE: f64 = 1.05;
const POINTER: f64 = 22.0;
pub const PARTS: f64 = 1_000.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub fn is_near(self, other: Self) -> bool {
        (self.x - other.x).hypot(self.y - other.y) <= STAYS
    }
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

    fn meets(self, other: Self) -> bool {
        self.x <= other.right()
            && other.x <= self.right()
            && self.y <= other.bottom()
            && other.y <= self.bottom()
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
    pub fn panel(&self) -> Option<Rect> {
        let mut windows = self.windows.iter();
        windows.find(|window| window.is_panel).map(|it| it.area)
    }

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

pub fn safe_area(screen: Screen, panel: Option<Rect>) -> Option<Rect> {
    let free = screen.free;
    let panel = panel.map(|panel| panel.grown(INK_REACH + 1.0));
    let Some(panel) = panel.filter(|panel| panel.shared(free) > 0.0) else {
        return Some(free);
    };
    let left = panel.x - free.x;
    let right = free.right() - panel.right();
    let above = panel.y - free.y;
    let below = free.bottom() - panel.bottom();
    [
        Rect {
            width: left,
            ..free
        },
        Rect {
            x: panel.right(),
            width: right,
            ..free
        },
        Rect {
            height: above,
            ..free
        },
        Rect {
            y: panel.bottom(),
            height: below,
            ..free
        },
    ]
    .into_iter()
    .filter(|side| side.width > 0.0 && side.height > 0.0)
    .max_by(|a, b| (a.width * a.height).total_cmp(&(b.width * b.height)))
}

pub fn parts_of(area: Rect, screen: Screen) -> Option<(Point, Point)> {
    let all = screen.all;
    let part = |at: f64, from: f64, length: f64| (at - from) / length * PARTS;
    let from = Point {
        x: part(area.x, all.x, all.width).ceil(),
        y: part(area.y, all.y, all.height).ceil(),
    };
    let to = Point {
        x: part(area.right(), all.x, all.width).floor(),
        y: part(area.bottom(), all.y, all.height).floor(),
    };
    (from.x < to.x && from.y < to.y).then_some((from, to))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    Spot(Point),
    Underline(Point, Point),
    Bracket(Point, Point),
    Arrow(Point, Point),
    Sides(Point, Point),
    Round(Point, Point),
    Piece(Point, Point),
}

impl Ink {
    fn is_on(self, screen: Screen, panel: Rect) -> bool {
        let panel = panel.grown(INK_REACH);
        let on = |at: Point| screen.all.spot(at);
        let is_crossed =
            |lines: &[(Point, Point)]| lines.iter().any(|(from, to)| crosses(*from, *to, panel));
        match self {
            Self::Spot(at) => panel.holds(on(at)),
            Self::Underline(from, to) => {
                let area = between(on(from), on(to));
                let y = area.bottom();
                is_crossed(&[(Point { x: area.x, y }, Point { x: area.right(), y })])
            }
            Self::Bracket(from, to) => is_crossed(&bracket(between(on(from), on(to)))),
            Self::Arrow(from, to) => is_crossed(&arrow(on(from), on(to))),
            Self::Sides(from, to) => {
                let area = between(on(from), on(to));
                let is_within = panel.x > area.x
                    && panel.y > area.y
                    && panel.right() < area.right()
                    && panel.bottom() < area.bottom();
                area.meets(panel) && !is_within
            }
            Self::Piece(from, to) => is_crossed(&[(on(from), on(to))]),
            Self::Round(from, to) => rings(between(on(from), on(to)), panel),
        }
    }
}

fn bracket(area: Rect) -> [(Point, Point); 3] {
    let at = |x: f64, y: f64| Point { x, y };
    let (left, right) = (area.right() - BRACKET_ENDS, area.right());
    let (top, bottom) = (area.y, area.bottom());
    [
        (at(left, top), at(right, top)),
        (at(right, top), at(right, bottom)),
        (at(left, bottom), at(right, bottom)),
    ]
}

fn arrow(from: Point, to: Point) -> Vec<(Point, Point)> {
    let area = between(from, to);
    let side = if to.x < from.x { -BEND } else { BEND };
    let near = |at: f64, low: f64, high: f64| at.clamp(low - MOST_OUTSIDE, high + MOST_OUTSIDE);
    let (x, y) = ((from.x + to.x) / 2.0, (from.y + to.y) / 2.0);
    let bend = Point {
        x: near(x + side * (to.y - from.y), area.x, area.right()),
        y: near(y - side * (to.x - from.x), area.y, area.bottom()),
    };
    let on_the_way = |step: u32| {
        let part = f64::from(step) / f64::from(ARROW_PIECES);
        let left = 1.0 - part;
        let mix = |from: f64, bend: f64, to: f64| {
            left * left * from + 2.0 * left * part * bend + part * part * to
        };
        Point {
            x: mix(from.x, bend.x, to.x),
            y: mix(from.y, bend.y, to.y),
        }
    };
    let angle = (to.y - bend.y).atan2(to.x - bend.x);
    let leg = |turn: f64| Point {
        x: to.x - HEAD * (angle + turn).cos(),
        y: to.y - HEAD * (angle + turn).sin(),
    };
    (0..ARROW_PIECES)
        .map(|step| (on_the_way(step), on_the_way(step + 1)))
        .chain([(leg(HEAD_ANGLE), to), (leg(-HEAD_ANGLE), to)])
        .collect()
}

pub fn is_on_panel(ink: &[Ink], screen: Screen, panel: Option<Rect>) -> bool {
    panel.is_some_and(|panel| ink.iter().any(|ink| ink.is_on(screen, panel)))
}

fn crosses(from: Point, to: Point, area: Rect) -> bool {
    let (across, down) = (to.x - from.x, to.y - from.y);
    let mut span = (0.0_f64, 1.0_f64);
    for (start, length, low, high) in [
        (from.x, across, area.x, area.right()),
        (from.y, down, area.y, area.bottom()),
    ] {
        if length == 0.0 {
            if start < low || start > high {
                return false;
            }
            continue;
        }
        let (one, other) = ((low - start) / length, (high - start) / length);
        span = (span.0.max(one.min(other)), span.1.min(one.max(other)));
    }
    span.0 <= span.1
}

fn rings(ring: Rect, area: Rect) -> bool {
    let (wide, high) = (ring.width / 2.0, ring.height / 2.0);
    if wide == 0.0 || high == 0.0 {
        return ring.meets(area);
    }
    let middle = Point {
        x: ring.x + wide,
        y: ring.y + high,
    };
    let is_in = |x: f64, y: f64, part: f64| {
        ((x - middle.x) / wide).powi(2) + ((y - middle.y) / high).powi(2) < part * part
    };
    let nearest = is_in(
        middle.x.clamp(area.x, area.right()),
        middle.y.clamp(area.y, area.bottom()),
        LOOP_OUTSIDE,
    );
    let corners = [
        (area.x, area.y),
        (area.right(), area.y),
        (area.x, area.bottom()),
        (area.right(), area.bottom()),
    ];
    nearest && !corners.into_iter().all(|(x, y)| is_in(x, y, LOOP_INSIDE))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub window: Rect,
    pub card: Rect,
    pub corner: Point,
    pub tip: Option<Point>,
    pub mouse: Option<Point>,
    pub marks: Vec<PutMark>,
    pub is_left: bool,
    pub is_above: bool,
    pub is_tip_left: bool,
    pub is_tip_above: bool,
    pub beside_ink: Vec<Rect>,
}

impl Place {
    pub fn is_over(&self, mouse: Point) -> bool {
        self.card.width > 0.0 && self.card.grown(CROSS).holds(mouse)
    }

    fn grown_to(&self, size: Size, free: Rect) -> Point {
        let Rect { x, y, .. } = self.card;
        let (right, bottom) = (self.card.right(), self.card.bottom());
        let x = if self.is_left { right - size.width } else { x };
        let y = if self.is_above {
            bottom - size.height
        } else {
            y
        };
        Point {
            x: inside(x, size.width, free.x, free.right()),
            y: inside(y, size.height, free.y, free.bottom()),
        }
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
    fn on(&self, screen: Rect, free: Rect, panel: Option<Rect>) -> OnScreen {
        let (from, to) = (screen.spot(self.from), screen.spot(self.to));
        let ink = between(from, to).grown(INK);
        let (label, is_label_turned) = match self.label {
            Some(size) => {
                let sides = [false, true]
                    .map(|is_other| label_beside(ink, size, self.is_underline, free, is_other));
                let is_clear = |label: Rect| panel.is_none_or(|panel| !label.meets(panel));
                let clear = sides.into_iter().find(|(label, _)| is_clear(*label));
                clear.map_or((None, false), |(label, is_turned)| (Some(label), is_turned))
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

fn pointer_at(tip: Point, is_left: bool, is_above: bool) -> Rect {
    let to = |at: f64, is_before: bool| {
        if is_before {
            at - POINTER
        } else {
            at + POINTER
        }
    };
    between(
        tip,
        Point {
            x: to(tip.x, is_left),
            y: to(tip.y, is_above),
        },
    )
}

pub fn is_any_on_panel(areas: &[Rect], panel: Option<Rect>) -> bool {
    panel.is_some_and(|panel| areas.iter().any(|area| area.meets(panel)))
}

fn between(from: Point, to: Point) -> Rect {
    Rect {
        x: from.x.min(to.x),
        y: from.y.min(to.y),
        width: (from.x - to.x).abs(),
        height: (from.y - to.y).abs(),
    }
}

fn label_beside(
    ink: Rect,
    size: Size,
    is_underline: bool,
    free: Rect,
    is_other: bool,
) -> (Rect, bool) {
    let Size { width, height } = size;
    let (x, y, is_turned) = if is_underline {
        let is_turned = is_other != (ink.bottom() + height > free.bottom());
        let y = if is_turned {
            ink.y - height
        } else {
            ink.bottom()
        };
        (ink.x + INK, y, is_turned)
    } else {
        let is_turned = is_other != (ink.right() + BESIDE + width > free.right());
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

fn put_card(
    spot: Point,
    taken: &[Rect],
    panel: Option<Rect>,
    size: Size,
    free: Rect,
    before: Option<Point>,
) -> Rect {
    let lefts = sides(spot.x, size.width, free.x, free.right());
    let tops = sides(spot.y, size.height, free.y, free.bottom());
    let by_the_spot = tops
        .iter()
        .flat_map(|y| lefts.iter().map(|x| Point { x: *x, y: *y }));
    let there = taken.iter().chain(&panel);
    let by_what_is_there = there.flat_map(|each| beside(*each, size, free));
    let at_the_spot = Rect {
        x: spot.x,
        y: spot.y,
        width: 0.0,
        height: 0.0,
    }
    .grown(REACH);
    let covers = |card: Rect| -> (f64, f64) {
        let card = card.grown(CROSS);
        let on_panel = panel.map_or(0.0, |panel| card.shared(panel));
        (on_panel, taken.iter().map(|each| card.shared(*each)).sum())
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
    if let Some(kept) = before.map(card) {
        if covers(kept) == (0.0, 0.0) && kept.shared(at_the_spot) == 0.0 {
            return kept;
        }
    }
    let mut best = card(first);
    let mut least = covers(best);
    for next in by_the_spot.chain(by_what_is_there).map(card) {
        if least == (0.0, 0.0) {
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
    panel: Option<Rect>,
    before: Option<&Place>,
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
        .map(|mark| mark.on(all, free, panel))
        .collect();
    let taken: Vec<Rect> = marks.iter().map(OnScreen::takes).collect();
    let within = |at: Point| Point {
        x: at.x - all.x,
        y: at.y - all.y,
    };
    let before = before.filter(|before| before.tip == tip.map(within));
    let before = before.map(|before| before.grown_to(card, free));
    let card = put_card(spot, &taken, panel, card, free, before);
    let put = |mark: &OnScreen| PutMark {
        from: within(mark.from),
        to: within(mark.to),
        label: mark.label.map(|Rect { x, y, .. }| within(Point { x, y })),
        is_label_turned: mark.is_label_turned,
    };
    let (is_left, is_above) = (card.x < spot.x, card.y < spot.y);
    let ways = [
        (is_left, is_above),
        (is_left, !is_above),
        (!is_left, is_above),
        (!is_left, !is_above),
    ];
    let is_clear = |tip: Point, (is_left, is_above): (bool, bool)| {
        !is_any_on_panel(&[pointer_at(tip, is_left, is_above)], panel)
    };
    let way = tip.and_then(|tip| ways.into_iter().find(|way| is_clear(tip, *way)));
    let (is_tip_left, is_tip_above) = way.unwrap_or(ways[0]);
    let pointer = tip.map(|tip| pointer_at(tip, is_tip_left, is_tip_above));
    let labels = marks.iter().filter_map(|mark| mark.label);
    Some(Place {
        beside_ink: labels.chain(pointer).collect(),
        window: all,
        card,
        corner: within(Point {
            x: card.x,
            y: card.y,
        }),
        tip: tip.map(within),
        mouse: None,
        marks: marks.iter().map(put).collect(),
        is_left,
        is_above,
        is_tip_left,
        is_tip_above,
    })
}
