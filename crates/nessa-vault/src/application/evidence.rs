use super::AuditRecord;
use crate::domain::EntryName;

pub(crate) struct Row<'a> {
    pub action: &'a str,
    pub before: &'a str,
    pub after: &'a str,
    pub cause: &'a str,
    pub result: &'a str,
    pub target: Option<&'a str>,
}
impl AuditRecord {
    pub fn is_known(&self) -> bool {
        self.event().is_some()
    }
    pub fn event(&self) -> Option<&'static str> {
        event(&Row {
            action: self.action,
            before: self.before.name(),
            after: self.after.name(),
            cause: self.cause,
            result: self.result,
            target: self.target.as_ref().map(EntryName::as_str),
        })
    }
}
pub(crate) fn is_known(row: &Row<'_>) -> bool {
    event(row).is_some()
}
fn event(row: &Row<'_>) -> Option<&'static str> {
    let stays = row.before == row.after;
    match row.action {
        "setup" | "unlock" | "recovery_unlock" if row.target.is_none() => opening(row),
        "passphrase_change" if row.target.is_none() => {
            match (row.before, row.after, row.cause, row.result) {
                ("unlocked", "unlocked", "explicit_request", "requested") => {
                    Some("vault.password_change_requested")
                }
                ("locked", "locked", "encrypted_receipt", "committed") => {
                    Some("vault.password_changed")
                }
                ("unlocked", "unlocked", "device_key_refused", "unchanged")
                | ("locked", "locked", "storage_refused" | "audit_refused", "unchanged") => {
                    Some("vault.password_change_failed")
                }
                ("locked", "locked", "storage_unavailable", "not_confirmed") => {
                    Some("vault.password_change_unconfirmed")
                }
                _ => None,
            }
        }
        "recovery_code_made" if row.target.is_none() && stays && row.before != "locked" => {
            match (row.cause, row.result) {
                ("explicit_request", "not_in_use") => Some("vault.recovery_code_made"),
                _ => None,
            }
        }
        "recovery_code_changed" if row.target.is_none() => recovery_code(row),
        "account_locked" if row.target.is_none() && stays && row.before == "unlocked" => {
            match (row.cause, row.result) {
                ("cloud_receipt", "requested") => Some("vault.account_lock_received"),
                ("cloud_receipt", "committed") => Some("vault.account_locked"),
                ("cloud_receipt", "another_code") => Some("vault.account_lock_of_another_code"),
                _ => None,
            }
        }
        "lock" if row.target.is_none() => match (row.before, row.after, row.cause, row.result) {
            ("unlocked", "locked", "explicit_request" | "connection_closed", "key_cleared") => {
                Some("vault.locked")
            }
            _ => None,
        },
        "entry_saved" | "entry_deleted"
            if stays
                && row.before == "unlocked"
                && row
                    .target
                    .is_some_and(|target| EntryName::new(target).is_ok()) =>
        {
            match (row.action, row.cause, row.result) {
                ("entry_saved", "internal_consumer", "requested") => {
                    Some("vault.entry_save_requested")
                }
                ("entry_saved", "encrypted_receipt", "committed") => Some("vault.entry_saved"),
                ("entry_deleted", "internal_consumer", "requested") => {
                    Some("vault.entry_delete_requested")
                }
                ("entry_deleted", "encrypted_receipt", "committed") => Some("vault.entry_deleted"),
                _ => None,
            }
        }
        _ => None,
    }
}
fn opening(row: &Row<'_>) -> Option<&'static str> {
    let (requested, opened, failed) = match row.action {
        "setup" => (
            "vault.setup_requested",
            "vault.set_up",
            "vault.setup_failed",
        ),
        "unlock" => (
            "vault.unlock_requested",
            "vault.unlocked",
            "vault.unlock_failed",
        ),
        "recovery_unlock" => (
            "vault.recovery_requested",
            "vault.recovered",
            "vault.recovery_failed",
        ),
        _ => return None,
    };
    match (row.cause, row.result) {
        ("explicit_request", "requested") => (row.before == row.after).then_some(requested),
        ("verified_receipt", "published") => (row.after == "unlocked").then_some(opened),
        ("connection_closed" | "explicit_lock", "not_published")
        | (
            "verification_failed",
            "wrong_passphrase_or_ciphertext"
            | "already_configured"
            | "capacity"
            | "device_key_missing"
            | "device_key_unavailable"
            | "wrong_recovery_code"
            | "unavailable",
        ) => Some(match (row.action, row.before, row.after, row.result) {
            (_, _, _, "already_configured") => failed,
            ("setup", "unconfigured", "locked", _) => "vault.set_up_but_locked",
            _ => failed,
        }),
        _ => None,
    }
}
fn recovery_code(row: &Row<'_>) -> Option<&'static str> {
    if (row.cause, row.result) == ("typed_back", "ready_for_setup") {
        return (row.before == "unconfigured" && row.after == "unconfigured")
            .then_some("vault.recovery_code_typed_back");
    }
    if !matches!(row.cause, "typed_back" | "set_on_another_computer") {
        return None;
    }
    match (row.before, row.after, row.result) {
        ("unlocked", "unlocked", "requested") => Some("vault.recovery_code_change_requested"),
        ("unlocked", "unlocked", "committed") => Some("vault.recovery_code_changed"),
        ("unlocked", "unlocked", "unchanged") | ("locked", "locked", "not_published") => {
            Some("vault.recovery_code_change_failed")
        }
        ("unlocked", "locked", "not_confirmed") => Some("vault.recovery_code_change_unconfirmed"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setup_that_left_a_vault_behind_is_not_called_failed() {
        for (cause, result) in [
            ("connection_closed", "not_published"),
            ("explicit_lock", "not_published"),
            ("verification_failed", "unavailable"),
        ] {
            for (before, after, name) in [
                ("unconfigured", "locked", "vault.set_up_but_locked"),
                ("unconfigured", "unconfigured", "vault.setup_failed"),
                ("locked", "locked", "vault.setup_failed"),
            ] {
                let row = Row {
                    action: "setup",
                    before,
                    after,
                    cause,
                    result,
                    target: None,
                };
                assert_eq!(event(&row), Some(name), "{cause} {before} {after}");
            }
        }
        let another_program_made_it = Row {
            action: "setup",
            before: "unconfigured",
            after: "locked",
            cause: "verification_failed",
            result: "already_configured",
            target: None,
        };
        assert_eq!(event(&another_program_made_it), Some("vault.setup_failed"));
    }
}
