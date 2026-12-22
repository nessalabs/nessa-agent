#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoredRecovery {
    None,
    ThisVaults,
    Another,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Upkeep {
    pub change_waits: bool,
    pub is_in: bool,
    pub vault_has_code: bool,
    pub needs_locking: bool,
    pub stored: StoredRecovery,
    pub keys_left: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpkeepStep {
    SendTheChange,
    LockForThisVaultsCode,
    ClearTheMark,
    TakeTheStoredCode,
    LockKeysAgain,
    Rest,
}

#[must_use]
pub fn next_upkeep_step(now: Upkeep) -> UpkeepStep {
    if now.change_waits {
        return UpkeepStep::SendTheChange;
    }
    if !now.is_in {
        return UpkeepStep::Rest;
    }
    if now.vault_has_code {
        match (now.stored, now.needs_locking) {
            (StoredRecovery::ThisVaults, true) => return UpkeepStep::ClearTheMark,
            (StoredRecovery::ThisVaults, false) => {}
            (StoredRecovery::Another, false) => return UpkeepStep::TakeTheStoredCode,
            (StoredRecovery::Another, true) | (StoredRecovery::None, _) => {
                return UpkeepStep::LockForThisVaultsCode
            }
        }
    } else if now.stored == StoredRecovery::Another {
        return UpkeepStep::TakeTheStoredCode;
    }
    if now.keys_left {
        UpkeepStep::LockKeysAgain
    } else {
        UpkeepStep::Rest
    }
}
