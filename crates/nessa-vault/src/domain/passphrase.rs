use super::Failure;
use crate::contract;
use nessa_vault_core::protection::{judge, Lengths, Protection};
use zeroize::Zeroizing;

const COMMON_PASSPHRASES: &str = include_str!("../../data/common-passphrases.txt");
const LENGTHS: Lengths = Lengths {
    with_computer_key: contract::MINIMUM_CHARACTERS,
    alone: contract::MINIMUM_ALONE_CHARACTERS,
};

/// Bounded input. Whether it may become a password is `protection`, so a vault
/// opens with whatever it was locked with.
pub struct Passphrase(Zeroizing<String>);
impl Passphrase {
    /// Apply the Unicode character and byte bounds, erasing rejected input.
    pub fn new(value: String) -> Result<Self, Failure> {
        let value = Zeroizing::new(value);
        if value.len() > contract::MAXIMUM_PASSPHRASE_BYTES
            || value.chars().count() < contract::MINIMUM_CHARACTERS
            || value.chars().all(char::is_whitespace)
        {
            return Err(Failure::PassphrasePolicy);
        }
        Ok(Self(value))
    }
    /// What a vault locked with this password needs beside it. Obvious and too
    /// short ones are refused; this is not an entropy guarantee.
    pub(crate) fn protection(&self) -> Result<Protection, Failure> {
        judge(&self.0, LENGTHS, COMMON_PASSPHRASES).map_err(|_| Failure::PassphrasePolicy)
    }
    /// Long enough to open a vault without this computer's key.
    pub fn is_long(&self) -> bool {
        LENGTHS.protection(self.0.trim().chars().count()) == Ok(Protection::Alone)
    }
    pub(crate) fn bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }
}
