use super::PersonId;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum AuthorKind {
    Person,
    Agent { lease: String, turn: Option<String> },
    Outside { name: Option<String>, agent: bool },
}

impl AuthorKind {
    #[must_use]
    pub const fn outside() -> Self {
        Self::Outside {
            name: None,
            agent: false,
        }
    }
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Author {
    pub kind: AuthorKind,
    pub person: PersonId,
    pub surface: String,
}
