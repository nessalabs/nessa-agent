#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoredRecovery {
    ThisVaults,
    Another,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Upkeep {
    pub is_in: bool,
    pub vault_has_code: bool,
    pub needs_locking: bool,
    pub stored: StoredRecovery,
    pub keys_left: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpkeepStep {
    ClearTheMark,
    TakeTheStoredCode,
    LockKeysAgain,
    Rest,
}

#[must_use]
pub fn new_code_waits(vault_has_code: bool, needs_locking: bool, stored: StoredRecovery) -> bool {
    vault_has_code && needs_locking && stored == StoredRecovery::Another
}

#[must_use]
pub fn next_upkeep_step(now: Upkeep) -> UpkeepStep {
    if !now.is_in {
        return UpkeepStep::Rest;
    }
    let waits = new_code_waits(now.vault_has_code, now.needs_locking, now.stored);
    if now.stored == StoredRecovery::Another && !waits {
        return UpkeepStep::TakeTheStoredCode;
    }
    if now.vault_has_code && now.needs_locking && !waits {
        return UpkeepStep::ClearTheMark;
    }
    if now.keys_left {
        UpkeepStep::LockKeysAgain
    } else {
        UpkeepStep::Rest
    }
}
