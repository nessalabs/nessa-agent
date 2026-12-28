pub const MAX_RECORDS: u32 = 2_000;
pub const MAX_RECORD_BYTES: u32 = 24 * 1024;
pub const MAX_SHELF_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Shelf {
    pub revision: u64,
    pub deletions: u64,
    pub records: u32,
    pub bytes: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeldRecord {
    pub revision: u64,
    pub bytes: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Expected {
    Anything,
    Absent,
    At(u64),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecordRefusal {
    Conflict { held: Option<u64> },
    TooLarge,
    Full,
    Exhausted,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Cursor {
    pub revision: u64,
    pub deletions: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Resume {
    After(u64),
    Restart,
}

impl Expected {
    pub fn if_revision(revision: Option<u64>) -> Self {
        match revision {
            None => Self::Anything,
            Some(0) => Self::Absent,
            Some(revision) => Self::At(revision),
        }
    }

    fn holds(self, held: Option<HeldRecord>) -> bool {
        match (self, held) {
            (Self::Anything, _) | (Self::Absent, None) => true,
            (Self::At(revision), Some(held)) => held.revision == revision,
            (Self::Absent, Some(_)) | (Self::At(_), None) => false,
        }
    }

    fn check(self, held: Option<HeldRecord>) -> Result<(), RecordRefusal> {
        if self.holds(held) {
            Ok(())
        } else {
            Err(RecordRefusal::Conflict {
                held: held.map(|held| held.revision),
            })
        }
    }
}

impl Shelf {
    pub fn begun(deletions: u64) -> Self {
        Self {
            deletions,
            ..Self::default()
        }
    }

    pub fn write(
        self,
        held: Option<HeldRecord>,
        expected: Expected,
        bytes: u32,
    ) -> Result<Self, RecordRefusal> {
        expected.check(held)?;
        if bytes > MAX_RECORD_BYTES {
            return Err(RecordRefusal::TooLarge);
        }
        let others = self.without(held).ok_or(RecordRefusal::Exhausted)?;
        let records = others.records.checked_add(1).ok_or(RecordRefusal::Full)?;
        let total = others
            .bytes
            .checked_add(u64::from(bytes))
            .ok_or(RecordRefusal::Full)?;
        if records > MAX_RECORDS || total > MAX_SHELF_BYTES {
            return Err(RecordRefusal::Full);
        }
        let revision = self
            .revision
            .checked_add(1)
            .ok_or(RecordRefusal::Exhausted)?;
        Ok(Self {
            revision,
            deletions: self.deletions,
            records,
            bytes: total,
        })
    }

    pub fn delete(
        self,
        held: Option<HeldRecord>,
        expected: Expected,
    ) -> Result<Option<Self>, RecordRefusal> {
        expected.check(held)?;
        if held.is_none() {
            return Ok(None);
        }
        let others = self.without(held).ok_or(RecordRefusal::Exhausted)?;
        let deletions = self
            .deletions
            .checked_add(1)
            .ok_or(RecordRefusal::Exhausted)?;
        Ok(Some(Self {
            deletions,
            ..others
        }))
    }

    pub fn resume(self, cursor: Option<Cursor>) -> Resume {
        match cursor {
            None => Resume::After(0),
            Some(cursor) if cursor.revision == 0 => Resume::After(0),
            Some(cursor)
                if cursor.deletions == self.deletions && cursor.revision <= self.revision =>
            {
                Resume::After(cursor.revision)
            }
            Some(_) => Resume::Restart,
        }
    }

    pub fn cursor_at(self, revision: u64) -> Cursor {
        Cursor {
            revision,
            deletions: self.deletions,
        }
    }

    fn without(self, held: Option<HeldRecord>) -> Option<Self> {
        let Some(held) = held else {
            return Some(self);
        };
        Some(Self {
            records: self.records.checked_sub(1)?,
            bytes: self.bytes.checked_sub(u64::from(held.bytes))?,
            ..self
        })
    }
}
