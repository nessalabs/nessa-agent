use std::time::Duration;

pub const LONGEST_TEXT: usize = 16 * 1024;
pub const MOST_KEYS: usize = 200;
pub const LONGEST_DRAG: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    x: f64,
    y: f64,
}

impl Spot {
    pub fn new(x: f64, y: f64) -> Option<Self> {
        let within = |part: f64| (0.0..=1.0).contains(&part);
        (within(x) && within(y)).then_some(Self { x, y })
    }

    pub const fn x(self) -> f64 {
        self.x
    }

    pub const fn y(self) -> f64 {
        self.y
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Button {
    Home,
    Side,
    Delete,
    Return,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Describe,
    TapElement(String),
    TapSpot(Spot),
    Drag {
        from: Spot,
        to: Spot,
        time: Duration,
    },
    Type {
        text: String,
        by_keys: bool,
    },
    Press(Button),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    pub element: String,
    pub role: String,
    pub label: Option<String>,
    pub value: Option<String>,
    pub enabled: bool,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}
