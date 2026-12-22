#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Joining<Answer> {
    Asked,
    Answered { answer: Answer, confirmed: bool },
}

impl<Answer: PartialEq> Joining<Answer> {
    #[must_use]
    pub fn reads(self, answer: Answer) -> Self {
        match self {
            Self::Asked => Self::Answered {
                answer,
                confirmed: false,
            },
            kept @ Self::Answered { .. } => kept,
        }
    }

    #[must_use]
    pub fn may_show(&self) -> bool {
        matches!(self, Self::Answered { .. })
    }

    #[must_use]
    pub fn confirms(self, numbers_match: bool) -> Self {
        match self {
            Self::Answered { answer, confirmed } => Self::Answered {
                answer,
                confirmed: confirmed || numbers_match,
            },
            Self::Asked => Self::Asked,
        }
    }

    #[must_use]
    pub fn is_in_with(&self, opened: &Answer) -> bool {
        matches!(self, Self::Answered { answer, confirmed: true } if answer == opened)
    }
}
