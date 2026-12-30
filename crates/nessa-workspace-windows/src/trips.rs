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
    line: String,
    color: String,
    letters: Option<LineLetters>,
    text: String,
    time: Option<String>,
    note: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trips {
    title: String,
    rows: Vec<TripRow>,
    source: String,
}

fn is_color(color: &str) -> bool {
    color
        .strip_prefix('#')
        .is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|each| each.is_ascii_hexdigit()))
}

fn is_short(word: Option<&str>) -> bool {
    word.is_none_or(|word| is_word(word, MAX_TIME_CHARS))
}

impl TripRow {
    pub fn new(
        line: String,
        color: String,
        letters: Option<LineLetters>,
        text: String,
        time: Option<String>,
        note: Option<String>,
    ) -> Result<Self, String> {
        if !is_word(&line, MAX_LINE_CHARS) {
            return Err(format!(
                "needs a line of 1 to {MAX_LINE_CHARS} letters, as on its sign"
            ));
        }
        if !is_color(&color) {
            return Err("needs a color such as #ee352e".into());
        }
        if !is_word(&text, MAX_ROW_CHARS) {
            return Err(format!("needs a text of 1 to {MAX_ROW_CHARS} letters"));
        }
        if !is_short(time.as_deref()) || !is_short(note.as_deref()) {
            return Err(format!(
                "has a time or a note that is empty or longer than {MAX_TIME_CHARS} letters"
            ));
        }
        Ok(Self {
            line,
            color,
            letters,
            text,
            time,
            note,
        })
    }

    pub fn line(&self) -> &str {
        &self.line
    }

    pub fn color(&self) -> &str {
        &self.color
    }

    pub fn letters(&self) -> Option<LineLetters> {
        self.letters
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn time(&self) -> Option<&str> {
        self.time.as_deref()
    }

    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }
}

impl Trips {
    pub fn new(title: String, rows: Vec<TripRow>, source: String) -> Result<Self, String> {
        if !is_word(&title, MAX_TITLE_CHARS) {
            return Err(format!(
                "A board needs a title of 1 to {MAX_TITLE_CHARS} letters."
            ));
        }
        if !is_word(&source, MAX_SOURCE_CHARS) {
            return Err(format!(
                "A board needs a source of 1 to {MAX_SOURCE_CHARS} letters."
            ));
        }
        if rows.is_empty() || rows.len() > MAX_ROWS {
            return Err(format!("A board has 1 to {MAX_ROWS} rows."));
        }
        Ok(Self {
            title,
            rows,
            source,
        })
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn rows(&self) -> &[TripRow] {
        &self.rows
    }

    pub fn source(&self) -> &str {
        &self.source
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
