/* eslint-disable */
/* Generated from protocol/product/manifest.json. Do not edit. */
import type {
  AccountKeyAcceptReplacedParams,
  AccountKeyApproveParams,
  AccountKeyChangeResult,
  AccountKeyConfirmRequestParams,
  AccountKeyDenyParams,
  AccountKeyListApprovalsParams,
  AccountKeyListApprovalsResult,
  AccountKeyListDevicesParams,
  AccountKeyListDevicesResult,
  AccountKeyListUnlocksParams,
  AccountKeyListUnlocksResult,
  AccountKeyRecoverParams,
  AccountKeyRemoveDeviceParams,
  AccountKeyReplaceCodeParams,
  AccountKeyRequestParams,
  AccountKeySetServerAccessParams,
  AccountKeySignOutDeviceParams,
  AccountKeyStatus,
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
  AgentProfilesDeleteParams,
  AgentProfilesListParams,
  AgentProfilesListResult,
  AgentProfilesSaveParams,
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
  ArtifactCommentResult,
  ArtifactLinkParams,
  ArtifactPlacement,
  ArtifactsAddCommentParams,
  ArtifactsAddReplyParams,
  ArtifactsAddVersionParams,
  ArtifactsAddVersionResult,
  ArtifactsCreateBlankParams,
  ArtifactsCreateParams,
  ArtifactsCreateResult,
  ArtifactsDeleteParams,
  ArtifactsFollowParams,
  ArtifactsFollowed,
  ArtifactsGetParams,
  ArtifactsGetResult,
  ArtifactsListCommentsParams,
  ArtifactsListCommentsResult,
  ArtifactsListParams,
  ArtifactsListRepliesParams,
  ArtifactsListRepliesResult,
  ArtifactsListResult,
  ArtifactsListSessionsParams,
  ArtifactsListSessionsResult,
  ArtifactsListVersionsParams,
  ArtifactsListVersionsResult,
  ArtifactsMarkOpenedParams,
  ArtifactsMarkOpenedResult,
  ArtifactsMoveParams,
  ArtifactsReadParams,
  ArtifactsReadResult,
  ArtifactsRenameParams,
  ArtifactsResolveCommentParams,
  AttachmentsBeginUploadParams,
  AttachmentsBeginUploadResult,
  AttachmentsReadParams,
  AttachmentsWriteUploadParams,
  AttachmentsWriteUploadResult,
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
  ChangesGetGuideParams,
  ChangesGetGuideResult,
  ChangesListParams,
  ChangesListResult,
  ChangesReadFileParams,
  ChangesReadFileResult,
  ChangesSetGuideParams,
  ChangesSetGuideResult,
  CloudBoxCreateResult,
  CloudBoxIdParams,
  CloudBoxResult,
  CloudChoice,
  CloudUsage,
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
  ConnectionAuthenticateParams,
  ConnectionReady,
  ConnectionRefreshParams,
  ConnectorChangeResult,
  ConnectorRefParams,
  ConnectorsAuthorizeResult,
  ConnectorsCreateParams,
  ConnectorsListParams,
  ConnectorsListResult,
  CopiesChangeResult,
  CopiesFindParams,
  CopiesFindResult,
  CopiesListComputersParams,
  CopiesListComputersResult,
  CopiesListParams,
  CopiesListResult,
  CopiesReadParams,
  CopiesReadResult,
  CopiesSetArtifactParams,
  CopiesSetParams,
  CopiesStatus,
  CredentialsCreateLoginCodeResult,
  CredentialsIssueForWindowParams,
  CredentialsIssueParams,
  CredentialsIssueResult,
  CredentialsListParams,
  CredentialsListResult,
  CredentialsRevokeParams,
  CredentialsRevokeResult,
  DecisionHelperSettingsState,
  DecisionsDeleteHelperNoteParams,
  DecisionsDeleteHelperNoteResult,
  DecisionsExplainParams,
  DecisionsExplainResult,
  DecisionsGetHelperParams,
  DecisionsGetHelperQueueParams,
  DecisionsGetHelperQueueResult,
  DecisionsGetOverviewParams,
  DecisionsGetOverviewResult,
  DecisionsListSettledParams,
  DecisionsListSettledResult,
  DecisionsSetAutoPickParams,
  DecisionsSetAutoPickResult,
  DecisionsSetHelperParams,
  DecisionsSetHelperResult,
  DecisionsShowAnywayParams,
  DecisionsShowAnywayResult,
  DocsChangeParams,
  DocsChangeResult,
  DocsGetPartParams,
  DocsGetPartResult,
  DocsGetPersonKeyResult,
  DocsJoinParams,
  DocsJoinResult,
  DocsKeepParams,
  DocsKeepResult,
  DocsLeaveParams,
  DocsSaveVersionParams,
  DocsSaveVersionResult,
  DocsSetPresenceParams,
  EmptyResult,
  EnterpriseCreateInviteParams,
  EnterpriseCreateInviteResult,
  EnterpriseGetInviteResult,
  EnterpriseGetResult,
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
  FolderCallsAnswerParams,
  FolderCallsTakeParams,
  FolderCallsTakeResult,
  FolderChangeResult,
  FolderGrantsListParams,
  FolderGrantsListResult,
  FolderGrantsRevokeParams,
  FolderGrantsRevokeResult,
  FolderGrantsSetParams,
  FolderGrantsSetResult,
  FoldersCreateParams,
  FoldersDeleteParams,
  FoldersListParams,
  FoldersListResult,
  FoldersMoveParams,
  FoldersRenameParams,
  FollowsStopParams,
  GatewayDrainResult,
  GatewayGetActivityResult,
  GatewayGetReachResult,
  GatewaySetAutoContinueParams,
  GatewaySetAutoContinueResult,
  GithubAddCommentParams,
  GithubAddCommentResult,
  GithubAddReactionParams,
  GithubAddReactionResult,
  GithubAppGetParams,
  GithubAppGetResult,
  GithubAppRegisterParams,
  GithubAppRegisterResult,
  GithubConnection,
  GithubGetDescriptionParams,
  GithubGetDescriptionResult,
  GithubGetFeedParams,
  GithubGetFeedResult,
  GithubListCommentsParams,
  GithubListCommentsResult,
  GithubListIssuesParams,
  GithubListIssuesResult,
  GithubListRepositoriesResult,
  GithubRemoveReactionParams,
  GithubRemoveReactionResult,
  GithubSetLiveEventsParams,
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
  HandoverAskList,
  HandoverList,
  HandoverResult,
  HandoversAcceptParams,
  HandoversDeclineParams,
  HandoversEndParams,
  HandoversStartParams,
  InvitesCreateParams,
  InvitesCreateResult,
  InvitesListParams,
  InvitesListResult,
  InvitesRevokeParams,
  IssueProvidersCheckParams,
  IssueProvidersCheckResult,
  IssueProvidersCloseIssueParams,
  IssueProvidersCloseIssueResult,
  IssueSourceResult,
  IssuedCredentialResult,
  IssuesAddCommentParams,
  IssuesAddCommentResult,
  IssuesCallSlotParams,
  IssuesCallSlotResult,
  IssuesCloseSlotParams,
  IssuesCreateParams,
  IssuesCreateResult,
  IssuesFollowParams,
  IssuesFollowed,
  IssuesGetGithubParams,
  IssuesGetGithubResult,
  IssuesGetParams,
  IssuesGetResult,
  IssuesGetSourceParams,
  IssuesGetTextParams,
  IssuesGetTextResult,
  IssuesListChildrenParams,
  IssuesListChildrenResult,
  IssuesListParams,
  IssuesListResult,
  IssuesOpenSlotParams,
  IssuesOpenSlotResult,
  IssuesSetExternalLinkParams,
  IssuesSetExternalLinkResult,
  IssuesSetHelperParams,
  IssuesSetHelperResult,
  IssuesSetLeadParams,
  IssuesSetLeadResult,
  IssuesSetSourceParams,
  IssuesSetStatusParams,
  IssuesSetStatusResult,
  IssuesSyncSourceParams,
  IssuesSyncSourceResult,
  IssuesUpdateParams,
  IssuesUpdateResult,
  LibraryChangeResult,
  LinkedFolder,
  LinkedFolderList,
  LinkedFoldersAddParams,
  LinkedFoldersListParams,
  LinkedFoldersRemoveParams,
  LiveFeed,
  MachineEntry,
  MachineFoldersCreateParams,
  MachineFoldersListParams,
  MachineFoldersListPlacesResult,
  MachineFoldersListResult,
  MachineFoldersSearchParams,
  MachineFoldersSearchResult,
  MachinesGetOverviewResult,
  McpAppsCallToolParams,
  McpAppsCallToolResult,
  McpAppsGetResourceParams,
  McpAppsGetResourceResult,
  McpAppsReleaseParams,
  McpAppsSendMessageParams,
  McpAppsSendMessageResult,
  McpAppsSetModelContextParams,
  McpServersAuthorizeParams,
  McpServersAuthorizeResult,
  McpServersCheckParams,
  McpServersCheckResult,
  McpServersDeleteParams,
  McpServersListResult,
  McpServersRevokeParams,
  McpServersRevokeResult,
  McpServersSaveParams,
  McpServersWriteResult,
  ModelAccountChangeResult,
  ModelAccountView,
  ModelKeysDeleteParams,
  ModelKeysListParams,
  ModelKeysSetParams,
  NessaCloudDeadLettersResult,
  NessaCloudHooksListResult,
  NessaCloudStatus,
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
  PageArtifactResult,
  PageChangeResult,
  PagePersonResult,
  PagesCloseDraftParams,
  PagesCopyParams,
  PagesCreateArtifactParams,
  PagesDeleteParams,
  PagesDeleteResult,
  PagesFindByArtifactParams,
  PagesFindByArtifactResult,
  PagesGetParams,
  PagesGetResult,
  PagesGetStandingParams,
  PagesGetStandingResult,
  PagesInviteParams,
  PagesListParams,
  PagesListPeopleParams,
  PagesListPeopleResult,
  PagesListReleasesParams,
  PagesListReleasesResult,
  PagesListResult,
  PagesListSavesParams,
  PagesListSavesResult,
  PagesListVisitsParams,
  PagesListVisitsResult,
  PagesPublishDraftParams,
  PagesPublishParams,
  PagesRemovePersonParams,
  PagesRemovePersonResult,
  PagesReplaceLinkParams,
  PagesRestoreReleaseParams,
  PagesRestoreSaveParams,
  PagesRestoreSaveResult,
  PagesSetAccessParams,
  PagesSetLiveParams,
  PagesSetOptionsParams,
  PagesSetRoleParams,
  PagesSetServerUnlockParams,
  PagesUnpublishParams,
  PairingInvitationParams,
  PairingOwnerStatus,
  PairingsApproveParams,
  PairingsApproveResult,
  PairingsCreateParams,
  PairingsCreateResult,
  PairingsGetTunnelResult,
  PairingsListResult,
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
  PeopleRemoveParams,
  PeopleRenameParams,
  PeopleRenameResult,
  PeopleRestoreParams,
  PeopleSetRoleParams,
  PermissionRulesListParams,
  PermissionRulesListResult,
  PermissionRulesRevokeParams,
  PermissionRulesRevokeResult,
  PersonChangeResult,
  PhoneAuthorizationStatus,
  PhoneDiscovery,
  PhonesAuthorizeParams,
  PhonesGetAuthorizationParams,
  PhonesGetEndpointParams,
  PluginPackageResult,
  PluginRecord,
  PluginReview,
  PluginsBeginTransferParams,
  PluginsBeginTransferResult,
  PluginsCreateStarterParams,
  PluginsGetCatalogPackageParams,
  PluginsGetPackageParams,
  PluginsGetPermissionsParams,
  PluginsGetPermissionsResult,
  PluginsInstallParams,
  PluginsInstallResult,
  PluginsIssueCredentialParams,
  PluginsIssueCredentialResult,
  PluginsListCatalogResult,
  PluginsListResult,
  PluginsListTrustedResult,
  PluginsReadTransferParams,
  PluginsReadTransferResult,
  PluginsReviewParams,
  PluginsRevokeCredentialsParams,
  PluginsRevokeCredentialsResult,
  PluginsRevokeTrustParams,
  PluginsRevokeTrustResult,
  PluginsSetPermissionParams,
  PluginsSetPermissionResult,
  PluginsSetPinnedParams,
  PluginsSetPinnedResult,
  PluginsSetSourceBlockedParams,
  PluginsSetSourceBlockedResult,
  PluginsSetVersionApprovedParams,
  PluginsSetVersionApprovedResult,
  PluginsStopSessionsParams,
  PluginsStopSessionsResult,
  PluginsUninstallParams,
  PluginsUninstallResult,
  PluginsUpdateParams,
  PluginsUpdateResult,
  PluginsWriteTransferParams,
  PluginsWriteTransferResult,
  PreviewOpenResult,
  PreviewsOpenParams,
  ProfileChangeResult,
  ProfileConnectorParams,
  ProjectsChangeRuleParams,
  ProjectsChangeRuleResult,
  ProjectsCreateParams,
  ProjectsCreateResult,
  ProjectsGetIconParams,
  ProjectsGetIconResult,
  ProjectsListParams,
  ProjectsListResult,
  ProjectsListRulesParams,
  ProjectsListRulesResult,
  ProjectsPackFolderParams,
  ProjectsPackFolderResult,
  ProjectsReadFolderPackParams,
  ProjectsReadFolderPackResult,
  ProjectsSetCoordinatorParams,
  ProjectsSetCoordinatorResult,
  ProjectsSetDefaultsParams,
  ProjectsSetDefaultsResult,
  ProjectsSetHomeParams,
  ProjectsSetHomeResult,
  ProjectsWriteFolderPackParams,
  ProjectsWriteFolderPackResult,
  QuestionsAnswerParams,
  QuestionsReadParams,
  QuestionsReadResult,
  RecordsDeleteParams,
  RecordsDeleteResult,
  RecordsFollowParams,
  RecordsGetParams,
  RecordsGetResult,
  RecordsListParams,
  RecordsListResult,
  RecordsSetParams,
  RecordsSetResult,
  RemoteGateway,
  RemoteGatewaysAddParams,
  RemoteGatewaysGetCredentialResult,
  RemoteGatewaysListResult,
  RemoteIdParams,
  ReplyStyles,
  ReplyStylesGetParams,
  ReplyStylesSetParams,
  ReviewsAnswerParams,
  ReviewsCancelParams,
  ReviewsReadParams,
  ReviewsReadResult,
  SecretDeleteParams,
  SecretLendParams,
  SecretSetParams,
  Secrets,
  ServerHealthResult,
  SessionCommandReceipt,
  SessionCopiesAddParams,
  SessionCopiesCloseParams,
  SessionCopiesDeleteParams,
  SessionCopiesGetParams,
  SessionCopiesOpenParams,
  SessionCopiesPackParams,
  SessionCopiesPackResult,
  SessionCopy,
  SessionCreateResult,
  SessionEarlier,
  SessionEvent,
  SessionIdentity,
  SessionMessageReceipt,
  SessionMutationResult,
  SessionPlaceList,
  SessionPlacesMoveParams,
  SessionPlacesMoveResult,
  SessionReceipt,
  SessionSendParams,
  SessionView,
  SessionViewFollowed,
  SessionsAddNoteParams,
  SessionsArchiveParams,
  SessionsCloseParams,
  SessionsCreateParams,
  SessionsDeleteParams,
  SessionsFollowListParams,
  SessionsFollowParams,
  SessionsFollowViewParams,
  SessionsForkParams,
  SessionsGetActiveTurnResult,
  SessionsGetCatalogEntryParams,
  SessionsGetCatalogEntryResult,
  SessionsGetCatalogHeadParams,
  SessionsGetCatalogHeadResult,
  SessionsGetEarlierParams,
  SessionsGetIdentityParams,
  SessionsGetNoteParams,
  SessionsGetNoteResult,
  SessionsGetParams,
  SessionsGetReceiptParams,
  SessionsGetReceiptResult,
  SessionsGetRecordsHeadParams,
  SessionsGetRecordsHeadResult,
  SessionsGetTranscriptParams,
  SessionsGetWebhookCursorParams,
  SessionsGetWebhookCursorResult,
  SessionsListAllParams,
  SessionsListAllResult,
  SessionsListCatalogParams,
  SessionsListCatalogResult,
  SessionsListDecisionsParams,
  SessionsListDecisionsResult,
  SessionsListFollowed,
  SessionsListParams,
  SessionsListRecordsParams,
  SessionsListRecordsResult,
  SessionsListResult,
  SessionsRemoveCompanionParams,
  SessionsRenameParams,
  SessionsReorderTurnsParams,
  SessionsReorderTurnsResult,
  SessionsResetSandboxParams,
  SessionsResetSandboxResult,
  SessionsResetWebhookCursorParams,
  SessionsResetWebhookCursorResult,
  SessionsSearchTranscriptParams,
  SessionsSetAgentParams,
  SessionsSetAgentResult,
  SessionsSetApprovalModeParams,
  SessionsSetApprovalModeResult,
  SessionsSetCompanionParams,
  SessionsSetModelParams,
  SessionsSetModelResult,
  SessionsSetProfileParams,
  SessionsStartFreshParams,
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
  SimulatorDragParams,
  SimulatorParams,
  SimulatorPicture,
  SimulatorPowerParams,
  SimulatorPressParams,
  SimulatorScreen,
  SimulatorTapParams,
  SimulatorTypeParams,
  Simulators,
  SimulatorsCancelInstallParams,
  SimulatorsInstallParams,
  StepAgents,
  StepAgentsGetParams,
  StepAgentsSetParams,
  TerminalResumeState,
  TerminalViewParams,
  TerminalsCloseParams,
  TerminalsDeleteSavedParams,
  TerminalsDetachParams,
  TerminalsGetHistoryParams,
  TerminalsGetTextParams,
  TerminalsGetTextResult,
  TerminalsListResult,
  TerminalsOpenParams,
  TerminalsOpenResult,
  TerminalsRenameParams,
  TerminalsSetResumeSettingsParams,
  TerminalsWriteParams,
  TranscriptAttachmentRange,
  TranscriptPage,
  TurnFollowed,
  TurnsFollowViewParams,
  TurnsRemoveParams,
  TurnsStopParams,
  UsageGetSummaryParams,
  UsageGetSummaryResult,
  UsageListModelRequestsParams,
  UsageListModelRequestsResult,
  VaultPassphraseChangeStatus,
  VaultPassphraseParams,
  VaultRecoveryCode,
  VaultRecoveryCodeParams,
  VaultStatus,
  VisitorsAttestParams,
  VisitorsAttestResult,
  VisitorsListOffersResult,
  VoiceCall,
  VoiceCallLeaseParams,
  VoiceCallToolParams,
  VoiceCallToolResult,
  VoiceRenewCallResult,
  VoiceSetKeyParams,
  VoiceStartCallParams,
  VoiceStatus,
  WebhooksCreateParams,
  WebhooksCreateResult,
  WebhooksRemoveDeadLetterParams,
  WebhooksRevokeParams,
  WebhooksSetSigningSecretParams,
  WindowAnswerParams,
  WindowAnswerResult,
  WindowArrangeParams,
  WindowClosePaneParams,
  WindowOpenTabParams,
  WindowOpenTabResult,
  WindowPublishParams,
  WindowPublishResult,
  WindowShowParams,
  WindowShowResult,
  WorkflowRun,
  WorkflowRunChangeParams,
  WorkflowRunParams,
  WorkflowRunSummary,
  WorkflowRunsAnswerParams,
  WorkflowRunsFollowListParams,
  WorkflowRunsFollowViewParams,
  WorkflowRunsGetStepParams,
  WorkflowRunsGetStepResult,
  WorkflowRunsListParams,
  WorkflowRunsListResult,
  WorkflowRunsStartParams,
  WorkflowsDeleteParams,
  WorkflowsFollowListParams,
  WorkflowsGetParams,
  WorkflowsGetResult,
  WorkflowsListResult,
  WorkflowsRunScriptParams,
  WorkflowsRunScriptResult,
  WorkflowsSaveParams,
  WorkflowsSaveResult,
  WorkspaceControlResult,
  WorkspaceReadResult,
} from "./product.js"

/** Every product method by its wire name, with the params it takes and what it answers. Where requestId is true, the request id belongs to the call and is not among the params. Errors are the codes the method adds to the shared refusals; without them, its codes are not listed yet. A follow tells changes of the type named by change. */
export interface ProductMethods {
  "connection.authenticate": {
    params: ConnectionAuthenticateParams
    result: ConnectionReady
  }
  "connection.get": { params: Record<string, never>; result: ConnectionReady }
  "connection.refresh": { params: ConnectionRefreshParams; result: ConnectionReady }
  "gateway.getHealth": {
    params: Record<string, never>
    result: ServerHealthResult
    errors: never
  }
  "gateway.getReach": {
    params: Record<string, never>
    result: GatewayGetReachResult
    errors: never
  }
  "issueProviders.closeIssue": {
    params: IssueProvidersCloseIssueParams
    result: IssueProvidersCloseIssueResult
    errors: never
  }
  "issueProviders.check": {
    params: IssueProvidersCheckParams
    result: IssueProvidersCheckResult
    errors: "audit_unavailable"
  }
  "gateway.getActivity": {
    params: Record<string, never>
    result: GatewayGetActivityResult
    errors: never
  }
  "gateway.drain": {
    params: Record<string, never>
    result: GatewayDrainResult
    errors: never
  }
  "gateway.reopen": { params: Record<string, never>; result: EmptyResult; errors: never }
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
  "sessions.create": {
    params: Omit<SessionsCreateParams, "requestId">
    result: SessionCreateResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "submission_unresolved"
      | "project_not_found"
      | "plugin_limit_reached"
      | "revoked"
      | "owner_required"
      | "profile_required"
      | "profile_not_usable"
      | "model_account_missing"
      | "drive_policy_unenforceable"
      | "approval_mode_not_applied"
      | "model_change_not_applied"
      | "turn_running"
  }
  "sessions.get": {
    params: SessionsGetParams
    result: SessionView
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "profile_required"
      | "profile_not_usable"
      | "model_account_missing"
      | "owner_required"
      | "revoked"
  }
  "sessions.getRecordsHead": {
    params: SessionsGetRecordsHeadParams
    result: SessionsGetRecordsHeadResult
    errors:
      | "wrong_owner"
      | "wrong_receiver"
      | "stale_epoch"
      | "unverifiable"
      | "identity_changed"
      | "read_timeout"
      | "history_pruned"
      | "record_too_large"
      | "source_preparing"
  }
  "sessions.listRecords": {
    params: SessionsListRecordsParams
    result: SessionsListRecordsResult
    errors:
      | "wrong_owner"
      | "wrong_receiver"
      | "stale_epoch"
      | "unverifiable"
      | "identity_changed"
      | "read_timeout"
      | "history_pruned"
      | "record_too_large"
      | "source_preparing"
  }
  "sessions.list": {
    params: SessionsListParams
    result: SessionsListResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_setup_changed"
  }
  "sessions.listAll": {
    params: SessionsListAllParams
    result: SessionsListAllResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_setup_changed"
  }
  "sessions.send": {
    params: Omit<SessionSendParams, "requestId">
    result: SessionReceipt
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "submission_unresolved"
      | "steering_unconfirmed"
      | "revoked"
      | "revoked_after_save"
      | "unavailable_after_save"
      | "share_comment_only"
      | "stale_permission"
      | "ask_not_settled"
      | "selection_changed"
      | "turn_running"
      | "approval_mode_not_applied"
      | "model_change_not_applied"
      | "profile_required"
      | "profile_not_usable"
      | "owner_required"
      | "model_account_missing"
      | "drive_policy_unenforceable"
      | "plugin_limit_reached"
      | "image_input_unsupported"
      | "attachment_not_found"
      | "attachment_unavailable"
      | "comment_target_gone"
      | "note_limit_reached"
      | "output_limit_reached"
  }
  "sessions.steer": {
    params: Omit<SessionSendParams, "requestId">
    result: SessionReceipt
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "submission_unresolved"
      | "steering_unconfirmed"
      | "revoked"
      | "revoked_after_save"
      | "unavailable_after_save"
      | "share_comment_only"
      | "stale_permission"
      | "ask_not_settled"
      | "selection_changed"
      | "turn_running"
      | "approval_mode_not_applied"
      | "model_change_not_applied"
      | "profile_required"
      | "profile_not_usable"
      | "owner_required"
      | "model_account_missing"
      | "drive_policy_unenforceable"
      | "plugin_limit_reached"
      | "image_input_unsupported"
      | "attachment_not_found"
      | "attachment_unavailable"
      | "comment_target_gone"
      | "note_limit_reached"
      | "output_limit_reached"
  }
  "turns.remove": {
    params: Omit<TurnsRemoveParams, "requestId">
    result: SessionMutationResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
  }
  "turns.stop": {
    params: Omit<TurnsStopParams, "requestId">
    result: SessionCommandReceipt
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "submission_unresolved"
      | "steering_unconfirmed"
      | "turn_running"
      | "revoked"
      | "revoked_after_save"
      | "unavailable_after_save"
      | "share_comment_only"
  }
  "sessions.getReceipt": {
    params: SessionsGetReceiptParams
    result: SessionsGetReceiptResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_closed"
      | "session_setup_changed"
      | "agent_unavailable"
      | "agent_operation_failed"
      | "revoked"
      | "share_comment_only"
      | "submission_unresolved"
      | "project_not_found"
  }
  "sessions.addNote": {
    params: Omit<SessionsAddNoteParams, "requestId">
    result: SessionMessageReceipt
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "note_limit_reached"
      | "revoked"
      | "share_comment_only"
  }
  "sessions.getNote": {
    params: SessionsGetNoteParams
    result: SessionsGetNoteResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_closed"
      | "session_setup_changed"
      | "agent_unavailable"
      | "agent_operation_failed"
      | "revoked"
      | "share_comment_only"
  }
  "reviews.answer": {
    params: Omit<ReviewsAnswerParams, "requestId">
    result: SessionMutationResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "stale_permission"
      | "submission_unresolved"
      | "revoked"
      | "share_comment_only"
  }
  "reviews.read": {
    params: ReviewsReadParams
    result: ReviewsReadResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_closed"
      | "session_setup_changed"
      | "agent_unavailable"
      | "agent_operation_failed"
      | "revoked"
      | "share_comment_only"
      | "stale_permission"
  }
  "questions.read": {
    params: QuestionsReadParams
    result: QuestionsReadResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_closed"
      | "session_setup_changed"
      | "agent_unavailable"
      | "agent_operation_failed"
      | "revoked"
      | "share_comment_only"
      | "stale_permission"
  }
  "questions.answer": {
    params: Omit<QuestionsAnswerParams, "requestId">
    result: SessionMutationResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "stale_permission"
      | "submission_unresolved"
      | "revoked"
      | "share_comment_only"
  }
  "reviews.cancel": {
    params: Omit<ReviewsCancelParams, "requestId">
    result: SessionMutationResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "stale_permission"
      | "submission_unresolved"
      | "revoked"
      | "share_comment_only"
  }
  "sessions.close": {
    params: Omit<SessionsCloseParams, "requestId">
    result: SessionMutationResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "attachment_cleanup_unavailable"
  }
  "sessions.archive": {
    params: Omit<SessionsArchiveParams, "requestId">
    result: SessionMutationResult
    requestId: true
  }
  "sessions.unarchive": {
    params: Omit<SessionsArchiveParams, "requestId">
    result: SessionMutationResult
    requestId: true
  }
  "sessions.setCompanion": {
    params: Omit<SessionsSetCompanionParams, "requestId">
    result: SessionMutationResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "plugin_limit_reached"
  }
  "sessions.removeCompanion": {
    params: Omit<SessionsRemoveCompanionParams, "requestId">
    result: SessionMutationResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
  }
  "sessions.rename": {
    params: Omit<SessionsRenameParams, "requestId">
    result: SessionMutationResult
    requestId: true
  }
  "sessions.listDecisions": {
    params: SessionsListDecisionsParams
    result: SessionsListDecisionsResult
  }
  "decisions.setAutoPick": {
    params: DecisionsSetAutoPickParams
    result: DecisionsSetAutoPickResult
  }
  "decisions.explain": { params: DecisionsExplainParams; result: DecisionsExplainResult }
  "decisions.listSettled": {
    params: DecisionsListSettledParams
    result: DecisionsListSettledResult
  }
  "decisions.getOverview": {
    params: DecisionsGetOverviewParams
    result: DecisionsGetOverviewResult
  }
  "decisions.getHelper": {
    params: DecisionsGetHelperParams
    result: DecisionHelperSettingsState
  }
  "decisions.setHelper": {
    params: DecisionsSetHelperParams
    result: DecisionsSetHelperResult
  }
  "decisions.getHelperQueue": {
    params: DecisionsGetHelperQueueParams
    result: DecisionsGetHelperQueueResult
  }
  "decisions.showAnyway": {
    params: DecisionsShowAnywayParams
    result: DecisionsShowAnywayResult
  }
  "decisions.deleteHelperNote": {
    params: DecisionsDeleteHelperNoteParams
    result: DecisionsDeleteHelperNoteResult
  }
  "projects.listRules": {
    params: ProjectsListRulesParams
    result: ProjectsListRulesResult
  }
  "projects.changeRule": {
    params: ProjectsChangeRuleParams
    result: ProjectsChangeRuleResult
  }
  "sessions.delete": {
    params: Omit<SessionsDeleteParams, "requestId">
    result: SessionMutationResult
    requestId: true
  }
  "sessions.reorderTurns": {
    params: Omit<SessionsReorderTurnsParams, "requestId">
    result: SessionsReorderTurnsResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "submission_unresolved"
  }
  "artifacts.read": {
    params: ArtifactsReadParams
    result: ArtifactsReadResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "attachment_not_found"
      | "attachment_unavailable"
      | "artifact_not_found"
  }
  "artifacts.get": {
    params: ArtifactsGetParams
    result: ArtifactsGetResult
    errors: "artifact_not_found" | "session_not_found"
  }
  "artifacts.listVersions": {
    params: ArtifactsListVersionsParams
    result: ArtifactsListVersionsResult
    errors: "artifact_not_found" | "session_not_found"
  }
  "artifacts.list": {
    params: ArtifactsListParams
    result: ArtifactsListResult
    errors: never
  }
  "artifacts.markOpened": {
    params: ArtifactsMarkOpenedParams
    result: ArtifactsMarkOpenedResult
    errors: "artifact_not_found" | "session_not_found"
  }
  "artifacts.addVersion": {
    params: Omit<ArtifactsAddVersionParams, "requestId">
    result: ArtifactsAddVersionResult
    requestId: true
    errors:
      | "artifact_not_found"
      | "session_not_found"
      | "capabilities_refused"
      | "quota"
      | "replace_required"
      | "not_a_document"
      | "version_limit_reached"
      | "attachment_not_found"
  }
  "artifacts.create": {
    params: Omit<ArtifactsCreateParams, "requestId">
    result: ArtifactsCreateResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "session_unreadable"
      | "session_setup_changed"
      | "session_limit_reached"
      | "session_closed"
      | "audit_unavailable"
      | "approval_mode_uncertain"
      | "agent_unsupported"
      | "agent_not_configured"
      | "agent_unavailable"
      | "agent_operation_failed"
      | "agent_startup_deadline"
      | "agent_sign_in_required"
      | "agent_exited"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "sandbox_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "environment_not_configured"
      | "environment_unavailable"
      | "project_not_found"
      | "owner_required"
      | "plugin_limit_reached"
      | "revoked"
      | "submission_unresolved"
      | "replace_required"
      | "version_limit_reached"
      | "artifact_limit_reached"
      | "output_limit_reached"
  }
  "window.openTab": { params: WindowOpenTabParams; result: WindowOpenTabResult }
  "records.list": {
    params: RecordsListParams
    result: RecordsListResult
    errors: "plugin_not_installed"
  }
  "records.follow": {
    params: RecordsFollowParams
    result: EmptyResult
    change: PluginRecord
    errors: "follow_limit_reached"
  }
  "records.get": { params: RecordsGetParams; result: RecordsGetResult; errors: never }
  "records.set": {
    params: RecordsSetParams
    result: RecordsSetResult
    errors: "plugin_not_installed" | "record_limit_reached"
  }
  "records.delete": {
    params: RecordsDeleteParams
    result: RecordsDeleteResult
    errors: "plugin_not_installed" | "audit_unavailable"
  }
  "window.show": {
    params: WindowShowParams
    result: WindowShowResult
    errors: "not_found"
  }
  "artifacts.listComments": {
    params: ArtifactsListCommentsParams
    result: ArtifactsListCommentsResult
    errors: "artifact_not_found" | "session_not_found"
  }
  "artifacts.listReplies": {
    params: ArtifactsListRepliesParams
    result: ArtifactsListRepliesResult
    errors: "artifact_not_found" | "session_not_found" | "comment_target_gone"
  }
  "artifacts.addComment": {
    params: Omit<ArtifactsAddCommentParams, "requestId">
    result: ArtifactCommentResult
    requestId: true
    errors:
      | "artifact_not_found"
      | "session_not_found"
      | "capabilities_refused"
      | "comment_target_gone"
      | "quota"
      | "rate_limited"
  }
  "artifacts.addReply": {
    params: Omit<ArtifactsAddReplyParams, "requestId">
    result: ArtifactCommentResult
    requestId: true
    errors:
      | "artifact_not_found"
      | "session_not_found"
      | "capabilities_refused"
      | "comment_target_gone"
      | "quota"
      | "rate_limited"
  }
  "artifacts.resolveComment": {
    params: Omit<ArtifactsResolveCommentParams, "requestId">
    result: ArtifactCommentResult
    requestId: true
    errors:
      | "artifact_not_found"
      | "session_not_found"
      | "capabilities_refused"
      | "comment_target_gone"
      | "rate_limited"
  }
  "attachments.beginUpload": {
    params: Omit<AttachmentsBeginUploadParams, "requestId">
    result: AttachmentsBeginUploadResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "image_input_unsupported"
      | "attachment_limit_reached"
      | "audit_unavailable"
  }
  "attachments.writeUpload": {
    params: AttachmentsWriteUploadParams
    result: AttachmentsWriteUploadResult
    errors:
      | "upload_ticket_invalid"
      | "upload_failed"
      | "image_input_unsupported"
      | "unsupported_image"
      | "image_too_large"
      | "audit_unavailable"
  }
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
  "follows.stop": { params: FollowsStopParams; result: EmptyResult; errors: never }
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
  "sessions.setApprovalMode": {
    params: Omit<SessionsSetApprovalModeParams, "requestId">
    result: SessionsSetApprovalModeResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "approval_mode_not_applied"
      | "model_change_not_applied"
  }
  "gateway.setAutoContinue": {
    params: Omit<GatewaySetAutoContinueParams, "requestId">
    result: GatewaySetAutoContinueResult
    requestId: true
    errors: never
  }
  "sessions.getCatalogHead": {
    params: SessionsGetCatalogHeadParams
    result: SessionsGetCatalogHeadResult
    errors:
      | "wrong_owner"
      | "wrong_receiver"
      | "stale_epoch"
      | "unverifiable"
      | "identity_changed"
      | "read_timeout"
      | "source_unavailable"
      | "oversized_entry"
  }
  "sessions.listCatalog": {
    params: SessionsListCatalogParams
    result: SessionsListCatalogResult
    errors:
      | "wrong_owner"
      | "wrong_receiver"
      | "stale_epoch"
      | "unverifiable"
      | "identity_changed"
      | "read_timeout"
      | "source_unavailable"
      | "oversized_entry"
  }
  "sessions.getCatalogEntry": {
    params: SessionsGetCatalogEntryParams
    result: SessionsGetCatalogEntryResult
    errors:
      | "wrong_owner"
      | "wrong_receiver"
      | "stale_epoch"
      | "unverifiable"
      | "identity_changed"
      | "read_timeout"
      | "source_unavailable"
      | "oversized_entry"
  }
  "mcpApps.callTool": {
    params: Omit<McpAppsCallToolParams, "requestId">
    result: McpAppsCallToolResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "session_unreadable"
      | "session_setup_changed"
      | "session_limit_reached"
      | "session_closed"
      | "audit_unavailable"
      | "approval_mode_uncertain"
      | "agent_unsupported"
      | "agent_not_configured"
      | "agent_unavailable"
      | "agent_operation_failed"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "sandbox_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "environment_not_configured"
      | "environment_unavailable"
      | "mcp_app_unknown"
      | "mcp_server_mismatch"
      | "mcp_cancelled"
      | "mcp_tool_not_for_app"
      | "mcp_request_too_large"
      | "mcp_approval_denied"
      | "mcp_approval_expired"
      | "mcp_server_unavailable"
      | "mcp_timed_out"
      | "mcp_result_too_large"
      | "mcp_unreachable"
      | "mcp_unauthorized"
      | "mcp_insufficient_scope"
      | "mcp_remote_error"
  }
  "mcpApps.getResource": {
    params: Omit<McpAppsGetResourceParams, "requestId">
    result: McpAppsGetResourceResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "session_unreadable"
      | "session_setup_changed"
      | "session_limit_reached"
      | "session_closed"
      | "audit_unavailable"
      | "approval_mode_uncertain"
      | "agent_unsupported"
      | "agent_not_configured"
      | "agent_unavailable"
      | "agent_operation_failed"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "sandbox_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "environment_not_configured"
      | "environment_unavailable"
      | "mcp_app_unknown"
      | "mcp_server_mismatch"
      | "mcp_cancelled"
      | "mcp_server_unavailable"
      | "mcp_timed_out"
      | "mcp_result_too_large"
      | "mcp_unreachable"
      | "mcp_unauthorized"
      | "mcp_insufficient_scope"
      | "mcp_remote_error"
  }
  "mcpApps.release": {
    params: Omit<McpAppsReleaseParams, "requestId">
    result: SessionMutationResult
    requestId: true
    errors: "session_not_found" | "session_deleted" | "session_setup_changed"
  }
  "mcpApps.sendMessage": {
    params: Omit<McpAppsSendMessageParams, "requestId">
    result: McpAppsSendMessageResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "session_unreadable"
      | "session_setup_changed"
      | "session_limit_reached"
      | "session_closed"
      | "audit_unavailable"
      | "approval_mode_uncertain"
      | "agent_unsupported"
      | "agent_not_configured"
      | "agent_unavailable"
      | "agent_operation_failed"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "sandbox_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "environment_not_configured"
      | "environment_unavailable"
      | "mcp_app_unknown"
      | "mcp_server_mismatch"
      | "mcp_cancelled"
      | "mcp_request_too_large"
      | "mcp_approval_denied"
      | "mcp_approval_expired"
      | "turn_running"
      | "submission_unresolved"
      | "approval_mode_not_applied"
      | "model_change_uncertain"
      | "agent_exited"
      | "context_not_restored"
      | "profile_required"
      | "profile_not_usable"
      | "model_account_missing"
      | "plugin_limit_reached"
      | "revoked"
  }
  "mcpApps.setModelContext": {
    params: Omit<McpAppsSetModelContextParams, "requestId">
    result: SessionMutationResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "session_unreadable"
      | "session_setup_changed"
      | "session_limit_reached"
      | "session_closed"
      | "audit_unavailable"
      | "approval_mode_uncertain"
      | "agent_unsupported"
      | "agent_not_configured"
      | "agent_unavailable"
      | "agent_operation_failed"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "sandbox_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "environment_not_configured"
      | "environment_unavailable"
      | "mcp_app_unknown"
      | "mcp_server_mismatch"
      | "mcp_cancelled"
      | "mcp_request_too_large"
  }
  "mcpServers.list": {
    params: Record<string, never>
    result: McpServersListResult
    errors: "mcp_config_invalid" | "mcp_config_too_large" | "mcp_config_unavailable"
  }
  "mcpServers.save": {
    params: McpServersSaveParams
    result: McpServersWriteResult
    errors:
      | "mcp_server_invalid"
      | "mcp_server_reserved_name"
      | "mcp_server_not_found"
      | "mcp_config_moved"
      | "mcp_config_invalid"
      | "mcp_config_too_large"
      | "mcp_config_unavailable"
      | "audit_unavailable"
      | "mcp_server_stopping"
      | "mcp_server_authorization_held"
  }
  "mcpServers.delete": {
    params: McpServersDeleteParams
    result: McpServersWriteResult
    errors:
      | "mcp_server_reserved_name"
      | "mcp_server_not_found"
      | "mcp_config_moved"
      | "mcp_config_invalid"
      | "mcp_config_too_large"
      | "mcp_config_unavailable"
      | "audit_unavailable"
      | "mcp_server_stopping"
      | "mcp_server_authorization_held"
  }
  "mcpServers.check": {
    params: McpServersCheckParams
    result: McpServersCheckResult
    errors:
      | "mcp_server_invalid"
      | "mcp_server_reserved_name"
      | "mcp_server_not_found"
      | "mcp_config_invalid"
      | "mcp_config_too_large"
      | "mcp_config_unavailable"
      | "audit_unavailable"
      | "mcp_server_stopping"
      | "mcp_server_start_failed"
      | "mcp_server_timed_out"
      | "mcp_server_gone"
      | "mcp_server_malformed"
      | "mcp_server_remote_error"
      | "mcp_server_unreachable"
      | "mcp_server_unauthorized"
      | "mcp_server_insufficient_scope"
      | "mcp_server_connection_collision"
  }
  "mcpServers.authorize": {
    params: McpServersAuthorizeParams
    result: McpServersAuthorizeResult
    errors:
      | "mcp_server_not_found"
      | "mcp_config_moved"
      | "mcp_config_invalid"
      | "mcp_config_too_large"
      | "mcp_config_unavailable"
      | "audit_unavailable"
      | "mcp_server_registration_unsupported"
      | "mcp_server_discovery_failed"
      | "mcp_server_authorization_incomplete"
  }
  "mcpServers.revoke": {
    params: McpServersRevokeParams
    result: McpServersRevokeResult
    errors:
      | "mcp_server_not_found"
      | "mcp_config_moved"
      | "mcp_config_invalid"
      | "mcp_config_too_large"
      | "mcp_config_unavailable"
  }
  "plugins.listTrusted": {
    params: Record<string, never>
    result: PluginsListTrustedResult
    errors: never
  }
  "plugins.revokeTrust": {
    params: Omit<PluginsRevokeTrustParams, "requestId">
    result: PluginsRevokeTrustResult
    requestId: true
    errors: never
  }
  "plugins.createStarter": {
    params: PluginsCreateStarterParams
    result: PluginPackageResult
    errors:
      | "plugin_package_invalid"
      | "plugin_package_too_large"
      | "plugin_transfer_not_found"
      | "plugin_transfer_limit_reached"
  }
  "plugins.review": {
    params: PluginsReviewParams
    result: PluginReview
    errors:
      "plugin_package_invalid" | "plugin_package_too_large" | "plugin_transfer_not_found"
  }
  "plugins.install": {
    params: Omit<PluginsInstallParams, "requestId">
    result: PluginsInstallResult
    requestId: true
    errors:
      | "plugin_package_invalid"
      | "plugin_package_too_large"
      | "plugin_transfer_not_found"
      | "plugin_review_stale"
      | "plugin_blocked"
      | "plugin_exists"
      | "plugin_limit_reached"
      | "plugin_not_installed"
      | "audit_unavailable"
  }
  "plugins.update": {
    params: Omit<PluginsUpdateParams, "requestId">
    result: PluginsUpdateResult
    requestId: true
    errors:
      | "plugin_package_invalid"
      | "plugin_package_too_large"
      | "plugin_transfer_not_found"
      | "plugin_review_stale"
      | "plugin_blocked"
      | "plugin_limit_reached"
      | "plugin_not_installed"
      | "audit_unavailable"
      | "plugin_credential_conflict"
  }
  "plugins.list": {
    params: Record<string, never>
    result: PluginsListResult
    errors: never
  }
  "plugins.getPackage": {
    params: PluginsGetPackageParams
    result: PluginPackageResult
    errors:
      | "plugin_not_installed"
      | "plugin_package_invalid"
      | "plugin_package_too_large"
      | "plugin_transfer_limit_reached"
  }
  "plugins.listCatalog": {
    params: Record<string, never>
    result: PluginsListCatalogResult
    errors: never
  }
  "plugins.getCatalogPackage": {
    params: PluginsGetCatalogPackageParams
    result: PluginPackageResult
    errors:
      | "plugin_not_installed"
      | "plugin_package_invalid"
      | "plugin_package_too_large"
      | "plugin_transfer_limit_reached"
  }
  "plugins.uninstall": {
    params: Omit<PluginsUninstallParams, "requestId">
    result: PluginsUninstallResult
    requestId: true
    errors: "plugin_not_installed" | "audit_unavailable" | "plugin_credential_conflict"
  }
  "plugins.setVersionApproved": {
    params: Omit<PluginsSetVersionApprovedParams, "requestId">
    result: PluginsSetVersionApprovedResult
    requestId: true
    errors:
      | "plugin_package_invalid"
      | "plugin_package_too_large"
      | "plugin_transfer_not_found"
      | "plugin_review_stale"
      | "plugin_source_missing"
      | "plugin_rule_limit_reached"
      | "audit_unavailable"
  }
  "plugins.setSourceBlocked": {
    params: Omit<PluginsSetSourceBlockedParams, "requestId">
    result: PluginsSetSourceBlockedResult
    requestId: true
    errors:
      "plugin_rule_limit_reached" | "audit_unavailable" | "plugin_credential_conflict"
  }
  "plugins.setPinned": {
    params: Omit<PluginsSetPinnedParams, "requestId">
    result: PluginsSetPinnedResult
    requestId: true
    errors: "plugin_not_installed" | "audit_unavailable"
  }
  "plugins.getPermissions": {
    params: PluginsGetPermissionsParams
    result: PluginsGetPermissionsResult
    errors: "plugin_not_installed"
  }
  "plugins.setPermission": {
    params: Omit<PluginsSetPermissionParams, "requestId">
    result: PluginsSetPermissionResult
    requestId: true
    errors:
      | "plugin_not_installed"
      | "plugin_permission_not_requested"
      | "audit_unavailable"
      | "plugin_credential_conflict"
  }
  "plugins.issueCredential": {
    params: Omit<PluginsIssueCredentialParams, "requestId">
    result: PluginsIssueCredentialResult
    requestId: true
    errors:
      | "plugin_not_installed"
      | "plugin_blocked"
      | "plugin_review_stale"
      | "plugin_requests_nothing"
      | "audit_unavailable"
      | "plugin_credential_conflict"
  }
  "plugins.revokeCredentials": {
    params: Omit<PluginsRevokeCredentialsParams, "requestId">
    result: PluginsRevokeCredentialsResult
    requestId: true
    errors: "audit_unavailable" | "plugin_credential_conflict"
  }
  "plugins.stopSessions": {
    params: Omit<PluginsStopSessionsParams, "requestId">
    result: PluginsStopSessionsResult
    requestId: true
    errors: "plugin_not_installed" | "audit_unavailable"
  }
  "plugins.beginTransfer": {
    params: PluginsBeginTransferParams
    result: PluginsBeginTransferResult
    errors: "plugin_transfer_limit_reached" | "plugin_package_too_large"
  }
  "plugins.writeTransfer": {
    params: PluginsWriteTransferParams
    result: PluginsWriteTransferResult
    errors: "plugin_transfer_not_found" | "plugin_transfer_mismatch"
  }
  "plugins.readTransfer": {
    params: PluginsReadTransferParams
    result: PluginsReadTransferResult
    errors: "plugin_transfer_not_found"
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
  "github.setLiveEvents": {
    params: GithubSetLiveEventsParams
    result: GithubConnection
    errors: "vault_locked" | "github_live_unavailable" | "github_live_limit_reached"
  }
  "github.getStatus": {
    params: Record<string, never>
    result: GithubConnection
    errors: "vault_locked" | "github_live_unavailable"
  }
  "github.connect": {
    params: Record<string, never>
    result: GithubConnection
    errors:
      | "vault_locked"
      | "github_unreachable"
      | "github_rejected"
      | "audit_unavailable"
      | "github_live_unavailable"
  }
  "machines.getOverview": {
    params: Record<string, never>
    result: MachinesGetOverviewResult
    errors: never
  }
  "github.cancelConnect": {
    params: Record<string, never>
    result: GithubConnection
    errors: "vault_locked" | "audit_unavailable" | "github_live_unavailable"
  }
  "github.disconnect": {
    params: Record<string, never>
    result: GithubConnection
    errors: "vault_locked" | "audit_unavailable" | "github_live_unavailable"
  }
  "github.listRepositories": {
    params: Record<string, never>
    result: GithubListRepositoriesResult
    errors: "vault_locked" | "github_not_connected" | "github_unreachable"
  }
  "github.getFeed": {
    params: GithubGetFeedParams
    result: GithubGetFeedResult
    errors: "vault_locked" | "github_not_connected" | "github_unreachable"
  }
  "github.listIssues": {
    params: GithubListIssuesParams
    result: GithubListIssuesResult
    errors: "vault_locked" | "github_not_connected" | "github_unreachable"
  }
  "github.getDescription": {
    params: GithubGetDescriptionParams
    result: GithubGetDescriptionResult
    errors: "vault_locked" | "github_not_connected" | "github_unreachable"
  }
  "github.listComments": {
    params: GithubListCommentsParams
    result: GithubListCommentsResult
    errors: "vault_locked" | "github_not_connected" | "github_unreachable"
  }
  "github.addComment": {
    params: GithubAddCommentParams
    result: GithubAddCommentResult
    errors: "vault_locked" | "github_not_connected" | "github_unreachable"
  }
  "github.addReaction": {
    params: GithubAddReactionParams
    result: GithubAddReactionResult
    errors: "vault_locked" | "github_not_connected" | "github_unreachable"
  }
  "github.removeReaction": {
    params: GithubRemoveReactionParams
    result: GithubRemoveReactionResult
    errors: "vault_locked" | "github_not_connected" | "github_unreachable"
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
  "grants.follow": {
    params: GrantsFollowParams
    result: EmptyResult
    change: GrantFollowed
    errors: "follow_limit_reached"
  }
  "sessions.followView": {
    params: SessionsFollowViewParams
    result: EmptyResult
    change: SessionViewFollowed
    errors: "follow_limit_reached"
  }
  "turns.followView": {
    params: TurnsFollowViewParams
    result: EmptyResult
    change: TurnFollowed
    errors: "follow_limit_reached" | "turn_not_found"
  }
  "sessions.followList": {
    params: SessionsFollowListParams
    result: EmptyResult
    change: SessionsListFollowed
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
  "permissionRules.list": {
    params: PermissionRulesListParams
    result: PermissionRulesListResult
  }
  "permissionRules.revoke": {
    params: Omit<PermissionRulesRevokeParams, "requestId">
    result: PermissionRulesRevokeResult
    requestId: true
  }
  "window.publish": {
    params: WindowPublishParams
    result: WindowPublishResult
    errors: never
  }
  "window.answer": {
    params: WindowAnswerParams
    result: WindowAnswerResult
    errors: never
  }
  "window.get": {
    params: Record<string, never>
    result: WorkspaceReadResult
    errors: never
  }
  "window.arrange": {
    params: WindowArrangeParams
    result: WorkspaceControlResult
    errors:
      | "session_not_found"
      | "window_unavailable"
      | "window_busy"
      | "window_not_answering"
      | "audit_unavailable"
      | "session_not_listed"
      | "not_on_screen"
      | "tab_not_found"
      | "no_session_list"
      | "no_session_focused"
      | "no_room"
      | "covered"
  }
  "window.closePane": {
    params: WindowClosePaneParams
    result: WorkspaceControlResult
    errors:
      | "session_not_found"
      | "window_unavailable"
      | "window_busy"
      | "window_not_answering"
      | "audit_unavailable"
      | "session_not_listed"
      | "not_on_screen"
      | "tab_not_found"
      | "no_session_list"
      | "no_session_focused"
      | "no_room"
      | "covered"
  }
  "projects.create": {
    params: Omit<ProjectsCreateParams, "requestId">
    result: ProjectsCreateResult
    requestId: true
    errors:
      | "owner_required"
      | "project_folder_not_found"
      | "project_folder_not_a_directory"
      | "project_folder_refused"
      | "project_resource_not_found"
      | "project_limit_reached"
      | "project_issues_source_not_found"
      | "project_issues_source_not_connected"
      | "project_issues_source_unauthorized"
      | "project_issues_source_unreachable"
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
  "projects.list": {
    params: ProjectsListParams
    result: ProjectsListResult
    errors: "owner_required"
  }
  "projects.setCoordinator": {
    params: Omit<ProjectsSetCoordinatorParams, "requestId">
    result: ProjectsSetCoordinatorResult
    requestId: true
    errors: "owner_required"
  }
  "projects.setDefaults": {
    params: Omit<ProjectsSetDefaultsParams, "requestId">
    result: ProjectsSetDefaultsResult
    requestId: true
    errors: "owner_required"
  }
  "projects.setHome": {
    params: Omit<ProjectsSetHomeParams, "requestId">
    result: ProjectsSetHomeResult
    requestId: true
    errors: "owner_required" | "box_not_found"
  }
  "projects.packFolder": {
    params: Omit<ProjectsPackFolderParams, "requestId">
    result: ProjectsPackFolderResult
    requestId: true
    errors: "owner_required" | "project_folder_too_large"
  }
  "projects.readFolderPack": {
    params: ProjectsReadFolderPackParams
    result: ProjectsReadFolderPackResult
    errors: "owner_required" | "folder_pack_gone"
  }
  "projects.getIcon": {
    params: ProjectsGetIconParams
    result: ProjectsGetIconResult
    errors: "owner_required"
  }
  "projects.writeFolderPack": {
    params: Omit<ProjectsWriteFolderPackParams, "requestId">
    result: ProjectsWriteFolderPackResult
    requestId: true
    errors: "owner_required" | "project_folder_too_large" | "folder_pack_mismatch"
  }
  "replyStyles.get": { params: ReplyStylesGetParams; result: ReplyStyles }
  "replyStyles.set": { params: ReplyStylesSetParams; result: ReplyStyles }
  "stepAgents.get": {
    params: StepAgentsGetParams
    result: StepAgents
    errors: "project_not_found"
  }
  "stepAgents.set": {
    params: Omit<StepAgentsSetParams, "requestId">
    result: StepAgents
    requestId: true
    errors: "project_not_found"
  }
  "sessions.follow": {
    params: SessionsFollowParams
    result: EmptyResult
    change: SessionEvent
    errors:
      | "follow_limit_reached"
      | "events_unsupported"
      | "event_history_pruned"
      | "event_history_gap"
      | "event_too_large"
  }
  "sessions.getEarlier": {
    params: SessionsGetEarlierParams
    result: SessionEarlier
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
  }
  "sessions.getIdentity": {
    params: SessionsGetIdentityParams
    result: SessionIdentity
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_closed"
      | "session_setup_changed"
      | "agent_operation_failed"
  }
  "sessions.getTranscript": {
    params: SessionsGetTranscriptParams
    result: TranscriptPage
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_closed"
      | "session_setup_changed"
      | "agent_operation_failed"
  }
  "sessions.searchTranscript": {
    params: SessionsSearchTranscriptParams
    result: TranscriptPage
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_closed"
      | "session_setup_changed"
      | "agent_operation_failed"
  }
  "attachments.read": {
    params: AttachmentsReadParams
    result: TranscriptAttachmentRange
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_closed"
      | "session_setup_changed"
      | "agent_operation_failed"
      | "attachment_not_found"
      | "attachment_unavailable"
  }
  "sessions.getActiveTurn": {
    params: SessionsGetParams
    result: SessionsGetActiveTurnResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
  }
  "sessions.setModel": {
    params: Omit<SessionsSetModelParams, "requestId">
    result: SessionsSetModelResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "selection_changed"
      | "model_change_not_applied"
      | "turn_running"
      | "profile_not_usable"
  }
  "sessions.setAgent": {
    params: Omit<SessionsSetAgentParams, "requestId">
    result: SessionsSetAgentResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "model_change_not_applied"
      | "turn_running"
      | "profile_not_usable"
  }
  "sessions.startFresh": {
    params: Omit<SessionsStartFreshParams, "requestId">
    result: SessionMutationResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
  }
  "sessions.fork": {
    params: Omit<SessionsForkParams, "requestId">
    result: SessionCreateResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "submission_unresolved"
      | "project_not_found"
      | "plugin_limit_reached"
      | "revoked"
      | "owner_required"
      | "profile_required"
      | "profile_not_usable"
      | "model_account_missing"
      | "drive_policy_unenforceable"
      | "approval_mode_not_applied"
      | "model_change_not_applied"
      | "turn_running"
  }
  "secrets.list": { params: Record<string, never>; result: Secrets; errors: never }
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
  "previews.open": {
    params: PreviewsOpenParams
    result: PreviewOpenResult
    errors: "preview_unavailable" | "preview_service_unavailable" | "preview_limit"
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
  "sessions.getWebhookCursor": {
    params: SessionsGetWebhookCursorParams
    result: SessionsGetWebhookCursorResult
    errors: "session_not_found"
  }
  "sessions.resetWebhookCursor": {
    params: SessionsResetWebhookCursorParams
    result: SessionsResetWebhookCursorResult
    errors: "session_not_found"
  }
  "sessions.resetSandbox": {
    params: Omit<SessionsResetSandboxParams, "requestId">
    result: SessionsResetSandboxResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "agent_unsupported"
      | "sandbox_reset_denied"
      | "environment_not_configured"
      | "turn_running"
      | "session_setup_changed"
  }
  "voice.getStatus": {
    params: Record<string, never>
    result: VoiceStatus
    errors: "vault_locked"
  }
  "voice.setKey": {
    params: VoiceSetKeyParams
    result: VoiceStatus
    errors: "vault_locked" | "audit_unavailable"
  }
  "voice.deleteKey": {
    params: Record<string, never>
    result: VoiceStatus
    errors: "vault_locked" | "audit_unavailable"
  }
  "voice.startCall": {
    params: VoiceStartCallParams
    result: VoiceCall
    errors:
      | "session_not_found"
      | "session_deleted"
      | "vault_locked"
      | "voice_key_missing"
      | "voice_key_rejected"
      | "voice_unreachable"
      | "audit_unavailable"
  }
  "voice.callTool": {
    params: VoiceCallToolParams
    result: VoiceCallToolResult
    errors:
      | "voice_grant_unknown"
      | "session_not_found"
      | "session_deleted"
      | "decision_not_waiting"
      | "audit_unavailable"
  }
  "voice.renewCall": {
    params: VoiceCallLeaseParams
    result: VoiceRenewCallResult
    errors: "voice_grant_unknown"
  }
  "voice.endCall": {
    params: VoiceCallLeaseParams
    result: EmptyResult
    errors: "voice_grant_unknown" | "audit_unavailable"
  }
  "terminals.open": {
    params: Omit<TerminalsOpenParams, "requestId">
    result: TerminalsOpenResult
    requestId: true
    errors:
      | "project_not_found"
      | "session_not_found"
      | "terminal_folder_missing"
      | "terminal_limit_reached"
      | "terminal_start_failed"
      | "terminal_not_found"
  }
  "terminals.list": {
    params: Record<string, never>
    result: TerminalsListResult
    errors: never
  }
  "terminals.attach": {
    params: TerminalViewParams
    result: EmptyResult
    errors: "terminal_not_found" | "terminal_limit_reached"
  }
  "terminals.focus": {
    params: TerminalViewParams
    result: EmptyResult
    errors: "terminal_not_found"
  }
  "terminals.fit": {
    params: TerminalViewParams
    result: EmptyResult
    errors: "terminal_not_found"
  }
  "terminals.detach": {
    params: TerminalsDetachParams
    result: EmptyResult
    errors: "terminal_not_found"
  }
  "terminals.write": {
    params: TerminalsWriteParams
    result: EmptyResult
    errors: "terminal_not_found"
  }
  "terminals.getHistory": {
    params: TerminalsGetHistoryParams
    result: EmptyResult
    errors: "terminal_not_found"
  }
  "terminals.getText": {
    params: TerminalsGetTextParams
    result: TerminalsGetTextResult
    errors: "terminal_not_found" | "terminal_limit_reached"
  }
  "terminals.close": {
    params: TerminalsCloseParams
    result: EmptyResult
    errors: "terminal_not_found" | "terminal_resume_unavailable"
  }
  "terminals.rename": {
    params: TerminalsRenameParams
    result: EmptyResult
    errors: "terminal_not_found" | "terminal_closing" | "terminal_resume_unavailable"
  }
  "terminals.getResumeSettings": {
    params: Record<string, never>
    result: TerminalResumeState
    errors: never
  }
  "terminals.setResumeSettings": {
    params: TerminalsSetResumeSettingsParams
    result: TerminalResumeState
    errors:
      | "terminal_resume_unavailable"
      | "terminal_resume_rule_limit_reached"
      | "terminal_resume_rule_invalid"
  }
  "terminals.deleteSaved": {
    params: TerminalsDeleteSavedParams
    result: TerminalResumeState
    errors: "terminal_not_found" | "terminal_resume_unavailable"
  }
  "issues.create": {
    params: Omit<IssuesCreateParams, "requestId">
    result: IssuesCreateResult
    requestId: true
    errors:
      | "issue_not_found"
      | "issue_parent_too_deep"
      | "issue_parent_other_project"
      | "project_issues_external"
      | "issue_link_limit_reached"
      | "session_not_found"
      | "session_not_started"
  }
  "issues.list": { params: IssuesListParams; result: IssuesListResult; errors: never }
  "issues.get": {
    params: IssuesGetParams
    result: IssuesGetResult
    errors: "issue_not_found"
  }
  "issues.openSlot": {
    params: IssuesOpenSlotParams
    result: IssuesOpenSlotResult
    errors:
      | "issue_not_found"
      | "issue_slot_closed"
      | "issue_slot_limit_reached"
      | "issue_source_unreachable"
  }
  "issues.callSlot": {
    params: IssuesCallSlotParams
    result: IssuesCallSlotResult
    errors: "issue_not_found" | "issue_slot_closed" | "issue_source_unreachable"
  }
  "issues.closeSlot": {
    params: IssuesCloseSlotParams
    result: EmptyResult
    errors: never
  }
  "issues.getText": {
    params: IssuesGetTextParams
    result: IssuesGetTextResult
    errors: "issue_not_found"
  }
  "issues.update": {
    params: IssuesUpdateParams
    result: IssuesUpdateResult
    errors:
      | "issue_not_found"
      | "issue_unchanged"
      | "issue_mirror_field"
      | "issue_own_parent"
      | "issue_parent_cycle"
      | "issue_parent_too_deep"
      | "issue_parent_other_project"
      | "project_issues_external"
  }
  "issues.setStatus": {
    params: IssuesSetStatusParams
    result: IssuesSetStatusResult
    errors: "issue_not_found" | "issue_status_move"
  }
  "issues.setLead": {
    params: IssuesSetLeadParams
    result: IssuesSetLeadResult
    errors:
      | "issue_not_found"
      | "issue_closed"
      | "already_linked"
      | "not_linked"
      | "session_not_found"
      | "session_not_started"
  }
  "issues.setHelper": {
    params: IssuesSetHelperParams
    result: IssuesSetHelperResult
    errors:
      | "issue_not_found"
      | "issue_closed"
      | "already_linked"
      | "not_linked"
      | "issue_helper_limit_reached"
      | "session_not_found"
  }
  "issues.addComment": {
    params: Omit<IssuesAddCommentParams, "requestId">
    result: IssuesAddCommentResult
    requestId: true
    errors: "issue_not_found"
  }
  "issues.setExternalLink": {
    params: IssuesSetExternalLinkParams
    result: IssuesSetExternalLinkResult
    errors:
      | "issue_not_found"
      | "already_linked"
      | "not_linked"
      | "issue_link_limit_reached"
      | "issue_mirror_field"
  }
  "changes.list": {
    params: ChangesListParams
    result: ChangesListResult
    errors:
      | "session_not_found"
      | "not_a_repository"
      | "changes_git_unavailable"
      | "changes_git_failed"
  }
  "changes.readFile": {
    params: ChangesReadFileParams
    result: ChangesReadFileResult
    errors:
      | "session_not_found"
      | "not_a_repository"
      | "changes_git_unavailable"
      | "changes_git_failed"
  }
  "changes.getGuide": {
    params: ChangesGetGuideParams
    result: ChangesGetGuideResult
    errors:
      | "session_not_found"
      | "not_a_repository"
      | "changes_git_unavailable"
      | "changes_git_failed"
  }
  "changes.setGuide": {
    params: ChangesSetGuideParams
    result: ChangesSetGuideResult
    errors:
      | "session_not_found"
      | "not_a_repository"
      | "changes_git_unavailable"
      | "changes_git_failed"
      | "guide_unknown_path"
      | "guide_incomplete"
      | "guide_parts_out_of_range"
      | "guide_bad_range"
      | "guide_bad_sequence"
      | "guide_too_large"
  }
  "issues.getSource": {
    params: IssuesGetSourceParams
    result: IssueSourceResult
    errors: never
  }
  "issues.setSource": {
    params: IssuesSetSourceParams
    result: IssueSourceResult
    errors:
      | "issue_source_not_connected"
      | "issue_source_not_found"
      | "issue_source_unauthorized"
      | "issue_source_unreachable"
  }
  "issues.syncSource": {
    params: IssuesSyncSourceParams
    result: IssuesSyncSourceResult
    errors: "project_issues_not_external" | "issue_source_pending"
  }
  "issues.getGithub": {
    params: IssuesGetGithubParams
    result: IssuesGetGithubResult
    errors:
      | "issue_not_found"
      | "issue_source_not_connected"
      | "issue_source_unauthorized"
      | "issue_source_unreachable"
      | "issue_source_rate_limited"
  }
  "issues.follow": {
    params: IssuesFollowParams
    result: EmptyResult
    change: IssuesFollowed
    errors: "follow_limit_reached" | "issue_not_permitted"
  }
  "issues.listChildren": {
    params: IssuesListChildrenParams
    result: IssuesListChildrenResult
    errors: "issue_not_found"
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
  "sessions.setProfile": {
    params: Omit<SessionsSetProfileParams, "requestId">
    result: SessionMutationResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "profile_not_usable"
      | "session_setup_changed"
      | "revoked"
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
  "cloud.getStatus": {
    params: Record<string, never>
    result: NessaCloudStatus
    errors: "vault_locked" | "cloud_not_set_up"
  }
  "cloud.signIn": {
    params: Record<string, never>
    result: NessaCloudStatus
    errors:
      | "vault_locked"
      | "cloud_not_set_up"
      | "audit_unavailable"
      | "cloud_sign_in_unavailable"
  }
  "cloud.cancelSignIn": {
    params: Record<string, never>
    result: NessaCloudStatus
    errors: "vault_locked" | "cloud_not_set_up" | "audit_unavailable"
  }
  "cloud.disconnect": {
    params: Record<string, never>
    result: NessaCloudStatus
    errors: "vault_locked" | "cloud_not_set_up" | "audit_unavailable"
  }
  "webhooks.list": {
    params: Record<string, never>
    result: NessaCloudHooksListResult
    errors:
      "cloud_not_set_up" | "vault_locked" | "cloud_not_connected" | "cloud_unreachable"
  }
  "webhooks.create": {
    params: WebhooksCreateParams
    result: WebhooksCreateResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "audit_unavailable"
      | "hook_limit_reached"
      | "session_not_found"
      | "webhooks_paused"
  }
  "webhooks.setSigningSecret": {
    params: WebhooksSetSigningSecretParams
    result: NessaCloudHooksListResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "audit_unavailable"
      | "hook_limit_reached"
      | "hook_not_found"
  }
  "webhooks.revoke": {
    params: WebhooksRevokeParams
    result: NessaCloudHooksListResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "audit_unavailable"
      | "hook_limit_reached"
      | "hook_not_found"
      | "webhooks_paused"
  }
  "webhooks.listDeadLetters": {
    params: Record<string, never>
    result: NessaCloudDeadLettersResult
    errors:
      "cloud_not_set_up" | "vault_locked" | "cloud_not_connected" | "cloud_unreachable"
  }
  "webhooks.removeDeadLetter": {
    params: WebhooksRemoveDeadLetterParams
    result: NessaCloudDeadLettersResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "audit_unavailable"
      | "dead_letter_not_found"
  }
  "artifacts.createBlank": {
    params: Omit<ArtifactsCreateBlankParams, "requestId">
    result: ArtifactPlacement
    requestId: true
    errors:
      | "artifact_not_found"
      | "folder_not_found"
      | "project_not_found"
      | "different_owner"
      | "artifact_storage_full"
  }
  "artifacts.rename": {
    params: Omit<ArtifactsRenameParams, "requestId">
    result: ArtifactPlacement
    requestId: true
    errors: "artifact_not_found" | "type_changed"
  }
  "artifacts.move": {
    params: Omit<ArtifactsMoveParams, "requestId">
    result: ArtifactPlacement
    requestId: true
    errors:
      "artifact_not_found" | "folder_not_found" | "project_not_found" | "different_owner"
  }
  "artifacts.delete": {
    params: Omit<ArtifactsDeleteParams, "requestId">
    result: LibraryChangeResult
    requestId: true
    errors: "artifact_not_found"
  }
  "artifacts.listSessions": {
    params: ArtifactsListSessionsParams
    result: ArtifactsListSessionsResult
    errors: "artifact_not_found"
  }
  "artifacts.linkSession": {
    params: Omit<ArtifactLinkParams, "requestId">
    result: LibraryChangeResult
    requestId: true
    errors: "artifact_not_found" | "session_not_found" | "link_limit_reached"
  }
  "artifacts.unlinkSession": {
    params: Omit<ArtifactLinkParams, "requestId">
    result: LibraryChangeResult
    requestId: true
    errors: "artifact_not_found" | "session_not_found"
  }
  "artifacts.follow": {
    params: ArtifactsFollowParams
    result: EmptyResult
    change: ArtifactsFollowed
    errors: "follow_limit_reached" | "artifact_not_found"
  }
  "folders.list": { params: FoldersListParams; result: FoldersListResult; errors: never }
  "folders.create": {
    params: Omit<FoldersCreateParams, "requestId">
    result: FolderChangeResult
    requestId: true
    errors:
      | "folder_not_found"
      | "project_not_found"
      | "different_owner"
      | "library_limit_reached"
  }
  "folders.rename": {
    params: Omit<FoldersRenameParams, "requestId">
    result: FolderChangeResult
    requestId: true
    errors: "folder_not_found"
  }
  "folders.move": {
    params: Omit<FoldersMoveParams, "requestId">
    result: FolderChangeResult
    requestId: true
    errors:
      | "folder_not_found"
      | "project_not_found"
      | "folder_cycle"
      | "different_owner"
      | "library_limit_reached"
  }
  "folders.delete": {
    params: Omit<FoldersDeleteParams, "requestId">
    result: LibraryChangeResult
    requestId: true
    errors: "folder_not_found"
  }
  "docs.join": {
    params: DocsJoinParams
    result: DocsJoinResult
    errors:
      | "artifact_not_found"
      | "not_a_document"
      | "missing_changes"
      | "invalid_change"
      | "doc_too_large"
      | "live_limit_reached"
      | "live_ended"
      | "version_limit_reached"
  }
  "docs.keep": {
    params: DocsKeepParams
    result: DocsKeepResult
    errors:
      | "artifact_not_found"
      | "not_a_document"
      | "doc_too_large"
      | "live_limit_reached"
      | "live_ended"
      | "version_limit_reached"
  }
  "docs.getPersonKey": {
    params: Record<string, never>
    result: DocsGetPersonKeyResult
    errors: never
  }
  "docs.getPart": {
    params: DocsGetPartParams
    result: DocsGetPartResult
    errors: "live_ended"
  }
  "docs.change": {
    params: DocsChangeParams
    result: DocsChangeResult
    errors:
      | "artifact_not_found"
      | "read_only"
      | "missing_changes"
      | "invalid_change"
      | "doc_too_large"
      | "live_limit_reached"
      | "live_ended"
      | "version_limit_reached"
  }
  "docs.setPresence": {
    params: DocsSetPresenceParams
    result: EmptyResult
    errors:
      | "artifact_not_found"
      | "read_only"
      | "doc_too_large"
      | "live_limit_reached"
      | "live_ended"
  }
  "docs.saveVersion": {
    params: DocsSaveVersionParams
    result: DocsSaveVersionResult
    errors:
      | "artifact_not_found"
      | "read_only"
      | "doc_too_large"
      | "live_ended"
      | "version_limit_reached"
  }
  "docs.leave": { params: DocsLeaveParams; result: EmptyResult; errors: never }
  "pages.list": {
    params: PagesListParams
    result: PagesListResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
  }
  "pages.findByArtifact": {
    params: PagesFindByArtifactParams
    result: PagesFindByArtifactResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "artifact_not_found"
  }
  "pages.get": {
    params: PagesGetParams
    result: PagesGetResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
  }
  "pages.listReleases": {
    params: PagesListReleasesParams
    result: PagesListReleasesResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
  }
  "pages.listSaves": {
    params: PagesListSavesParams
    result: PagesListSavesResult
    errors:
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "save_not_found"
  }
  "pages.listVisits": {
    params: PagesListVisitsParams
    result: PagesListVisitsResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
  }
  "pages.publish": {
    params: Omit<PagesPublishParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "not_publishable"
      | "page_too_large"
      | "release_not_found"
      | "username_needed"
      | "address_taken"
      | "shared_content_stays"
      | "already_published"
  }
  "pages.restoreRelease": {
    params: Omit<PagesRestoreReleaseParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "not_publishable"
      | "page_too_large"
      | "release_not_found"
      | "shared_content_stays"
      | "not_live"
  }
  "pages.restoreSave": {
    params: Omit<PagesRestoreSaveParams, "requestId">
    result: PagesRestoreSaveResult
    requestId: true
    errors:
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "save_not_found"
  }
  "pages.setAccess": {
    params: Omit<PagesSetAccessParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "not_publishable"
      | "page_too_large"
      | "release_not_found"
      | "username_needed"
      | "address_taken"
      | "shared_content_stays"
      | "not_live"
  }
  "pages.replaceLink": {
    params: Omit<PagesReplaceLinkParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "not_live"
  }
  "pages.setOptions": {
    params: Omit<PagesSetOptionsParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "shared_content_stays"
  }
  "pages.setLive": {
    params: Omit<PagesSetLiveParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "artifact_not_found"
  }
  "pages.setServerUnlock": {
    params: Omit<PagesSetServerUnlockParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors: never
  }
  "pages.unpublish": {
    params: Omit<PagesUnpublishParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "not_live"
  }
  "pages.delete": {
    params: Omit<PagesDeleteParams, "requestId">
    result: PagesDeleteResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
  }
  "pages.invite": {
    params: Omit<PagesInviteParams, "requestId">
    result: PagePersonResult
    requestId: true
    errors:
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "person_not_found"
      | "already_invited"
  }
  "pages.setRole": {
    params: Omit<PagesSetRoleParams, "requestId">
    result: PagePersonResult
    requestId: true
    errors:
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "person_not_found"
  }
  "pages.removePerson": {
    params: Omit<PagesRemovePersonParams, "requestId">
    result: PagesRemovePersonResult
    requestId: true
    errors:
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "account_key_missing"
      | "person_not_found"
  }
  "pages.publishDraft": {
    params: Omit<PagesPublishDraftParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "not_publishable"
      | "page_too_large"
      | "draft_not_found"
      | "release_not_found"
      | "person_not_found"
  }
  "pages.closeDraft": {
    params: Omit<PagesCloseDraftParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "draft_not_found"
      | "release_not_found"
  }
  "pages.listPeople": {
    params: PagesListPeopleParams
    result: PagesListPeopleResult
    errors:
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
  }
  "pages.copy": {
    params: Omit<PagesCopyParams, "requestId">
    result: PageArtifactResult
    requestId: true
    errors:
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "not_publishable"
      | "page_too_large"
      | "folder_not_found"
      | "project_not_found"
      | "library_limit_reached"
      | "version_limit_reached"
      | "release_not_found"
      | "copies_off"
  }
  "pages.createArtifact": {
    params: Omit<PagesCreateArtifactParams, "requestId">
    result: PageArtifactResult
    requestId: true
    errors:
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "not_publishable"
      | "page_too_large"
      | "folder_not_found"
      | "project_not_found"
      | "library_limit_reached"
      | "version_limit_reached"
      | "unpublished_versions"
      | "release_not_found"
      | "copies_off"
  }
  "pages.getStanding": {
    params: PagesGetStandingParams
    result: PagesGetStandingResult
    errors:
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "artifact_not_found"
      | "release_not_found"
      | "page_changed"
  }
  "copies.getStatus": {
    params: Record<string, never>
    result: CopiesStatus
    errors:
      "cloud_not_set_up" | "vault_locked" | "cloud_not_connected" | "cloud_unreachable"
  }
  "copies.set": {
    params: Omit<CopiesSetParams, "requestId">
    result: CopiesChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
  }
  "copies.setArtifact": {
    params: Omit<CopiesSetArtifactParams, "requestId">
    result: CopiesChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "artifact_not_found"
      | "not_copyable"
  }
  "copies.listComputers": {
    params: CopiesListComputersParams
    result: CopiesListComputersResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
  }
  "copies.list": {
    params: CopiesListParams
    result: CopiesListResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "computer_not_found"
  }
  "copies.find": {
    params: CopiesFindParams
    result: CopiesFindResult
    errors:
      "cloud_not_set_up" | "vault_locked" | "cloud_not_connected" | "cloud_unreachable"
  }
  "copies.read": {
    params: CopiesReadParams
    result: CopiesReadResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "computer_not_found"
      | "copy_not_found"
      | "copy_unreadable"
  }
  "accountKey.getStatus": {
    params: Record<string, never>
    result: AccountKeyStatus
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "audit_unavailable"
  }
  "accountKey.create": {
    params: Omit<AccountKeyRequestParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "account_key_exists"
      | "recovery_code_missing"
  }
  "accountKey.requestApproval": {
    params: Omit<AccountKeyRequestParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "account_key_exists"
      | "approval_not_found"
  }
  "accountKey.confirmRequest": {
    params: Omit<AccountKeyConfirmRequestParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "approval_not_found"
      | "approval_number_wrong"
  }
  "accountKey.cancelRequest": {
    params: Omit<AccountKeyRequestParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "approval_not_found"
  }
  "accountKey.listApprovals": {
    params: AccountKeyListApprovalsParams
    result: AccountKeyListApprovalsResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
  }
  "accountKey.approve": {
    params: Omit<AccountKeyApproveParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "approval_not_found"
      | "approval_number_wrong"
      | "recovery_code_needed"
  }
  "accountKey.deny": {
    params: Omit<AccountKeyDenyParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "approval_not_found"
      | "recovery_code_needed"
  }
  "accountKey.recover": {
    params: Omit<AccountKeyRecoverParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "account_key_exists"
      | "recovery_code_missing"
      | "recovery_code_wrong"
  }
  "accountKey.listDevices": {
    params: AccountKeyListDevicesParams
    result: AccountKeyListDevicesResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "audit_unavailable"
  }
  "accountKey.removeDevice": {
    params: Omit<AccountKeyRemoveDeviceParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "device_not_found"
      | "last_device"
      | "recovery_code_missing"
      | "recovery_code_needed"
      | "recovery_code_wrong"
  }
  "accountKey.signOutDevice": {
    params: Omit<AccountKeySignOutDeviceParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "audit_unavailable"
  }
  "accountKey.replaceCode": {
    params: Omit<AccountKeyReplaceCodeParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "recovery_code_missing"
      | "recovery_code_needed"
      | "recovery_code_wrong"
  }
  "accountKey.acceptReplaced": {
    params: Omit<AccountKeyAcceptReplacedParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "account_key_exists"
  }
  "accountKey.setServerAccess": {
    params: Omit<AccountKeySetServerAccessParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "not_confirmed"
      | "recovery_code_missing"
  }
  "accountKey.listUnlocks": {
    params: AccountKeyListUnlocksParams
    result: AccountKeyListUnlocksResult
    errors: never
  }
  "cloud.getUsage": {
    params: Record<string, never>
    result: CloudUsage
    errors:
      "cloud_not_set_up" | "vault_locked" | "cloud_not_connected" | "cloud_unreachable"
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
    result: EmptyResult
    requestId: true
    errors:
      | "simulator_element_gone"
      | "simulator_failed"
      | "simulator_not_found"
      | "simulator_off"
      | "simulator_stopped"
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
  "workflows.list": {
    params: Record<string, never>
    result: WorkflowsListResult
    errors: never
  }
  "workflows.followList": {
    params: WorkflowsFollowListParams
    result: EmptyResult
    change: WorkflowsListResult
    errors: "follow_limit_reached"
  }
  "workflows.get": {
    params: WorkflowsGetParams
    result: WorkflowsGetResult
    errors: "workflow_not_found" | "workflow_run_not_found"
  }
  "workflows.save": {
    params: Omit<WorkflowsSaveParams, "requestId">
    result: WorkflowsSaveResult
    requestId: true
    errors: "workflow_invalid" | "workflow_limit_reached" | "workflow_session_refused"
  }
  "workflows.delete": {
    params: Omit<WorkflowsDeleteParams, "requestId">
    result: EmptyResult
    requestId: true
    errors: "workflow_not_found" | "workflow_running"
  }
  "workflows.runScript": {
    params: WorkflowsRunScriptParams
    result: WorkflowsRunScriptResult
    errors: never
  }
  "workflowRuns.list": {
    params: WorkflowRunsListParams
    result: WorkflowRunsListResult
    errors: "workflow_not_found"
  }
  "workflowRuns.followList": {
    params: WorkflowRunsFollowListParams
    result: EmptyResult
    change: WorkflowRunsListResult
    errors: "follow_limit_reached" | "workflow_not_found"
  }
  "workflowRuns.get": {
    params: WorkflowRunParams
    result: WorkflowRun
    errors: "workflow_run_not_found"
  }
  "workflowRuns.followView": {
    params: WorkflowRunsFollowViewParams
    result: EmptyResult
    change: WorkflowRun
    errors: "follow_limit_reached" | "workflow_run_not_found"
  }
  "workflowRuns.getStep": {
    params: WorkflowRunsGetStepParams
    result: WorkflowRunsGetStepResult
    errors: "workflow_run_not_found"
  }
  "workflowRuns.start": {
    params: Omit<WorkflowRunsStartParams, "requestId">
    result: WorkflowRunSummary
    requestId: true
    errors:
      | "workflow_not_found"
      | "workflow_unfinished"
      | "workflow_run_limit_reached"
      | "workflow_session_refused"
  }
  "workflowRuns.answer": {
    params: Omit<WorkflowRunsAnswerParams, "requestId">
    result: EmptyResult
    requestId: true
    errors: "workflow_run_not_found" | "workflow_not_asked" | "workflow_answered"
  }
  "workflowRuns.stop": {
    params: Omit<WorkflowRunChangeParams, "requestId">
    result: EmptyResult
    requestId: true
    errors: "workflow_run_not_found" | "workflow_run_ended"
  }
  "workflowRuns.retry": {
    params: Omit<WorkflowRunChangeParams, "requestId">
    result: EmptyResult
    requestId: true
    errors:
      "workflow_run_not_found" | "workflow_run_not_failed" | "workflow_run_limit_reached"
  }
}

/** The codes any method may be refused with. */
export const sharedRefusals = [
  "invalid_request",
  "not_allowed",
  "not_signed_in",
  "too_large",
  "busy",
  "unavailable",
  "not_supported",
  "revision_moved",
  "request_reused",
] as const
export type SharedRefusal = (typeof sharedRefusals)[number]
