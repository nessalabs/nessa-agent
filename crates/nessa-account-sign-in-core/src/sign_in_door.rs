#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum At {
    #[default]
    Nobody,
    Open,
    Shut,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SignInDoor {
    number: u64,
    at: At,
    holding: u32,
}

impl SignInDoor {
    #[must_use]
    pub fn opens(self) -> Option<Self> {
        let number = self.number.checked_add(1)?;
        Some(Self {
            number,
            at: At::Open,
            holding: 0,
        })
    }

    #[must_use]
    pub fn number(self) -> Option<u64> {
        (self.at == At::Open).then_some(self.number)
    }

    #[must_use]
    pub fn enters(self, pass: u64) -> Option<Self> {
        let holding = self.holding.checked_add(1)?;
        (self.number() == Some(pass)).then_some(Self { holding, ..self })
    }

    #[must_use]
    pub fn leaves(self, pass: u64) -> Self {
        if pass == self.number {
            let holding = self.holding.saturating_sub(1);
            Self { holding, ..self }
        } else {
            self
        }
    }

    #[must_use]
    pub fn shuts(self) -> Self {
        Self {
            at: At::Shut,
            ..self
        }
    }

    #[must_use]
    pub fn is_shut(self) -> bool {
        self.at == At::Shut
    }

    #[must_use]
    pub fn is_held(self) -> bool {
        self.holding > 0
    }

    #[must_use]
    pub fn forgets(self) -> Self {
        Self {
            number: self.number,
            ..Self::default()
        }
    }
}
