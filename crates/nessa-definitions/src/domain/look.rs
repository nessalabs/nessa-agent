const MAX_WORD_BYTES: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    color: String,
    picture: String,
}

impl Look {
    pub fn new(color: &str, picture: &str) -> Option<Self> {
        (word(color) && word(picture)).then(|| Self {
            color: color.to_owned(),
            picture: picture.to_owned(),
        })
    }

    pub fn read(written: &str) -> Option<Self> {
        let (color, picture) = written.split_once(' ')?;
        Self::new(color, picture)
    }

    pub fn written(&self) -> String {
        format!("{} {}", self.color, self.picture)
    }

    pub fn color(&self) -> &str {
        &self.color
    }

    pub fn picture(&self) -> &str {
        &self.picture
    }
}

fn word(text: &str) -> bool {
    (1..=MAX_WORD_BYTES).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_lowercase())
}
