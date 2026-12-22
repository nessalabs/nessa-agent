#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum There {
    #[default]
    No,
    Maybe,
    Leaving,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Trouble {
    Failed { change: u64 },
    Full { change: u64 },
    NotRemoved,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CopyFact {
    pub there: There,
    pub says: Option<u64>,
    pub trouble: Option<Trouble>,
    pub again: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CopyStep {
    Rest,
    Save { trust_cloud: bool },
    Remove,
}

impl CopyFact {
    pub fn next(&self, wanted: Option<u64>) -> CopyStep {
        match wanted {
            None if self.there == There::No => CopyStep::Rest,
            None => CopyStep::Remove,
            Some(change) if self.says == Some(change) || self.gave_up_on(change) => CopyStep::Rest,
            Some(_) => CopyStep::Save {
                trust_cloud: self.there != There::Leaving,
            },
        }
    }

    fn gave_up_on(&self, change: u64) -> bool {
        if self.again {
            return false;
        }
        match self.trouble {
            Some(Trouble::Failed { change: tried } | Trouble::Full { change: tried }) => {
                tried == change
            }
            Some(Trouble::NotRemoved) | None => false,
        }
    }

    pub fn before_saving(self) -> Self {
        Self {
            there: match self.there {
                There::Leaving => There::Leaving,
                There::No | There::Maybe => There::Maybe,
            },
            ..self
        }
    }

    pub fn before_removing(self) -> Self {
        Self {
            there: There::Leaving,
            says: None,
            trouble: self.trouble.filter(|one| *one == Trouble::NotRemoved),
            again: false,
        }
    }

    pub fn saved(self, change: u64) -> Self {
        Self {
            there: There::Maybe,
            says: Some(change),
            trouble: None,
            again: false,
        }
    }

    pub fn removed(self) -> Self {
        Self::default()
    }

    pub fn troubled(self, trouble: Trouble) -> Self {
        Self {
            trouble: Some(trouble),
            again: false,
            ..self
        }
    }

    pub fn compared(self, in_cloud: bool) -> Self {
        let there = match (self.there, in_cloud) {
            (There::No, true) => There::Maybe,
            (there, _) => there,
        };
        Self {
            there,
            says: self.says.filter(|_| in_cloud),
            trouble: self.trouble,
            again: self.trouble.is_some(),
        }
    }
}
