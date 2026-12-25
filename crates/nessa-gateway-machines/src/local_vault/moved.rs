use std::panic::{catch_unwind, AssertUnwindSafe};

use nessa_vault::application::{ChangeReceipt, Lease, Standing, Vault};
use nessa_vault::domain::{Failure, Passphrase, RecoveryCode, Status};

use super::old_secrets::{verify_and_retire, MigrationSnapshot};
use super::refusals::NotDone;
use super::KeptVault;

pub(super) enum Change {
    Admitted(ChangeReceipt),
    Refused(Failure),
    Broke,
}

fn standing(vault: &Vault, lease: &Lease, unread: Failure) -> Result<Standing, NotDone> {
    vault.standing().map_err(|_| {
        let _ = vault.lock(lease);
        NotDone::unknown(unread)
    })
}

fn open(
    kept: &KeptVault,
    lease: &Lease,
    prove: impl FnOnce(&dyn MigrationSnapshot) -> Result<Status, NotDone>,
) -> Result<Standing, NotDone> {
    let snapshot = kept.migration.capture().map_err(NotDone::nothing)?;
    prove(snapshot.as_ref())?;
    verify_and_retire(&kept.vault, snapshot.as_ref()).map_err(|problem| {
        let _ = kept.vault.lock(lease);
        NotDone::unknown(problem)
    })?;
    standing(&kept.vault, lease, Failure::Unavailable)
}

pub(super) fn setup(
    kept: &KeptVault,
    lease: &Lease,
    passphrase: Passphrase,
) -> Result<Standing, NotDone> {
    open(kept, lease, |snapshot| {
        let entries = snapshot.entries();
        let mut required = snapshot.required().iter();
        if !required.all(|name| entries.iter().any(|(entry, _)| entry == name)) {
            return Err(NotDone::nothing(Failure::MigrationUnavailable));
        }
        let created = kept.vault.create(lease, passphrase, entries);
        created.map_err(NotDone::by_setup)
    })
}

pub(super) fn unlock(
    kept: &KeptVault,
    lease: &Lease,
    passphrase: Passphrase,
) -> Result<Standing, NotDone> {
    open(kept, lease, |_| {
        let unlocked = kept.vault.unlock(lease, passphrase);
        unlocked.map_err(NotDone::by_the_vault)
    })
}

pub(super) fn unlock_with_code(
    vault: &Vault,
    lease: &Lease,
    code: RecoveryCode,
) -> Result<Standing, NotDone> {
    let unlocked = vault.unlock_with_code(lease, code);
    unlocked.map_err(NotDone::by_the_vault)?;
    standing(vault, lease, Failure::Unavailable)
}

pub(super) fn confirm_code(
    vault: &Vault,
    lease: &Lease,
    code: &RecoveryCode,
) -> Result<Standing, NotDone> {
    let confirmed = vault.confirm_recovery_code(lease, code);
    confirmed.map_err(NotDone::by_the_vault)?;
    standing(vault, lease, Failure::RecoveryCodeNotConfirmed)
}

pub(super) fn lock(vault: &Vault, lease: &Lease) -> Result<Standing, NotDone> {
    vault.lock(lease).map_err(NotDone::by_the_vault)?;
    standing(vault, lease, Failure::Unavailable)
}

pub(super) fn change_passphrase(vault: &Vault, lease: &Lease, passphrase: Passphrase) -> Change {
    let changed = AssertUnwindSafe(|| vault.change_passphrase(lease, passphrase));
    match catch_unwind(changed) {
        Ok(Ok(receipt)) => Change::Admitted(receipt),
        Ok(Err(problem)) => Change::Refused(problem),
        Err(_) => Change::Broke,
    }
}
