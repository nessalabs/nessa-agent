use super::PersonId;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum AuthorKind {
    Person,
    Agent { lease: String, turn: Option<String> },
    Outside,
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Author {
    pub kind: AuthorKind,
    pub person: PersonId,
    pub surface: String,
}
