pub const MAX_EDITS: usize = 64;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TextEdit {
    pub old: String,
    pub new: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EditRefusal {
    NotFound { edit: usize },
    Ambiguous { edit: usize },
    Empty,
    TooMany,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Splice {
    pub at: usize,
    pub delete: usize,
    pub insert: String,
}

impl Splice {
    pub fn apply(&self, text: &mut String) {
        text.replace_range(self.at..self.at + self.delete, &self.insert);
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LocatedEdits {
    pub splices: Vec<Splice>,
    pub text: String,
}

pub fn locate(text: &str, edits: &[TextEdit]) -> Result<LocatedEdits, EditRefusal> {
    if edits.is_empty() {
        return Err(EditRefusal::Empty);
    }
    if edits.len() > MAX_EDITS {
        return Err(EditRefusal::TooMany);
    }
    let mut text = text.to_owned();
    let mut splices = Vec::with_capacity(edits.len());
    for (index, edit) in edits.iter().enumerate() {
        let at = only_place(&text, &edit.old).map_err(|places| match places {
            Places::None => EditRefusal::NotFound { edit: index },
            Places::Several => EditRefusal::Ambiguous { edit: index },
        })?;
        let splice = Splice {
            at,
            delete: edit.old.len(),
            insert: edit.new.clone(),
        };
        splice.apply(&mut text);
        splices.push(splice);
    }
    Ok(LocatedEdits { splices, text })
}

pub fn replacement(text: &str, new: &str) -> Option<Splice> {
    if text == new {
        return None;
    }
    let pairs = text.chars().zip(new.chars());
    let start: usize = pairs
        .take_while(|(old, new)| old == new)
        .map(|(letter, _)| letter.len_utf8())
        .sum();
    let (old, new) = (&text[start..], &new[start..]);
    let pairs = old.chars().rev().zip(new.chars().rev());
    let end: usize = pairs
        .take_while(|(old, new)| old == new)
        .map(|(letter, _)| letter.len_utf8())
        .sum();
    Some(Splice {
        at: start,
        delete: old.len() - end,
        insert: new[..new.len() - end].to_owned(),
    })
}

enum Places {
    None,
    Several,
}

fn only_place(text: &str, wanted: &str) -> Result<usize, Places> {
    let first_char = wanted.chars().next().ok_or(Places::None)?;
    let at = text.find(wanted).ok_or(Places::None)?;
    if text[at + first_char.len_utf8()..].contains(wanted) {
        return Err(Places::Several);
    }
    Ok(at)
}
