use crate::words::is_word;

pub const MAX_ROWS: usize = 4;
pub const MAX_LINE_CHARS: usize = 5;
pub const MAX_TITLE_CHARS: usize = 40;
pub const MAX_ROW_CHARS: usize = 32;
pub const MAX_TIME_CHARS: usize = 8;
pub const MAX_SOURCE_CHARS: usize = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineLetters {
    White,
    Black,
}

impl LineLetters {
    pub const ALL: &[Self] = &[Self::White, Self::Black];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::White => "white",
            Self::Black => "black",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|each| each.as_str() == name)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TripRow {
    pub line: String,
    pub color: String,
    pub letters: Option<LineLetters>,
    pub text: String,
    pub time: Option<String>,
    pub note: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trips {
    pub title: String,
    pub rows: Vec<TripRow>,
    pub source: String,
}

fn is_color(color: &str) -> bool {
    color
        .strip_prefix('#')
        .is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|each| each.is_ascii_hexdigit()))
}

impl TripRow {
    fn wrong(&self) -> Option<String> {
        let is_short = |word: &Option<String>| {
            word.as_deref()
                .is_none_or(|word| is_word(word, MAX_TIME_CHARS))
        };
        if !is_word(&self.line, MAX_LINE_CHARS) {
            Some(format!(
                "needs a line of 1 to {MAX_LINE_CHARS} letters, as on its sign"
            ))
        } else if !is_color(&self.color) {
            Some("needs a color such as #ee352e".into())
        } else if !is_word(&self.text, MAX_ROW_CHARS) {
            Some(format!("needs a text of 1 to {MAX_ROW_CHARS} letters"))
        } else if !is_short(&self.time) || !is_short(&self.note) {
            Some(format!(
                "has a time or a note that is empty or longer than {MAX_TIME_CHARS} letters"
            ))
        } else {
            None
        }
    }
}

impl Trips {
    pub fn wrong(&self) -> Option<String> {
        if !is_word(&self.title, MAX_TITLE_CHARS) {
            return Some(format!(
                "A board needs a title of 1 to {MAX_TITLE_CHARS} letters."
            ));
        }
        if !is_word(&self.source, MAX_SOURCE_CHARS) {
            return Some(format!(
                "A board needs a source of 1 to {MAX_SOURCE_CHARS} letters."
            ));
        }
        if self.rows.is_empty() || self.rows.len() > MAX_ROWS {
            return Some(format!("A board has 1 to {MAX_ROWS} rows."));
        }
        self.rows.iter().enumerate().find_map(|(at, row)| {
            let wrong = row.wrong()?;
            Some(format!("Row {} {wrong}.", at + 1))
        })
    }

    pub fn letters(&self) -> usize {
        let rows = self.rows.iter().flat_map(|row| {
            [
                Some(&row.line),
                Some(&row.text),
                row.time.as_ref(),
                row.note.as_ref(),
            ]
        });
        rows.flatten()
            .chain([&self.title, &self.source])
            .map(|text| text.chars().count())
            .sum()
    }
}
