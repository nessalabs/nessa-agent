//! An agent account as every part reads it: its id, whether it is still
//! there, and the one rule that says whether a process may open on it.
//!
//! ```text
//! registry ──publishes──▶ AccountPresence + signed in ──admissible(.., purpose)──▶ yes | no
//! ```
//!
//! `admissible` is the design's one admission rule (docs/design/agent-accounts.md,
//! "One account view, one admission rule"); the three account models share
//! the same rule as their `Admissible` block.

use std::fmt;

use super::launch::OpeningPurpose;

/// The id of the account every agent has without being added.
pub const DEFAULT_ACCOUNT_ID: &str = "default";

const ID_PREFIX: &str = "acct_";
const ID_SUFFIX_LEN: usize = 10;

/// An agent account's id: `default`, or `acct_` and ten lowercase base32
/// characters. Ids are never reused.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AgentAccountId(String);

impl AgentAccountId {
    /// The account every agent has.
    pub fn default_account() -> Self {
        Self(DEFAULT_ACCOUNT_ID.to_owned())
    }

    /// `text` when it is a well-formed account id.
    pub fn parse(text: &str) -> Result<Self, InvalidAccountId> {
        if text == DEFAULT_ACCOUNT_ID {
            return Ok(Self::default_account());
        }
        let suffix = text.strip_prefix(ID_PREFIX).ok_or(InvalidAccountId)?;
        let base32 = |byte: &u8| matches!(byte, b'a'..=b'z' | b'2'..=b'7');
        if suffix.len() == ID_SUFFIX_LEN && suffix.as_bytes().iter().all(base32) {
            Ok(Self(text.to_owned()))
        } else {
            Err(InvalidAccountId)
        }
    }

    /// Whether this is the account every agent has.
    pub fn is_default(&self) -> bool {
        self.0 == DEFAULT_ACCOUNT_ID
    }

    /// The id as the wire and the store spell it.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AgentAccountId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// A string that is not an agent account id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidAccountId;

impl fmt::Display for InvalidAccountId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("not an agent account id")
    }
}

impl std::error::Error for InvalidAccountId {}

/// Whether an account is there, as the registry publishes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AccountPresence {
    /// It can be opened on.
    Active,
    /// A removal has started; only the removal's own logout may open on it.
    Removing,
    /// Its row is deleted.
    Gone,
}

/// Whether a process for `purpose` may open on an account that is
/// `presence` and, as far as the registry knows, `signed_in`.
pub fn admissible(presence: AccountPresence, signed_in: bool, purpose: OpeningPurpose) -> bool {
    match presence {
        AccountPresence::Active => match purpose {
            OpeningPurpose::Logout => false,
            OpeningPurpose::Delete | OpeningPurpose::StatusProbe => true,
            OpeningPurpose::Turn
            | OpeningPurpose::Resume
            | OpeningPurpose::Read
            | OpeningPurpose::Delivery
            | OpeningPurpose::App
            | OpeningPurpose::WarmUp => signed_in,
        },
        AccountPresence::Removing => purpose == OpeningPurpose::Logout,
        AccountPresence::Gone => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PURPOSES: [OpeningPurpose; 9] = [
        OpeningPurpose::Turn,
        OpeningPurpose::Resume,
        OpeningPurpose::Read,
        OpeningPurpose::Delivery,
        OpeningPurpose::App,
        OpeningPurpose::WarmUp,
        OpeningPurpose::Delete,
        OpeningPurpose::StatusProbe,
        OpeningPurpose::Logout,
    ];

    fn model_name(purpose: OpeningPurpose) -> &'static str {
        match purpose {
            OpeningPurpose::Turn => "turn",
            OpeningPurpose::Resume => "resume",
            OpeningPurpose::Read => "read",
            OpeningPurpose::Delivery => "delivery",
            OpeningPurpose::App => "app",
            OpeningPurpose::WarmUp => "warmup",
            OpeningPurpose::Delete => "erase",
            OpeningPurpose::StatusProbe => "status",
            OpeningPurpose::Logout => "logout",
        }
    }

    fn model_admissible(presence: &str, signed_in: bool, purpose: &str) -> bool {
        let needs_sign_in = ["turn", "resume", "read", "delivery", "app", "warmup"];
        (presence == "active"
            && purpose != "logout"
            && (!needs_sign_in.contains(&purpose) || signed_in))
            || (presence == "removing" && purpose == "logout")
    }

    #[test]
    fn admissible_is_the_models_rule_for_every_presence_sign_in_and_purpose() {
        let presences = [
            (AccountPresence::Active, "active"),
            (AccountPresence::Removing, "removing"),
            (AccountPresence::Gone, "gone"),
        ];
        for (presence, name) in presences {
            for signed_in in [false, true] {
                for purpose in PURPOSES {
                    assert_eq!(
                        admissible(presence, signed_in, purpose),
                        model_admissible(name, signed_in, model_name(purpose)),
                        "{name} signed_in={signed_in} {}",
                        model_name(purpose)
                    );
                }
            }
        }
    }

    #[test]
    fn the_model_names_every_purpose_the_code_has() {
        let view = include_str!("../../../../docs/state/tla/services/gateway/AgentAccounts.tla");
        for purpose in PURPOSES {
            assert!(
                view.contains(&format!("\"{}\"", model_name(purpose))),
                "{} missing from the account view",
                model_name(purpose)
            );
        }
    }

    #[test]
    fn ids_are_default_or_acct_and_ten_base32_characters() {
        assert!(AgentAccountId::parse("default").unwrap().is_default());
        assert_eq!(
            AgentAccountId::parse("acct_abcde23456").unwrap().as_str(),
            "acct_abcde23456"
        );
        for bad in [
            "",
            "acct_",
            "acct_abcde2345",
            "acct_abcde234567",
            "acct_ABCDE23456",
            "acct_abcde23451",
            "x_abcde23456",
        ] {
            assert_eq!(AgentAccountId::parse(bad), Err(InvalidAccountId), "{bad}");
        }
    }
}
