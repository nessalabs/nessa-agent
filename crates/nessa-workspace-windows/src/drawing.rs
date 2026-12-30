use std::collections::BTreeSet;

use crate::ScreenSpot;

pub const MAX_PARTS: usize = 40;
pub const MAX_STEPS: usize = 8;
pub const MAX_MARKS: usize = 5;
pub const MAX_WORD_CHARS: usize = 24;
pub const MAX_STEP_CHARS: usize = 140;
pub const MAX_POINTS: usize = 24;
pub const SPOTS: u32 = 1_000;
pub const WIDTH: u32 = 1_600;
pub const HEIGHT: u32 = 900;
pub const MAX_WITHIN: u32 = 200;

macro_rules! names {
    ($name:ident { $($kind:ident = $text:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name { $($kind),+ }

        impl $name {
            pub const ALL: &[Self] = &[$(Self::$kind),+];

            pub fn as_str(self) -> &'static str {
                match self { $(Self::$kind => $text),+ }
            }

            pub fn named(name: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|kind| kind.as_str() == name)
            }
        }
    };
}

names!(MarkKind {
    Circle = "circle",
    Box = "box",
    Underline = "underline",
    Arrow = "arrow",
    Bracket = "bracket",
});

names!(DrawnKind {
    Line = "line",
    Arrow = "arrow",
    Box = "box",
    Circle = "circle",
    Shape = "shape",
    Word = "word",
});

names!(DrawnColor {
    Ink = "ink",
    Gray = "gray",
    White = "white",
    Blue = "blue",
    Green = "green",
    Yellow = "yellow",
    Red = "red",
    Brown = "brown",
});

names!(GuessWay {
    Height = "height",
    Across = "across",
});

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub kind: MarkKind,
    pub from: ScreenSpot,
    pub to: ScreenSpot,
    pub label: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrawnPart {
    pub name: String,
    pub kind: DrawnKind,
    pub color: DrawnColor,
    pub points: Vec<ScreenSpot>,
    pub word: Option<String>,
    pub is_filled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrawnMove {
    pub names: Vec<String>,
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrawnHeight {
    pub name: String,
    pub height: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DrawingStep {
    pub text: Option<String>,
    pub hidden: Vec<String>,
    pub moved: Vec<DrawnMove>,
    pub heights: Vec<DrawnHeight>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrawnGuess {
    pub way: GuessWay,
    pub answer: u32,
    pub within: u32,
    pub right: String,
    pub low: String,
    pub high: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawing {
    pub parts: Vec<DrawnPart>,
    pub steps: Vec<DrawingStep>,
    pub guess: Option<DrawnGuess>,
}

fn is_word(word: &str, most: usize) -> bool {
    !word.trim().is_empty() && word.chars().count() <= most
}

impl Mark {
    pub fn wrong(&self) -> Option<String> {
        let (from, to) = (self.from, self.to);
        let (has_width, has_height) = (from.x != to.x, from.y != to.y);
        let is_drawable = match self.kind {
            MarkKind::Circle | MarkKind::Box => has_width && has_height,
            MarkKind::Underline => has_width,
            MarkKind::Arrow => has_width || has_height,
            MarkKind::Bracket => has_height,
        };
        if [from.x, from.y, to.x, to.y].iter().any(|at| *at > SPOTS) {
            Some(format!(
                "goes outside the picture, which is 0 to {SPOTS} each way"
            ))
        } else if !is_drawable {
            Some("has no size: from and to must be two corners".into())
        } else if !self
            .label
            .as_deref()
            .is_none_or(|label| is_word(label, MAX_WORD_CHARS))
        {
            Some(format!(
                "has a label that is empty or longer than {MAX_WORD_CHARS} letters"
            ))
        } else {
            None
        }
    }

    pub fn letters(&self) -> usize {
        self.label
            .as_deref()
            .map_or(0, |label| label.chars().count())
    }
}

impl DrawnPart {
    fn wrong(&self) -> Option<String> {
        let points = &self.points;
        let is_inside = points.iter().all(|at| at.x <= WIDTH && at.y <= HEIGHT);
        let is_word_right = match (self.kind, self.word.as_deref()) {
            (DrawnKind::Word, Some(word)) => is_word(word, MAX_WORD_CHARS),
            (DrawnKind::Word, None) | (_, Some(_)) => false,
            (_, None) => true,
        };
        let is_counted = match self.kind {
            DrawnKind::Line => (2..=MAX_POINTS).contains(&points.len()),
            DrawnKind::Arrow | DrawnKind::Box | DrawnKind::Circle => points.len() == 2,
            DrawnKind::Shape => (3..=MAX_POINTS).contains(&points.len()),
            DrawnKind::Word => points.len() == 1,
        };
        let has_size = match (self.kind, points.as_slice()) {
            (DrawnKind::Box | DrawnKind::Circle, [from, to]) => from.x != to.x && from.y != to.y,
            (DrawnKind::Arrow, [from, to]) => from != to,
            _ => true,
        };
        if !is_word(&self.name, MAX_WORD_CHARS) {
            Some(format!("needs a name of 1 to {MAX_WORD_CHARS} letters"))
        } else if !is_counted {
            Some(format!("has the wrong number of points: a line takes 2 to {MAX_POINTS}, an arrow, a box and a circle 2, a shape 3 to {MAX_POINTS}, a word 1"))
        } else if !is_inside {
            Some(format!(
                "begins outside the drawing, which is {WIDTH} by {HEIGHT}"
            ))
        } else if !has_size {
            Some("has no size: its two points must be two corners".into())
        } else if !is_word_right {
            Some(format!("must have word when it is a word, of up to {MAX_WORD_CHARS} letters, and not otherwise"))
        } else {
            None
        }
    }
}

impl DrawingStep {
    fn wrong(&self, number: usize, parts: &[DrawnPart], is_guess: bool) -> Option<String> {
        let part = |name: &str| parts.iter().find(|part| part.name == name);
        let is_text_right = match self.text.as_deref() {
            None => number == 1 || is_guess && number == 2,
            Some(text) => number > if is_guess { 2 } else { 1 } && is_word(text, MAX_STEP_CHARS),
        };
        if !is_text_right && is_guess {
            return Some(format!("needs a text of up to {MAX_STEP_CHARS} letters. With a guess the first step and the second have none: the card's text asks, and right, low or high answers"));
        }
        if !is_text_right {
            return Some(format!("needs a text of up to {MAX_STEP_CHARS} letters. Only the first step has none, since the card's text is its line"));
        }
        let moved = self.moved.iter().flat_map(|each| &each.names);
        let heights = self.heights.iter().map(|each| &each.name);
        let mut named = self
            .hidden
            .iter()
            .chain(moved.clone())
            .chain(heights.clone());
        if let Some(name) = named.find(|name| part(name).is_none()) {
            return Some(format!("names the part {name:?}, which is not there"));
        }
        let twice = |names: Vec<&String>, what: &str| {
            let mut seen = BTreeSet::new();
            let name = names.into_iter().find(|name| !seen.insert(*name))?;
            Some(format!("{what} the part {name:?} twice"))
        };
        if let Some(wrong) = twice(self.hidden.iter().collect(), "hides")
            .or_else(|| twice(moved.collect(), "moves"))
            .or_else(|| twice(heights.collect(), "gives a height to"))
        {
            return Some(wrong);
        }
        let is_far = |each: &&DrawnMove| {
            each.x.unsigned_abs() > WIDTH || each.y.unsigned_abs() > HEIGHT || each.names.is_empty()
        };
        if self.moved.iter().any(|each| is_far(&each)) {
            return Some("has a move that names nothing or goes further than the drawing".into());
        }
        let is_box = |each: &&DrawnHeight| {
            part(&each.name).is_some_and(|part| part.kind == DrawnKind::Box)
                && each.height <= HEIGHT
        };
        self.heights.iter().find(|each| !is_box(each)).map(|each| {
            format!(
                "gives a height to {:?}, which only a box can have, up to {HEIGHT}",
                each.name
            )
        })
    }
}

impl GuessWay {
    pub fn length(self) -> u32 {
        match self {
            Self::Height => HEIGHT,
            Self::Across => WIDTH,
        }
    }
}

impl DrawnGuess {
    fn wrong(&self) -> Option<String> {
        let length = self.way.length();
        let texts = [&self.right, &self.low, &self.high];
        if self.answer > length {
            Some(format!(
                "has its answer outside the drawing, which is 0 to {length} that way"
            ))
        } else if self.within == 0 || self.within > MAX_WITHIN {
            Some(format!("needs a within of 1 to {MAX_WITHIN}"))
        } else if self.answer.abs_diff(length / 2) <= self.within {
            Some("is right without being moved, since its line starts in the middle: use a smaller within, or place the drawing so that the answer is elsewhere".into())
        } else if !texts.iter().all(|text| is_word(text, MAX_STEP_CHARS)) {
            Some(format!(
                "needs right, low and high, each of up to {MAX_STEP_CHARS} letters"
            ))
        } else {
            None
        }
    }
}

impl Drawing {
    pub fn wrong(&self) -> Option<String> {
        if self.parts.is_empty() || self.parts.len() > MAX_PARTS {
            return Some(format!("A drawing has 1 to {MAX_PARTS} parts."));
        }
        if self.steps.is_empty() || self.steps.len() > MAX_STEPS {
            return Some(format!("A drawing has 1 to {MAX_STEPS} steps."));
        }
        if let Some(wrong) = self.guess.as_ref().and_then(DrawnGuess::wrong) {
            return Some(format!("The guess {wrong}."));
        }
        if self.guess.is_some() && self.steps.len() < 2 {
            return Some(
                "A drawing with a guess needs a second step, which shows the answer.".into(),
            );
        }
        let mut names = BTreeSet::new();
        for part in &self.parts {
            if let Some(wrong) = part.wrong() {
                return Some(format!("The part {:?} {wrong}.", part.name));
            }
            if !names.insert(&part.name) {
                return Some(format!("Two parts have the name {:?}.", part.name));
            }
        }
        self.steps.iter().enumerate().find_map(|(at, step)| {
            let number = at + 1;
            let wrong = step.wrong(number, &self.parts, self.guess.is_some())?;
            Some(format!("Step {number} {wrong}."))
        })
    }

    pub fn letters(&self) -> usize {
        let words = self.parts.iter().filter_map(|part| part.word.as_deref());
        let texts = self.steps.iter().filter_map(|step| step.text.as_deref());
        let told = self
            .guess
            .iter()
            .flat_map(|guess| [&*guess.right, &*guess.low, &*guess.high]);
        words
            .chain(texts)
            .chain(told)
            .map(|text| text.chars().count())
            .sum()
    }
}
