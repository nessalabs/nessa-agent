pub(crate) mod biometrics;
pub(crate) mod contract;
use serde::Deserialize;

pub(crate) const MAY_NOT_MANAGE: &str = "vault_forbidden";

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Operation {
    Status,
    Setup,
    Unlock,
    Lock,
    ChangePassphrase,
    MakeRecoveryCode,
    ConfirmRecoveryCode,
    UnlockWithRecoveryCode,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    pub operation: Operation,
    pub passphrase: Option<zeroize::Zeroizing<String>>,
    pub code: Option<zeroize::Zeroizing<String>>,
    #[serde(default)]
    pub remember: bool,
}
impl Command {
    pub fn operation(&self) -> &'static str {
        match self.operation {
            Operation::Status => "status",
            Operation::Setup => "setup",
            Operation::Unlock => "unlock",
            Operation::Lock => "lock",
            Operation::ChangePassphrase => "changePassphrase",
            Operation::MakeRecoveryCode => "makeRecoveryCode",
            Operation::ConfirmRecoveryCode => "confirmRecoveryCode",
            Operation::UnlockWithRecoveryCode => "unlockWithRecoveryCode",
        }
    }
    pub fn unconfirmed_failure(&self) -> Failure {
        match self.operation {
            Operation::ChangePassphrase => Failure::VaultChangeUnconfirmed,
            Operation::ConfirmRecoveryCode => Failure::VaultRecoveryCodeNotConfirmed,
            _ => Failure::VaultUnavailable,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Failure {
    VaultUnavailable,
    VaultBusy,
    VaultChangeUnconfirmed,
    VaultRecoveryCodeNotConfirmed,
    Forbidden,
}
pub trait VaultConnection: Send + Sync {
    fn next_request(&self) -> u64;
    fn command(&self, request: Command, request_id: u64) -> Result<serde_json::Value, Failure>;
    fn interrupt(&self, request_id: u64);
    fn close(&self);
}

mod execute;
pub use execute::execute;
