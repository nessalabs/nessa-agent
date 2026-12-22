use crate::{next_upkeep_step, StoredRecovery, Upkeep, UpkeepStep};

fn any() -> Upkeep {
    Upkeep {
        change_waits: kani::any(),
        is_in: kani::any(),
        vault_has_code: kani::any(),
        needs_locking: kani::any(),
        stored: match kani::any::<u8>() % 3 {
            0 => StoredRecovery::None,
            1 => StoredRecovery::ThisVaults,
            _ => StoredRecovery::Another,
        },
        keys_left: kani::any(),
    }
}

#[kani::proof]
fn proof_acctkey_008_the_mark_goes_only_when_this_vaults_code_is_stored() {
    let now = any();
    let step = next_upkeep_step(now);
    kani::cover!(step == UpkeepStep::SendTheChange);
    kani::cover!(step == UpkeepStep::LockForThisVaultsCode);
    kani::cover!(step == UpkeepStep::ClearTheMark);
    kani::cover!(step == UpkeepStep::TakeTheStoredCode);
    kani::cover!(step == UpkeepStep::LockKeysAgain);
    kani::cover!(step == UpkeepStep::Rest);
    if step == UpkeepStep::ClearTheMark {
        assert!(now.needs_locking && now.stored == StoredRecovery::ThisVaults);
    }
    if step == UpkeepStep::TakeTheStoredCode {
        assert!(now.stored == StoredRecovery::Another);
        assert!(!now.vault_has_code || !now.needs_locking);
    }
    if step != UpkeepStep::SendTheChange && step != UpkeepStep::Rest {
        assert!(now.is_in && !now.change_waits);
    }
}

#[kani::proof]
fn proof_acctkey_008_upkeep_ends() {
    let mut now = any();
    kani::assume(!(now.stored == StoredRecovery::ThisVaults && !now.vault_has_code));
    let mut steps = 0;
    while steps < 5 {
        match next_upkeep_step(now) {
            UpkeepStep::SendTheChange => now.change_waits = false,
            UpkeepStep::LockForThisVaultsCode => now.stored = StoredRecovery::ThisVaults,
            UpkeepStep::ClearTheMark => now.needs_locking = false,
            UpkeepStep::TakeTheStoredCode => {
                now.vault_has_code = true;
                now.needs_locking = false;
                now.stored = StoredRecovery::ThisVaults;
            }
            UpkeepStep::LockKeysAgain => now.keys_left = false,
            UpkeepStep::Rest => break,
        }
        steps += 1;
    }
    assert_eq!(next_upkeep_step(now), UpkeepStep::Rest);
    if now.is_in {
        assert!(!now.keys_left);
        assert!(now.stored == StoredRecovery::ThisVaults || !now.vault_has_code);
        assert!(!now.vault_has_code || !now.needs_locking);
    }
}
