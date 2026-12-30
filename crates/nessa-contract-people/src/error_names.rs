use crate::shapes::{
    ConnectorErrorCode, CredentialErrorCode, DeviceGrantErrorCode, DirectoryErrorCode,
    EnterpriseAdminErrorCode, EnterpriseErrorCode, EnterpriseJoinErrorCode,
    EnterpriseLeaveErrorCode, FolderGrantErrorCode, GroupErrorCode, GuestDialErrorCode,
    GuestErrorCode, LinkedFolderErrorCode, OrganizationErrorCode, OrganizationLinkErrorCode,
    OrganizationPolicyErrorCode, PersonErrorCode, ProfileErrorCode, ShareErrorCode,
    VisitorStatementErrorCode,
};
use nessa_product_values::ErrorCode;

impl EnterpriseErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotSupported => "not_supported",
            Self::Unavailable => "unavailable",
        }
    }
}
impl ErrorCode for EnterpriseErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl EnterpriseLeaveErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EnterpriseOfOne => "enterprise_of_one",
            Self::EnterpriseRefused => "enterprise_refused",
            Self::EnterprisePublicationTooLarge => "enterprise_publication_too_large",
        }
    }
}
impl ErrorCode for EnterpriseLeaveErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl OrganizationPolicyErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::RevisionMoved => "revision_moved",
            Self::Unavailable => "unavailable",
            Self::OrganizationPolicyLimitReached => "organization_policy_limit_reached",
        }
    }
}
impl ErrorCode for OrganizationPolicyErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl EnterpriseJoinErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InviteTokenInvalid => "invite_token_invalid",
            Self::EnterpriseRefused => "enterprise_refused",
        }
    }
}
impl ErrorCode for EnterpriseJoinErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl EnterpriseAdminErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EnterpriseRefused => "enterprise_refused",
            Self::EnterpriseSignInRequired => "enterprise_sign_in_required",
            Self::RevisionMoved => "revision_moved",
        }
    }
}
impl ErrorCode for EnterpriseAdminErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ShareErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::ShareNotFound => "share_not_found",
            Self::ShareSubjectNotFound => "share_subject_not_found",
            Self::RevisionMoved => "revision_moved",
            Self::ShareLimitReached => "share_limit_reached",
            Self::Unavailable => "unavailable",
        }
    }
}
impl ErrorCode for ShareErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl GroupErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::RevisionMoved => "revision_moved",
            Self::GroupNotFound => "group_not_found",
            Self::GroupParentNotFound => "group_parent_not_found",
            Self::GroupRootFixed => "group_root_fixed",
            Self::GroupCycle => "group_cycle",
            Self::GroupTooDeep => "group_too_deep",
            Self::GroupHasChildren => "group_has_children",
            Self::GroupOwnsResources => "group_owns_resources",
            Self::GroupHasShares => "group_has_shares",
            Self::GroupMemberNotFound => "group_member_not_found",
            Self::GroupMemberExists => "group_member_exists",
            Self::GroupNotMember => "group_not_member",
            Self::GroupLimitReached => "group_limit_reached",
            Self::Unavailable => "unavailable",
        }
    }
}
impl ErrorCode for GroupErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl PersonErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::RevisionMoved => "revision_moved",
            Self::PersonNotFound => "person_not_found",
            Self::PersonLimitReached => "person_limit_reached",
            Self::Unavailable => "unavailable",
            Self::MembershipManagedByProvider => "membership_managed_by_provider",
            Self::InviteNotFound => "invite_not_found",
            Self::PersonStandingConflict => "person_standing_conflict",
            Self::PersonLastAdmin => "person_last_admin",
        }
    }
}
impl ErrorCode for PersonErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl CredentialErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AuditUnavailable => "audit_unavailable",
            Self::BrowserLoginCodesFull => "browser_login_codes_full",
            Self::CredentialCapacity => "credential_capacity",
            Self::CredentialConflict => "credential_conflict",
            Self::CredentialNotFound => "credential_not_found",
            Self::CredentialStoreUnavailable => "credential_store_unavailable",
            Self::DisplayNameRequired => "display_name_required",
        }
    }
}
impl ErrorCode for CredentialErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl OrganizationErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::NotAMember => "not_a_member",
            Self::GatewayProofInvalid => "gateway_proof_invalid",
            Self::NoOffer => "no_offer",
            Self::NotRegistered => "not_registered",
            Self::SubjectNotFound => "subject_not_found",
            Self::OfferNotFound => "offer_not_found",
            Self::OfferLimitReached => "offer_limit_reached",
            Self::Unavailable => "unavailable",
        }
    }
}
impl ErrorCode for OrganizationErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl OrganizationLinkErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::OrganizationMismatch => "organization_mismatch",
            Self::PersonMismatch => "person_mismatch",
            Self::Unavailable => "unavailable",
            Self::StatementMalformed => "statement_malformed",
            Self::StatementBadSignature => "statement_bad_signature",
            Self::StatementWrongKind => "statement_wrong_kind",
            Self::StatementUnknownSigner => "statement_unknown_signer",
            Self::StatementOtherOrganization => "statement_other_organization",
            Self::StatementOtherGateway => "statement_other_gateway",
            Self::StatementOtherKey => "statement_other_key",
            Self::StatementNotYetValid => "statement_not_yet_valid",
            Self::StatementExpired => "statement_expired",
            Self::StatementTooLong => "statement_too_long",
            Self::StatementOlder => "statement_older",
            Self::RevisionMoved => "revision_moved",
        }
    }
}
impl ErrorCode for OrganizationLinkErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl GuestDialErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::OrganizationNotLinked => "organization_not_linked",
            Self::GuestLimitReached => "guest_limit_reached",
            Self::Unavailable => "unavailable",
            Self::StatementMalformed => "statement_malformed",
            Self::StatementBadSignature => "statement_bad_signature",
            Self::StatementWrongKind => "statement_wrong_kind",
            Self::StatementUnknownSigner => "statement_unknown_signer",
            Self::StatementOtherOrganization => "statement_other_organization",
            Self::StatementOtherGateway => "statement_other_gateway",
            Self::StatementOtherKey => "statement_other_key",
            Self::StatementNotYetValid => "statement_not_yet_valid",
            Self::StatementExpired => "statement_expired",
            Self::StatementTooLong => "statement_too_long",
        }
    }
}
impl ErrorCode for GuestDialErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl GuestErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::NotAGuest => "not_a_guest",
            Self::GuestEnded => "guest_ended",
            Self::StatementMalformed => "statement_malformed",
            Self::StatementBadSignature => "statement_bad_signature",
            Self::StatementWrongKind => "statement_wrong_kind",
            Self::StatementUnknownSigner => "statement_unknown_signer",
            Self::StatementOtherOrganization => "statement_other_organization",
            Self::StatementOtherGateway => "statement_other_gateway",
            Self::StatementOtherKey => "statement_other_key",
            Self::StatementNotYetValid => "statement_not_yet_valid",
            Self::StatementExpired => "statement_expired",
            Self::StatementTooLong => "statement_too_long",
            Self::StatementOlder => "statement_older",
        }
    }
}
impl ErrorCode for GuestErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ConnectorErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::RevisionMoved => "revision_moved",
            Self::ConnectorNotFound => "connector_not_found",
            Self::ConnectorOwnerNotFound => "connector_owner_not_found",
            Self::ConnectorInUse => "connector_in_use",
            Self::ConnectorUrlInvalid => "connector_url_invalid",
            Self::ConnectorRegistrationUnsupported => "connector_registration_unsupported",
            Self::ConnectorDiscoveryFailed => "connector_discovery_failed",
            Self::ConnectorLimitReached => "connector_limit_reached",
            Self::Unavailable => "unavailable",
            Self::NotAllowed => "not_allowed",
            Self::GithubAppNotRegistered => "github_app_not_registered",
            Self::GithubAppUnavailable => "github_app_unavailable",
            Self::GithubInstallationUnknown => "github_installation_unknown",
        }
    }
}
impl ErrorCode for ConnectorErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ProfileErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::RevisionMoved => "revision_moved",
            Self::ProfileNotFound => "profile_not_found",
            Self::ProfileOwnerNotFound => "profile_owner_not_found",
            Self::ProfileAgentUnsupported => "profile_agent_unsupported",
            Self::ProfileModelUnknown => "profile_model_unknown",
            Self::ConnectorNotFound => "connector_not_found",
            Self::ConnectorNotAttachable => "connector_not_attachable",
            Self::ProfileInUse => "profile_in_use",
            Self::ProfileLimitReached => "profile_limit_reached",
            Self::Unavailable => "unavailable",
            Self::NotAllowed => "not_allowed",
        }
    }
}
impl ErrorCode for ProfileErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl DirectoryErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::NotSupported => "not_supported",
            Self::Unavailable => "unavailable",
            Self::DirectoryViewTooOld => "directory_view_too_old",
            Self::PageExpired => "page_expired",
        }
    }
}
impl ErrorCode for DirectoryErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl VisitorStatementErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotActiveMember => "not_active_member",
            Self::NotAPerson => "not_a_person",
            Self::SharingInOff => "sharing_in_off",
            Self::TargetHasNoOrigin => "target_has_no_origin",
            Self::TargetNotJoined => "target_not_joined",
            Self::ViewTooOld => "view_too_old",
        }
    }
}
impl ErrorCode for VisitorStatementErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl DeviceGrantErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionDeleted => "session_deleted",
            Self::SessionNotFound => "session_not_found",
            Self::Unavailable => "unavailable",
            Self::NotSupported => "not_supported",
            Self::RevisionMoved => "revision_moved",
            Self::DeviceNotPaired => "device_not_paired",
        }
    }
}
impl ErrorCode for DeviceGrantErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl LinkedFolderErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FolderAskGone => "folder_ask_gone",
            Self::TooManyFolders => "too_many_folders",
            Self::NotAFolder => "not_a_folder",
            Self::PathNotFound => "path_not_found",
            Self::FolderNotSupported => "folder_not_supported",
            Self::Unavailable => "unavailable",
        }
    }
}
impl ErrorCode for LinkedFolderErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl FolderGrantErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unavailable => "unavailable",
            Self::NotAFolder => "not_a_folder",
            Self::PathNotFound => "path_not_found",
            Self::RequestReused => "request_reused",
            Self::DeviceNotPaired => "device_not_paired",
            Self::FolderNotSupported => "folder_not_supported",
        }
    }
}
impl ErrorCode for FolderGrantErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
