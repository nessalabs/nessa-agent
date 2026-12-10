#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactEdit {
    pub old: String,
    pub new: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArtifactEditRefusal {
    NotFound { edit: usize },
    Ambiguous { edit: usize },
    Empty,
    TooMany,
}

pub struct ArtifactEdits;

impl ArtifactEdits {
    pub const MAX_EDITS: usize = 64;

    pub fn apply(text: &[u8], edits: &[ArtifactEdit]) -> Result<Vec<u8>, ArtifactEditRefusal> {
        if edits.is_empty() {
            return Err(ArtifactEditRefusal::Empty);
        }
        if edits.len() > Self::MAX_EDITS {
            return Err(ArtifactEditRefusal::TooMany);
        }
        let mut current = text.to_vec();
        for (index, edit) in edits.iter().enumerate() {
            let old = edit.old.as_bytes();
            if old.is_empty() {
                return Err(ArtifactEditRefusal::NotFound { edit: index });
            }
            let found: Vec<usize> = occurrences(&current, old).take(2).collect();
            let at = match found.as_slice() {
                [] => return Err(ArtifactEditRefusal::NotFound { edit: index }),
                [at] => *at,
                _ => return Err(ArtifactEditRefusal::Ambiguous { edit: index }),
            };
            let mut next = Vec::with_capacity(current.len() - old.len() + edit.new.len());
            next.extend_from_slice(&current[..at]);
            next.extend_from_slice(edit.new.as_bytes());
            next.extend_from_slice(&current[at + old.len()..]);
            current = next;
        }
        Ok(current)
    }
}

fn occurrences<'a>(text: &'a [u8], needle: &'a [u8]) -> impl Iterator<Item = usize> + 'a {
    (0..=text.len().saturating_sub(needle.len()))
        .filter(move |at| text.len() >= needle.len() && text[*at..].starts_with(needle))
}
