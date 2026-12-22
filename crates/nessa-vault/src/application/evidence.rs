use super::AuditRecord;
use crate::domain::EntryName;

/// What one journal row says happened.
pub(crate) struct Row<'a> {
    pub action: &'a str,
    pub before: &'a str,
    pub after: &'a str,
    pub cause: &'a str,
    pub result: &'a str,
    pub target: Option<&'a str>,
}
impl AuditRecord {
    /// Whether a journal keeps this row.
    pub fn is_known(&self) -> bool {
        is_known(&Row {
            action: self.action,
            before: self.before.name(),
            after: self.after.name(),
            cause: self.cause,
            result: self.result,
            target: self.target.as_ref().map(EntryName::as_str),
        })
    }
}
/// The one list of rows the vault may write and a journal may hold.
pub(crate) fn is_known(row: &Row<'_>) -> bool {
    match row.action {
        "setup" | "unlock" | "recovery_unlock" if row.target.is_none() => {
            match (row.cause, row.result) {
                ("explicit_request", "requested") => row.before == row.after,
                ("verified_receipt", "published") => row.after == "unlocked",
                ("connection_closed" | "explicit_lock", "not_published") => true,
                (
                    "verification_failed",
                    "wrong_passphrase_or_ciphertext"
                    | "already_configured"
                    | "capacity"
                    | "device_key_missing"
                    | "device_key_unavailable"
                    | "wrong_recovery_code"
                    | "unavailable",
                ) => true,
                _ => false,
            }
        }
        "passphrase_change" if row.target.is_none() => match (row.cause, row.result) {
            ("explicit_request", "requested") => {
                row.before == "unlocked" && row.after == "unlocked"
            }
            ("encrypted_receipt", "committed")
            | ("storage_refused" | "audit_refused", "unchanged")
            | ("storage_unavailable", "not_confirmed") => {
                row.before == "locked" && row.after == "locked"
            }
            _ => false,
        },
        "recovery_code_made" => {
            row.target.is_none()
                && row.before == row.after
                && row.before != "locked"
                && (row.cause, row.result) == ("explicit_request", "not_in_use")
        }
        "recovery_code_changed" if row.target.is_none() => match (row.cause, row.result) {
            ("typed_back", "ready_for_setup") => {
                row.before == "unconfigured" && row.after == "unconfigured"
            }
            ("typed_back" | "set_on_another_computer", "requested" | "unchanged" | "committed") => {
                row.before == "unlocked" && row.after == "unlocked"
            }
            ("typed_back" | "set_on_another_computer", "not_confirmed") => {
                row.before == "unlocked" && row.after == "locked"
            }
            ("typed_back" | "set_on_another_computer", "not_published") => {
                row.before == "locked" && row.after == "locked"
            }
            _ => false,
        },
        "account_locked" => {
            row.target.is_none()
                && row.before == "unlocked"
                && row.after == "unlocked"
                && row.cause == "cloud_receipt"
                && matches!(row.result, "requested" | "committed" | "another_code")
        }
        "lock" => {
            row.target.is_none()
                && row.before == "unlocked"
                && row.after == "locked"
                && matches!(row.cause, "explicit_request" | "connection_closed")
                && row.result == "key_cleared"
        }
        "entry_saved" | "entry_deleted" => {
            row.target
                .is_some_and(|target| EntryName::new(target).is_ok())
                && row.before == "unlocked"
                && row.after == "unlocked"
                && matches!(
                    (row.cause, row.result),
                    ("internal_consumer", "requested") | ("encrypted_receipt", "committed")
                )
        }
        _ => false,
    }
}
