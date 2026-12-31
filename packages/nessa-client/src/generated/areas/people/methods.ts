/* eslint-disable */
/* Generated from protocol/product/manifest.json. Do not edit. */
import type {
  AgentProfilesDeleteParams,
  AgentProfilesListParams,
  AgentProfilesListResult,
  AgentProfilesSaveParams,
  ConnectorChangeResult,
  ConnectorRefParams,
  ConnectorsAuthorizeResult,
  ConnectorsCreateParams,
  ConnectorsListParams,
  ConnectorsListResult,
  CredentialsCreateLoginCodeResult,
  CredentialsIssueForWindowParams,
  CredentialsIssueParams,
  CredentialsIssueResult,
  CredentialsListParams,
  CredentialsListResult,
  CredentialsRevokeParams,
  CredentialsRevokeResult,
  EnterpriseCreateInviteParams,
  EnterpriseCreateInviteResult,
  EnterpriseGetInviteResult,
  EnterpriseGetResult,
  EnterpriseGetWaitingInviteResult,
  EnterpriseJoinResult,
  EnterpriseLeaveResult,
  EnterpriseListAdminsResult,
  EnterpriseListInvitesResult,
  EnterpriseListPeopleParams,
  EnterpriseListPeopleResult,
  EnterpriseListTeamsParams,
  EnterpriseListTeamsResult,
  EnterprisePersonStandingParams,
  EnterprisePrepareChangeParams,
  EnterprisePrepareChangeResult,
  EnterpriseRemoveOrganizationParams,
  EnterpriseRenamePersonParams,
  EnterpriseRevisionResult,
  EnterpriseRevokeInviteParams,
  EnterpriseSearchPeopleParams,
  EnterpriseSearchPeopleResult,
  EnterpriseSetAdminsParams,
  EnterpriseSetIdentityParams,
  EnterpriseSetPolicyParams,
  EnterpriseTokenParams,
  FolderAsksAnswerParams,
  FolderGrantsListParams,
  FolderGrantsListResult,
  FolderGrantsRevokeParams,
  FolderGrantsRevokeResult,
  FolderGrantsSetParams,
  FolderGrantsSetResult,
  GithubAppGetParams,
  GithubAppGetResult,
  GithubAppRegisterParams,
  GithubAppRegisterResult,
  GrantFollowed,
  GrantsFollowParams,
  GrantsListParams,
  GrantsListResult,
  GrantsRevokeParams,
  GrantsSetParams,
  GrantsSetResult,
  GroupChangeResult,
  GroupMemberParams,
  GroupsCreateParams,
  GroupsDeleteParams,
  GroupsListMembersParams,
  GroupsListMembersResult,
  GroupsListResult,
  GroupsMoveParams,
  GroupsRenameParams,
  GuestsDialParams,
  GuestsDialResult,
  GuestsGetKeyResult,
  GuestsHangUpParams,
  GuestsRefreshParams,
  GuestsRefreshResult,
  InvitesCreateParams,
  InvitesCreateResult,
  InvitesListParams,
  InvitesListResult,
  InvitesRevokeParams,
  IssuedCredentialResult,
  LinkedFolder,
  LinkedFolderList,
  LinkedFoldersAddParams,
  LinkedFoldersListParams,
  LinkedFoldersRemoveParams,
  OrganizationAttestGatewayParams,
  OrganizationAttestGuestParams,
  OrganizationGetMembershipSourceResult,
  OrganizationGetPolicyResult,
  OrganizationLinkParams,
  OrganizationLinkStatusResult,
  OrganizationListKeysResult,
  OrganizationProveGatewayParams,
  OrganizationProveGatewayResult,
  OrganizationSetPolicyParams,
  OrganizationSetPolicyResult,
  OrganizationStatementResult,
  OrganizationUnlinkResult,
  OwnersListPeopleParams,
  OwnersListPeopleResult,
  OwnersListResult,
  OwnersSetParams,
  OwnersSetResult,
  PeopleRemoveParams,
  PeopleRenameParams,
  PeopleRenameResult,
  PeopleRestoreParams,
  PeopleSetRoleParams,
  PersonChangeResult,
  ProfileChangeResult,
  ProfileConnectorParams,
  ShareChangeResult,
  ShareOffersCreateParams,
  ShareOffersCreateResult,
  ShareOffersListParams,
  ShareOffersListResult,
  ShareOffersRevokeParams,
  SharesGetCandidatesParams,
  SharesGetCandidatesResult,
  SharesListParams,
  SharesListReceivedParams,
  SharesListReceivedResult,
  SharesListResult,
  SharesListSessionsParams,
  SharesListSessionsResult,
  SharesRevokeParams,
  SharesSetParams,
  VisitorsAttestParams,
  VisitorsAttestResult,
  VisitorsListOffersResult,
} from "./types.js"
import type { EmptyResult, SessionMutationResult } from "../shared/types.js"

export interface AreaMethods {
  "credentials.issue": {
    params: Omit<CredentialsIssueParams, "requestId">
    result: IssuedCredentialResult | CredentialsIssueResult
    requestId: true
    errors:
      | "credential_capacity"
      | "credential_conflict"
      | "credential_store_unavailable"
      | "display_name_required"
  }
  "credentials.issueForWindow": {
    params: CredentialsIssueForWindowParams
    result: IssuedCredentialResult
    errors:
      | "credential_capacity"
      | "credential_conflict"
      | "credential_not_found"
      | "credential_store_unavailable"
  }
  "credentials.list": {
    params: CredentialsListParams
    result: CredentialsListResult
    errors: "credential_store_unavailable"
  }
  "credentials.revoke": {
    params: Omit<CredentialsRevokeParams, "requestId">
    result: CredentialsRevokeResult
    requestId: true
    errors:
      | "audit_unavailable"
      | "credential_capacity"
      | "credential_conflict"
      | "credential_not_found"
      | "credential_store_unavailable"
  }
  "groups.list": {
    params: Record<string, never>
    result: GroupsListResult
    errors: never
  }
  "groups.listMembers": {
    params: GroupsListMembersParams
    result: GroupsListMembersResult
    errors: "group_not_found"
  }
  "groups.create": {
    params: GroupsCreateParams
    result: GroupChangeResult
    errors:
      | "group_parent_not_found"
      | "group_too_deep"
      | "group_member_not_found"
      | "group_limit_reached"
  }
  "people.rename": {
    params: PeopleRenameParams
    result: PeopleRenameResult
    errors: "person_not_found" | "person_limit_reached"
  }
  "organization.getMembershipSource": {
    params: Record<string, never>
    result: OrganizationGetMembershipSourceResult
    errors: never
  }
  "invites.create": {
    params: InvitesCreateParams
    result: InvitesCreateResult
    errors:
      | "person_limit_reached"
      | "membership_managed_by_provider"
      | "person_standing_conflict"
  }
  "invites.list": {
    params: InvitesListParams
    result: InvitesListResult
    errors: "membership_managed_by_provider"
  }
  "invites.revoke": {
    params: InvitesRevokeParams
    result: PersonChangeResult
    errors:
      | "person_limit_reached"
      | "membership_managed_by_provider"
      | "invite_not_found"
      | "person_standing_conflict"
  }
  "people.remove": {
    params: PeopleRemoveParams
    result: PersonChangeResult
    errors:
      | "person_not_found"
      | "person_limit_reached"
      | "membership_managed_by_provider"
      | "person_standing_conflict"
      | "person_last_admin"
  }
  "people.restore": {
    params: PeopleRestoreParams
    result: PersonChangeResult
    errors:
      | "person_not_found"
      | "person_limit_reached"
      | "membership_managed_by_provider"
      | "person_standing_conflict"
  }
  "people.setRole": {
    params: PeopleSetRoleParams
    result: PersonChangeResult
    errors:
      | "person_not_found"
      | "person_limit_reached"
      | "membership_managed_by_provider"
      | "person_standing_conflict"
      | "person_last_admin"
  }
  "groups.rename": {
    params: GroupsRenameParams
    result: GroupChangeResult
    errors: "group_not_found" | "group_member_not_found" | "group_limit_reached"
  }
  "groups.move": {
    params: GroupsMoveParams
    result: GroupChangeResult
    errors:
      | "group_not_found"
      | "group_parent_not_found"
      | "group_root_fixed"
      | "group_cycle"
      | "group_too_deep"
      | "group_member_not_found"
      | "group_limit_reached"
  }
  "groups.delete": {
    params: GroupsDeleteParams
    result: GroupChangeResult
    errors:
      | "group_not_found"
      | "group_root_fixed"
      | "group_has_children"
      | "group_owns_resources"
      | "group_has_shares"
      | "group_member_not_found"
      | "group_limit_reached"
  }
  "groups.addMember": {
    params: GroupMemberParams
    result: GroupChangeResult
    errors:
      | "group_not_found"
      | "group_root_fixed"
      | "group_member_exists"
      | "group_member_not_found"
      | "group_limit_reached"
  }
  "groups.removeMember": {
    params: GroupMemberParams
    result: GroupChangeResult
    errors:
      | "group_not_found"
      | "group_root_fixed"
      | "group_not_member"
      | "group_member_not_found"
      | "group_limit_reached"
  }
  "credentials.createLoginCode": {
    params: Record<string, never>
    result: CredentialsCreateLoginCodeResult
    errors: "browser_login_codes_full"
  }
  "grants.follow": {
    params: GrantsFollowParams
    result: EmptyResult
    change: GrantFollowed
    errors: "follow_limit_reached"
  }
  "grants.set": {
    params: Omit<GrantsSetParams, "requestId">
    result: GrantsSetResult
    requestId: true
    errors:
      | "capabilities_refused"
      | "session_deleted"
      | "session_not_found"
      | "device_not_paired"
  }
  "grants.revoke": {
    params: Omit<GrantsRevokeParams, "requestId">
    result: SessionMutationResult
    requestId: true
    errors: "session_deleted" | "session_not_found"
  }
  "grants.list": {
    params: GrantsListParams
    result: GrantsListResult
    errors: "session_deleted" | "session_not_found"
  }
  "linkedFolders.add": {
    params: Omit<LinkedFoldersAddParams, "requestId">
    result: LinkedFolder
    requestId: true
    errors:
      "too_many_folders" | "not_a_folder" | "path_not_found" | "folder_not_supported"
  }
  "linkedFolders.remove": {
    params: Omit<LinkedFoldersRemoveParams, "requestId">
    result: EmptyResult
    requestId: true
    errors: never
  }
  "linkedFolders.list": {
    params: LinkedFoldersListParams
    result: LinkedFolderList
    errors: never
  }
  "folderAsks.answer": {
    params: Omit<FolderAsksAnswerParams, "requestId">
    result: EmptyResult
    requestId: true
    errors:
      | "too_many_folders"
      | "folder_ask_gone"
      | "not_a_folder"
      | "path_not_found"
      | "folder_not_supported"
  }
  "folderGrants.set": {
    params: Omit<FolderGrantsSetParams, "requestId">
    result: FolderGrantsSetResult
    requestId: true
    errors:
      "not_a_folder" | "path_not_found" | "device_not_paired" | "folder_not_supported"
  }
  "folderGrants.revoke": {
    params: Omit<FolderGrantsRevokeParams, "requestId">
    result: FolderGrantsRevokeResult
    requestId: true
    errors: "device_not_paired"
  }
  "folderGrants.list": {
    params: FolderGrantsListParams
    result: FolderGrantsListResult
    errors: never
  }
  "owners.set": {
    params: Omit<OwnersSetParams, "requestId">
    result: OwnersSetResult
    requestId: true
    errors: "project_holds_issues" | "owner_required" | "profile_not_usable"
  }
  "owners.list": {
    params: Record<string, never>
    result: OwnersListResult
    errors: never
  }
  "owners.listPeople": {
    params: OwnersListPeopleParams
    result: OwnersListPeopleResult
    errors: never
  }
  "shares.set": {
    params: Omit<SharesSetParams, "requestId">
    result: ShareChangeResult
    requestId: true
    errors: "share_not_found" | "share_subject_not_found" | "share_limit_reached"
  }
  "shares.revoke": {
    params: Omit<SharesRevokeParams, "requestId">
    result: ShareChangeResult
    requestId: true
    errors: "share_not_found"
  }
  "shares.list": {
    params: SharesListParams
    result: SharesListResult
    errors: "share_not_found"
  }
  "shares.listReceived": {
    params: SharesListReceivedParams
    result: SharesListReceivedResult
    errors: never
  }
  "shares.listSessions": {
    params: SharesListSessionsParams
    result: SharesListSessionsResult
    errors: never
  }
  "shares.getCandidates": {
    params: SharesGetCandidatesParams
    result: SharesGetCandidatesResult
    errors: never
  }
  "organization.listKeys": {
    params: Record<string, never>
    result: OrganizationListKeysResult
    errors: never
  }
  "organization.attestGateway": {
    params: OrganizationAttestGatewayParams
    result: OrganizationStatementResult
    errors: "gateway_proof_invalid" | "not_a_member" | "offer_limit_reached"
  }
  "organization.attestGuest": {
    params: OrganizationAttestGuestParams
    result: OrganizationStatementResult
    errors: "no_offer" | "not_a_member" | "offer_limit_reached"
  }
  "shareOffers.create": {
    params: Omit<ShareOffersCreateParams, "requestId">
    result: ShareOffersCreateResult
    requestId: true
    errors:
      "not_a_member" | "not_registered" | "offer_limit_reached" | "subject_not_found"
  }
  "shareOffers.revoke": {
    params: ShareOffersRevokeParams
    result: EmptyResult
    errors: "not_a_member" | "offer_limit_reached" | "offer_not_found"
  }
  "shareOffers.list": {
    params: ShareOffersListParams
    result: ShareOffersListResult
    errors: "not_a_member"
  }
  "organization.link": {
    params: OrganizationLinkParams
    result: OrganizationLinkStatusResult
    errors:
      | "organization_mismatch"
      | "person_mismatch"
      | "statement_bad_signature"
      | "statement_expired"
      | "statement_malformed"
      | "statement_not_yet_valid"
      | "statement_older"
      | "statement_other_gateway"
      | "statement_other_key"
      | "statement_other_organization"
      | "statement_too_long"
      | "statement_unknown_signer"
      | "statement_wrong_kind"
  }
  "organization.proveGateway": {
    params: OrganizationProveGatewayParams
    result: OrganizationProveGatewayResult
    errors: "organization_mismatch" | "person_mismatch"
  }
  "organization.unlink": {
    params: Record<string, never>
    result: OrganizationUnlinkResult
    errors: never
  }
  "enterprise.get": {
    params: Record<string, never>
    result: EnterpriseGetResult
    errors: never
  }
  "enterprise.leave": {
    params: Record<string, never>
    result: EnterpriseLeaveResult
    errors:
      "enterprise_of_one" | "enterprise_refused" | "enterprise_publication_too_large"
  }
  "enterprise.getInvite": {
    params: EnterpriseTokenParams
    result: EnterpriseGetInviteResult
    errors: "invite_token_invalid"
  }
  "enterprise.getWaitingInvite": {
    params: Record<string, never>
    result: EnterpriseGetWaitingInviteResult
    errors: never
  }
  "enterprise.join": {
    params: EnterpriseTokenParams
    result: EnterpriseJoinResult
    errors: "invite_token_invalid" | "enterprise_refused"
  }
  "enterprise.renewLink": {
    params: EnterpriseTokenParams
    result: EnterpriseRevisionResult
    errors: "invite_token_invalid"
  }
  "enterprise.listInvites": {
    params: Record<string, never>
    result: EnterpriseListInvitesResult
    errors: never
  }
  "enterprise.listAdmins": {
    params: Record<string, never>
    result: EnterpriseListAdminsResult
    errors: never
  }
  "enterprise.prepareChange": {
    params: EnterprisePrepareChangeParams
    result: EnterprisePrepareChangeResult
    errors: never
  }
  "enterprise.createInvite": {
    params: EnterpriseCreateInviteParams
    result: EnterpriseCreateInviteResult
    errors: "enterprise_refused" | "enterprise_sign_in_required"
  }
  "enterprise.revokeInvite": {
    params: EnterpriseRevokeInviteParams
    result: EnterpriseRevisionResult
    errors: "enterprise_refused" | "enterprise_sign_in_required"
  }
  "enterprise.removeOrganization": {
    params: EnterpriseRemoveOrganizationParams
    result: EnterpriseRevisionResult
    errors: "enterprise_refused" | "enterprise_sign_in_required"
  }
  "enterprise.setPolicy": {
    params: EnterpriseSetPolicyParams
    result: EnterpriseRevisionResult
    errors: "enterprise_refused" | "enterprise_sign_in_required"
  }
  "enterprise.setIdentity": {
    params: EnterpriseSetIdentityParams
    result: EnterpriseRevisionResult
    errors: "enterprise_refused" | "enterprise_sign_in_required"
  }
  "enterprise.setAdmins": {
    params: EnterpriseSetAdminsParams
    result: EnterpriseRevisionResult
    errors: "enterprise_refused" | "enterprise_sign_in_required"
  }
  "enterprise.renamePerson": {
    params: EnterpriseRenamePersonParams
    result: EnterpriseRevisionResult
    errors: "enterprise_refused" | "enterprise_sign_in_required"
  }
  "enterprise.suspendPerson": {
    params: EnterprisePersonStandingParams
    result: EnterpriseRevisionResult
    errors: "enterprise_refused" | "enterprise_sign_in_required"
  }
  "enterprise.removePerson": {
    params: EnterprisePersonStandingParams
    result: EnterpriseRevisionResult
    errors: "enterprise_refused" | "enterprise_sign_in_required"
  }
  "enterprise.restorePerson": {
    params: EnterprisePersonStandingParams
    result: EnterpriseRevisionResult
    errors: "enterprise_refused" | "enterprise_sign_in_required"
  }
  "enterprise.listPeople": {
    params: EnterpriseListPeopleParams
    result: EnterpriseListPeopleResult
    errors: "enterprise_refused"
  }
  "organization.getPolicy": {
    params: Record<string, never>
    result: OrganizationGetPolicyResult
    errors: never
  }
  "organization.setPolicy": {
    params: OrganizationSetPolicyParams
    result: OrganizationSetPolicyResult
    errors: "organization_policy_limit_reached"
  }
  "enterprise.searchPeople": {
    params: EnterpriseSearchPeopleParams
    result: EnterpriseSearchPeopleResult
    errors: "directory_view_too_old" | "page_expired"
  }
  "enterprise.listTeams": {
    params: EnterpriseListTeamsParams
    result: EnterpriseListTeamsResult
    errors: "directory_view_too_old"
  }
  "organization.getLink": {
    params: Record<string, never>
    result: OrganizationLinkStatusResult
    errors: never
  }
  "guests.refresh": {
    params: GuestsRefreshParams
    result: GuestsRefreshResult
    errors:
      | "guest_ended"
      | "not_a_guest"
      | "statement_bad_signature"
      | "statement_expired"
      | "statement_malformed"
      | "statement_not_yet_valid"
      | "statement_older"
      | "statement_other_gateway"
      | "statement_other_key"
      | "statement_other_organization"
      | "statement_too_long"
      | "statement_unknown_signer"
      | "statement_wrong_kind"
  }
  "guests.getKey": {
    params: Record<string, never>
    result: GuestsGetKeyResult
    errors: "organization_not_linked"
  }
  "guests.dial": {
    params: GuestsDialParams
    result: GuestsDialResult
    errors:
      | "guest_limit_reached"
      | "organization_not_linked"
      | "statement_bad_signature"
      | "statement_expired"
      | "statement_malformed"
      | "statement_not_yet_valid"
      | "statement_other_gateway"
      | "statement_other_key"
      | "statement_other_organization"
      | "statement_too_long"
      | "statement_unknown_signer"
      | "statement_wrong_kind"
  }
  "guests.hangUp": {
    params: GuestsHangUpParams
    result: EmptyResult
    errors: "organization_not_linked"
  }
  "visitors.attest": {
    params: VisitorsAttestParams
    result: VisitorsAttestResult
    errors:
      | "not_active_member"
      | "not_a_person"
      | "sharing_in_off"
      | "target_has_no_origin"
      | "target_not_joined"
      | "view_too_old"
  }
  "visitors.listOffers": {
    params: Record<string, never>
    result: VisitorsListOffersResult
    errors: "not_a_person" | "sharing_in_off" | "view_too_old"
  }
  "agentProfiles.list": {
    params: AgentProfilesListParams
    result: AgentProfilesListResult
    errors: never
  }
  "agentProfiles.save": {
    params: Omit<AgentProfilesSaveParams, "requestId">
    result: ProfileChangeResult
    requestId: true
    errors:
      | "profile_not_found"
      | "profile_owner_not_found"
      | "profile_agent_unsupported"
      | "profile_model_unknown"
      | "profile_limit_reached"
  }
  "agentProfiles.delete": {
    params: Omit<AgentProfilesDeleteParams, "requestId">
    result: ProfileChangeResult
    requestId: true
    errors: "profile_not_found" | "profile_in_use"
  }
  "agentProfiles.addConnector": {
    params: Omit<ProfileConnectorParams, "requestId">
    result: ProfileChangeResult
    requestId: true
    errors:
      | "profile_not_found"
      | "connector_not_found"
      | "connector_not_attachable"
      | "profile_limit_reached"
  }
  "agentProfiles.removeConnector": {
    params: Omit<ProfileConnectorParams, "requestId">
    result: ProfileChangeResult
    requestId: true
    errors: "profile_not_found"
  }
  "connectors.list": {
    params: ConnectorsListParams
    result: ConnectorsListResult
    errors: never
  }
  "connectors.create": {
    params: Omit<ConnectorsCreateParams, "requestId">
    result: ConnectorChangeResult
    requestId: true
    errors:
      | "connector_not_found"
      | "connector_owner_not_found"
      | "connector_url_invalid"
      | "connector_limit_reached"
      | "github_app_not_registered"
      | "github_app_unavailable"
      | "github_installation_unknown"
  }
  "connectors.delete": {
    params: Omit<ConnectorRefParams, "requestId">
    result: ConnectorChangeResult
    requestId: true
    errors: "connector_not_found" | "connector_in_use"
  }
  "connectors.authorize": {
    params: Omit<ConnectorRefParams, "requestId">
    result: ConnectorsAuthorizeResult
    requestId: true
    errors:
      | "connector_not_found"
      | "connector_registration_unsupported"
      | "connector_discovery_failed"
      | "connector_limit_reached"
  }
  "connectors.revoke": {
    params: Omit<ConnectorRefParams, "requestId">
    result: ConnectorChangeResult
    requestId: true
    errors: "connector_not_found"
  }
  "githubApp.get": {
    params: GithubAppGetParams
    result: GithubAppGetResult
    errors: "github_app_unavailable"
  }
  "githubApp.register": {
    params: Omit<GithubAppRegisterParams, "requestId">
    result: GithubAppRegisterResult
    requestId: true
    errors: "github_app_unavailable"
  }
}

export const areaMethodNames = {
  CredentialsIssue: "credentials.issue",
  CredentialsIssueForWindow: "credentials.issueForWindow",
  CredentialsList: "credentials.list",
  CredentialsRevoke: "credentials.revoke",
  GroupsList: "groups.list",
  GroupsListMembers: "groups.listMembers",
  GroupsCreate: "groups.create",
  PeopleRename: "people.rename",
  OrganizationGetMembershipSource: "organization.getMembershipSource",
  InvitesCreate: "invites.create",
  InvitesList: "invites.list",
  InvitesRevoke: "invites.revoke",
  PeopleRemove: "people.remove",
  PeopleRestore: "people.restore",
  PeopleSetRole: "people.setRole",
  GroupsRename: "groups.rename",
  GroupsMove: "groups.move",
  GroupsDelete: "groups.delete",
  GroupsAddMember: "groups.addMember",
  GroupsRemoveMember: "groups.removeMember",
  CredentialsCreateLoginCode: "credentials.createLoginCode",
  GrantsFollow: "grants.follow",
  GrantsSet: "grants.set",
  GrantsRevoke: "grants.revoke",
  GrantsList: "grants.list",
  LinkedFoldersAdd: "linkedFolders.add",
  LinkedFoldersRemove: "linkedFolders.remove",
  LinkedFoldersList: "linkedFolders.list",
  FolderAsksAnswer: "folderAsks.answer",
  FolderGrantsSet: "folderGrants.set",
  FolderGrantsRevoke: "folderGrants.revoke",
  FolderGrantsList: "folderGrants.list",
  OwnersSet: "owners.set",
  OwnersList: "owners.list",
  OwnersListPeople: "owners.listPeople",
  SharesSet: "shares.set",
  SharesRevoke: "shares.revoke",
  SharesList: "shares.list",
  SharesListReceived: "shares.listReceived",
  SharesListSessions: "shares.listSessions",
  SharesGetCandidates: "shares.getCandidates",
  OrganizationListKeys: "organization.listKeys",
  OrganizationAttestGateway: "organization.attestGateway",
  OrganizationAttestGuest: "organization.attestGuest",
  ShareOffersCreate: "shareOffers.create",
  ShareOffersRevoke: "shareOffers.revoke",
  ShareOffersList: "shareOffers.list",
  OrganizationLink: "organization.link",
  OrganizationProveGateway: "organization.proveGateway",
  OrganizationUnlink: "organization.unlink",
  EnterpriseGet: "enterprise.get",
  EnterpriseLeave: "enterprise.leave",
  EnterpriseGetInvite: "enterprise.getInvite",
  EnterpriseGetWaitingInvite: "enterprise.getWaitingInvite",
  EnterpriseJoin: "enterprise.join",
  EnterpriseRenewLink: "enterprise.renewLink",
  EnterpriseListInvites: "enterprise.listInvites",
  EnterpriseListAdmins: "enterprise.listAdmins",
  EnterprisePrepareChange: "enterprise.prepareChange",
  EnterpriseCreateInvite: "enterprise.createInvite",
  EnterpriseRevokeInvite: "enterprise.revokeInvite",
  EnterpriseRemoveOrganization: "enterprise.removeOrganization",
  EnterpriseSetPolicy: "enterprise.setPolicy",
  EnterpriseSetIdentity: "enterprise.setIdentity",
  EnterpriseSetAdmins: "enterprise.setAdmins",
  EnterpriseRenamePerson: "enterprise.renamePerson",
  EnterpriseSuspendPerson: "enterprise.suspendPerson",
  EnterpriseRemovePerson: "enterprise.removePerson",
  EnterpriseRestorePerson: "enterprise.restorePerson",
  EnterpriseListPeople: "enterprise.listPeople",
  OrganizationGetPolicy: "organization.getPolicy",
  OrganizationSetPolicy: "organization.setPolicy",
  EnterpriseSearchPeople: "enterprise.searchPeople",
  EnterpriseListTeams: "enterprise.listTeams",
  OrganizationGetLink: "organization.getLink",
  GuestsRefresh: "guests.refresh",
  GuestsGetKey: "guests.getKey",
  GuestsDial: "guests.dial",
  GuestsHangUp: "guests.hangUp",
  VisitorsAttest: "visitors.attest",
  VisitorsListOffers: "visitors.listOffers",
  AgentProfilesList: "agentProfiles.list",
  AgentProfilesSave: "agentProfiles.save",
  AgentProfilesDelete: "agentProfiles.delete",
  AgentProfilesAddConnector: "agentProfiles.addConnector",
  AgentProfilesRemoveConnector: "agentProfiles.removeConnector",
  ConnectorsList: "connectors.list",
  ConnectorsCreate: "connectors.create",
  ConnectorsDelete: "connectors.delete",
  ConnectorsAuthorize: "connectors.authorize",
  ConnectorsRevoke: "connectors.revoke",
  GithubAppGet: "githubApp.get",
  GithubAppRegister: "githubApp.register",
} as const
export const areaReadyMethods = [
  "credentials.issue",
  "credentials.issueForWindow",
  "credentials.list",
  "credentials.revoke",
  "groups.list",
  "groups.listMembers",
  "groups.create",
  "people.rename",
  "organization.getMembershipSource",
  "invites.create",
  "invites.list",
  "invites.revoke",
  "people.remove",
  "people.restore",
  "people.setRole",
  "groups.rename",
  "groups.move",
  "groups.delete",
  "groups.addMember",
  "groups.removeMember",
  "credentials.createLoginCode",
  "grants.follow",
  "grants.set",
  "grants.revoke",
  "grants.list",
  "linkedFolders.add",
  "linkedFolders.remove",
  "linkedFolders.list",
  "folderAsks.answer",
  "folderGrants.set",
  "folderGrants.revoke",
  "folderGrants.list",
  "owners.set",
  "owners.list",
  "owners.listPeople",
  "shares.set",
  "shares.revoke",
  "shares.list",
  "shares.listReceived",
  "shares.listSessions",
  "shares.getCandidates",
  "organization.listKeys",
  "organization.attestGateway",
  "organization.attestGuest",
  "shareOffers.create",
  "shareOffers.revoke",
  "shareOffers.list",
  "organization.link",
  "organization.proveGateway",
  "organization.unlink",
  "enterprise.get",
  "enterprise.leave",
  "enterprise.getInvite",
  "enterprise.getWaitingInvite",
  "enterprise.join",
  "enterprise.renewLink",
  "enterprise.listInvites",
  "enterprise.listAdmins",
  "enterprise.prepareChange",
  "enterprise.createInvite",
  "enterprise.revokeInvite",
  "enterprise.removeOrganization",
  "enterprise.setPolicy",
  "enterprise.setIdentity",
  "enterprise.setAdmins",
  "enterprise.renamePerson",
  "enterprise.suspendPerson",
  "enterprise.removePerson",
  "enterprise.restorePerson",
  "enterprise.listPeople",
  "organization.getPolicy",
  "organization.setPolicy",
  "enterprise.searchPeople",
  "enterprise.listTeams",
  "organization.getLink",
  "guests.refresh",
  "guests.getKey",
  "guests.dial",
  "guests.hangUp",
  "visitors.attest",
  "visitors.listOffers",
  "agentProfiles.list",
  "agentProfiles.save",
  "agentProfiles.delete",
  "agentProfiles.addConnector",
  "agentProfiles.removeConnector",
  "connectors.list",
  "connectors.create",
  "connectors.delete",
  "connectors.authorize",
  "connectors.revoke",
  "githubApp.get",
  "githubApp.register",
] as const
export const areaMethodGrants = {
  "credentials.issue": "organization.manage",
  "credentials.issueForWindow": "organization.manage",
  "credentials.list": "organization.manage",
  "credentials.revoke": "organization.manage",
  "groups.list": "organization.manage",
  "groups.listMembers": "organization.manage",
  "groups.create": "organization.manage",
  "people.rename": "organization.manage",
  "organization.getMembershipSource": "organization.manage",
  "invites.create": "organization.manage",
  "invites.list": "organization.manage",
  "invites.revoke": "organization.manage",
  "people.remove": "organization.manage",
  "people.restore": "organization.manage",
  "people.setRole": "organization.manage",
  "groups.rename": "organization.manage",
  "groups.move": "organization.manage",
  "groups.delete": "organization.manage",
  "groups.addMember": "organization.manage",
  "groups.removeMember": "organization.manage",
  "credentials.createLoginCode": "organization.manage",
  "grants.follow": "sharing.read",
  "grants.set": "sharing.manage",
  "grants.revoke": "sharing.manage",
  "grants.list": "sharing.manage",
  "linkedFolders.add": "sharing.manage",
  "linkedFolders.remove": "sharing.manage",
  "linkedFolders.list": "sharing.manage",
  "folderAsks.answer": "sharing.manage",
  "folderGrants.set": "sharing.manage",
  "folderGrants.revoke": "sharing.manage",
  "folderGrants.list": "sharing.manage",
  "owners.set": "organization.change",
  "owners.list": "organization.read",
  "owners.listPeople": "organization.read",
  "shares.set": "sharing.change",
  "shares.revoke": "sharing.change",
  "shares.list": "sharing.read",
  "shares.listReceived": "sharing.read",
  "shares.listSessions": "sharing.read",
  "shares.getCandidates": "sharing.read",
  "organization.listKeys": "organization.read",
  "organization.attestGateway": "organization.change",
  "organization.attestGuest": "organization.change",
  "shareOffers.create": "sharing.change",
  "shareOffers.revoke": "sharing.change",
  "shareOffers.list": "sharing.read",
  "organization.link": "organization.manage",
  "organization.proveGateway": "organization.manage",
  "organization.unlink": "organization.manage",
  "enterprise.get": "organization.read",
  "enterprise.leave": "organization.manage",
  "enterprise.getInvite": "organization.manage",
  "enterprise.getWaitingInvite": "organization.manage",
  "enterprise.join": "organization.manage",
  "enterprise.renewLink": "organization.manage",
  "enterprise.listInvites": "organization.read",
  "enterprise.listAdmins": "organization.read",
  "enterprise.prepareChange": "organization.read",
  "enterprise.createInvite": "organization.change",
  "enterprise.revokeInvite": "organization.change",
  "enterprise.removeOrganization": "organization.change",
  "enterprise.setPolicy": "organization.change",
  "enterprise.setIdentity": "organization.change",
  "enterprise.setAdmins": "organization.change",
  "enterprise.renamePerson": "organization.change",
  "enterprise.suspendPerson": "organization.change",
  "enterprise.removePerson": "organization.change",
  "enterprise.restorePerson": "organization.change",
  "enterprise.listPeople": "organization.read",
  "organization.getPolicy": "organization.read",
  "organization.setPolicy": "organization.manage",
  "enterprise.searchPeople": "organization.read",
  "enterprise.listTeams": "organization.read",
  "organization.getLink": "organization.read",
  "guests.refresh": "sharing.change",
  "guests.getKey": "sharing.manage",
  "guests.dial": "sharing.manage",
  "guests.hangUp": "sharing.manage",
  "visitors.attest": "organization.visit",
  "visitors.listOffers": "organization.visit",
  "agentProfiles.list": "organization.read",
  "agentProfiles.save": "organization.change",
  "agentProfiles.delete": "organization.change",
  "agentProfiles.addConnector": "organization.change",
  "agentProfiles.removeConnector": "organization.change",
  "connectors.list": "organization.read",
  "connectors.create": "organization.change",
  "connectors.delete": "organization.change",
  "connectors.authorize": "organization.change",
  "connectors.revoke": "organization.change",
  "githubApp.get": "organization.read",
  "githubApp.register": "organization.change",
} as const
export const areaEventNames = {} as const
