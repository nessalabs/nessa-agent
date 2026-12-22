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
pub enum EndReason {
    Removed,
    Reload,
    Idle,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StepRefusal {
    Ended(EndReason),
    Interrupted,
    OwedFull,
    LogFull,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LogWrite {
    pub adds: bool,
    pub head: u64,
    pub settles: bool,
    pub owes: [Option<OwedVersion>; 2],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SavedLog {
    head: u64,
    in_a_version: u64,
    versioned: u64,
    copied: u64,
    owed: [Option<OwedVersion>; MAX_OWED],
    saving: Option<LogWrite>,
    ended: Option<EndReason>,
}

impl SavedLog {
    pub fn opened(
        head: u64,
        in_a_version: u64,
        versioned: u64,
        copied: u64,
        owed: impl IntoIterator<Item = OwedVersion>,
    ) -> Option<Self> {
        let mut log = Self {
            head,
            in_a_version,
            versioned,
            copied,
            owed: [None; MAX_OWED],
            saving: None,
            ended: None,
        };
        for version in owed {
            log.owe(version)?;
        }
        log.is_valid().then_some(log)
    }

    pub fn is_valid(&self) -> bool {
        let mut after = 0;
        let mut open_slot = false;
        for slot in &self.owed {
            match slot {
                Some(version) => {
                    if open_slot || version.seq <= after || version.seq < self.copied {
                        return false;
                    }
                    after = version.seq;
                }
                None => open_slot = true,
            }
        }
        after <= self.versioned
            && self.versioned <= self.head
            && self.copied <= self.head
            && match self.owed[0] {
                Some(first) => after == self.versioned && self.in_a_version < first.seq,
                None => self.in_a_version == self.versioned,
            }
    }

    pub fn head(&self) -> u64 {
        self.head
    }

    pub fn in_a_version(&self) -> u64 {
        self.in_a_version
    }

    pub fn versioned(&self) -> u64 {
        self.versioned
    }

    pub fn is_settled(&self) -> bool {
        self.owed[0].is_none() && !self.has_unversioned()
    }

    pub fn copied(&self) -> u64 {
        self.copied
    }

    pub fn ended(&self) -> Option<EndReason> {
        self.ended
    }

    pub fn has_unversioned(&self) -> bool {
        self.versioned < self.head
    }

    pub fn next_owed(&self) -> Option<OwedVersion> {
        self.owed[0]
    }

    pub fn is_owed(&self, seq: u64) -> bool {
        self.owed.iter().flatten().any(|owed| owed.seq == seq)
    }

    pub fn ready(&self) -> Result<(), StepRefusal> {
        match (self.ended, self.saving) {
            (Some(reason), _) => Err(StepRefusal::Ended(reason)),
            (None, Some(_)) => Err(StepRefusal::Interrupted),
            (None, None) => Ok(()),
        }
    }

    pub fn change(&mut self) -> Result<LogWrite, StepRefusal> {
        self.ready()?;
        self.save(LogWrite {
            adds: true,
            head: self.after()?,
            settles: false,
            owes: [None, None],
        })
    }

    pub fn take_version(&mut self, adds: bool) -> Result<Option<LogWrite>, StepRefusal> {
        self.ready()?;
        if !self.is_settled() {
            return Ok(None);
        }
        let head = if adds { self.after()? } else { self.head };
        self.save(LogWrite {
            adds,
            head,
            settles: true,
            owes: [None, None],
        })
        .map(Some)
    }

    pub fn version(&mut self) -> Result<Option<LogWrite>, StepRefusal> {
        self.ready()?;
        if !self.has_unversioned() {
            return Ok(None);
        }
        self.unchanged().map(Some)
    }

    pub fn unchanged(&mut self) -> Result<LogWrite, StepRefusal> {
        self.ready()?;
        let typing = self.has_unversioned().then(|| self.typing());
        self.room_for(usize::from(typing.is_some()))?;
        self.save(LogWrite {
            adds: false,
            head: self.head,
            settles: false,
            owes: [typing, None],
        })
    }

    pub fn edit(&mut self, by: VersionBy) -> Result<LogWrite, StepRefusal> {
        self.ready()?;
        let head = self.after()?;
        let edit = OwedVersion { seq: head, by };
        let owes = if self.has_unversioned() {
            self.room_for(2)?;
            [Some(self.typing()), Some(edit)]
        } else {
            self.room_for(1)?;
            [Some(edit), None]
        };
        self.save(LogWrite {
            adds: true,
            head,
            settles: false,
            owes,
        })
    }

    pub fn saved(&mut self) -> Option<LogWrite> {
        if self.ended.is_some() {
            return None;
        }
        let write = self.saving.take()?;
        self.head = write.head;
        if write.settles {
            self.versioned = write.head;
            self.in_a_version = write.head;
        }
        for version in write.owes.into_iter().flatten() {
            self.owe(version);
            self.versioned = version.seq;
        }
        Some(write)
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

    pub fn can_copy(&self) -> bool {
        self.ready().is_ok() && self.owed[0].is_none() && self.copied < self.head
    }

    pub fn copy(&mut self) -> Option<u64> {
        if !self.can_copy() {
            return None;
        }
        self.copied = self.head;
        Some(self.head)
    }

    pub fn end(&mut self, reason: EndReason) -> EndReason {
        let first = *self.ended.get_or_insert(reason);
        self.saving = None;
        first
    }

    fn after(&self) -> Result<u64, StepRefusal> {
        self.head.checked_add(1).ok_or(StepRefusal::LogFull)
    }

    fn typing(&self) -> OwedVersion {
        OwedVersion {
            seq: self.head,
            by: VersionBy::Typing,
        }
    }

    fn room_for(&self, versions: usize) -> Result<(), StepRefusal> {
        let free = self.owed.iter().filter(|slot| slot.is_none()).count();
        if free < versions {
            return Err(StepRefusal::OwedFull);
        }
        Ok(())
    }

    fn save(&mut self, write: LogWrite) -> Result<LogWrite, StepRefusal> {
        self.saving = Some(write);
        Ok(write)
    }

    fn owe(&mut self, version: OwedVersion) -> Option<()> {
        *self.owed.iter_mut().find(|slot| slot.is_none())? = Some(version);
        Some(())
    }
}
