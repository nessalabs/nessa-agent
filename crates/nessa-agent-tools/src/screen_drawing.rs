use nessa_workspace_windows::{limits, ScreenSpot};
use nessa_workspace_windows::{
    Drawing, DrawingStep, DrawnColor, DrawnGuess, DrawnHeight, DrawnKind, DrawnMove, DrawnPart,
    GuessWay, Mark, MarkKind,
};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Spot {
    pub(super) x: u32,
    pub(super) y: u32,
}

impl From<Spot> for ScreenSpot {
    fn from(Spot { x, y }: Spot) -> Self {
        Self { x, y }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct MarkGiven {
    kind: String,
    from: Spot,
    to: Spot,
    #[serde(default, deserialize_with = "super::owner_ask::supplied")]
    label: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PartGiven {
    name: String,
    kind: String,
    color: String,
    points: Vec<Spot>,
    #[serde(default, deserialize_with = "super::owner_ask::supplied")]
    word: Option<String>,
    #[serde(default)]
    filled: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MoveGiven {
    names: Vec<String>,
    x: i32,
    y: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HeightGiven {
    name: String,
    height: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StepGiven {
    #[serde(default, deserialize_with = "super::owner_ask::supplied")]
    text: Option<String>,
    #[serde(default)]
    hidden: Vec<String>,
    #[serde(default)]
    moved: Vec<MoveGiven>,
    #[serde(default)]
    heights: Vec<HeightGiven>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GuessGiven {
    way: String,
    answer: u32,
    within: u32,
    right: String,
    low: String,
    high: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DrawingGiven {
    parts: Vec<PartGiven>,
    steps: Vec<StepGiven>,
    #[serde(default, deserialize_with = "super::owner_ask::supplied")]
    guess: Option<GuessGiven>,
}

pub(super) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) fn marks(given: Vec<MarkGiven>) -> Result<Vec<Mark>, String> {
    if given.len() > limits::MAX_MARKS {
        return Err(format!("A card has up to {} marks.", limits::MAX_MARKS));
    }
    let mark = |(at, given): (usize, MarkGiven)| {
        let number = at + 1;
        let kind = MarkKind::named(&given.kind)
            .ok_or_else(|| format!("Mark {number} has a kind that is not there."))?;
        let mark = Mark {
            kind,
            from: given.from.into(),
            to: given.to.into(),
            label: given.label.as_deref().map(one_line),
        };
        match mark.wrong() {
            Some(wrong) => Err(format!("Mark {number} {wrong}.")),
            None => Ok(mark),
        }
    };
    given.into_iter().enumerate().map(mark).collect()
}

fn part(given: PartGiven) -> Result<DrawnPart, String> {
    let no = |what: &str| format!("The part {:?} has a {what} that is not there.", given.name);
    let kind = DrawnKind::named(&given.kind).ok_or_else(|| no("kind"))?;
    let color = DrawnColor::named(&given.color).ok_or_else(|| no("color"))?;
    Ok(DrawnPart {
        name: given.name,
        kind,
        color,
        points: given.points.into_iter().map(Into::into).collect(),
        word: given.word.as_deref().map(one_line),
        is_filled: given.filled,
    })
}

fn step(given: StepGiven) -> DrawingStep {
    let moved = given.moved.into_iter().map(|each| DrawnMove {
        names: each.names,
        x: each.x,
        y: each.y,
    });
    let heights = given.heights.into_iter().map(|each| DrawnHeight {
        name: each.name,
        height: each.height,
    });
    DrawingStep {
        text: given.text.as_deref().map(one_line),
        hidden: given.hidden,
        moved: moved.collect(),
        heights: heights.collect(),
    }
}

fn guess(given: GuessGiven) -> Result<DrawnGuess, String> {
    Ok(DrawnGuess {
        way: GuessWay::named(&given.way).ok_or("The guess has a way that is not there.")?,
        answer: given.answer,
        within: given.within,
        right: one_line(&given.right),
        low: one_line(&given.low),
        high: one_line(&given.high),
    })
}

pub(super) fn drawing(given: DrawingGiven) -> Result<Drawing, String> {
    let drawing = Drawing {
        parts: given
            .parts
            .into_iter()
            .map(part)
            .collect::<Result<_, _>>()?,
        steps: given.steps.into_iter().map(step).collect(),
        guess: given.guess.map(guess).transpose()?,
    };
    match drawing.wrong() {
        Some(wrong) => Err(wrong),
        None => Ok(drawing),
    }
}

pub(super) fn spot(description: &str, width: u32, height: u32) -> Value {
    json!({
        "type": "object",
        "description": description,
        "properties": {
            "x": {"type": "integer", "minimum": 0, "maximum": width},
            "y": {"type": "integer", "minimum": 0, "maximum": height},
        },
        "required": ["x", "y"],
        "additionalProperties": false,
    })
}

pub(super) fn word(description: &str, most: usize) -> Value {
    json!({"type": "string", "minLength": 1, "maxLength": most, "description": description})
}

pub(super) fn list(items: &Value, most: usize, description: &str) -> Value {
    json!({"type": "array", "minItems": 1, "maxItems": most, "items": items, "description": description})
}

pub(super) fn names<T: Copy>(all: &[T], name: impl Fn(T) -> &'static str) -> Vec<&'static str> {
    all.iter().map(|each| name(*each)).collect()
}

pub(super) fn marks_schema() -> Value {
    let spots = limits::SPOTS;
    let mark = json!({
        "type": "object",
        "properties": {
            "kind": {"type": "string", "enum": names(MarkKind::ALL, MarkKind::as_str)},
            "from": spot("One corner, or where an arrow starts.", spots, spots),
            "to": spot("The other corner, or where an arrow points.", spots, spots),
            "label": word("A word or two beside it.", limits::MAX_WORD_CHARS),
        },
        "required": ["kind", "from", "to"],
        "additionalProperties": false,
    });
    list(&mark, limits::MAX_MARKS, "Marks drawn over the app, in the same thousandths of the picture as at. An underline runs along the bottom of its two corners. A bracket stands on their right side and opens to the left. Use the fewest that make the point.")
}

pub(super) fn drawing_schema() -> Value {
    let name = word("The name of a part.", limits::MAX_WORD_CHARS);
    let (width, height) = (limits::WIDTH, limits::HEIGHT);
    let part = json!({
        "type": "object",
        "properties": {
            "name": word("What steps call it. Each name is used once.", limits::MAX_WORD_CHARS),
            "kind": {"type": "string", "enum": names(DrawnKind::ALL, DrawnKind::as_str)},
            "color": {"type": "string", "enum": names(DrawnColor::ALL, DrawnColor::as_str)},
            "points": list(&spot("", width, height), limits::MAX_POINTS, "A line: 2 to 24. An arrow: 2, the second is its head. A box or a circle: 2 corners. A shape: 3 to 24. A word: 1, where it starts, at half its height."),
            "word": word("For a word: what it says.", limits::MAX_WORD_CHARS),
            "filled": {"type": "boolean", "description": "Fill a box, a circle or a shape. Without it only its outline is drawn."},
        },
        "required": ["name", "kind", "color", "points"],
        "additionalProperties": false,
    });
    let step = json!({
        "type": "object",
        "properties": {
            "text": word("The one line of this step. Leave it out in the first step, whose line is the card's text. With a guess leave it out in the second too, whose line is right, low or high.", limits::MAX_STEP_CHARS),
            "hidden": list(&name, limits::MAX_PARTS, "The parts that do not show in this step."),
            "moved": list(&json!({
                "type": "object",
                "properties": {
                    "names": list(&name, limits::MAX_PARTS, "The parts that move together."),
                    "x": {"type": "integer", "minimum": -i64::from(width), "maximum": width},
                    "y": {"type": "integer", "minimum": -i64::from(height), "maximum": height},
                },
                "required": ["names", "x", "y"],
                "additionalProperties": false,
            }), limits::MAX_PARTS, "How far parts stand from where they were given, right and down."),
            "heights": list(&json!({
                "type": "object",
                "properties": {"name": name, "height": {"type": "integer", "minimum": 0, "maximum": height}},
                "required": ["name", "height"],
                "additionalProperties": false,
            }), limits::MAX_PARTS, "Boxes with another height. The bottom stays, so water can rise."),
        },
        "additionalProperties": false,
    });
    let guess = json!({
        "type": "object",
        "description": "Let the person guess before they see, when you teach them something that ends up somewhere. The card shows the first step with a line in the middle, which they drag to where they think it ends up. Then it shows the second step, with a thin line at answer. So the card's text asks the question and says to drag the line, the first step must not give the answer away, and neither it nor the second step has a text: the second one's line is right, low or high. For water that rises until its top is at y 300: {\"way\": \"height\", \"answer\": 300, \"within\": 40, \"right\": \"Yes, level with the river.\", \"low\": \"Higher than that.\", \"high\": \"Not that high.\"}.",
        "properties": {
            "way": {"type": "string", "enum": names(GuessWay::ALL, GuessWay::as_str), "description": "height for a level line dragged up and down, across for an upright line dragged sideways."},
            "answer": {"type": "integer", "minimum": 0, "maximum": width, "description": "Where the line belongs, as the same y (height) or x (across) that points use. So for a height 0 is the top and a larger number is lower. It must be further than within from the middle, where the line starts."},
            "within": {"type": "integer", "minimum": 1, "maximum": limits::MAX_WITHIN, "description": "How far off still counts as right."},
            "right": word("What the card says to a right guess, and why it is so.", limits::MAX_STEP_CHARS),
            "low": word("What it says when their line is below the answer, or left of it.", limits::MAX_STEP_CHARS),
            "high": word("What it says when their line is above the answer, or right of it.", limits::MAX_STEP_CHARS),
        },
        "required": ["way", "answer", "within", "right", "low", "high"],
        "additionalProperties": false,
    });
    json!({
        "type": "object",
        "description": format!("A drawing on the card, {width} wide and {height} high, for something that needs a picture. With it, text has at most {} letters, and there is no copy and no marks. ", limits::MAX_STEP_CHARS) + "The person goes through its steps with Next. A step says where everything is, not what changes: a part it does not name is visible and where it was given, so repeat a move in each later step where it still holds. For a ball that rises and then goes: steps [{}, {\"text\": \"It rises.\", \"moved\": [{\"names\": [\"ball\"], \"x\": 0, \"y\": -300}]}, {\"text\": \"It is gone.\", \"hidden\": [\"ball\"]}]. Leave room between words and other parts.",
        "properties": {
            "parts": list(&part, limits::MAX_PARTS, "What it is made of. Later ones are drawn on top."),
            "steps": list(&step, limits::MAX_STEPS, "Its steps. The first is what the card opens with."),
            "guess": guess,
        },
        "required": ["parts", "steps"],
        "additionalProperties": false,
    })
}

#[cfg(test)]
#[path = "../tests/conversation/screen_drawing.rs"]
mod tests;
