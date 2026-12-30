use std::time::Duration;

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
    Touch {
        touch: String,
        step: u64,
        at: Spot,
        lifted: bool,
    },
    Type {
        text: String,
        by_keys: bool,
    },
    Press(Button),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told {
    pub elements: Vec<Element>,
    pub at: Option<Spot>,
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
