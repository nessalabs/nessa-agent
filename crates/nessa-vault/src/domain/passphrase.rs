use super::Failure;
use crate::contract;
use nessa_vault_core::protection::{judge, Lengths, Protection};
use zeroize::Zeroizing;

const COMMON_PASSPHRASES: &str = include_str!("../../data/common-passphrases.txt");
const LENGTHS: Lengths = Lengths {
    with_computer_key: contract::MINIMUM_CHARACTERS,
    alone: contract::MINIMUM_ALONE_CHARACTERS,
};

pub struct Passphrase(Zeroizing<String>);
impl Passphrase {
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
    pub(crate) fn protection(&self) -> Result<Protection, Failure> {
        judge(&self.0, LENGTHS, COMMON_PASSPHRASES).map_err(|_| Failure::PassphrasePolicy)
    }
    pub fn is_long(&self) -> bool {
        LENGTHS.protection(self.0.trim().chars().count()) == Ok(Protection::Alone)
    }
    pub(crate) fn bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }
}
