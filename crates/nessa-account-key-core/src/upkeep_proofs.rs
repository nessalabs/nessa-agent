use crate::{new_code_waits, next_upkeep_step, StoredRecovery, Upkeep, UpkeepStep};

fn any() -> Upkeep {
    Upkeep {
        is_in: kani::any(),
        vault_has_code: kani::any(),
        needs_locking: kani::any(),
        stored: if kani::any() {
            StoredRecovery::ThisVaults
        } else {
            StoredRecovery::Another
        },
        keys_left: kani::any(),
    }
}

#[kani::proof]
fn proof_acctkey_008_the_mark_goes_only_when_this_vaults_code_is_stored() {
    let now = any();
    let step = next_upkeep_step(now);
    let waits = new_code_waits(now.vault_has_code, now.needs_locking, now.stored);
    kani::cover!(waits);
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
    if waits {
        assert!(step == UpkeepStep::LockKeysAgain || step == UpkeepStep::Rest);
    }
    if step != UpkeepStep::Rest {
        assert!(now.is_in);
    }
}

#[kani::proof]
fn proof_acctkey_008_upkeep_ends() {
    let mut now = any();
    kani::assume(!(now.stored == StoredRecovery::ThisVaults && !now.vault_has_code));
    kani::cover!(now.is_in && now.stored == StoredRecovery::Another && now.keys_left);
    let mut steps = 0;
    while steps < 4 {
        match next_upkeep_step(now) {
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
    kani::cover!(steps == 2);
    kani::cover!(steps == 0 && now.is_in);
    assert_eq!(next_upkeep_step(now), UpkeepStep::Rest);
    if now.is_in {
        assert!(!now.keys_left);
        let waits = new_code_waits(now.vault_has_code, now.needs_locking, now.stored);
        assert!(waits || now.stored == StoredRecovery::ThisVaults);
        assert!(waits || !now.needs_locking || !now.vault_has_code);
    }
}
