use crate::shapes::{
    Agent37ErrorCode, AgentAccountErrorCode, AgentRuntimeCommandErrorCode, AwayKeyErrorCode,
    AwsSetupErrorCode, BoatErrorCode, BudgetErrorCode, CloudBoxErrorCode, CloudErrorCode,
    ComputeErrorCode, HandoverErrorCode, MachineFolderErrorCode, ModelAccountErrorCode,
    PairingErrorCode, PeerErrorCode, PhoneAlertErrorCode, RemoteErrorCode, SecretErrorCode,
    SessionCopyErrorCode, SessionPlaceErrorCode, SimulatorErrorCode, VaultErrorCode,
};
use nessa_product_values::ErrorCode;

impl AgentRuntimeCommandErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RequestReused => "request_reused",
            Self::AgentExecutableInvalid => "agent_executable_invalid",
            Self::RateLimited => "rate_limited",
            Self::AgentRuntimeManaged => "agent_runtime_managed",
            Self::AgentRuntimeStorageFailed => "agent_runtime_storage_failed",
            Self::AgentRuntimeAuditFailed => "agent_runtime_audit_failed",
            Self::NotSupported => "not_supported",
            Self::Busy => "busy",
            Self::NotACatalogAgent => "not_a_catalog_agent",
            Self::LaunchChanged => "launch_changed",
            Self::GatewayCannotRestart => "gateway_cannot_restart",
        }
    }
}
impl ErrorCode for AgentRuntimeCommandErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl AgentAccountErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unavailable => "unavailable",
            Self::AccountNotFound => "account_not_found",
            Self::AccountNotActive => "account_not_active",
            Self::AccountLimitReached => "account_limit_reached",
            Self::LabelTaken => "label_taken",
            Self::AgentNotInstalled => "agent_not_installed",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignsInWithItsProvider => "agent_signs_in_with_its_provider",
        }
    }
}
impl ErrorCode for AgentAccountErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl SessionCopyErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CopyAtWork => "copy_at_work",
            Self::CopyNotNow => "copy_not_now",
            Self::CopyUnfit => "copy_unfit",
            Self::Unavailable => "unavailable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl ErrorCode for SessionCopyErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl SessionPlaceErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::Unavailable => "unavailable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl ErrorCode for SessionPlaceErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl HandoverErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::Unavailable => "unavailable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl ErrorCode for HandoverErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl AwayKeyErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AwayKeyNotTaken => "away_key_not_taken",
            Self::Unavailable => "unavailable",
            Self::AuditUnavailable => "audit_unavailable",
            Self::VaultLocked => "vault_locked",
        }
    }
}
impl ErrorCode for AwayKeyErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl PairingErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotSupported => "not_supported",
            Self::PairingNotFound => "pairing_not_found",
            Self::PairingSlotOccupied => "pairing_slot_occupied",
            Self::PairingLimitReached => "pairing_limit_reached",
            Self::PairingConflict => "pairing_conflict",
            Self::PairingIneligible => "pairing_ineligible",
            Self::Busy => "busy",
            Self::Unavailable => "unavailable",
            Self::PairingAddressInUse => "pairing_address_in_use",
            Self::AuditUnavailable => "audit_unavailable",
            Self::PairingLinkingOff => "pairing_linking_off",
            Self::PairingTunnelIncomplete => "pairing_tunnel_incomplete",
        }
    }
}
impl ErrorCode for PairingErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl PeerErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotSupported => "not_supported",
            Self::PeerNotFound => "peer_not_found",
            Self::PeerExists => "peer_exists",
            Self::PeerLimitReached => "peer_limit_reached",
            Self::Busy => "busy",
            Self::PeerUnreachable => "peer_unreachable",
            Self::PeerInvitationRefused => "peer_invitation_refused",
            Self::PeerWrongInvitation => "peer_wrong_invitation",
            Self::PeerOwnGateway => "peer_own_gateway",
            Self::Unavailable => "unavailable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl ErrorCode for PeerErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl SecretErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SecretNameTaken => "secret_name_taken",
            Self::SecretNotFound => "secret_not_found",
            Self::SecretLimitReached => "secret_limit_reached",
            Self::VaultLocked => "vault_locked",
            Self::AuditUnavailable => "audit_unavailable",
            Self::Unavailable => "unavailable",
        }
    }
}
impl ErrorCode for SecretErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl VaultErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unavailable => "unavailable",
            Self::VaultLocked => "vault_locked",
            Self::VaultPassphrasePolicy => "vault_passphrase_policy",
            Self::VaultWrongPassphrase => "vault_wrong_passphrase",
            Self::Busy => "busy",
            Self::VaultCooldown => "vault_cooldown",
            Self::VaultConnectionClosed => "vault_connection_closed",
            Self::VaultHeldElsewhere => "vault_held_elsewhere",
            Self::VaultAlreadyConfigured => "vault_already_configured",
            Self::VaultLimitReached => "vault_limit_reached",
            Self::AuditUnavailable => "audit_unavailable",
            Self::VaultUnchanged => "vault_unchanged",
            Self::VaultUnchangedUnrecorded => "vault_unchanged_unrecorded",
            Self::VaultChangeUnconfirmed => "vault_change_unconfirmed",
            Self::VaultChangeUnconfirmedUnrecorded => "vault_change_unconfirmed_unrecorded",
            Self::VaultChangedUnrecorded => "vault_changed_unrecorded",
            Self::VaultDeviceKeyMissing => "vault_device_key_missing",
            Self::VaultDeviceKeyUnavailable => "vault_device_key_unavailable",
            Self::VaultRecoveryCodeNeeded => "vault_recovery_code_needed",
            Self::VaultRecoveryCodeInvalid => "vault_recovery_code_invalid",
            Self::VaultWrongRecoveryCode => "vault_wrong_recovery_code",
            Self::VaultRecoveryCodeNotConfirmed => "vault_recovery_code_not_confirmed",
            Self::VaultPasswordChangeNeeded => "vault_password_change_needed",
        }
    }
}
impl ErrorCode for VaultErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl BoatErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::InvalidRequest => "invalid_request",
            Self::Unavailable => "unavailable",
            Self::BoatResourceMissing => "boat_resource_missing",
            Self::BoatUnreachable => "boat_unreachable",
            Self::BoatEnvironmentBlocksCredentials => "boat_environment_blocks_credentials",
            Self::BoatSignInUnavailable => "boat_sign_in_unavailable",
        }
    }
}
impl ErrorCode for BoatErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl Agent37ErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::Agent37NotConnected => "agent37_not_connected",
            Self::InvalidRequest => "invalid_request",
            Self::Unavailable => "unavailable",
            Self::Agent37ResourceMissing => "agent37_resource_missing",
            Self::Agent37Unreachable => "agent37_unreachable",
            Self::Agent37Unavailable => "agent37_unavailable",
        }
    }
}
impl ErrorCode for Agent37ErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl CloudErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::BoxProviderNotConnected => "box_provider_not_connected",
            Self::InvalidRequest => "invalid_request",
            Self::Unavailable => "unavailable",
        }
    }
}
impl ErrorCode for CloudErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl MachineFolderErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PathNotFound => "path_not_found",
            Self::NotAFolder => "not_a_folder",
            Self::FolderDenied => "folder_denied",
            Self::FolderExists => "folder_exists",
            Self::FolderNameRefused => "folder_name_refused",
        }
    }
}
impl ErrorCode for MachineFolderErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl AwsSetupErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::NotSupported => "not_supported",
            Self::AwsSetupNotOpen => "aws_setup_not_open",
            Self::AwsSetupMovedOn => "aws_setup_moved_on",
            Self::AwsProfileUnknown => "aws_profile_unknown",
            Self::AwsRegionNeeded => "aws_region_needed",
            Self::AwsSignedOut => "aws_signed_out",
            Self::AwsDenied => "aws_denied",
            Self::AwsUnavailable => "aws_unavailable",
            Self::AwsStackStuck => "aws_stack_stuck",
            Self::AwsRegionUnknown => "aws_region_unknown",
            Self::AwsNoBrowserSignIn => "aws_no_browser_sign_in",
            Self::AwsSignInNotOpen => "aws_sign_in_not_open",
            Self::AwsSignInMovedOn => "aws_sign_in_moved_on",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl ErrorCode for AwsSetupErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl CloudBoxErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::VaultLocked => "vault_locked",
            Self::BoxProviderNotConnected => "box_provider_not_connected",
            Self::BoxNotFound => "box_not_found",
            Self::BoxExists => "box_exists",
            Self::BoxNotActive => "box_not_active",
            Self::BoxActiveWork => "box_active_work",
            Self::BoxInUse => "box_in_use",
            Self::BoxStopping => "box_stopping",
            Self::BoxStillRunning => "box_still_running",
            Self::BoxBeingRemoved => "box_being_removed",
            Self::BoxOnAnotherAccount => "box_on_another_account",
            Self::BoxOnThisAccount => "box_on_this_account",
            Self::BoxNotOffered => "box_not_offered",
            Self::BoxNotRunning => "box_not_running",
            Self::BoxHeld => "box_held",
            Self::BoxSignInRefused => "box_sign_in_refused",
            Self::BoxNoFunds => "box_no_funds",
            Self::BoxAccountNotReady => "box_account_not_ready",
            Self::BoxNoClearAnswer => "box_no_clear_answer",
            Self::BoxSeveralMachines => "box_several_machines",
            Self::BoxStillBeingSetUp => "box_still_being_set_up",
            Self::BoxAdmissionRefused => "box_admission_refused",
            Self::BoxMachineGone => "box_machine_gone",
            Self::BoxAnotherMachine => "box_another_machine",
            Self::BoxLostItsLabel => "box_lost_its_label",
            Self::BoxImageMissing => "box_image_missing",
            Self::BoxNoRelease => "box_no_release",
            Self::BoxBootstrapFailed => "box_bootstrap_failed",
            Self::Unavailable => "unavailable",
        }
    }
}
impl ErrorCode for CloudBoxErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl RemoteErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::WrongGateway => "wrong_gateway",
            Self::RemoteExists => "remote_exists",
            Self::RemoteNotFound => "remote_not_found",
            Self::RemoteLimitReached => "remote_limit_reached",
            Self::RemoteNoPort => "remote_no_port",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl ErrorCode for RemoteErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl BudgetErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::RevisionMoved => "revision_moved",
            Self::BudgetSubjectNotFound => "budget_subject_not_found",
            Self::BudgetLimitReached => "budget_limit_reached",
            Self::Unavailable => "unavailable",
            Self::UsageWindowTooLong => "usage_window_too_long",
        }
    }
}
impl ErrorCode for BudgetErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ModelAccountErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::RevisionMoved => "revision_moved",
            Self::GroupNotFound => "group_not_found",
            Self::ModelKeyRejected => "model_key_rejected",
            Self::ModelProviderUnanswered => "model_provider_unanswered",
            Self::Unavailable => "unavailable",
        }
    }
}
impl ErrorCode for ModelAccountErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl SimulatorErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SimulatorsNotReady => "simulators_not_ready",
            Self::SimulatorNotFound => "simulator_not_found",
            Self::SimulatorOff => "simulator_off",
            Self::SimulatorStopped => "simulator_stopped",
            Self::SimulatorElementGone => "simulator_element_gone",
            Self::SimulatorFailed => "simulator_failed",
        }
    }
}
impl ErrorCode for SimulatorErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ComputeErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ComputeNotConfigured => "compute_not_configured",
            Self::ComputeNotConnected => "compute_not_connected",
            Self::ComputeAlreadyConnected => "compute_already_connected",
            Self::ComputeInUse => "compute_in_use",
            Self::ComputeKeyRefused => "compute_key_refused",
            Self::ComputeAccountRefused => "compute_account_refused",
            Self::ComputeQuota => "compute_quota",
            Self::ComputeNoRoom => "compute_no_room",
            Self::ComputeShapeNotOffered => "compute_shape_not_offered",
            Self::ComputeOutOfBounds => "compute_out_of_bounds",
            Self::ComputeGroupDiffers => "compute_group_differs",
            Self::ComputeJobDiffers => "compute_job_differs",
            Self::ComputeRejected => "compute_rejected",
            Self::ComputeNotFound => "compute_not_found",
            Self::ComputeUnavailable => "compute_unavailable",
            Self::ComputeUncertain => "compute_uncertain",
            Self::ComputeLeftRunning => "compute_left_running",
            Self::ComputeUnrecorded => "compute_unrecorded",
            Self::ComputeStorageUnavailable => "compute_storage_unavailable",
            Self::VaultLocked => "vault_locked",
        }
    }
}
impl ErrorCode for ComputeErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl PhoneAlertErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DeviceNotPaired => "device_not_paired",
            Self::Unavailable => "unavailable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl ErrorCode for PhoneAlertErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
