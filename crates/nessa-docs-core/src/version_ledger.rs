pub const MAX_OWED: usize = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VersionBy {
    Typing,
    Edit,
    Replacement,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OwedVersion {
    pub seq: u64,
    pub by: VersionBy,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OwedFull;

pub type Owes = [Option<OwedVersion>; 2];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VersionLedger {
    in_a_version: u64,
    versioned: u64,
    owed: [Option<OwedVersion>; MAX_OWED],
}

impl VersionLedger {
    pub fn opened(
        head: u64,
        in_a_version: u64,
        versioned: u64,
        owed: impl IntoIterator<Item = OwedVersion>,
    ) -> Option<Self> {
        let mut ledger = Self {
            in_a_version,
            versioned,
            owed: [None; MAX_OWED],
        };
        for version in owed {
            ledger.add(version)?;
        }
        ledger.is_valid_at(head).then_some(ledger)
    }

    pub fn is_valid_at(&self, head: u64) -> bool {
        let mut last = self.in_a_version;
        let mut open_slot = false;
        for slot in &self.owed {
            match slot {
                Some(version) => {
                    if open_slot || version.seq <= last {
                        return false;
                    }
                    last = version.seq;
                }
                None => open_slot = true,
            }
        }
        last == self.versioned && self.versioned <= head
    }

    pub fn in_a_version(&self) -> u64 {
        self.in_a_version
    }

    pub fn has_unversioned(&self, head: u64) -> bool {
        self.versioned < head
    }

    pub fn is_settled(&self, head: u64) -> bool {
        self.owed[0].is_none() && !self.has_unversioned(head)
    }

    pub fn next_owed(&self) -> Option<OwedVersion> {
        self.owed[0]
    }

    pub fn is_owed(&self, seq: u64) -> bool {
        self.owed.iter().flatten().any(|owed| owed.seq == seq)
    }

    pub fn for_the_text_at(&self, head: u64) -> Result<Owes, OwedFull> {
        let typing = OwedVersion {
            seq: head,
            by: VersionBy::Typing,
        };
        self.with_room([self.has_unversioned(head).then_some(typing), None])
    }

    pub fn for_an_edit_after(&self, head: u64, by: VersionBy) -> Result<Owes, OwedFull> {
        let edit = OwedVersion {
            seq: head.saturating_add(1),
            by,
        };
        let [typing, _] = self.for_the_text_at(head)?;
        self.with_room(match typing {
            None => [Some(edit), None],
            typing => [typing, Some(edit)],
        })
    }

    pub fn owe(&mut self, owes: Owes) {
        for version in owes.into_iter().flatten() {
            if self.add(version).is_some() {
                self.versioned = version.seq;
            }
        }
    }

    pub fn took_version(&mut self, head: u64) {
        self.in_a_version = head;
        self.versioned = head;
    }

    pub fn made(&mut self, seq: u64) -> bool {
        if self.owed[0].is_none_or(|owed| owed.seq != seq) {
            return false;
        }
        self.in_a_version = seq;
        self.owed.rotate_left(1);
        self.owed[MAX_OWED - 1] = None;
        true
    }

    pub fn capped(&mut self) {
        self.owed = [None; MAX_OWED];
        self.versioned = self.in_a_version;
    }

    fn with_room(&self, owes: Owes) -> Result<Owes, OwedFull> {
        let free = self.owed.iter().filter(|slot| slot.is_none()).count();
        if owes.iter().flatten().count() > free {
            return Err(OwedFull);
        }
        Ok(owes)
    }

    fn add(&mut self, version: OwedVersion) -> Option<()> {
        *self.owed.iter_mut().find(|slot| slot.is_none())? = Some(version);
        Some(())
    }
}
