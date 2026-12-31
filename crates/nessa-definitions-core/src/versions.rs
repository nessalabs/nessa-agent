pub const MAX_VERSIONS: u32 = 1_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Versions {
    latest: u32,
    in_use: u32,
    archived: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Moved { latest: u32, in_use: u32 },
    NoSuchVersion,
    Archived,
    Full,
}

impl Versions {
    pub fn first() -> Self {
        Self {
            latest: 1,
            in_use: 1,
            archived: false,
        }
    }

    pub fn read(latest: u32, in_use: u32, archived: bool) -> Option<Self> {
        let whole = latest <= MAX_VERSIONS && (1..=latest).contains(&in_use);
        whole.then_some(Self {
            latest,
            in_use,
            archived,
        })
    }

    pub fn latest(self) -> u32 {
        self.latest
    }

    pub fn in_use(self) -> u32 {
        self.in_use
    }

    pub fn archived(self) -> bool {
        self.archived
    }

    pub fn has(self, version: u32) -> bool {
        (1..=self.latest).contains(&version)
    }

    pub fn added(self, seen_latest: u32) -> Result<Self, Refusal> {
        self.open()?;
        if seen_latest != self.latest {
            return Err(self.moved());
        }
        if self.latest >= MAX_VERSIONS {
            return Err(Refusal::Full);
        }
        Ok(Self {
            latest: self.latest + 1,
            ..self
        })
    }

    pub fn used(self, version: u32, seen_in_use: u32) -> Result<Self, Refusal> {
        self.open()?;
        if !self.has(version) {
            return Err(Refusal::NoSuchVersion);
        }
        if seen_in_use != self.in_use {
            return Err(self.moved());
        }
        Ok(Self {
            in_use: version,
            ..self
        })
    }

    pub fn put_away(self, archived: bool) -> Self {
        Self { archived, ..self }
    }

    fn open(self) -> Result<(), Refusal> {
        if self.archived {
            Err(Refusal::Archived)
        } else {
            Ok(())
        }
    }

    fn moved(self) -> Refusal {
        Refusal::Moved {
            latest: self.latest,
            in_use: self.in_use,
        }
    }
}
