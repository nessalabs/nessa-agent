use super::{AccountName, Cloud, MadeFrom};
pub use nessa_cloud_box_core::RefusedFor;
use nessa_cloud_box_core::{Event, Found, Life, Phase, Refusal, Why};
use std::fmt;
use workspace_sdk::domain::machines::{MachineError, MachineKey, MachineRef, Proven};
use zeroize::Zeroizing;

/// Maximum character length of a cloud box display name.
pub const MAX_CLOUD_BOX_NAME_CHARS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloudBoxError {
    InvalidName,
    InvalidId,
    InvalidUrl,
    AlreadyExists,
    NotFound,
    NotActive,
    BeingRemoved,
    ActiveWorkInFlight,
    StopUnsettled,
    StillRunning,
    InUse,
    AccountDisconnected,
    OnAnotherAccount,
    OnThisAccount,
    VaultLocked,
    ImageMissing,
    MachineGone,
    AnotherMachine,
    LostItsLabel,
    Machine(MachineError),
    SetupFailed(String),
    RecordUnavailable(String),
    AuditDeliveryFailed {
        operation: Option<Box<CloudBoxError>>,
        audit: String,
    },
}

impl CloudBoxError {
    pub fn changed_nothing(&self) -> bool {
        matches!(
            self,
            Self::InvalidName
                | Self::InvalidId
                | Self::AlreadyExists
                | Self::NotFound
                | Self::InUse
                | Self::AccountDisconnected
                | Self::OnAnotherAccount
                | Self::OnThisAccount
                | Self::VaultLocked
                | Self::Machine(MachineError::InvalidInput | MachineError::NotOffered(_))
        )
    }

    pub fn word(&self) -> &'static str {
        match self {
            Self::InvalidName => "invalid_name",
            Self::InvalidId => "invalid_id",
            Self::InvalidUrl => "invalid_url",
            Self::AlreadyExists => "already_exists",
            Self::NotFound => "not_found",
            Self::NotActive => "not_active",
            Self::BeingRemoved => "being_removed",
            Self::ActiveWorkInFlight => "active_work",
            Self::StopUnsettled => "stop_unsettled",
            Self::StillRunning => "still_running",
            Self::InUse => "in_use",
            Self::AccountDisconnected => "account_disconnected",
            Self::OnAnotherAccount => "on_another_account",
            Self::OnThisAccount => "on_this_account",
            Self::VaultLocked => "vault_locked",
            Self::ImageMissing => "image_missing",
            Self::MachineGone => "machine_gone",
            Self::AnotherMachine => "another_machine",
            Self::LostItsLabel => "lost_its_label",
            Self::Machine(error) => machine_word(error),
            Self::SetupFailed(_) => "setup_failed",
            Self::RecordUnavailable(_) => "record_unavailable",
            Self::AuditDeliveryFailed { .. } => "audit_unavailable",
        }
    }
}

fn machine_word(error: &MachineError) -> &'static str {
    match error {
        MachineError::InvalidInput => "invalid_input",
        MachineError::NotOffered(_) => "not_offered",
        MachineError::KeyRetired => "key_given_up",
        MachineError::Held => "held",
        MachineError::NotRunning => "not_running",
        MachineError::Records => "records",
        MachineError::Missing => "missing",
        MachineError::Unauthorized => "not_signed_in",
        MachineError::Funds => "funds",
        MachineError::EnvironmentUnavailable => "environment_unavailable",
        MachineError::AdmissionRejected(refused) => refused.detail,
        MachineError::ProvisioningUncertain => "uncertain",
        MachineError::Ambiguous => "several",
        MachineError::Timeout => "timeout",
        _ => "cloud_failed",
    }
}

impl fmt::Display for CloudBoxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidName => f.write_str("cloud box name is empty or exceeds bounds"),
            Self::InvalidId => f.write_str("cloud box id is not a valid UUID"),
            Self::InvalidUrl => f.write_str("cloud box endpoint must be a valid wss:// URL"),
            Self::AlreadyExists => f.write_str("cloud box already exists"),
            Self::NotFound => f.write_str("cloud box was not found"),
            Self::NotActive => f.write_str("cloud box is not active"),
            Self::BeingRemoved => f.write_str("cloud box is being removed"),
            Self::ActiveWorkInFlight => {
                f.write_str("cloud box has active conversations or terminals and cannot sleep")
            }
            Self::StopUnsettled => f.write_str("cloud box machine is still starting or stopping"),
            Self::StillRunning => f.write_str("the cloud did not stop the box"),
            Self::InUse => f.write_str("a project's new sessions start on this cloud box"),
            Self::AccountDisconnected => f.write_str("cloud provider account is not connected"),
            Self::OnAnotherAccount => f.write_str("cloud box is on another cloud account"),
            Self::OnThisAccount => {
                f.write_str("cloud box is on the connected account and can be removed there")
            }
            Self::VaultLocked => f.write_str("vault is locked; unlock before managing cloud boxes"),
            Self::ImageMissing => f.write_str("the cloud does not have the box's image"),
            Self::MachineGone => f.write_str("the cloud does not have the box's machine"),
            Self::AnotherMachine => {
                f.write_str("the box's machine is gone and another one carries its key")
            }
            Self::LostItsLabel => f.write_str("the box's machine no longer carries its key"),
            Self::Machine(error) => write!(f, "cloud machine: {error}"),
            Self::SetupFailed(detail) => write!(f, "gateway setup failed: {detail}"),
            Self::RecordUnavailable(detail) => write!(f, "cloud box record error: {detail}"),
            Self::AuditDeliveryFailed { operation, audit } => match operation {
                Some(operation) => write!(f, "{operation}; audit delivery failed: {audit}"),
                None => write!(f, "audit delivery failed: {audit}"),
            },
        }
    }
}

impl std::error::Error for CloudBoxError {}

impl From<Refusal> for CloudBoxError {
    fn from(_: Refusal) -> Self {
        Self::NotActive
    }
}

/// Validated UUID identifying a persistent cloud gateway VM.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CloudBoxId(String);

impl CloudBoxId {
    pub fn parse(raw: impl Into<String>) -> Result<Self, CloudBoxError> {
        let value = raw.into();
        let parsed = uuid::Uuid::parse_str(value.trim()).map_err(|_| CloudBoxError::InvalidId)?;
        Ok(Self(parsed.hyphenated().to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for CloudBoxId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Validated display label for a persistent cloud gateway VM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudBoxName(String);

impl CloudBoxName {
    pub fn new(raw: impl Into<String>) -> Result<Self, CloudBoxError> {
        let trimmed = raw.into().trim().to_owned();
        if trimmed.is_empty()
            || trimmed.chars().count() > MAX_CLOUD_BOX_NAME_CHARS
            || trimmed.chars().any(char::is_control)
        {
            return Err(CloudBoxError::InvalidName);
        }
        Ok(Self(trimmed))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for CloudBoxName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Validated WebSocket endpoint URL for a cloud box gateway (`wss://` for
/// remote hosts, or numeric loopback `ws://127.0.0.1` / `ws://[::1]` for tests).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudBoxUrl(String);

impl CloudBoxUrl {
    pub fn new(raw: impl Into<String>) -> Result<Self, CloudBoxError> {
        let trimmed = raw.into().trim().to_owned();
        let parsed = url::Url::parse(&trimmed).map_err(|_| CloudBoxError::InvalidUrl)?;
        if !parsed.username().is_empty() || parsed.password().is_some() {
            return Err(CloudBoxError::InvalidUrl);
        }
        match parsed.scheme() {
            "wss" => {
                if parsed.host_str().is_none() {
                    return Err(CloudBoxError::InvalidUrl);
                }
                Ok(Self(parsed.to_string()))
            }
            "ws" => match parsed.host_str() {
                Some("127.0.0.1" | "[::1]" | "::1") => Ok(Self(parsed.to_string())),
                _ => Err(CloudBoxError::InvalidUrl),
            },
            _ => Err(CloudBoxError::InvalidUrl),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for CloudBoxUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudBoxState {
    Asking,
    SettingUp,
    Running,
    Stopping,
    Sleeping,
    Refused,
    Removing,
    Failed,
    Removed,
}

impl CloudBoxState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Asking => "asking",
            Self::SettingUp => "setting_up",
            Self::Running => "running",
            Self::Stopping => "stopping",
            Self::Sleeping => "sleeping",
            Self::Refused => "refused",
            Self::Removing => "removing",
            Self::Failed => "failed",
            Self::Removed => "removed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Power {
    MayRun,
    Stopping,
    Rests,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoxMachine {
    pub id: String,
    pub proven: Proven,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MadeFor {
    Person,
    Thread,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudBoxRecord {
    pub box_id: CloudBoxId,
    pub name: CloudBoxName,
    pub cloud: Cloud,
    pub account: AccountName,
    pub made_from: MadeFrom,
    pub made_for: MadeFor,
    pub life: Life<BoxMachine>,
    pub url: Option<CloudBoxUrl>,
    pub power: Power,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
}

impl CloudBoxRecord {
    pub fn key(&self) -> Result<MachineKey, CloudBoxError> {
        MachineKey::new(format!("box-{}-{}", self.box_id, self.life.attempt()))
            .map_err(CloudBoxError::Machine)
    }

    pub fn machine(&self) -> Result<MachineRef, CloudBoxError> {
        let named = MachineRef::new(self.key()?);
        Ok(match self.life.machine() {
            Some(machine) => named.with_id(&machine.id),
            None => named,
        })
    }

    pub fn owned(&self) -> Result<(&BoxMachine, MachineRef), CloudBoxError> {
        let machine = self.life.machine().ok_or(CloudBoxError::NotActive)?;
        Ok((machine, MachineRef::new(self.key()?).with_id(&machine.id)))
    }

    pub fn state(&self) -> CloudBoxState {
        match (self.life.phase(), self.power) {
            (Phase::Asking, _) => CloudBoxState::Asking,
            (Phase::SettingUp(_), _) => CloudBoxState::SettingUp,
            (Phase::Ready(_), Power::MayRun) => CloudBoxState::Running,
            (Phase::Ready(_), Power::Stopping) => CloudBoxState::Stopping,
            (Phase::Ready(_), Power::Rests) => CloudBoxState::Sleeping,
            (Phase::Refused(..), _) => CloudBoxState::Refused,
            (Phase::Removing { .. }, _) => CloudBoxState::Removing,
            (Phase::Failed, _) => CloudBoxState::Failed,
            (Phase::Removed, _) => CloudBoxState::Removed,
        }
    }

    pub fn listed(&self) -> bool {
        !matches!(self.life.phase(), Phase::Removed)
    }

    pub fn stays(&self) -> bool {
        !matches!(
            self.life.phase(),
            Phase::Removed
                | Phase::Removing {
                    why: Why::PersonAsked,
                    ..
                }
        )
    }

    pub fn may_have_a_machine(&self) -> bool {
        !matches!(self.life.phase(), Phase::Failed | Phase::Removed)
    }

    pub fn refused_for(&self) -> Option<RefusedFor> {
        match self.life.phase() {
            Phase::Refused(_, why) => Some(*why),
            _ => None,
        }
    }

    pub fn refused(&self, why: RefusedFor) -> Result<Self, CloudBoxError> {
        Ok(Self {
            life: self.life.after(Event::Woke(Found::Refused(why)))?,
            power: match why {
                RefusedFor::Gone => Power::Rests,
                RefusedFor::NotAsAgreed | RefusedFor::AnotherMachine | RefusedFor::LostItsLabel => {
                    Power::MayRun
                }
            },
            ..self.clone()
        })
    }

    pub fn seen_again(&self, power: Power) -> Result<Self, CloudBoxError> {
        let set_up = self.url.is_some();
        Ok(Self {
            life: match self.refused_for() {
                Some(RefusedFor::NotAsAgreed) => self.life.clone(),
                _ => self.life.after(Event::SeenAgain { set_up })?,
            },
            power,
            ..self.clone()
        })
    }

    pub fn ready_at(&self, url: CloudBoxUrl) -> Result<Self, CloudBoxError> {
        let machine = self.life.machine().ok_or(CloudBoxError::NotActive)?;
        let woke = Event::Woke(Found::Machine(machine.clone()));
        Ok(Self {
            life: self.life.after(woke)?,
            url: Some(url),
            power: Power::MayRun,
            ..self.clone()
        })
    }
}

/// Where the gateway inside a cloud box can be reached, as the VM's own
/// `nessa-server` reports it on create or wake. The gateway's identity is not
/// part of it: a client learns that from the gateway's own handshake.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudBoxEndpoint {
    pub url: CloudBoxUrl,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudBoxSummary {
    pub box_id: CloudBoxId,
    pub name: CloudBoxName,
    pub cloud: Cloud,
    pub made_for: MadeFor,
    pub machine: Option<String>,
    pub url: Option<CloudBoxUrl>,
    pub state: CloudBoxState,
    pub may_run: bool,
    pub refused_for: Option<RefusedFor>,
    pub extra_machines: Vec<String>,
    pub lost_its_label: bool,
    pub on_another_account: bool,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherMachine {
    pub cloud: Cloud,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudBoxList {
    pub boxes: Vec<CloudBoxSummary>,
    pub others: Vec<OtherMachine>,
    pub unread: Vec<Cloud>,
}

#[derive(Debug)]
pub struct CloudBoxEnrollment {
    pub summary: CloudBoxSummary,
    pub url: CloudBoxUrl,
    pub credential: Zeroizing<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_name_id_and_url_boundaries() {
        assert!(CloudBoxName::new("  Cloud Box  ").is_ok());
        assert_eq!(CloudBoxName::new("   "), Err(CloudBoxError::InvalidName));
        assert_eq!(
            CloudBoxName::new("a".repeat(MAX_CLOUD_BOX_NAME_CHARS + 1)),
            Err(CloudBoxError::InvalidName)
        );
        assert_eq!(
            CloudBoxName::new("bad\nname"),
            Err(CloudBoxError::InvalidName)
        );

        assert!(CloudBoxId::parse("11111111-2222-3333-4444-555555555555").is_ok());
        assert_eq!(
            CloudBoxId::parse("not-a-uuid"),
            Err(CloudBoxError::InvalidId)
        );

        assert!(CloudBoxUrl::new("wss://box.example.com").is_ok());
        assert!(CloudBoxUrl::new("ws://127.0.0.1:18789").is_ok());
        assert!(CloudBoxUrl::new("ws://[::1]:18789").is_ok());
        assert_eq!(
            CloudBoxUrl::new("ws://remote.example.com:18789"),
            Err(CloudBoxError::InvalidUrl)
        );
        assert_eq!(
            CloudBoxUrl::new("wss://user:pass@box.example.com"),
            Err(CloudBoxError::InvalidUrl)
        );
    }
}
