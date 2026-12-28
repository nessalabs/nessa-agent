use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fmt};

const TOKEN_LENGTHS: std::ops::RangeInclusive<usize> = 64..=512;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlertKind {
    NeedsYou,
    Finished,
    Failed,
    Handoff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PushService {
    Development,
    Production,
}

#[derive(Clone, PartialEq, Eq)]
pub struct DeviceToken(String);

impl DeviceToken {
    pub fn new(digits: &str) -> Option<Self> {
        let is_hexadecimal = digits.bytes().all(|digit| digit.is_ascii_hexdigit());
        let is_whole = digits.len().is_multiple_of(2) && TOKEN_LENGTHS.contains(&digits.len());
        (is_hexadecimal && is_whole).then(|| Self(digits.to_ascii_lowercase()))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }

    pub fn fingerprint(&self) -> String {
        let digest = Sha256::digest(self.0.as_bytes());
        digest[..8]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }
}

impl fmt::Debug for DeviceToken {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "DeviceToken({})", self.fingerprint())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WantedAlerts {
    pub token: DeviceToken,
    pub service: PushService,
    pub kinds: BTreeSet<AlertKind>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertsRefused {
    NotKept,
    NotConfirmed,
    NotRecorded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Forgotten {
    Asked,
    CredentialRevoked,
    Unpaired,
}

pub struct AlertChange<'a> {
    pub credential: &'a str,
    pub request: &'a str,
    pub by: &'a str,
}

pub trait PhoneAlerts: Send + Sync {
    fn set(&self, change: AlertChange<'_>, wanted: WantedAlerts) -> Result<(), AlertsRefused>;

    fn forget(&self, change: AlertChange<'_>, cause: Forgotten) -> Result<(), AlertsRefused>;

    fn forget_gone(
        &self,
        change: AlertChange<'_>,
        token: &DeviceToken,
    ) -> Result<(), AlertsRefused>;

    fn kept(&self) -> Result<Vec<(String, WantedAlerts)>, AlertsRefused>;
}
