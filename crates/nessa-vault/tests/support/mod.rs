/// The rest of `Repository` for a stand-in that only changes some answers.
#[macro_export]
macro_rules! passes_on_recovery {
    ($inner:ident) => {
        fn create(
            &self,
            passphrase: &nessa_vault::domain::Passphrase,
            code: Option<&nessa_vault::domain::RecoveryCode>,
            entries: &[(nessa_vault::domain::EntryName, nessa_vault::domain::Secret)],
        ) -> Result<nessa_vault::domain::VaultKey, nessa_vault::domain::Failure> {
            self.$inner.create(passphrase, code, entries)
        }
        fn unlock_with_code(
            &self,
            code: &nessa_vault::domain::RecoveryCode,
        ) -> Result<nessa_vault::domain::VaultKey, nessa_vault::domain::Failure> {
            self.$inner.unlock_with_code(code)
        }
        fn make_code(
            &self,
        ) -> Result<nessa_vault::domain::RecoveryCode, nessa_vault::domain::Failure> {
            self.$inner.make_code()
        }
        fn change_recovery(
            &self,
            key: &nessa_vault::domain::VaultKey,
            change: nessa_vault::domain::RecoveryChange<'_>,
        ) -> nessa_vault::domain::RecoveryPublication {
            self.$inner.change_recovery(key, change)
        }
        fn recovery(
            &self,
        ) -> Result<Option<nessa_vault::domain::RecoveryLock>, nessa_vault::domain::Failure> {
            self.$inner.recovery()
        }
        fn account_locked(
            &self,
            key: &nessa_vault::domain::VaultKey,
            public_key: &nessa_vault::domain::RecoveryPublicKey,
        ) -> Result<bool, nessa_vault::domain::Failure> {
            self.$inner.account_locked(key, public_key)
        }
        fn keeps_device_keys(&self) -> bool {
            self.$inner.keeps_device_keys()
        }
        fn tries(&self) -> Result<nessa_vault::application::Tries, nessa_vault::domain::Failure> {
            self.$inner.tries()
        }
        fn change_tries(
            &self,
            change: nessa_vault::application::TriesChange,
        ) -> Result<nessa_vault::application::Tries, nessa_vault::domain::Failure> {
            self.$inner.change_tries(change)
        }
    };
}
