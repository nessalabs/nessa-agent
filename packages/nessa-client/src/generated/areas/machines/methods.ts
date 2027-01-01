/* eslint-disable */
/* Generated from protocol/product/manifest.json. Do not edit. */
import type {
  Agent37ConnectParams,
  Agent37Status,
  AgentAccount,
  AgentAccountsAddParams,
  AgentAccountsDeleteParams,
  AgentAccountsGetSignInCommandParams,
  AgentAccountsGetSignInCommandResult,
  AgentAccountsListResult,
  AgentAccountsRenameParams,
  AgentAccountsSetDefaultParams,
  AgentAccountsSetKeyParams,
  AgentsApplyLaunchSourcesParams,
  AgentsApplyLaunchSourcesResult,
  AgentsCheckRuntimesParams,
  AgentsCheckRuntimesResult,
  AgentsFollowParams,
  AgentsListDetailsResult,
  AgentsListResult,
  AgentsListRuntimesResult,
  AgentsSetEnabledParams,
  AgentsSetEnabledResult,
  AgentsSetExecutablePathParams,
  AgentsSetExecutablePathResult,
  AgentsSetLaunchSourceParams,
  AgentsSetLaunchSourceResult,
  AgentsSetNativeHooksParams,
  AgentsSetNativeHooksResult,
  AgentsUpdateRuntimesParams,
  AgentsUpdateRuntimesResult,
  AwayKeyDeleteParams,
  AwayKeyLendParams,
  AwayKeySetParams,
  AwayKeys,
  AwsSetupBeginParams,
  AwsSetupCloseParams,
  AwsSetupGetGatewayParams,
  AwsSetupGetGatewayResult,
  AwsSetupGetResult,
  AwsSetupGetTemplateParams,
  AwsSetupGetTemplateResult,
  AwsSetupListProfilesResult,
  AwsSetupPlanParams,
  AwsSetupPressParams,
  AwsSetupResult,
  AwsSignInAnswerParams,
  AwsSignInBeginParams,
  AwsSignInCancelParams,
  AwsSignInGetResult,
  AwsSignInRenewParams,
  AwsSignInResult,
  BoatConnectParams,
  BoatStatus,
  BoxesCreateParams,
  BoxesDeleteResult,
  BoxesEnsureParams,
  BoxesListResult,
  BoxesRemoveParams,
  BoxesRemoveResult,
  BoxesRenameParams,
  BoxesSetProviderParams,
  BoxesWakeResult,
  BudgetChangeResult,
  BudgetsDeleteParams,
  BudgetsListParams,
  BudgetsListResult,
  BudgetsSetParams,
  CloudBoxCreateResult,
  CloudBoxIdParams,
  CloudBoxResult,
  CloudChoice,
  ComputeAccounts,
  ComputeAddresses,
  ComputeCloudParams,
  ComputeConnectParams,
  ComputeDisconnectParams,
  ComputeGroup,
  ComputeGroupParams,
  ComputeGroups,
  ComputeJobParams,
  ComputeJobRead,
  ComputeOffers,
  ComputePrices,
  ComputeReadJobParams,
  ComputeRunParams,
  ComputeRunResult,
  ComputeStartJobParams,
  ComputeStartParams,
  ComputeStopResult,
  FolderCallsAnswerParams,
  FolderCallsTakeParams,
  FolderCallsTakeResult,
  HandoverAskList,
  HandoverList,
  HandoverResult,
  HandoversAcceptParams,
  HandoversDeclineParams,
  HandoversEndParams,
  HandoversStartParams,
  LiveFeed,
  MachineEntry,
  MachineFoldersCreateParams,
  MachineFoldersListParams,
  MachineFoldersListPlacesResult,
  MachineFoldersListResult,
  MachineFoldersSearchParams,
  MachineFoldersSearchResult,
  MachinesGetOverviewResult,
  MessageContact,
  MessageEntries,
  MessagePeople,
  MessageSent,
  MessageTalks,
  MessagesAccess,
  MessagesFindPeopleParams,
  MessagesGetPersonParams,
  MessagesListParams,
  MessagesListTalksParams,
  MessagesSendParams,
  ModelAccountChangeResult,
  ModelAccountView,
  ModelKeysDeleteParams,
  ModelKeysListParams,
  ModelKeysSetParams,
  PairingInvitationParams,
  PairingOwnerStatus,
  PairingsApproveParams,
  PairingsApproveResult,
  PairingsCreateParams,
  PairingsCreateResult,
  PairingsGetAccountDevicesResult,
  PairingsGetTunnelResult,
  PairingsListResult,
  PairingsSetAccountDevicesParams,
  PairingsSetAccountDevicesResult,
  PairingsSetLinkingParams,
  PairingsSetLinkingResult,
  PairingsSetTunnelParams,
  PairingsSetTunnelResult,
  PeerGateway,
  PeerGatewaysAddParams,
  PeerGatewaysListResult,
  PeerGatewaysRemoveParams,
  PeerGatewaysSetCopiedParams,
  PeerGatewaysSetCopiedResult,
  PeerGatewaysSetRelayParams,
  PhoneAlertsRemoveParams,
  PhoneAlertsSetParams,
  PhoneAuthorizationStatus,
  PhoneDiscovery,
  PhonesAuthorizeParams,
  PhonesGetAuthorizationParams,
  PhonesGetEndpointParams,
  RemoteGateway,
  RemoteGatewaysAddParams,
  RemoteGatewaysGetCredentialResult,
  RemoteGatewaysListResult,
  RemoteIdParams,
  SecretDeleteParams,
  SecretLendParams,
  SecretListParams,
  SecretReplaceParams,
  SecretRevokeParams,
  SecretSetParams,
  Secrets,
  SessionCopiesAddParams,
  SessionCopiesCloseParams,
  SessionCopiesDeleteParams,
  SessionCopiesGetParams,
  SessionCopiesOpenParams,
  SessionCopiesPackParams,
  SessionCopiesPackResult,
  SessionCopy,
  SessionPlaceList,
  SessionPlacesMoveParams,
  SessionPlacesMoveResult,
  SimulatorDragParams,
  SimulatorFoldParams,
  SimulatorLook,
  SimulatorParams,
  SimulatorPicture,
  SimulatorPowerParams,
  SimulatorPressParams,
  SimulatorScreen,
  SimulatorSetLookParams,
  SimulatorSpot,
  SimulatorTapParams,
  SimulatorTouchParams,
  SimulatorTurnParams,
  SimulatorTypeParams,
  Simulators,
  SimulatorsCancelInstallParams,
  SimulatorsInstallParams,
  UsageGetSummaryParams,
  UsageGetSummaryResult,
  UsageListModelRequestsParams,
  UsageListModelRequestsResult,
  VaultPassphraseChangeStatus,
  VaultPassphraseParams,
  VaultRecoveryCode,
  VaultRecoveryCodeParams,
  VaultStatus,
  WorktreeContents,
  WorktreeSettings,
  WorktreeSettingsChange,
  WorktreeSetup,
  WorktreesGetContentsParams,
  WorktreesListResult,
  WorktreesListSetupsResult,
  WorktreesRemoveParams,
  WorktreesRemoveResult,
  WorktreesRestoreParams,
  WorktreesRestoreResult,
  WorktreesSetSetupParams,
} from "./types.js"
import type { EmptyResult } from "../shared/types.js"

export interface AreaMethods {
  "agentAccounts.list": {
    params: Record<string, never>
    result: AgentAccountsListResult
    errors: never
  }
  "agentAccounts.add": {
    params: Omit<AgentAccountsAddParams, "requestId">
    result: AgentAccount
    requestId: true
    errors:
      "account_limit_reached" | "account_not_found" | "agent_unavailable" | "label_taken"
  }
  "agentAccounts.rename": {
    params: AgentAccountsRenameParams
    result: AgentAccount
    errors: "account_not_found" | "label_taken"
  }
  "agentAccounts.setDefault": {
    params: AgentAccountsSetDefaultParams
    result: EmptyResult
    errors: "account_not_active" | "account_not_found"
  }
  "agentAccounts.setKey": {
    params: Omit<AgentAccountsSetKeyParams, "requestId">
    result: AgentAccount
    requestId: true
    errors: "account_not_active" | "account_not_found" | "agent_unavailable"
  }
  "agentAccounts.delete": {
    params: AgentAccountsDeleteParams
    result: AgentAccount
    errors: "account_not_found"
  }
  "agentAccounts.getSignInCommand": {
    params: AgentAccountsGetSignInCommandParams
    result: AgentAccountsGetSignInCommandResult
    errors:
      | "account_not_active"
      | "account_not_found"
      | "agent_not_installed"
      | "agent_signs_in_with_its_provider"
      | "agent_unavailable"
  }
  "awayKeys.list": {
    params: Record<string, never>
    result: AwayKeys
    errors: "vault_locked"
  }
  "awayKeys.set": {
    params: Omit<AwayKeySetParams, "requestId">
    result: AwayKeys
    requestId: true
    errors: "audit_unavailable" | "away_key_not_taken" | "vault_locked"
  }
  "awayKeys.delete": {
    params: Omit<AwayKeyDeleteParams, "requestId">
    result: AwayKeys
    requestId: true
    errors: "audit_unavailable" | "away_key_not_taken" | "vault_locked"
  }
  "awayKeys.lend": {
    params: Omit<AwayKeyLendParams, "requestId">
    result: EmptyResult
    requestId: true
    errors: "audit_unavailable" | "away_key_not_taken"
  }
  "sessionCopies.get": {
    params: SessionCopiesGetParams
    result: SessionCopy
    errors: never
  }
  "sessionCopies.add": {
    params: Omit<SessionCopiesAddParams, "requestId">
    result: EmptyResult
    requestId: true
    errors: "audit_unavailable" | "copy_not_now" | "copy_unfit"
  }
  "sessionCopies.open": {
    params: Omit<SessionCopiesOpenParams, "requestId">
    result: EmptyResult
    requestId: true
    errors: "audit_unavailable" | "copy_not_now"
  }
  "sessionCopies.close": {
    params: Omit<SessionCopiesCloseParams, "requestId">
    result: EmptyResult
    requestId: true
    errors: "audit_unavailable" | "copy_at_work" | "copy_not_now"
  }
  "sessionCopies.pack": {
    params: Omit<SessionCopiesPackParams, "requestId">
    result: SessionCopiesPackResult
    requestId: true
    errors: "copy_not_now" | "copy_unfit"
  }
  "sessionCopies.delete": {
    params: Omit<SessionCopiesDeleteParams, "requestId">
    result: EmptyResult
    requestId: true
    errors: "audit_unavailable" | "copy_not_now"
  }
  "folderCalls.take": {
    params: Omit<FolderCallsTakeParams, "requestId">
    result: FolderCallsTakeResult
    requestId: true
    errors: never
  }
  "folderCalls.answer": {
    params: Omit<FolderCallsAnswerParams, "requestId">
    result: EmptyResult
    requestId: true
    errors: never
  }
  "sessionPlaces.list": {
    params: Record<string, never>
    result: SessionPlaceList
    errors: never
  }
  "sessionPlaces.move": {
    params: Omit<SessionPlacesMoveParams, "requestId">
    result: SessionPlacesMoveResult
    requestId: true
    errors: "audit_unavailable" | "session_not_found"
  }
  "handovers.list": { params: Record<string, never>; result: HandoverList; errors: never }
  "handovers.listAsks": {
    params: Record<string, never>
    result: HandoverAskList
    errors: never
  }
  "handovers.start": {
    params: Omit<HandoversStartParams, "requestId">
    result: HandoverResult
    requestId: true
    errors: "audit_unavailable" | "session_not_found"
  }
  "handovers.accept": {
    params: Omit<HandoversAcceptParams, "requestId">
    result: HandoverResult
    requestId: true
    errors: "audit_unavailable"
  }
  "handovers.decline": {
    params: Omit<HandoversDeclineParams, "requestId">
    result: HandoverResult
    requestId: true
    errors: "audit_unavailable"
  }
  "handovers.end": {
    params: Omit<HandoversEndParams, "requestId">
    result: HandoverResult
    requestId: true
    errors: "audit_unavailable" | "session_not_found"
  }
  "agents.list": {
    params: Record<string, never>
    result: AgentsListResult
    errors: never
  }
  "agents.listDetails": {
    params: Record<string, never>
    result: AgentsListDetailsResult
    errors: never
  }
  "agents.applyLaunchSources": {
    params: Omit<AgentsApplyLaunchSourcesParams, "requestId">
    result: AgentsApplyLaunchSourcesResult
    requestId: true
    errors: "agent_runtime_audit_failed" | "gateway_cannot_restart"
  }
  "agents.setLaunchSource": {
    params: Omit<AgentsSetLaunchSourceParams, "requestId">
    result: AgentsSetLaunchSourceResult
    requestId: true
    errors: "agent_runtime_audit_failed" | "agent_runtime_storage_failed"
  }
  "agents.setNativeHooks": {
    params: Omit<AgentsSetNativeHooksParams, "requestId">
    result: AgentsSetNativeHooksResult
    requestId: true
    errors: "agent_runtime_audit_failed" | "agent_runtime_storage_failed"
  }
  "agents.follow": {
    params: AgentsFollowParams
    result: EmptyResult
    change: AgentsListResult
    errors: "follow_limit_reached"
  }
  "agents.listRuntimes": {
    params: Record<string, never>
    result: AgentsListRuntimesResult
    errors: never
  }
  "agents.checkRuntimes": {
    params: Omit<AgentsCheckRuntimesParams, "requestId">
    result: AgentsCheckRuntimesResult
    requestId: true
    errors: "agent_runtime_managed" | "rate_limited"
  }
  "agents.updateRuntimes": {
    params: Omit<AgentsUpdateRuntimesParams, "requestId">
    result: AgentsUpdateRuntimesResult
    requestId: true
    errors: "agent_runtime_audit_failed" | "agent_runtime_managed"
  }
  "agents.setExecutablePath": {
    params: Omit<AgentsSetExecutablePathParams, "requestId">
    result: AgentsSetExecutablePathResult
    requestId: true
    errors:
      | "agent_executable_invalid"
      | "agent_runtime_audit_failed"
      | "agent_runtime_managed"
      | "agent_runtime_storage_failed"
  }
  "agents.setEnabled": {
    params: Omit<AgentsSetEnabledParams, "requestId">
    result: AgentsSetEnabledResult
    requestId: true
    errors:
      | "agent_runtime_audit_failed"
      | "agent_runtime_storage_failed"
      | "launch_changed"
      | "not_a_catalog_agent"
  }
  "phones.getEndpoint": {
    params: PhonesGetEndpointParams
    result: PhoneDiscovery
    errors: never
  }
  "phones.authorize": {
    params: PhonesAuthorizeParams
    result: PhoneAuthorizationStatus
    errors:
      | "pairing_not_found"
      | "pairing_conflict"
      | "pairing_ineligible"
      | "pairing_limit_reached"
      | "pairing_slot_occupied"
  }
  "phones.getAuthorization": {
    params: PhonesGetAuthorizationParams
    result: PhoneAuthorizationStatus
    errors: "pairing_not_found" | "pairing_conflict" | "pairing_ineligible"
  }
  "phoneAlerts.set": {
    params: Omit<PhoneAlertsSetParams, "requestId">
    result: EmptyResult
    requestId: true
    errors: "device_not_paired" | "audit_unavailable"
  }
  "phoneAlerts.remove": {
    params: Omit<PhoneAlertsRemoveParams, "requestId">
    result: EmptyResult
    requestId: true
    errors: "device_not_paired" | "audit_unavailable"
  }
  "pairings.create": {
    params: PairingsCreateParams
    result: PairingsCreateResult
    errors:
      | "pairing_not_found"
      | "pairing_conflict"
      | "pairing_ineligible"
      | "pairing_limit_reached"
      | "pairing_slot_occupied"
  }
  "pairings.list": {
    params: Record<string, never>
    result: PairingsListResult
    errors: "pairing_not_found" | "pairing_conflict" | "pairing_ineligible"
  }
  "pairings.get": {
    params: PairingInvitationParams
    result: PairingOwnerStatus
    errors: "pairing_not_found" | "pairing_conflict" | "pairing_ineligible"
  }
  "pairings.approve": {
    params: PairingsApproveParams
    result: PairingsApproveResult
    errors: "pairing_not_found" | "pairing_conflict" | "pairing_ineligible"
  }
  "pairings.deny": {
    params: PairingInvitationParams
    result: PairingOwnerStatus
    errors: "pairing_not_found" | "pairing_conflict" | "pairing_ineligible"
  }
  "pairings.cancel": {
    params: PairingInvitationParams
    result: PairingOwnerStatus
    errors: "pairing_not_found" | "pairing_conflict" | "pairing_ineligible"
  }
  "pairings.setLinking": {
    params: PairingsSetLinkingParams
    result: PairingsSetLinkingResult
    errors: "pairing_address_in_use" | "audit_unavailable"
  }
  "pairings.setTunnel": {
    params: PairingsSetTunnelParams
    result: PairingsSetTunnelResult
    errors:
      | "pairing_address_in_use"
      | "audit_unavailable"
      | "pairing_linking_off"
      | "pairing_tunnel_incomplete"
  }
  "pairings.getTunnel": {
    params: Record<string, never>
    result: PairingsGetTunnelResult
    errors: never
  }
  "pairings.getAccountDevices": {
    params: Record<string, never>
    result: PairingsGetAccountDevicesResult
    errors: never
  }
  "pairings.setAccountDevices": {
    params: Omit<PairingsSetAccountDevicesParams, "requestId">
    result: PairingsSetAccountDevicesResult
    requestId: true
    errors: "pairing_linking_off" | "audit_unavailable"
  }
  "machines.getOverview": {
    params: Record<string, never>
    result: MachinesGetOverviewResult
    errors: never
  }
  "peerGateways.add": {
    params: PeerGatewaysAddParams
    result: PeerGateway
    errors:
      | "peer_unreachable"
      | "peer_invitation_refused"
      | "peer_wrong_invitation"
      | "peer_own_gateway"
      | "peer_exists"
      | "peer_limit_reached"
      | "audit_unavailable"
  }
  "peerGateways.list": {
    params: Record<string, never>
    result: PeerGatewaysListResult
    errors: never
  }
  "peerGateways.remove": {
    params: PeerGatewaysRemoveParams
    result: PeerGateway
    errors: "peer_not_found" | "audit_unavailable"
  }
  "peerGateways.setRelay": {
    params: PeerGatewaysSetRelayParams
    result: PeerGateway
    errors: "peer_not_found" | "audit_unavailable"
  }
  "peerGateways.setCopied": {
    params: PeerGatewaysSetCopiedParams
    result: PeerGatewaysSetCopiedResult
    errors: "peer_not_found" | "audit_unavailable"
  }
  "remoteGateways.list": {
    params: Record<string, never>
    result: RemoteGatewaysListResult
    errors: "vault_locked"
  }
  "remoteGateways.add": {
    params: RemoteGatewaysAddParams
    result: RemoteGateway
    errors:
      | "vault_locked"
      | "wrong_gateway"
      | "remote_exists"
      | "remote_limit_reached"
      | "remote_no_port"
      | "audit_unavailable"
  }
  "remoteGateways.remove": {
    params: RemoteIdParams
    result: RemoteGateway
    errors: "vault_locked" | "remote_not_found" | "audit_unavailable"
  }
  "remoteGateways.getCredential": {
    params: RemoteIdParams
    result: RemoteGatewaysGetCredentialResult
    errors: "vault_locked" | "remote_not_found"
  }
  "secrets.list": { params: SecretListParams; result: Secrets; errors: never }
  "secrets.set": {
    params: Omit<SecretSetParams, "requestId">
    result: Secrets
    requestId: true
    errors:
      "audit_unavailable" | "secret_limit_reached" | "secret_name_taken" | "vault_locked"
  }
  "secrets.lend": {
    params: Omit<SecretLendParams, "requestId">
    result: Secrets
    requestId: true
    errors: "audit_unavailable" | "secret_not_found" | "vault_locked"
  }
  "secrets.replace": {
    params: Omit<SecretReplaceParams, "requestId">
    result: Secrets
    requestId: true
    errors:
      "audit_unavailable" | "secret_limit_reached" | "secret_not_found" | "vault_locked"
  }
  "secrets.revoke": {
    params: Omit<SecretRevokeParams, "requestId">
    result: Secrets
    requestId: true
    errors: "audit_unavailable" | "secret_not_found" | "vault_locked"
  }
  "secrets.delete": {
    params: Omit<SecretDeleteParams, "requestId">
    result: Secrets
    requestId: true
    errors: "audit_unavailable" | "secret_not_found" | "vault_locked"
  }
  "vault.getStatus": { params: Record<string, never>; result: VaultStatus; errors: never }
  "vault.create": {
    params: VaultPassphraseParams
    result: VaultStatus
    errors:
      | "vault_locked"
      | "vault_connection_closed"
      | "vault_held_elsewhere"
      | "audit_unavailable"
      | "vault_passphrase_policy"
      | "vault_already_configured"
      | "vault_limit_reached"
      | "vault_device_key_unavailable"
      | "vault_recovery_code_needed"
  }
  "vault.unlock": {
    params: VaultPassphraseParams
    result: VaultStatus
    errors:
      | "vault_locked"
      | "vault_connection_closed"
      | "vault_held_elsewhere"
      | "audit_unavailable"
      | "vault_passphrase_policy"
      | "vault_wrong_passphrase"
      | "vault_cooldown"
      | "vault_device_key_missing"
      | "vault_device_key_unavailable"
  }
  "vault.setPassphrase": {
    params: VaultPassphraseParams
    result: VaultPassphraseChangeStatus
    errors:
      | "vault_locked"
      | "vault_connection_closed"
      | "vault_held_elsewhere"
      | "audit_unavailable"
      | "vault_passphrase_policy"
      | "vault_device_key_unavailable"
      | "vault_recovery_code_needed"
      | "vault_unchanged"
      | "vault_unchanged_unrecorded"
      | "vault_change_unconfirmed"
      | "vault_change_unconfirmed_unrecorded"
      | "vault_changed_unrecorded"
  }
  "vault.createRecoveryCode": {
    params: Record<string, never>
    result: VaultRecoveryCode
    errors:
      | "vault_locked"
      | "vault_connection_closed"
      | "vault_held_elsewhere"
      | "audit_unavailable"
      | "vault_password_change_needed"
  }
  "vault.confirmRecoveryCode": {
    params: VaultRecoveryCodeParams
    result: VaultStatus
    errors:
      | "vault_locked"
      | "vault_connection_closed"
      | "vault_held_elsewhere"
      | "audit_unavailable"
      | "vault_limit_reached"
      | "vault_recovery_code_needed"
      | "vault_recovery_code_invalid"
      | "vault_wrong_recovery_code"
      | "vault_recovery_code_not_confirmed"
      | "vault_password_change_needed"
  }
  "vault.unlockWithRecoveryCode": {
    params: VaultRecoveryCodeParams
    result: VaultStatus
    errors:
      | "vault_locked"
      | "vault_connection_closed"
      | "vault_held_elsewhere"
      | "audit_unavailable"
      | "vault_recovery_code_invalid"
      | "vault_wrong_recovery_code"
  }
  "vault.lock": {
    params: Record<string, never>
    result: VaultStatus
    errors: "vault_connection_closed" | "vault_held_elsewhere" | "audit_unavailable"
  }
  "boat.getStatus": {
    params: Record<string, never>
    result: BoatStatus
    errors: "boat_unreachable"
  }
  "boat.connect": {
    params: BoatConnectParams
    result: BoatStatus
    errors:
      | "vault_locked"
      | "boat_environment_blocks_credentials"
      | "boat_resource_missing"
      | "boat_unreachable"
  }
  "boat.signIn": {
    params: Record<string, never>
    result: BoatStatus
    errors: "vault_locked" | "boat_sign_in_unavailable" | "boat_unreachable"
  }
  "boat.cancelSignIn": {
    params: Record<string, never>
    result: BoatStatus
    errors: "boat_unreachable"
  }
  "boat.disconnect": {
    params: Record<string, never>
    result: BoatStatus
    errors: "vault_locked" | "boat_unreachable"
  }
  "agent37.getStatus": {
    params: Record<string, never>
    result: Agent37Status
    errors: "agent37_unavailable"
  }
  "agent37.connect": {
    params: Agent37ConnectParams
    result: Agent37Status
    errors:
      | "vault_locked"
      | "agent37_not_connected"
      | "agent37_unavailable"
      | "agent37_resource_missing"
      | "agent37_unreachable"
  }
  "agent37.disconnect": {
    params: Record<string, never>
    result: Agent37Status
    errors: "vault_locked" | "agent37_not_connected"
  }
  "boxes.getProvider": {
    params: Record<string, never>
    result: CloudChoice
    errors: never
  }
  "boxes.setProvider": {
    params: BoxesSetProviderParams
    result: CloudChoice
    errors: "vault_locked" | "box_provider_not_connected"
  }
  "worktrees.getSettings": {
    params: Record<string, never>
    result: WorktreeSettings
    errors: never
  }
  "worktrees.setSettings": {
    params: Omit<WorktreeSettingsChange, "requestId">
    result: WorktreeSettings
    requestId: true
    errors: never
  }
  "worktrees.listSetups": {
    params: Record<string, never>
    result: WorktreesListSetupsResult
    errors: never
  }
  "worktrees.setSetup": {
    params: Omit<WorktreesSetSetupParams, "requestId">
    result: WorktreeSetup
    requestId: true
    errors: never
  }
  "worktrees.list": {
    params: Record<string, never>
    result: WorktreesListResult
    errors: never
  }
  "worktrees.getContents": {
    params: WorktreesGetContentsParams
    result: WorktreeContents
    errors: never
  }
  "worktrees.remove": {
    params: Omit<WorktreesRemoveParams, "requestId">
    result: WorktreesRemoveResult
    requestId: true
    errors: never
  }
  "worktrees.restore": {
    params: Omit<WorktreesRestoreParams, "requestId">
    result: WorktreesRestoreResult
    requestId: true
    errors: never
  }
  "machineFolders.listPlaces": {
    params: Record<string, never>
    result: MachineFoldersListPlacesResult
    errors: never
  }
  "machineFolders.list": {
    params: MachineFoldersListParams
    result: MachineFoldersListResult
    errors: "path_not_found" | "not_a_folder" | "folder_denied"
  }
  "machineFolders.search": {
    params: MachineFoldersSearchParams
    result: MachineFoldersSearchResult
    errors: "path_not_found" | "not_a_folder" | "folder_denied"
  }
  "machineFolders.create": {
    params: Omit<MachineFoldersCreateParams, "requestId">
    result: MachineEntry
    requestId: true
    errors:
      | "path_not_found"
      | "not_a_folder"
      | "folder_denied"
      | "folder_exists"
      | "folder_name_refused"
  }
  "awsSetup.listProfiles": {
    params: Record<string, never>
    result: AwsSetupListProfilesResult
    errors: never
  }
  "awsSetup.begin": {
    params: AwsSetupBeginParams
    result: AwsSetupResult
    errors:
      | "aws_profile_unknown"
      | "aws_region_needed"
      | "aws_signed_out"
      | "aws_denied"
      | "aws_unavailable"
      | "aws_stack_stuck"
      | "audit_unavailable"
  }
  "awsSetup.get": {
    params: Record<string, never>
    result: AwsSetupGetResult
    errors: never
  }
  "awsSetup.plan": {
    params: AwsSetupPlanParams
    result: AwsSetupResult
    errors: "aws_setup_not_open" | "aws_setup_moved_on"
  }
  "awsSetup.goBack": {
    params: AwsSetupPressParams
    result: AwsSetupResult
    errors: "aws_setup_not_open" | "aws_setup_moved_on"
  }
  "awsSetup.approve": {
    params: AwsSetupPressParams
    result: AwsSetupResult
    errors: "aws_setup_not_open" | "aws_setup_moved_on"
  }
  "awsSetup.delete": {
    params: AwsSetupPressParams
    result: AwsSetupResult
    errors: "aws_setup_not_open" | "aws_setup_moved_on"
  }
  "awsSetup.retry": {
    params: AwsSetupPressParams
    result: AwsSetupResult
    errors: "aws_setup_not_open" | "aws_setup_moved_on"
  }
  "awsSetup.close": {
    params: AwsSetupCloseParams
    result: EmptyResult
    errors: "audit_unavailable"
  }
  "awsSetup.getGateway": {
    params: AwsSetupGetGatewayParams
    result: AwsSetupGetGatewayResult
    errors:
      | "aws_setup_not_open"
      | "aws_setup_moved_on"
      | "aws_denied"
      | "aws_unavailable"
      | "aws_stack_stuck"
  }
  "awsSetup.getTemplate": {
    params: AwsSetupGetTemplateParams
    result: AwsSetupGetTemplateResult
    errors: never
  }
  "awsSignIn.begin": {
    params: Omit<AwsSignInBeginParams, "requestId">
    result: AwsSignInResult
    requestId: true
    errors: "aws_region_unknown" | "audit_unavailable"
  }
  "awsSignIn.renew": {
    params: Omit<AwsSignInRenewParams, "requestId">
    result: AwsSignInResult
    requestId: true
    errors: "aws_profile_unknown" | "aws_no_browser_sign_in" | "audit_unavailable"
  }
  "awsSignIn.get": {
    params: Record<string, never>
    result: AwsSignInGetResult
    errors: never
  }
  "awsSignIn.answer": {
    params: Omit<AwsSignInAnswerParams, "requestId">
    result: AwsSignInResult
    requestId: true
    errors: "aws_sign_in_not_open" | "aws_sign_in_moved_on" | "audit_unavailable"
  }
  "awsSignIn.cancel": {
    params: Omit<AwsSignInCancelParams, "requestId">
    result: AwsSignInResult
    requestId: true
    errors: "aws_sign_in_not_open" | "aws_sign_in_moved_on" | "audit_unavailable"
  }
  "boxes.list": { params: Record<string, never>; result: BoxesListResult; errors: never }
  "boxes.create": {
    params: BoxesCreateParams
    result: CloudBoxCreateResult
    errors:
      | "vault_locked"
      | "box_provider_not_connected"
      | "box_on_another_account"
      | "box_not_offered"
      | "box_held"
      | "box_sign_in_refused"
      | "box_no_funds"
      | "box_account_not_ready"
      | "box_several_machines"
      | "box_no_clear_answer"
      | "box_not_active"
      | "box_being_removed"
      | "box_stopping"
      | "box_not_running"
      | "box_machine_gone"
      | "box_another_machine"
      | "box_lost_its_label"
      | "box_still_being_set_up"
      | "box_admission_refused"
      | "box_bootstrap_failed"
      | "box_not_found"
      | "box_exists"
      | "box_image_missing"
      | "box_no_release"
  }
  "boxes.ensure": {
    params: BoxesEnsureParams
    result: CloudBoxCreateResult
    errors:
      | "vault_locked"
      | "box_provider_not_connected"
      | "box_on_another_account"
      | "box_not_offered"
      | "box_held"
      | "box_sign_in_refused"
      | "box_no_funds"
      | "box_account_not_ready"
      | "box_several_machines"
      | "box_no_clear_answer"
      | "box_not_active"
      | "box_being_removed"
      | "box_stopping"
      | "box_not_running"
      | "box_machine_gone"
      | "box_another_machine"
      | "box_lost_its_label"
      | "box_still_being_set_up"
      | "box_admission_refused"
      | "box_bootstrap_failed"
      | "box_image_missing"
      | "box_no_release"
  }
  "boxes.wake": {
    params: CloudBoxIdParams
    result: BoxesWakeResult
    errors:
      | "vault_locked"
      | "box_provider_not_connected"
      | "box_on_another_account"
      | "box_not_offered"
      | "box_held"
      | "box_sign_in_refused"
      | "box_no_funds"
      | "box_account_not_ready"
      | "box_several_machines"
      | "box_no_clear_answer"
      | "box_not_active"
      | "box_being_removed"
      | "box_stopping"
      | "box_not_running"
      | "box_machine_gone"
      | "box_another_machine"
      | "box_lost_its_label"
      | "box_still_being_set_up"
      | "box_admission_refused"
      | "box_bootstrap_failed"
      | "box_not_found"
  }
  "boxes.sleep": {
    params: CloudBoxIdParams
    result: CloudBoxResult
    errors:
      | "vault_locked"
      | "box_provider_not_connected"
      | "box_on_another_account"
      | "box_not_offered"
      | "box_held"
      | "box_sign_in_refused"
      | "box_no_funds"
      | "box_account_not_ready"
      | "box_several_machines"
      | "box_no_clear_answer"
      | "box_not_found"
      | "box_not_active"
      | "box_active_work"
      | "box_stopping"
      | "box_still_running"
      | "box_being_removed"
      | "box_not_running"
      | "box_machine_gone"
      | "box_bootstrap_failed"
  }
  "boxes.rename": {
    params: BoxesRenameParams
    result: CloudBoxResult
    errors: "box_not_found" | "box_being_removed"
  }
  "boxes.delete": {
    params: CloudBoxIdParams
    result: BoxesDeleteResult
    errors:
      | "vault_locked"
      | "box_provider_not_connected"
      | "box_on_another_account"
      | "box_not_offered"
      | "box_held"
      | "box_sign_in_refused"
      | "box_no_funds"
      | "box_account_not_ready"
      | "box_several_machines"
      | "box_no_clear_answer"
      | "box_not_found"
      | "box_not_active"
      | "box_in_use"
      | "box_being_removed"
      | "box_machine_gone"
  }
  "boxes.remove": {
    params: Omit<BoxesRemoveParams, "requestId">
    result: BoxesRemoveResult
    requestId: true
    errors:
      | "vault_locked"
      | "box_not_found"
      | "box_not_active"
      | "box_in_use"
      | "box_on_this_account"
      | "box_not_offered"
      | "box_held"
      | "box_sign_in_refused"
      | "box_no_funds"
      | "box_account_not_ready"
      | "box_no_clear_answer"
  }
  "budgets.list": { params: BudgetsListParams; result: BudgetsListResult; errors: never }
  "budgets.set": {
    params: Omit<BudgetsSetParams, "requestId">
    result: BudgetChangeResult
    requestId: true
    errors: "budget_subject_not_found" | "budget_limit_reached"
  }
  "budgets.delete": {
    params: Omit<BudgetsDeleteParams, "requestId">
    result: BudgetChangeResult
    requestId: true
    errors: never
  }
  "usage.listModelRequests": {
    params: UsageListModelRequestsParams
    result: UsageListModelRequestsResult
    errors: "budget_subject_not_found"
  }
  "usage.getSummary": {
    params: UsageGetSummaryParams
    result: UsageGetSummaryResult
    errors: "usage_window_too_long" | "budget_subject_not_found"
  }
  "modelKeys.list": {
    params: ModelKeysListParams
    result: ModelAccountView
    errors: "group_not_found"
  }
  "modelKeys.set": {
    params: Omit<ModelKeysSetParams, "requestId">
    result: ModelAccountChangeResult
    requestId: true
    errors: "group_not_found" | "model_key_rejected" | "model_provider_unanswered"
  }
  "modelKeys.delete": {
    params: Omit<ModelKeysDeleteParams, "requestId">
    result: ModelAccountChangeResult
    requestId: true
    errors: never
  }
  "computeAccounts.list": {
    params: Record<string, never>
    result: ComputeAccounts
    errors: "compute_storage_unavailable" | "vault_locked"
  }
  "computeAccounts.connect": {
    params: ComputeConnectParams
    result: ComputeAccounts
    errors:
      | "compute_account_refused"
      | "compute_already_connected"
      | "compute_in_use"
      | "compute_key_refused"
      | "compute_no_room"
      | "compute_not_configured"
      | "compute_not_found"
      | "compute_quota"
      | "compute_rejected"
      | "compute_storage_unavailable"
      | "compute_unavailable"
      | "compute_uncertain"
      | "compute_unrecorded"
      | "vault_locked"
  }
  "computeAccounts.disconnect": {
    params: ComputeDisconnectParams
    result: ComputeAccounts
    errors:
      | "compute_account_refused"
      | "compute_in_use"
      | "compute_key_refused"
      | "compute_no_room"
      | "compute_not_configured"
      | "compute_not_found"
      | "compute_quota"
      | "compute_rejected"
      | "compute_storage_unavailable"
      | "compute_unavailable"
      | "compute_uncertain"
      | "compute_unrecorded"
      | "vault_locked"
  }
  "computePrices.list": {
    params: Record<string, never>
    result: ComputePrices
    errors: "compute_not_configured"
  }
  "computeOffers.list": {
    params: ComputeCloudParams
    result: ComputeOffers
    errors:
      | "compute_account_refused"
      | "compute_key_refused"
      | "compute_no_room"
      | "compute_not_configured"
      | "compute_not_connected"
      | "compute_not_found"
      | "compute_quota"
      | "compute_rejected"
      | "compute_storage_unavailable"
      | "compute_unavailable"
      | "compute_uncertain"
      | "vault_locked"
  }
  "computeGroups.list": {
    params: ComputeCloudParams
    result: ComputeGroups
    errors:
      | "compute_account_refused"
      | "compute_key_refused"
      | "compute_no_room"
      | "compute_not_configured"
      | "compute_not_connected"
      | "compute_not_found"
      | "compute_quota"
      | "compute_rejected"
      | "compute_storage_unavailable"
      | "compute_unavailable"
      | "compute_uncertain"
      | "vault_locked"
  }
  "computeGroups.get": {
    params: ComputeGroupParams
    result: ComputeGroup
    errors:
      | "compute_account_refused"
      | "compute_key_refused"
      | "compute_no_room"
      | "compute_not_configured"
      | "compute_not_connected"
      | "compute_not_found"
      | "compute_quota"
      | "compute_rejected"
      | "compute_storage_unavailable"
      | "compute_unavailable"
      | "compute_uncertain"
      | "vault_locked"
  }
  "computeGroups.start": {
    params: ComputeStartParams
    result: ComputeGroup
    errors:
      | "compute_account_refused"
      | "compute_group_differs"
      | "compute_key_refused"
      | "compute_left_running"
      | "compute_no_room"
      | "compute_not_configured"
      | "compute_not_connected"
      | "compute_not_found"
      | "compute_out_of_bounds"
      | "compute_quota"
      | "compute_rejected"
      | "compute_shape_not_offered"
      | "compute_storage_unavailable"
      | "compute_unavailable"
      | "compute_uncertain"
      | "compute_unrecorded"
      | "vault_locked"
  }
  "computeGroups.stop": {
    params: ComputeGroupParams
    result: ComputeStopResult
    errors:
      | "compute_account_refused"
      | "compute_key_refused"
      | "compute_no_room"
      | "compute_not_configured"
      | "compute_not_connected"
      | "compute_not_found"
      | "compute_quota"
      | "compute_rejected"
      | "compute_storage_unavailable"
      | "compute_unavailable"
      | "compute_uncertain"
      | "compute_unrecorded"
      | "vault_locked"
  }
  "computeGroups.listAddresses": {
    params: ComputeGroupParams
    result: ComputeAddresses
    errors:
      | "compute_account_refused"
      | "compute_key_refused"
      | "compute_no_room"
      | "compute_not_configured"
      | "compute_not_connected"
      | "compute_not_found"
      | "compute_quota"
      | "compute_rejected"
      | "compute_storage_unavailable"
      | "compute_unavailable"
      | "compute_uncertain"
      | "vault_locked"
  }
  "computeGroups.runScript": {
    params: ComputeRunParams
    result: ComputeRunResult
    errors:
      | "compute_account_refused"
      | "compute_key_refused"
      | "compute_no_room"
      | "compute_not_configured"
      | "compute_not_connected"
      | "compute_not_found"
      | "compute_out_of_bounds"
      | "compute_quota"
      | "compute_rejected"
      | "compute_storage_unavailable"
      | "compute_unavailable"
      | "compute_uncertain"
      | "compute_unrecorded"
      | "vault_locked"
  }
  "computeJobs.start": {
    params: ComputeStartJobParams
    result: EmptyResult
    errors:
      | "compute_account_refused"
      | "compute_job_differs"
      | "compute_key_refused"
      | "compute_no_room"
      | "compute_not_configured"
      | "compute_not_connected"
      | "compute_not_found"
      | "compute_out_of_bounds"
      | "compute_quota"
      | "compute_rejected"
      | "compute_storage_unavailable"
      | "compute_unavailable"
      | "compute_uncertain"
      | "compute_unrecorded"
      | "vault_locked"
  }
  "computeJobs.get": {
    params: ComputeReadJobParams
    result: ComputeJobRead
    errors:
      | "compute_account_refused"
      | "compute_key_refused"
      | "compute_no_room"
      | "compute_not_configured"
      | "compute_not_connected"
      | "compute_not_found"
      | "compute_out_of_bounds"
      | "compute_quota"
      | "compute_rejected"
      | "compute_storage_unavailable"
      | "compute_unavailable"
      | "compute_uncertain"
      | "vault_locked"
  }
  "computeJobs.stop": {
    params: ComputeJobParams
    result: EmptyResult
    errors:
      | "compute_account_refused"
      | "compute_key_refused"
      | "compute_no_room"
      | "compute_not_configured"
      | "compute_not_connected"
      | "compute_not_found"
      | "compute_out_of_bounds"
      | "compute_quota"
      | "compute_rejected"
      | "compute_storage_unavailable"
      | "compute_unavailable"
      | "compute_uncertain"
      | "compute_unrecorded"
      | "vault_locked"
  }
  "simulators.list": {
    params: Record<string, never>
    result: Simulators
    errors: "simulator_failed"
  }
  "simulators.getScreen": {
    params: SimulatorParams
    result: SimulatorScreen
    errors:
      | "simulator_failed"
      | "simulator_not_found"
      | "simulator_off"
      | "simulator_stopped"
      | "simulators_not_ready"
  }
  "simulators.getPicture": {
    params: SimulatorParams
    result: SimulatorPicture
    errors:
      | "simulator_failed"
      | "simulator_not_found"
      | "simulator_off"
      | "simulator_stopped"
      | "simulators_not_ready"
  }
  "simulators.watch": {
    params: SimulatorParams
    result: LiveFeed
    errors:
      | "simulator_failed"
      | "simulator_not_found"
      | "simulator_off"
      | "simulator_stopped"
      | "simulators_not_ready"
  }
  "simulators.start": {
    params: Omit<SimulatorPowerParams, "requestId">
    result: EmptyResult
    requestId: true
    errors:
      | "simulator_failed"
      | "simulator_not_found"
      | "simulator_stopped"
      | "simulators_not_ready"
  }
  "simulators.stop": {
    params: Omit<SimulatorPowerParams, "requestId">
    result: EmptyResult
    requestId: true
    errors: "simulator_failed" | "simulator_not_found" | "simulators_not_ready"
  }
  "simulators.tap": {
    params: Omit<SimulatorTapParams, "requestId">
    result: SimulatorSpot
    requestId: true
    errors:
      | "simulator_element_gone"
      | "simulator_failed"
      | "simulator_not_found"
      | "simulator_off"
      | "simulator_stopped"
      | "simulator_touch_off"
      | "simulators_not_ready"
  }
  "simulators.drag": {
    params: Omit<SimulatorDragParams, "requestId">
    result: EmptyResult
    requestId: true
    errors:
      | "simulator_failed"
      | "simulator_not_found"
      | "simulator_off"
      | "simulator_stopped"
      | "simulator_touch_off"
      | "simulators_not_ready"
  }
  "simulators.touch": {
    params: Omit<SimulatorTouchParams, "requestId">
    result: EmptyResult
    requestId: true
    errors:
      | "simulator_failed"
      | "simulator_not_found"
      | "simulator_off"
      | "simulator_stopped"
      | "simulator_touch_off"
      | "simulators_not_ready"
  }
  "simulators.fold": {
    params: Omit<SimulatorFoldParams, "requestId">
    result: EmptyResult
    requestId: true
    errors:
      | "simulator_failed"
      | "simulator_not_found"
      | "simulator_off"
      | "simulator_stopped"
      | "simulators_not_ready"
  }
  "simulators.turn": {
    params: Omit<SimulatorTurnParams, "requestId">
    result: EmptyResult
    requestId: true
    errors:
      | "simulator_failed"
      | "simulator_not_found"
      | "simulator_off"
      | "simulator_stopped"
      | "simulators_not_ready"
  }
  "simulators.getLook": {
    params: SimulatorParams
    result: SimulatorLook
    errors:
      | "simulator_failed"
      | "simulator_not_found"
      | "simulator_off"
      | "simulator_stopped"
      | "simulators_not_ready"
  }
  "simulators.setLook": {
    params: Omit<SimulatorSetLookParams, "requestId">
    result: EmptyResult
    requestId: true
    errors:
      | "simulator_failed"
      | "simulator_not_found"
      | "simulator_off"
      | "simulator_stopped"
      | "simulators_not_ready"
  }
  "simulators.type": {
    params: Omit<SimulatorTypeParams, "requestId">
    result: EmptyResult
    requestId: true
    errors:
      | "simulator_failed"
      | "simulator_not_found"
      | "simulator_off"
      | "simulator_stopped"
      | "simulator_touch_off"
      | "simulators_not_ready"
  }
  "simulators.press": {
    params: Omit<SimulatorPressParams, "requestId">
    result: EmptyResult
    requestId: true
    errors:
      | "simulator_failed"
      | "simulator_not_found"
      | "simulator_off"
      | "simulator_stopped"
      | "simulator_touch_off"
      | "simulators_not_ready"
  }
  "simulators.repair": {
    params: Omit<SimulatorPowerParams, "requestId">
    result: EmptyResult
    requestId: true
    errors:
      | "simulator_failed"
      | "simulator_not_found"
      | "simulator_off"
      | "simulator_stopped"
      | "simulator_touch_off"
      | "simulators_not_ready"
  }
  "simulators.install": {
    params: Omit<SimulatorsInstallParams, "requestId">
    result: EmptyResult
    requestId: true
    errors: "simulator_failed" | "simulators_not_ready"
  }
  "simulators.cancelInstall": {
    params: Omit<SimulatorsCancelInstallParams, "requestId">
    result: EmptyResult
    requestId: true
    errors: "simulator_failed"
  }
  "messages.getAccess": {
    params: Record<string, never>
    result: MessagesAccess
    errors: never
  }
  "messages.findPeople": {
    params: MessagesFindPeopleParams
    result: MessagePeople
    errors: "messages_failed" | "messages_not_ready"
  }
  "messages.getPerson": {
    params: MessagesGetPersonParams
    result: MessageContact
    errors: "messages_failed" | "messages_not_ready"
  }
  "messages.listTalks": {
    params: MessagesListTalksParams
    result: MessageTalks
    errors: "messages_failed" | "messages_not_ready"
  }
  "messages.list": {
    params: MessagesListParams
    result: MessageEntries
    errors: "messages_failed" | "messages_nobody_found" | "messages_not_ready"
  }
  "messages.send": {
    params: Omit<MessagesSendParams, "requestId">
    result: MessageSent
    requestId: true
    errors: "messages_not_sent"
  }
}

export const areaMethodNames = {
  AgentAccountsList: "agentAccounts.list",
  AgentAccountsAdd: "agentAccounts.add",
  AgentAccountsRename: "agentAccounts.rename",
  AgentAccountsSetDefault: "agentAccounts.setDefault",
  AgentAccountsSetKey: "agentAccounts.setKey",
  AgentAccountsDelete: "agentAccounts.delete",
  AgentAccountsGetSignInCommand: "agentAccounts.getSignInCommand",
  AwayKeysList: "awayKeys.list",
  AwayKeysSet: "awayKeys.set",
  AwayKeysDelete: "awayKeys.delete",
  AwayKeysLend: "awayKeys.lend",
  SessionCopiesGet: "sessionCopies.get",
  SessionCopiesAdd: "sessionCopies.add",
  SessionCopiesOpen: "sessionCopies.open",
  SessionCopiesClose: "sessionCopies.close",
  SessionCopiesPack: "sessionCopies.pack",
  SessionCopiesDelete: "sessionCopies.delete",
  FolderCallsTake: "folderCalls.take",
  FolderCallsAnswer: "folderCalls.answer",
  SessionPlacesList: "sessionPlaces.list",
  SessionPlacesMove: "sessionPlaces.move",
  HandoversList: "handovers.list",
  HandoversListAsks: "handovers.listAsks",
  HandoversStart: "handovers.start",
  HandoversAccept: "handovers.accept",
  HandoversDecline: "handovers.decline",
  HandoversEnd: "handovers.end",
  AgentsList: "agents.list",
  AgentsListDetails: "agents.listDetails",
  AgentsApplyLaunchSources: "agents.applyLaunchSources",
  AgentsSetLaunchSource: "agents.setLaunchSource",
  AgentsSetNativeHooks: "agents.setNativeHooks",
  AgentsFollow: "agents.follow",
  AgentsListRuntimes: "agents.listRuntimes",
  AgentsCheckRuntimes: "agents.checkRuntimes",
  AgentsUpdateRuntimes: "agents.updateRuntimes",
  AgentsSetExecutablePath: "agents.setExecutablePath",
  AgentsSetEnabled: "agents.setEnabled",
  PhonesGetEndpoint: "phones.getEndpoint",
  PhonesAuthorize: "phones.authorize",
  PhonesGetAuthorization: "phones.getAuthorization",
  PhoneAlertsSet: "phoneAlerts.set",
  PhoneAlertsRemove: "phoneAlerts.remove",
  PairingsCreate: "pairings.create",
  PairingsList: "pairings.list",
  PairingsGet: "pairings.get",
  PairingsApprove: "pairings.approve",
  PairingsDeny: "pairings.deny",
  PairingsCancel: "pairings.cancel",
  PairingsSetLinking: "pairings.setLinking",
  PairingsSetTunnel: "pairings.setTunnel",
  PairingsGetTunnel: "pairings.getTunnel",
  PairingsGetAccountDevices: "pairings.getAccountDevices",
  PairingsSetAccountDevices: "pairings.setAccountDevices",
  MachinesGetOverview: "machines.getOverview",
  PeerGatewaysAdd: "peerGateways.add",
  PeerGatewaysList: "peerGateways.list",
  PeerGatewaysRemove: "peerGateways.remove",
  PeerGatewaysSetRelay: "peerGateways.setRelay",
  PeerGatewaysSetCopied: "peerGateways.setCopied",
  RemoteGatewaysList: "remoteGateways.list",
  RemoteGatewaysAdd: "remoteGateways.add",
  RemoteGatewaysRemove: "remoteGateways.remove",
  RemoteGatewaysGetCredential: "remoteGateways.getCredential",
  SecretsList: "secrets.list",
  SecretsSet: "secrets.set",
  SecretsLend: "secrets.lend",
  SecretsReplace: "secrets.replace",
  SecretsRevoke: "secrets.revoke",
  SecretsDelete: "secrets.delete",
  VaultGetStatus: "vault.getStatus",
  VaultCreate: "vault.create",
  VaultUnlock: "vault.unlock",
  VaultSetPassphrase: "vault.setPassphrase",
  VaultCreateRecoveryCode: "vault.createRecoveryCode",
  VaultConfirmRecoveryCode: "vault.confirmRecoveryCode",
  VaultUnlockWithRecoveryCode: "vault.unlockWithRecoveryCode",
  VaultLock: "vault.lock",
  BoatGetStatus: "boat.getStatus",
  BoatConnect: "boat.connect",
  BoatSignIn: "boat.signIn",
  BoatCancelSignIn: "boat.cancelSignIn",
  BoatDisconnect: "boat.disconnect",
  Agent37GetStatus: "agent37.getStatus",
  Agent37Connect: "agent37.connect",
  Agent37Disconnect: "agent37.disconnect",
  BoxesGetProvider: "boxes.getProvider",
  BoxesSetProvider: "boxes.setProvider",
  WorktreesGetSettings: "worktrees.getSettings",
  WorktreesSetSettings: "worktrees.setSettings",
  WorktreesListSetups: "worktrees.listSetups",
  WorktreesSetSetup: "worktrees.setSetup",
  WorktreesList: "worktrees.list",
  WorktreesGetContents: "worktrees.getContents",
  WorktreesRemove: "worktrees.remove",
  WorktreesRestore: "worktrees.restore",
  MachineFoldersListPlaces: "machineFolders.listPlaces",
  MachineFoldersList: "machineFolders.list",
  MachineFoldersSearch: "machineFolders.search",
  MachineFoldersCreate: "machineFolders.create",
  AwsSetupListProfiles: "awsSetup.listProfiles",
  AwsSetupBegin: "awsSetup.begin",
  AwsSetupGet: "awsSetup.get",
  AwsSetupPlan: "awsSetup.plan",
  AwsSetupGoBack: "awsSetup.goBack",
  AwsSetupApprove: "awsSetup.approve",
  AwsSetupDelete: "awsSetup.delete",
  AwsSetupRetry: "awsSetup.retry",
  AwsSetupClose: "awsSetup.close",
  AwsSetupGetGateway: "awsSetup.getGateway",
  AwsSetupGetTemplate: "awsSetup.getTemplate",
  AwsSignInBegin: "awsSignIn.begin",
  AwsSignInRenew: "awsSignIn.renew",
  AwsSignInGet: "awsSignIn.get",
  AwsSignInAnswer: "awsSignIn.answer",
  AwsSignInCancel: "awsSignIn.cancel",
  BoxesList: "boxes.list",
  BoxesCreate: "boxes.create",
  BoxesEnsure: "boxes.ensure",
  BoxesWake: "boxes.wake",
  BoxesSleep: "boxes.sleep",
  BoxesRename: "boxes.rename",
  BoxesDelete: "boxes.delete",
  BoxesRemove: "boxes.remove",
  BudgetsList: "budgets.list",
  BudgetsSet: "budgets.set",
  BudgetsDelete: "budgets.delete",
  UsageListModelRequests: "usage.listModelRequests",
  UsageGetSummary: "usage.getSummary",
  ModelKeysList: "modelKeys.list",
  ModelKeysSet: "modelKeys.set",
  ModelKeysDelete: "modelKeys.delete",
  ComputeAccountsList: "computeAccounts.list",
  ComputeAccountsConnect: "computeAccounts.connect",
  ComputeAccountsDisconnect: "computeAccounts.disconnect",
  ComputePricesList: "computePrices.list",
  ComputeOffersList: "computeOffers.list",
  ComputeGroupsList: "computeGroups.list",
  ComputeGroupsGet: "computeGroups.get",
  ComputeGroupsStart: "computeGroups.start",
  ComputeGroupsStop: "computeGroups.stop",
  ComputeGroupsListAddresses: "computeGroups.listAddresses",
  ComputeGroupsRunScript: "computeGroups.runScript",
  ComputeJobsStart: "computeJobs.start",
  ComputeJobsGet: "computeJobs.get",
  ComputeJobsStop: "computeJobs.stop",
  SimulatorsList: "simulators.list",
  SimulatorsGetScreen: "simulators.getScreen",
  SimulatorsGetPicture: "simulators.getPicture",
  SimulatorsWatch: "simulators.watch",
  SimulatorsStart: "simulators.start",
  SimulatorsStop: "simulators.stop",
  SimulatorsTap: "simulators.tap",
  SimulatorsDrag: "simulators.drag",
  SimulatorsTouch: "simulators.touch",
  SimulatorsFold: "simulators.fold",
  SimulatorsTurn: "simulators.turn",
  SimulatorsGetLook: "simulators.getLook",
  SimulatorsSetLook: "simulators.setLook",
  SimulatorsType: "simulators.type",
  SimulatorsPress: "simulators.press",
  SimulatorsRepair: "simulators.repair",
  SimulatorsInstall: "simulators.install",
  SimulatorsCancelInstall: "simulators.cancelInstall",
  MessagesGetAccess: "messages.getAccess",
  MessagesFindPeople: "messages.findPeople",
  MessagesGetPerson: "messages.getPerson",
  MessagesListTalks: "messages.listTalks",
  MessagesList: "messages.list",
  MessagesSend: "messages.send",
} as const
export const areaReadyMethods = [
  "agentAccounts.list",
  "agentAccounts.add",
  "agentAccounts.rename",
  "agentAccounts.setDefault",
  "agentAccounts.setKey",
  "agentAccounts.delete",
  "agentAccounts.getSignInCommand",
  "awayKeys.list",
  "awayKeys.set",
  "awayKeys.delete",
  "awayKeys.lend",
  "sessionCopies.get",
  "sessionCopies.add",
  "sessionCopies.open",
  "sessionCopies.close",
  "sessionCopies.pack",
  "sessionCopies.delete",
  "folderCalls.take",
  "folderCalls.answer",
  "sessionPlaces.list",
  "sessionPlaces.move",
  "handovers.list",
  "handovers.listAsks",
  "handovers.start",
  "handovers.accept",
  "handovers.decline",
  "handovers.end",
  "agents.list",
  "agents.listDetails",
  "agents.applyLaunchSources",
  "agents.setLaunchSource",
  "agents.setNativeHooks",
  "agents.follow",
  "agents.listRuntimes",
  "agents.checkRuntimes",
  "agents.updateRuntimes",
  "agents.setExecutablePath",
  "agents.setEnabled",
  "phones.getEndpoint",
  "phones.authorize",
  "phones.getAuthorization",
  "phoneAlerts.set",
  "phoneAlerts.remove",
  "pairings.create",
  "pairings.list",
  "pairings.get",
  "pairings.approve",
  "pairings.deny",
  "pairings.cancel",
  "pairings.setLinking",
  "pairings.setTunnel",
  "pairings.getTunnel",
  "pairings.getAccountDevices",
  "pairings.setAccountDevices",
  "machines.getOverview",
  "peerGateways.add",
  "peerGateways.list",
  "peerGateways.remove",
  "peerGateways.setRelay",
  "peerGateways.setCopied",
  "remoteGateways.list",
  "remoteGateways.add",
  "remoteGateways.remove",
  "remoteGateways.getCredential",
  "secrets.list",
  "secrets.set",
  "secrets.lend",
  "secrets.replace",
  "secrets.revoke",
  "secrets.delete",
  "vault.getStatus",
  "vault.create",
  "vault.unlock",
  "vault.setPassphrase",
  "vault.createRecoveryCode",
  "vault.confirmRecoveryCode",
  "vault.unlockWithRecoveryCode",
  "vault.lock",
  "boat.getStatus",
  "boat.connect",
  "boat.signIn",
  "boat.cancelSignIn",
  "boat.disconnect",
  "agent37.getStatus",
  "agent37.connect",
  "agent37.disconnect",
  "boxes.getProvider",
  "boxes.setProvider",
  "worktrees.getSettings",
  "worktrees.setSettings",
  "worktrees.listSetups",
  "worktrees.setSetup",
  "worktrees.list",
  "worktrees.getContents",
  "worktrees.remove",
  "worktrees.restore",
  "machineFolders.listPlaces",
  "machineFolders.list",
  "machineFolders.search",
  "machineFolders.create",
  "awsSetup.listProfiles",
  "awsSetup.begin",
  "awsSetup.get",
  "awsSetup.plan",
  "awsSetup.goBack",
  "awsSetup.approve",
  "awsSetup.delete",
  "awsSetup.retry",
  "awsSetup.close",
  "awsSetup.getGateway",
  "awsSetup.getTemplate",
  "awsSignIn.begin",
  "awsSignIn.renew",
  "awsSignIn.get",
  "awsSignIn.answer",
  "awsSignIn.cancel",
  "boxes.list",
  "boxes.create",
  "boxes.ensure",
  "boxes.wake",
  "boxes.sleep",
  "boxes.rename",
  "boxes.delete",
  "boxes.remove",
  "budgets.list",
  "budgets.set",
  "budgets.delete",
  "usage.listModelRequests",
  "usage.getSummary",
  "modelKeys.list",
  "modelKeys.set",
  "modelKeys.delete",
  "computeAccounts.list",
  "computeAccounts.connect",
  "computeAccounts.disconnect",
  "computePrices.list",
  "computeOffers.list",
  "computeGroups.list",
  "computeGroups.get",
  "computeGroups.start",
  "computeGroups.stop",
  "computeGroups.listAddresses",
  "computeGroups.runScript",
  "computeJobs.start",
  "computeJobs.get",
  "computeJobs.stop",
  "simulators.list",
  "simulators.getScreen",
  "simulators.getPicture",
  "simulators.watch",
  "simulators.start",
  "simulators.stop",
  "simulators.tap",
  "simulators.drag",
  "simulators.touch",
  "simulators.fold",
  "simulators.turn",
  "simulators.getLook",
  "simulators.setLook",
  "simulators.type",
  "simulators.press",
  "simulators.repair",
  "simulators.install",
  "simulators.cancelInstall",
  "messages.getAccess",
  "messages.findPeople",
  "messages.getPerson",
  "messages.listTalks",
  "messages.list",
  "messages.send",
] as const
export const areaMethodGrants = {
  "agentAccounts.list": "agents.read",
  "agentAccounts.add": "agents.change",
  "agentAccounts.rename": "agents.change",
  "agentAccounts.setDefault": "agents.change",
  "agentAccounts.setKey": "agents.change",
  "agentAccounts.delete": "agents.change",
  "agentAccounts.getSignInCommand": "agents.change",
  "awayKeys.list": "machines.manage",
  "awayKeys.set": "machines.manage",
  "awayKeys.delete": "machines.manage",
  "awayKeys.lend": "machines.manage",
  "sessionCopies.get": "machines.manage",
  "sessionCopies.add": "machines.manage",
  "sessionCopies.open": "machines.manage",
  "sessionCopies.close": "machines.manage",
  "sessionCopies.pack": "machines.manage",
  "sessionCopies.delete": "machines.manage",
  "folderCalls.take": "machines.manage",
  "folderCalls.answer": "machines.manage",
  "sessionPlaces.list": "machines.manage",
  "sessionPlaces.move": "machines.manage",
  "handovers.list": "machines.manage",
  "handovers.listAsks": "machines.manage",
  "handovers.start": "machines.manage",
  "handovers.accept": "machines.manage",
  "handovers.decline": "machines.manage",
  "handovers.end": "machines.manage",
  "agents.list": "agents.read",
  "agents.listDetails": "agents.read",
  "agents.applyLaunchSources": "agents.manage",
  "agents.setLaunchSource": "agents.manage",
  "agents.setNativeHooks": "agents.manage",
  "agents.follow": "agents.read",
  "agents.listRuntimes": "agents.read",
  "agents.checkRuntimes": "agents.manage",
  "agents.updateRuntimes": "agents.manage",
  "agents.setExecutablePath": "agents.manage",
  "agents.setEnabled": "agents.manage",
  "phones.getEndpoint": "machines.read",
  "phones.authorize": "machines.manage",
  "phones.getAuthorization": "machines.manage",
  "phoneAlerts.set": "sessions.read",
  "phoneAlerts.remove": "sessions.read",
  "pairings.create": "machines.manage",
  "pairings.list": "machines.manage",
  "pairings.get": "machines.manage",
  "pairings.approve": "machines.manage",
  "pairings.deny": "machines.manage",
  "pairings.cancel": "machines.manage",
  "pairings.setLinking": "machines.manage",
  "pairings.setTunnel": "machines.manage",
  "pairings.getTunnel": "machines.manage",
  "pairings.getAccountDevices": "machines.manage",
  "pairings.setAccountDevices": "machines.manage",
  "machines.getOverview": "machines.read",
  "peerGateways.add": "machines.manage",
  "peerGateways.list": "machines.manage",
  "peerGateways.remove": "machines.manage",
  "peerGateways.setRelay": "machines.manage",
  "peerGateways.setCopied": "machines.manage",
  "remoteGateways.list": "machines.read",
  "remoteGateways.add": "machines.manage",
  "remoteGateways.remove": "machines.manage",
  "remoteGateways.getCredential": "machines.manage",
  "secrets.list": "account.manage",
  "secrets.set": "account.manage",
  "secrets.lend": "account.manage",
  "secrets.replace": "account.manage",
  "secrets.revoke": "account.manage",
  "secrets.delete": "account.manage",
  "vault.getStatus": "account.manage",
  "vault.create": "account.manage",
  "vault.unlock": "account.manage",
  "vault.setPassphrase": "account.manage",
  "vault.createRecoveryCode": "account.manage",
  "vault.confirmRecoveryCode": "account.manage",
  "vault.unlockWithRecoveryCode": "account.manage",
  "vault.lock": "account.manage",
  "boat.getStatus": "machines.manage",
  "boat.connect": "machines.manage",
  "boat.signIn": "machines.manage",
  "boat.cancelSignIn": "machines.manage",
  "boat.disconnect": "machines.manage",
  "agent37.getStatus": "machines.manage",
  "agent37.connect": "machines.manage",
  "agent37.disconnect": "machines.manage",
  "boxes.getProvider": "machines.manage",
  "boxes.setProvider": "machines.manage",
  "worktrees.getSettings": "machines.manage",
  "worktrees.setSettings": "machines.manage",
  "worktrees.listSetups": "machines.manage",
  "worktrees.setSetup": "machines.manage",
  "worktrees.list": "machines.manage",
  "worktrees.getContents": "machines.manage",
  "worktrees.remove": "machines.manage",
  "worktrees.restore": "machines.manage",
  "machineFolders.listPlaces": "machines.manage",
  "machineFolders.list": "machines.manage",
  "machineFolders.search": "machines.manage",
  "machineFolders.create": "machines.manage",
  "awsSetup.listProfiles": "machines.manage",
  "awsSetup.begin": "machines.manage",
  "awsSetup.get": "machines.manage",
  "awsSetup.plan": "machines.manage",
  "awsSetup.goBack": "machines.manage",
  "awsSetup.approve": "machines.manage",
  "awsSetup.delete": "machines.manage",
  "awsSetup.retry": "machines.manage",
  "awsSetup.close": "machines.manage",
  "awsSetup.getGateway": "machines.manage",
  "awsSetup.getTemplate": "machines.manage",
  "awsSignIn.begin": "machines.manage",
  "awsSignIn.renew": "machines.manage",
  "awsSignIn.get": "machines.manage",
  "awsSignIn.answer": "machines.manage",
  "awsSignIn.cancel": "machines.manage",
  "boxes.list": "machines.manage",
  "boxes.create": "machines.manage",
  "boxes.ensure": "machines.manage",
  "boxes.wake": "machines.manage",
  "boxes.sleep": "machines.manage",
  "boxes.rename": "machines.manage",
  "boxes.delete": "machines.manage",
  "boxes.remove": "machines.manage",
  "budgets.list": "usage.manage",
  "budgets.set": "usage.manage",
  "budgets.delete": "usage.manage",
  "usage.listModelRequests": "usage.manage",
  "usage.getSummary": "usage.manage",
  "modelKeys.list": "account.manage",
  "modelKeys.set": "account.manage",
  "modelKeys.delete": "account.manage",
  "computeAccounts.list": "compute.manage",
  "computeAccounts.connect": "compute.manage",
  "computeAccounts.disconnect": "compute.manage",
  "computePrices.list": "compute.manage",
  "computeOffers.list": "compute.manage",
  "computeGroups.list": "compute.manage",
  "computeGroups.get": "compute.manage",
  "computeGroups.start": "compute.manage",
  "computeGroups.stop": "compute.manage",
  "computeGroups.listAddresses": "compute.manage",
  "computeGroups.runScript": "compute.manage",
  "computeJobs.start": "compute.manage",
  "computeJobs.get": "compute.manage",
  "computeJobs.stop": "compute.manage",
  "simulators.list": "simulators.manage",
  "simulators.getScreen": "simulators.manage",
  "simulators.getPicture": "simulators.manage",
  "simulators.watch": "simulators.manage",
  "simulators.start": "simulators.manage",
  "simulators.stop": "simulators.manage",
  "simulators.tap": "simulators.manage",
  "simulators.drag": "simulators.manage",
  "simulators.touch": "simulators.manage",
  "simulators.fold": "simulators.manage",
  "simulators.turn": "simulators.manage",
  "simulators.getLook": "simulators.manage",
  "simulators.setLook": "simulators.manage",
  "simulators.type": "simulators.manage",
  "simulators.press": "simulators.manage",
  "simulators.repair": "simulators.manage",
  "simulators.install": "simulators.manage",
  "simulators.cancelInstall": "simulators.manage",
  "messages.getAccess": "messages.manage",
  "messages.findPeople": "messages.manage",
  "messages.getPerson": "messages.manage",
  "messages.listTalks": "messages.manage",
  "messages.list": "messages.manage",
  "messages.send": "messages.manage",
} as const
export const areaEventNames = {
  PairingsWaitingChanged: "pairings.waitingChanged",
  RemoteGatewaysListChanged: "remoteGateways.listChanged",
  HandoversListChanged: "handovers.listChanged",
} as const
