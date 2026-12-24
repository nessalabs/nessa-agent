/* eslint-disable */
/* Generated from protocol/product/manifest.json. Do not edit. */
import type {
  AccountKeyAcceptReplacedParams,
  AccountKeyApprovalsParams,
  AccountKeyApprovalsResult,
  AccountKeyApproveParams,
  AccountKeyChangeResult,
  AccountKeyConfirmParams,
  AccountKeyDenyParams,
  AccountKeyDevicesParams,
  AccountKeyDevicesResult,
  AccountKeyRecoverParams,
  AccountKeyRemoveDeviceParams,
  AccountKeyReplaceCodeParams,
  AccountKeyRequestParams,
  AccountKeySetServerAccessParams,
  AccountKeySignOutDeviceParams,
  AccountKeyStatus,
  AccountKeyUnlocksParams,
  AccountKeyUnlocksResult,
  Agent37SaveParams,
  Agent37Status,
  AgentAccount,
  AgentAccountAddParams,
  AgentAccountListResult,
  AgentAccountRemoveParams,
  AgentAccountRenameParams,
  AgentAccountSetDefaultParams,
  AgentAccountSetKeyParams,
  AgentAccountSignInCommandParams,
  AgentAccountSignInCommandResult,
  AgentsApplyLaunchSourcesParams,
  AgentsApplyLaunchSourcesResult,
  AgentsDescribeResult,
  AgentsFollowParams,
  AgentsListResult,
  AgentsRecheckRuntimesParams,
  AgentsRecheckRuntimesResult,
  AgentsRuntimeStatusResult,
  AgentsSetEnabledParams,
  AgentsSetEnabledResult,
  AgentsSetExecutablePathParams,
  AgentsSetExecutablePathResult,
  AgentsSetLaunchSourceParams,
  AgentsSetLaunchSourceResult,
  AgentsSetNativeHooksParams,
  AgentsSetNativeHooksResult,
  AppRecordDeleteParams,
  AppRecordDeleteResult,
  AppRecordListParams,
  AppRecordListResult,
  AppRecordReadParams,
  AppRecordReadResult,
  AppRecordWriteParams,
  AppRecordWriteResult,
  AppReview,
  AppsApproveVersionParams,
  AppsApproveVersionResult,
  AppsBlockSourceParams,
  AppsBlockSourceResult,
  AppsCatalogueReadParams,
  AppsCatalogueResult,
  AppsInstallParams,
  AppsInstallResult,
  AppsInstalledResult,
  AppsIssueCredentialParams,
  AppsIssueCredentialResult,
  AppsPackageResult,
  AppsPermissionsParams,
  AppsPermissionsResult,
  AppsReadParams,
  AppsReviewParams,
  AppsRevokeCredentialsParams,
  AppsRevokeCredentialsResult,
  AppsSetMountedParams,
  AppsSetMountedResult,
  AppsSetPermissionParams,
  AppsSetPermissionResult,
  AppsStarterParams,
  AppsStopParams,
  AppsStopResult,
  AppsTransferBeginParams,
  AppsTransferBeginResult,
  AppsTransferReadParams,
  AppsTransferReadResult,
  AppsTransferWriteParams,
  AppsTransferWriteResult,
  AppsTrustedResult,
  AppsUninstallParams,
  AppsUninstallResult,
  AppsUntrustParams,
  AppsUntrustResult,
  AppsUpdateParams,
  AppsUpdateResult,
  ArtifactChatsParams,
  ArtifactChatsResult,
  ArtifactCommentParams,
  ArtifactCommentResult,
  ArtifactCommentsParams,
  ArtifactCommentsResult,
  ArtifactCreateParams,
  ArtifactDeleteParams,
  ArtifactFollowParams,
  ArtifactFollowed,
  ArtifactGetParams,
  ArtifactGetResult,
  ArtifactLibraryParams,
  ArtifactLibraryResult,
  ArtifactLinkParams,
  ArtifactMoveParams,
  ArtifactOpenedParams,
  ArtifactOpenedResult,
  ArtifactPlacement,
  ArtifactReadParams,
  ArtifactReadResult,
  ArtifactRenameParams,
  ArtifactRepliesParams,
  ArtifactRepliesResult,
  ArtifactReplyParams,
  ArtifactResolveParams,
  ArtifactReviseParams,
  ArtifactSaveParams,
  ArtifactSaveResult,
  ArtifactVersionsParams,
  ArtifactVersionsResult,
  ArtifactWriteResult,
  AttachmentBeginParams,
  AttachmentBeginResult,
  AttachmentWriteParams,
  AttachmentWriteResult,
  AwayKeyForgetParams,
  AwayKeyLendParams,
  AwayKeySaveParams,
  AwayKeys,
  AwsProfilesResult,
  AwsSetupBeginParams,
  AwsSetupCloseParams,
  AwsSetupGatewayParams,
  AwsSetupGatewayResult,
  AwsSetupPlanParams,
  AwsSetupPressParams,
  AwsSetupReadResult,
  AwsSetupResult,
  BoatSaveParams,
  BoatStatus,
  BrowserLoginCodeResult,
  BudgetChangeResult,
  BudgetListResult,
  BudgetRemoveParams,
  BudgetSetParams,
  ChangesFileParams,
  ChangesFileResult,
  ChangesGuideReadParams,
  ChangesGuideReadResult,
  ChangesGuideSetParams,
  ChangesGuideSetResult,
  ChangesReadParams,
  ChangesReadResult,
  ChannelCreateParams,
  ChannelCreateResult,
  ChannelFolderPackParams,
  ChannelFolderPackResult,
  ChannelFolderReadParams,
  ChannelFolderReadResult,
  ChannelFolderSeedParams,
  ChannelFolderSeedResult,
  ChannelIconParams,
  ChannelIconResult,
  ChannelListParams,
  ChannelListResult,
  ChannelSetCoordinatorParams,
  ChannelSetCoordinatorResult,
  ChannelSetDefaultsParams,
  ChannelSetDefaultsResult,
  ChannelSetHomeParams,
  ChannelSetHomeResult,
  CloudBoxCreateParams,
  CloudBoxCreateResult,
  CloudBoxDeleteResult,
  CloudBoxEnsureParams,
  CloudBoxIdParams,
  CloudBoxRemoveParams,
  CloudBoxRemoveResult,
  CloudBoxRenameParams,
  CloudBoxResult,
  CloudBoxWakeResult,
  CloudBoxesListResult,
  CloudChoice,
  CloudChooseParams,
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
  ConnectorAuthorizeResult,
  ConnectorChangeResult,
  ConnectorCreateParams,
  ConnectorListParams,
  ConnectorListResult,
  ConnectorRefParams,
  ConversationAnswerParams,
  ConversationAnswerQuestionParams,
  ConversationArchiveParams,
  ConversationCancelParams,
  ConversationCatalogueHeadParams,
  ConversationCatalogueHeadResult,
  ConversationCatalogueManifestParams,
  ConversationCatalogueManifestResult,
  ConversationCatalogueResolveParams,
  ConversationCatalogueResolveResult,
  ConversationCloseParams,
  ConversationCommandReceipt,
  ConversationCreateParams,
  ConversationCreateResult,
  ConversationDecisionsParams,
  ConversationDecisionsResult,
  ConversationDeleteParams,
  ConversationEarlier,
  ConversationEvent,
  ConversationFollowEventsParams,
  ConversationFollowListParams,
  ConversationFollowViewParams,
  ConversationForkParams,
  ConversationListFollowed,
  ConversationListParams,
  ConversationListResult,
  ConversationMessageParams,
  ConversationMessageReceipt,
  ConversationMessageStatusParams,
  ConversationMessageStatusResult,
  ConversationMutationResult,
  ConversationObserveParams,
  ConversationObserveResult,
  ConversationPauseAutoPickParams,
  ConversationPauseAutoPickResult,
  ConversationPeekResult,
  ConversationPermissionReviewParams,
  ConversationPermissionReviewResult,
  ConversationPermissionRulesParams,
  ConversationPermissionRulesResult,
  ConversationQuestionReviewParams,
  ConversationQuestionReviewResult,
  ConversationReadAttachmentParams,
  ConversationReadEarlierParams,
  ConversationReadParams,
  ConversationReadTranscriptParams,
  ConversationReceipt,
  ConversationReceiptParams,
  ConversationReceiptResult,
  ConversationRecordsHeadParams,
  ConversationRecordsHeadResult,
  ConversationRecordsPageParams,
  ConversationRecordsPageResult,
  ConversationRemoveParams,
  ConversationRenameParams,
  ConversationReorderParams,
  ConversationReorderResult,
  ConversationResetSandboxParams,
  ConversationResetSandboxResult,
  ConversationRevokePermissionRuleParams,
  ConversationRevokePermissionRuleResult,
  ConversationSearchTranscriptParams,
  ConversationSendParams,
  ConversationSetApprovalModeParams,
  ConversationSetApprovalModeResult,
  ConversationSetModelParams,
  ConversationSetModelResult,
  ConversationSetProfileParams,
  ConversationSetUsageLimitAutoContinueParams,
  ConversationSetUsageLimitAutoContinueResult,
  ConversationShareParams,
  ConversationShareResult,
  ConversationSharesParams,
  ConversationSharesResult,
  ConversationStartFreshParams,
  ConversationStopParams,
  ConversationSwitchAgentParams,
  ConversationSwitchAgentResult,
  ConversationUnshareParams,
  ConversationView,
  ConversationViewFollowed,
  ConversationWebhookCursorParams,
  ConversationWebhookCursorResult,
  ConversationWebhookResetParams,
  ConversationWebhookResetResult,
  ConversationWhoamiParams,
  CopiesChangeResult,
  CopiesComputersParams,
  CopiesComputersResult,
  CopiesFindParams,
  CopiesFindResult,
  CopiesListParams,
  CopiesListResult,
  CopiesReadParams,
  CopiesReadResult,
  CopiesSetArtifactParams,
  CopiesSetParams,
  CopiesStatus,
  CredentialIssueParams,
  CredentialIssueWindowParams,
  CredentialListParams,
  CredentialListResult,
  CredentialRevokeParams,
  CredentialRevokeResult,
  DecisionExplainParams,
  DecisionExplainResult,
  DecisionForgetNoteParams,
  DecisionForgetNoteResult,
  DecisionHelperQueueParams,
  DecisionHelperQueueResult,
  DecisionHelperSettingsParams,
  DecisionHelperSettingsState,
  DecisionLogParams,
  DecisionLogResult,
  DecisionOverviewParams,
  DecisionOverviewResult,
  DecisionSetHelperParams,
  DecisionSetHelperResult,
  DecisionShowAnywayParams,
  DecisionShowAnywayResult,
  DevicesListResult,
  DirectoryGrantsParams,
  DirectoryGrantsResult,
  DirectoryRevokeParams,
  DirectoryRevokeResult,
  DirectorySearchParams,
  DirectorySearchResult,
  DirectoryShareParams,
  DirectoryShareResult,
  DirectoryTeamsParams,
  DirectoryTeamsResult,
  DocChangeParams,
  DocChangeResult,
  DocDoneParams,
  DocDoneResult,
  DocJoinParams,
  DocJoinResult,
  DocKeepParams,
  DocKeepResult,
  DocLeaveParams,
  DocPartParams,
  DocPartResult,
  DocPersonKeyResult,
  DocPresenceParams,
  EmptyResult,
  EnterpriseAdminsSetParams,
  EnterpriseInspectInviteResult,
  EnterpriseInviteParams,
  EnterpriseInviteResult,
  EnterpriseInvitesResult,
  EnterpriseJoinResult,
  EnterpriseLeaveResult,
  EnterprisePeopleParams,
  EnterprisePeopleResult,
  EnterprisePersonRenameParams,
  EnterprisePersonStandingParams,
  EnterprisePrepareAdminParams,
  EnterprisePrepareAdminResult,
  EnterpriseRemoveOrgParams,
  EnterpriseRevisionResult,
  EnterpriseSetIdentityParams,
  EnterpriseSetPolicyParams,
  EnterpriseStatusResult,
  EnterpriseTokenParams,
  EnterpriseWithdrawInviteParams,
  ExistingCredentialResult,
  FolderChangeResult,
  FolderCreateParams,
  FolderDeleteParams,
  FolderListParams,
  FolderListResult,
  FolderMoveParams,
  FolderRenameParams,
  FollowsStopParams,
  GithubAddCommentParams,
  GithubAddCommentResult,
  GithubAppReadParams,
  GithubAppReadResult,
  GithubAppRegisterParams,
  GithubAppRegisterResult,
  GithubCommentsParams,
  GithubCommentsResult,
  GithubConnection,
  GithubFeedParams,
  GithubFeedResult,
  GithubLiveEventsParams,
  GithubReactCommentParams,
  GithubReactCommentResult,
  GithubRepositoriesResult,
  GithubUnreactCommentParams,
  GithubUnreactCommentResult,
  GrantFollowed,
  GrantsFollowParams,
  GroupChangeResult,
  GroupCreateParams,
  GroupDeleteParams,
  GroupListResult,
  GroupMemberParams,
  GroupMembersParams,
  GroupMembersResult,
  GroupMoveParams,
  GroupRenameParams,
  GuestDialParams,
  GuestDialResult,
  GuestHangUpParams,
  GuestKeyResult,
  GuestRefreshParams,
  GuestRefreshResult,
  IssueChildrenParams,
  IssueChildrenResult,
  IssueCommentParams,
  IssueCommentResult,
  IssueCreateParams,
  IssueCreateResult,
  IssueFollowParams,
  IssueFollowed,
  IssueHandOffParams,
  IssueHandOffResult,
  IssueLinkExternalParams,
  IssueLinkExternalResult,
  IssueListParams,
  IssueListResult,
  IssueReadGithubParams,
  IssueReadGithubResult,
  IssueReadParams,
  IssueReadResult,
  IssueReadSourceParams,
  IssueReadTextParams,
  IssueReadTextResult,
  IssueSetHelperParams,
  IssueSetHelperResult,
  IssueSetSourceParams,
  IssueSetStatusParams,
  IssueSetStatusResult,
  IssueSlotCallParams,
  IssueSlotCallResult,
  IssueSlotCloseParams,
  IssueSlotParams,
  IssueSlotResult,
  IssueSourceResult,
  IssueSyncParams,
  IssueSyncResult,
  IssueUpdateParams,
  IssueUpdateResult,
  IssuedCredentialResult,
  LibraryChangeResult,
  McpCallToolParams,
  McpCallToolResult,
  McpReadResourceParams,
  McpReadResourceResult,
  McpReleaseAppParams,
  McpSendMessageParams,
  McpSendMessageResult,
  McpServersAuthorizeParams,
  McpServersAuthorizeResult,
  McpServersInspectParams,
  McpServersInspectResult,
  McpServersListResult,
  McpServersRemoveParams,
  McpServersRevokeParams,
  McpServersRevokeResult,
  McpServersSaveParams,
  McpServersWriteResult,
  McpUpdateModelContextParams,
  ModelAccountChangeResult,
  ModelAccountClearKeyParams,
  ModelAccountParams,
  ModelAccountSetKeyParams,
  ModelAccountView,
  ModelUsageListParams,
  ModelUsageListResult,
  NessaCloudDeadLettersResult,
  NessaCloudDismissDeadLetterParams,
  NessaCloudHookCreateParams,
  NessaCloudHookCreateResult,
  NessaCloudHookRevokeParams,
  NessaCloudHookSetSigningSecretParams,
  NessaCloudHooksListResult,
  NessaCloudStatus,
  OrgAttestGatewayParams,
  OrgAttestSessionParams,
  OrgGatewayProofParams,
  OrgGatewayProofResult,
  OrgKeysResult,
  OrgLinkParams,
  OrgLinkStatusResult,
  OrgPolicyGetResult,
  OrgPolicySetParams,
  OrgPolicySetResult,
  OrgStatementResult,
  OrgUnlinkResult,
  OwnerChoicesResult,
  OwnerPeopleParams,
  OwnerPeopleResult,
  OwnerTransferParams,
  OwnerTransferResult,
  PageArtifactResult,
  PageChangeResult,
  PageCheckOutParams,
  PageCloseDraftParams,
  PageCopyParams,
  PageDeleteParams,
  PageDeleteResult,
  PageFindParams,
  PageFindResult,
  PageInviteParams,
  PageListParams,
  PageListResult,
  PagePeopleParams,
  PagePeopleResult,
  PagePersonResult,
  PagePublishDraftParams,
  PagePublishParams,
  PageReadParams,
  PageReleasesParams,
  PageReleasesResult,
  PageRemovePersonParams,
  PageRemovePersonResult,
  PageReplaceLinkParams,
  PageRestoreParams,
  PageRestoreSaveParams,
  PageRestoreSaveResult,
  PageResult,
  PageSavesParams,
  PageSavesResult,
  PageSetAccessParams,
  PageSetLiveParams,
  PageSetOptionsParams,
  PageSetRoleParams,
  PageSetServerUnlockParams,
  PageStandingParams,
  PageStandingResult,
  PageTakeDownParams,
  PageVisitsParams,
  PageVisitsResult,
  PairingApproveParams,
  PairingApproveResult,
  PairingCreateParams,
  PairingCreateResult,
  PairingInvitationParams,
  PairingOwnerStatus,
  PairingPendingResult,
  PairingSetLinkingParams,
  PairingSetLinkingResult,
  PairingSetTunnelParams,
  PairingSetTunnelResult,
  PairingTunnelResult,
  PeerEnrollParams,
  PeerFollowParams,
  PeerFollowResult,
  PeerForgetParams,
  PeerGateway,
  PeerListResult,
  PeerRelayParams,
  PersonChangeResult,
  PersonInviteParams,
  PersonInviteResult,
  PersonInvitesParams,
  PersonInvitesResult,
  PersonMembershipResult,
  PersonRemoveParams,
  PersonRenameParams,
  PersonRenameResult,
  PersonRestoreParams,
  PersonSetRoleParams,
  PersonWithdrawInviteParams,
  PhoneAuthorizationStatus,
  PhoneAuthorizeParams,
  PhoneDiscovery,
  PhoneEndpointParams,
  PhoneStatusParams,
  PreviewOpenParams,
  PreviewOpenResult,
  ProductSessionReady,
  ProfileChangeResult,
  ProfileConnectorParams,
  ProfileListParams,
  ProfileListResult,
  ProfileRemoveParams,
  ProfileSaveParams,
  ProjectRulesParams,
  ProjectRulesResult,
  ProviderCloseParams,
  ProviderCloseResult,
  ProviderProbeParams,
  ProviderProbeResult,
  ReferenceOpenParams,
  ReferenceOpenResult,
  RemoteAddParams,
  RemoteCredentialResult,
  RemoteGateway,
  RemoteIdParams,
  RemoteListResult,
  ReplyStyleReadParams,
  ReplyStyleSetParams,
  ReplyStyles,
  RuleChangeParams,
  RuleChangeResult,
  ServerActivityResult,
  ServerDrainResult,
  ServerHealthResult,
  ServerReachResult,
  SessionAuthenticateParams,
  SessionIdentity,
  SessionRefreshParams,
  ShareCandidatesParams,
  ShareCandidatesResult,
  ShareChangeResult,
  ShareChatsParams,
  ShareChatsResult,
  ShareGrantParams,
  ShareListParams,
  ShareListResult,
  ShareOfferParams,
  ShareOfferResult,
  ShareOfferRevokeParams,
  ShareOffersParams,
  ShareOffersResult,
  ShareReceivedParams,
  ShareReceivedResult,
  ShareRevokeParams,
  TabOpenParams,
  TabOpenResult,
  TerminalCloseParams,
  TerminalDetachParams,
  TerminalForgetSavedParams,
  TerminalHistoryParams,
  TerminalInputParams,
  TerminalListResult,
  TerminalOpenParams,
  TerminalOpenResult,
  TerminalReadParams,
  TerminalReadResult,
  TerminalRenameParams,
  TerminalResumeSettings,
  TerminalResumeState,
  TerminalViewParams,
  TranscriptAttachmentRange,
  TranscriptPage,
  UsageSummaryParams,
  UsageSummaryResult,
  VaultPassphraseChangeStatus,
  VaultPassphraseParams,
  VaultRecoveryCode,
  VaultRecoveryCodeParams,
  VaultStatus,
  VisitorStatementParams,
  VisitorStatementResult,
  VoiceCall,
  VoiceCallLeaseParams,
  VoiceCallLeaseResult,
  VoiceReadParams,
  VoiceReadResult,
  VoiceSaveKeyParams,
  VoiceStartCallParams,
  VoiceStatus,
  WorkspaceAnswerParams,
  WorkspaceAnswerResult,
  WorkspaceArrangeParams,
  WorkspaceClosePaneParams,
  WorkspaceControlResult,
  WorkspacePublishParams,
  WorkspacePublishResult,
  WorkspaceReadResult,
} from "./product.js"

/** Every product method by its wire name, with the params it takes and what it answers. Where requestId is true, the request id belongs to the call and is not among the params. Errors are the codes the method adds to the shared refusals; without them, its codes are not listed yet. A follow tells changes of the type named by change. */
export interface ProductMethods {
  "session.authenticate": {
    params: SessionAuthenticateParams
    result: ProductSessionReady
  }
  "auth.session": { params: Record<string, never>; result: ProductSessionReady }
  "session.refresh": { params: SessionRefreshParams; result: ProductSessionReady }
  "server.health": {
    params: Record<string, never>
    result: ServerHealthResult
    errors: never
  }
  "server.reach": {
    params: Record<string, never>
    result: ServerReachResult
    errors: never
  }
  "providers.closeIssue": {
    params: ProviderCloseParams
    result: ProviderCloseResult
    errors: "issues_unavailable" | "issue_source_stale"
  }
  "providers.probe": {
    params: ProviderProbeParams
    result: ProviderProbeResult
    errors: "audit_unavailable"
  }
  "server.activity": {
    params: Record<string, never>
    result: ServerActivityResult
    errors: never
  }
  "server.drain": {
    params: Record<string, never>
    result: ServerDrainResult
    errors: never
  }
  "server.reopen": { params: Record<string, never>; result: EmptyResult; errors: never }
  "credential.issue": {
    params: Omit<CredentialIssueParams, "requestId">
    result: IssuedCredentialResult | ExistingCredentialResult
    requestId: true
    errors:
      | "credential_capacity"
      | "credential_conflict"
      | "credential_store_unavailable"
      | "display_name_required"
  }
  "credential.issueWindow": {
    params: CredentialIssueWindowParams
    result: IssuedCredentialResult
    errors:
      | "credential_capacity"
      | "credential_conflict"
      | "credential_not_found"
      | "credential_store_unavailable"
  }
  "credential.list": {
    params: CredentialListParams
    result: CredentialListResult
    errors: "credential_store_unavailable"
  }
  "credential.revoke": {
    params: Omit<CredentialRevokeParams, "requestId">
    result: CredentialRevokeResult
    requestId: true
    errors:
      | "audit_unavailable"
      | "credential_capacity"
      | "credential_conflict"
      | "credential_not_found"
      | "credential_store_unavailable"
  }
  "group.list": {
    params: Record<string, never>
    result: GroupListResult
    errors: "group_store_unavailable"
  }
  "group.members": {
    params: GroupMembersParams
    result: GroupMembersResult
    errors: "group_not_found" | "group_store_unavailable"
  }
  "group.create": {
    params: GroupCreateParams
    result: GroupChangeResult
    errors:
      | "group_parent_not_found"
      | "group_too_deep"
      | "group_member_not_found"
      | "group_capacity"
      | "group_store_unavailable"
  }
  "person.rename": {
    params: PersonRenameParams
    result: PersonRenameResult
    errors: "person_not_found" | "person_capacity" | "person_store_unavailable"
  }
  "person.membership": {
    params: Record<string, never>
    result: PersonMembershipResult
    errors: never
  }
  "person.invite": {
    params: PersonInviteParams
    result: PersonInviteResult
    errors:
      | "person_capacity"
      | "person_store_unavailable"
      | "membership_managed_by_provider"
      | "person_standing_conflict"
  }
  "person.invites": {
    params: PersonInvitesParams
    result: PersonInvitesResult
    errors: "person_store_unavailable" | "membership_managed_by_provider"
  }
  "person.withdrawInvite": {
    params: PersonWithdrawInviteParams
    result: PersonChangeResult
    errors:
      | "person_capacity"
      | "person_store_unavailable"
      | "membership_managed_by_provider"
      | "invite_not_found"
      | "person_standing_conflict"
  }
  "person.remove": {
    params: PersonRemoveParams
    result: PersonChangeResult
    errors:
      | "person_not_found"
      | "person_capacity"
      | "person_store_unavailable"
      | "membership_managed_by_provider"
      | "person_standing_conflict"
      | "person_last_admin"
  }
  "person.restore": {
    params: PersonRestoreParams
    result: PersonChangeResult
    errors:
      | "person_not_found"
      | "person_capacity"
      | "person_store_unavailable"
      | "membership_managed_by_provider"
      | "person_standing_conflict"
  }
  "person.setRole": {
    params: PersonSetRoleParams
    result: PersonChangeResult
    errors:
      | "person_not_found"
      | "person_capacity"
      | "person_store_unavailable"
      | "membership_managed_by_provider"
      | "person_standing_conflict"
      | "person_last_admin"
  }
  "group.rename": {
    params: GroupRenameParams
    result: GroupChangeResult
    errors:
      | "group_not_found"
      | "group_member_not_found"
      | "group_capacity"
      | "group_store_unavailable"
  }
  "group.move": {
    params: GroupMoveParams
    result: GroupChangeResult
    errors:
      | "group_not_found"
      | "group_parent_not_found"
      | "group_root_fixed"
      | "group_cycle"
      | "group_too_deep"
      | "group_member_not_found"
      | "group_capacity"
      | "group_store_unavailable"
  }
  "group.delete": {
    params: GroupDeleteParams
    result: GroupChangeResult
    errors:
      | "group_not_found"
      | "group_root_fixed"
      | "group_has_children"
      | "group_owns_resources"
      | "group_has_shares"
      | "group_member_not_found"
      | "group_capacity"
      | "group_store_unavailable"
  }
  "group.addMember": {
    params: GroupMemberParams
    result: GroupChangeResult
    errors:
      | "group_not_found"
      | "group_root_fixed"
      | "group_already_member"
      | "group_member_not_found"
      | "group_capacity"
      | "group_store_unavailable"
  }
  "group.removeMember": {
    params: GroupMemberParams
    result: GroupChangeResult
    errors:
      | "group_not_found"
      | "group_root_fixed"
      | "group_not_member"
      | "group_member_not_found"
      | "group_capacity"
      | "group_store_unavailable"
  }
  "browser.loginCode": {
    params: Record<string, never>
    result: BrowserLoginCodeResult
    errors: "browser_login_codes_full"
  }
  "conversation.create": {
    params: Omit<ConversationCreateParams, "requestId">
    result: ConversationCreateResult
    requestId: true
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_capacity"
      | "conversation_closed"
      | "conversation_configuration_changed"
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
      | "approval_request_conflict"
      | "model_change_uncertain"
      | "submission_conflict"
      | "submission_unresolved"
      | "channel_not_found"
      | "app_limit_reached"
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
  "conversation.read": {
    params: ConversationReadParams
    result: ConversationView
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_capacity"
      | "conversation_closed"
      | "conversation_configuration_changed"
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
      | "approval_request_conflict"
      | "model_change_uncertain"
      | "profile_required"
      | "profile_not_usable"
      | "model_account_missing"
      | "owner_required"
      | "revoked"
  }
  "conversation.recordsHead": {
    params: ConversationRecordsHeadParams
    result: ConversationRecordsHeadResult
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
  "conversation.recordsPage": {
    params: ConversationRecordsPageParams
    result: ConversationRecordsPageResult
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
  "conversation.list": {
    params: ConversationListParams
    result: ConversationListResult
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_configuration_changed"
  }
  "conversation.observe": {
    params: ConversationObserveParams
    result: ConversationObserveResult
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_configuration_changed"
  }
  "conversation.send": {
    params: Omit<ConversationSendParams, "requestId">
    result: ConversationReceipt
    requestId: true
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_capacity"
      | "conversation_closed"
      | "conversation_configuration_changed"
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
      | "approval_request_conflict"
      | "model_change_uncertain"
      | "submission_conflict"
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
      | "app_limit_reached"
      | "image_input_unsupported"
      | "attachment_not_found"
      | "attachment_unavailable"
      | "comment_target_gone"
      | "message_quota_exceeded"
      | "outputs_full"
  }
  "conversation.steer": {
    params: Omit<ConversationSendParams, "requestId">
    result: ConversationReceipt
    requestId: true
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_capacity"
      | "conversation_closed"
      | "conversation_configuration_changed"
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
      | "approval_request_conflict"
      | "model_change_uncertain"
      | "submission_conflict"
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
      | "app_limit_reached"
      | "image_input_unsupported"
      | "attachment_not_found"
      | "attachment_unavailable"
      | "comment_target_gone"
      | "message_quota_exceeded"
      | "outputs_full"
  }
  "conversation.remove": {
    params: Omit<ConversationRemoveParams, "requestId">
    result: ConversationMutationResult
    requestId: true
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_capacity"
      | "conversation_closed"
      | "conversation_configuration_changed"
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
      | "approval_request_conflict"
      | "model_change_uncertain"
  }
  "conversation.stop": {
    params: Omit<ConversationStopParams, "requestId">
    result: ConversationCommandReceipt
    requestId: true
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_capacity"
      | "conversation_closed"
      | "conversation_configuration_changed"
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
      | "approval_request_conflict"
      | "model_change_uncertain"
      | "submission_conflict"
      | "submission_unresolved"
      | "steering_unconfirmed"
      | "turn_running"
      | "revoked"
      | "revoked_after_save"
      | "unavailable_after_save"
      | "share_comment_only"
  }
  "conversation.receipt": {
    params: ConversationReceiptParams
    result: ConversationReceiptResult
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_closed"
      | "conversation_configuration_changed"
      | "agent_unavailable"
      | "agent_operation_failed"
      | "revoked"
      | "share_comment_only"
      | "submission_conflict"
      | "submission_unresolved"
      | "channel_not_found"
  }
  "conversation.message": {
    params: Omit<ConversationMessageParams, "requestId">
    result: ConversationMessageReceipt
    requestId: true
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_capacity"
      | "conversation_closed"
      | "conversation_configuration_changed"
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
      | "approval_request_conflict"
      | "model_change_uncertain"
      | "idempotency_conflict"
      | "message_quota_exceeded"
      | "revoked"
      | "share_comment_only"
  }
  "conversation.messageStatus": {
    params: ConversationMessageStatusParams
    result: ConversationMessageStatusResult
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_closed"
      | "conversation_configuration_changed"
      | "agent_unavailable"
      | "agent_operation_failed"
      | "revoked"
      | "share_comment_only"
  }
  "conversation.answer": {
    params: Omit<ConversationAnswerParams, "requestId">
    result: ConversationMutationResult
    requestId: true
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_capacity"
      | "conversation_closed"
      | "conversation_configuration_changed"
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
      | "approval_request_conflict"
      | "model_change_uncertain"
      | "stale_permission"
      | "submission_unresolved"
      | "revoked"
      | "share_comment_only"
  }
  "conversation.permissionReview": {
    params: ConversationPermissionReviewParams
    result: ConversationPermissionReviewResult
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_closed"
      | "conversation_configuration_changed"
      | "agent_unavailable"
      | "agent_operation_failed"
      | "revoked"
      | "share_comment_only"
      | "stale_permission"
  }
  "conversation.questionReview": {
    params: ConversationQuestionReviewParams
    result: ConversationQuestionReviewResult
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_closed"
      | "conversation_configuration_changed"
      | "agent_unavailable"
      | "agent_operation_failed"
      | "revoked"
      | "share_comment_only"
      | "stale_permission"
  }
  "conversation.answerQuestion": {
    params: Omit<ConversationAnswerQuestionParams, "requestId">
    result: ConversationMutationResult
    requestId: true
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_capacity"
      | "conversation_closed"
      | "conversation_configuration_changed"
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
      | "approval_request_conflict"
      | "model_change_uncertain"
      | "stale_permission"
      | "submission_unresolved"
      | "revoked"
      | "share_comment_only"
  }
  "conversation.cancel": {
    params: Omit<ConversationCancelParams, "requestId">
    result: ConversationMutationResult
    requestId: true
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_capacity"
      | "conversation_closed"
      | "conversation_configuration_changed"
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
      | "approval_request_conflict"
      | "model_change_uncertain"
      | "stale_permission"
      | "submission_unresolved"
      | "revoked"
      | "share_comment_only"
  }
  "conversation.close": {
    params: Omit<ConversationCloseParams, "requestId">
    result: ConversationMutationResult
    requestId: true
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_capacity"
      | "conversation_closed"
      | "conversation_configuration_changed"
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
      | "approval_request_conflict"
      | "model_change_uncertain"
      | "attachment_cleanup_unavailable"
  }
  "conversation.archive": {
    params: Omit<ConversationArchiveParams, "requestId">
    result: ConversationMutationResult
    requestId: true
  }
  "conversation.unarchive": {
    params: Omit<ConversationArchiveParams, "requestId">
    result: ConversationMutationResult
    requestId: true
  }
  "conversation.rename": {
    params: Omit<ConversationRenameParams, "requestId">
    result: ConversationMutationResult
    requestId: true
  }
  "conversation.decisions": {
    params: ConversationDecisionsParams
    result: ConversationDecisionsResult
  }
  "conversation.pauseAutoPick": {
    params: ConversationPauseAutoPickParams
    result: ConversationPauseAutoPickResult
  }
  "decision.explain": { params: DecisionExplainParams; result: DecisionExplainResult }
  "decision.log": { params: DecisionLogParams; result: DecisionLogResult }
  "decision.overview": { params: DecisionOverviewParams; result: DecisionOverviewResult }
  "decision.helperSettings": {
    params: DecisionHelperSettingsParams
    result: DecisionHelperSettingsState
  }
  "decision.setHelper": {
    params: DecisionSetHelperParams
    result: DecisionSetHelperResult
  }
  "decision.helperQueue": {
    params: DecisionHelperQueueParams
    result: DecisionHelperQueueResult
  }
  "decision.showAnyway": {
    params: DecisionShowAnywayParams
    result: DecisionShowAnywayResult
  }
  "decision.forgetNote": {
    params: DecisionForgetNoteParams
    result: DecisionForgetNoteResult
  }
  "project.rules": { params: ProjectRulesParams; result: ProjectRulesResult }
  "rule.change": { params: RuleChangeParams; result: RuleChangeResult }
  "conversation.delete": {
    params: Omit<ConversationDeleteParams, "requestId">
    result: ConversationMutationResult
    requestId: true
  }
  "conversation.reorder": {
    params: Omit<ConversationReorderParams, "requestId">
    result: ConversationReorderResult
    requestId: true
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_capacity"
      | "conversation_closed"
      | "conversation_configuration_changed"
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
      | "approval_request_conflict"
      | "model_change_uncertain"
      | "submission_unresolved"
  }
  "artifact.read": {
    params: ArtifactReadParams
    result: ArtifactReadResult
    errors:
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "attachment_not_found"
      | "attachment_unavailable"
      | "artifact_not_found"
  }
  "artifact.get": {
    params: ArtifactGetParams
    result: ArtifactGetResult
    errors: "artifact_not_found" | "conversation_not_found"
  }
  "artifact.versions": {
    params: ArtifactVersionsParams
    result: ArtifactVersionsResult
    errors: "artifact_not_found" | "conversation_not_found"
  }
  "artifact.library": {
    params: ArtifactLibraryParams
    result: ArtifactLibraryResult
    errors: never
  }
  "artifact.opened": {
    params: ArtifactOpenedParams
    result: ArtifactOpenedResult
    errors: "artifact_not_found" | "conversation_not_found"
  }
  "artifact.revise": {
    params: Omit<ArtifactReviseParams, "requestId">
    result: ArtifactWriteResult
    requestId: true
    errors:
      | "artifact_not_found"
      | "conversation_not_found"
      | "capabilities_refused"
      | "quota"
      | "idempotency_conflict"
      | "stale_version"
      | "replace_required"
      | "not_a_document"
      | "version_cap"
      | "attachment_not_found"
  }
  "artifact.save": {
    params: Omit<ArtifactSaveParams, "requestId">
    result: ArtifactSaveResult
    requestId: true
    errors:
      | "conversation_not_found"
      | "conversation_deleted"
      | "conversation_storage_unavailable"
      | "conversation_state_unreadable"
      | "conversation_configuration_changed"
      | "conversation_capacity"
      | "conversation_closed"
      | "audit_unavailable"
      | "approval_mode_uncertain"
      | "approval_request_conflict"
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
      | "channel_not_found"
      | "owner_required"
      | "method_unavailable"
      | "app_limit_reached"
      | "revoked"
      | "submission_conflict"
      | "submission_unresolved"
      | "idempotency_conflict"
      | "replace_required"
      | "version_cap"
      | "quota"
      | "outputs_full"
  }
  "tab.open": { params: TabOpenParams; result: TabOpenResult }
  "record.list": {
    params: AppRecordListParams
    result: AppRecordListResult
    errors: "app_not_installed" | "apps_storage_unavailable"
  }
  "record.read": {
    params: AppRecordReadParams
    result: AppRecordReadResult
    errors: "apps_storage_unavailable"
  }
  "record.write": {
    params: AppRecordWriteParams
    result: AppRecordWriteResult
    errors:
      | "app_not_installed"
      | "app_record_conflict"
      | "app_records_full"
      | "apps_storage_unavailable"
  }
  "record.delete": {
    params: AppRecordDeleteParams
    result: AppRecordDeleteResult
    errors:
      | "app_not_installed"
      | "app_record_conflict"
      | "apps_audit_unavailable"
      | "apps_storage_unavailable"
  }
  "reference.open": {
    params: ReferenceOpenParams
    result: ReferenceOpenResult
    errors: "not_found"
  }
  "artifact.comments": {
    params: ArtifactCommentsParams
    result: ArtifactCommentsResult
    errors: "artifact_not_found" | "conversation_not_found"
  }
  "artifact.replies": {
    params: ArtifactRepliesParams
    result: ArtifactRepliesResult
    errors: "artifact_not_found" | "conversation_not_found" | "comment_target_gone"
  }
  "artifact.comment": {
    params: Omit<ArtifactCommentParams, "requestId">
    result: ArtifactCommentResult
    requestId: true
    errors:
      | "artifact_not_found"
      | "conversation_not_found"
      | "capabilities_refused"
      | "comment_target_gone"
      | "quota"
      | "rate_limited"
      | "idempotency_conflict"
  }
  "artifact.reply": {
    params: Omit<ArtifactReplyParams, "requestId">
    result: ArtifactCommentResult
    requestId: true
    errors:
      | "artifact_not_found"
      | "conversation_not_found"
      | "capabilities_refused"
      | "comment_target_gone"
      | "quota"
      | "rate_limited"
      | "idempotency_conflict"
  }
  "artifact.resolve": {
    params: Omit<ArtifactResolveParams, "requestId">
    result: ArtifactCommentResult
    requestId: true
    errors:
      | "artifact_not_found"
      | "conversation_not_found"
      | "capabilities_refused"
      | "comment_target_gone"
      | "rate_limited"
      | "idempotency_conflict"
  }
  "attachment.begin": {
    params: Omit<AttachmentBeginParams, "requestId">
    result: AttachmentBeginResult
    requestId: true
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "image_input_unsupported"
      | "attachment_capacity"
      | "attachment_storage_unavailable"
      | "audit_unavailable"
  }
  "attachment.write": {
    params: AttachmentWriteParams
    result: AttachmentWriteResult
    errors:
      | "conversations_not_configured"
      | "upload_ticket_invalid"
      | "upload_failed"
      | "image_input_unsupported"
      | "unsupported_image"
      | "image_too_large"
      | "attachment_storage_unavailable"
      | "audit_unavailable"
  }
  "agentAccount.list": {
    params: Record<string, never>
    result: AgentAccountListResult
    errors: "account_store_unavailable"
  }
  "agentAccount.add": {
    params: Omit<AgentAccountAddParams, "requestId">
    result: AgentAccount
    requestId: true
    errors:
      | "account_limit_reached"
      | "account_not_found"
      | "account_store_unavailable"
      | "agent_unavailable"
      | "label_taken"
  }
  "agentAccount.rename": {
    params: AgentAccountRenameParams
    result: AgentAccount
    errors: "account_not_found" | "account_store_unavailable" | "label_taken"
  }
  "agentAccount.setDefault": {
    params: AgentAccountSetDefaultParams
    result: EmptyResult
    errors: "account_not_active" | "account_not_found" | "account_store_unavailable"
  }
  "agentAccount.setKey": {
    params: Omit<AgentAccountSetKeyParams, "requestId">
    result: AgentAccount
    requestId: true
    errors:
      | "account_not_active"
      | "account_not_found"
      | "account_store_unavailable"
      | "agent_unavailable"
  }
  "agentAccount.remove": {
    params: AgentAccountRemoveParams
    result: AgentAccount
    errors: "account_not_found" | "account_store_unavailable"
  }
  "agentAccount.signInCommand": {
    params: AgentAccountSignInCommandParams
    result: AgentAccountSignInCommandResult
    errors:
      | "account_not_active"
      | "account_not_found"
      | "account_store_unavailable"
      | "agent_not_installed"
      | "agent_signs_in_with_its_provider"
      | "agent_unavailable"
  }
  "awayKey.list": {
    params: Record<string, never>
    result: AwayKeys
    errors: "away_key_storage_unavailable" | "vault_locked"
  }
  "awayKey.save": {
    params: Omit<AwayKeySaveParams, "requestId">
    result: AwayKeys
    requestId: true
    errors:
      | "away_key_audit_unavailable"
      | "away_key_not_taken"
      | "away_key_storage_unavailable"
      | "vault_locked"
  }
  "awayKey.forget": {
    params: Omit<AwayKeyForgetParams, "requestId">
    result: AwayKeys
    requestId: true
    errors:
      | "away_key_audit_unavailable"
      | "away_key_not_taken"
      | "away_key_storage_unavailable"
      | "vault_locked"
  }
  "awayKey.lend": {
    params: Omit<AwayKeyLendParams, "requestId">
    result: EmptyResult
    requestId: true
    errors: "away_key_audit_unavailable" | "away_key_not_taken"
  }
  "agents.list": {
    params: Record<string, never>
    result: AgentsListResult
    errors: "conversations_not_configured"
  }
  "agents.describe": {
    params: Record<string, never>
    result: AgentsDescribeResult
    errors: never
  }
  "agents.applyLaunchSources": {
    params: Omit<AgentsApplyLaunchSourcesParams, "requestId">
    result: AgentsApplyLaunchSourcesResult
    requestId: true
    errors:
      | "agent_runtime_audit_failed"
      | "conversations_not_configured"
      | "gateway_cannot_restart"
  }
  "agents.setLaunchSource": {
    params: Omit<AgentsSetLaunchSourceParams, "requestId">
    result: AgentsSetLaunchSourceResult
    requestId: true
    errors:
      | "agent_runtime_audit_failed"
      | "agent_runtime_storage_failed"
      | "conversations_not_configured"
  }
  "agents.setNativeHooks": {
    params: Omit<AgentsSetNativeHooksParams, "requestId">
    result: AgentsSetNativeHooksResult
    requestId: true
    errors:
      | "agent_runtime_audit_failed"
      | "agent_runtime_storage_failed"
      | "conversations_not_configured"
  }
  "agents.follow": {
    params: AgentsFollowParams
    result: EmptyResult
    change: AgentsListResult
    errors: "follow_limit_reached"
  }
  "follows.stop": { params: FollowsStopParams; result: EmptyResult; errors: never }
  "agents.runtimeStatus": {
    params: Record<string, never>
    result: AgentsRuntimeStatusResult
    errors: never
  }
  "agents.recheckRuntimes": {
    params: Omit<AgentsRecheckRuntimesParams, "requestId">
    result: AgentsRecheckRuntimesResult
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
      | "conversations_not_configured"
  }
  "agents.setEnabled": {
    params: Omit<AgentsSetEnabledParams, "requestId">
    result: AgentsSetEnabledResult
    requestId: true
    errors:
      | "agent_runtime_audit_failed"
      | "agent_runtime_storage_failed"
      | "conversations_not_configured"
      | "launch_changed"
      | "not_a_catalog_agent"
  }
  "conversation.setApprovalMode": {
    params: Omit<ConversationSetApprovalModeParams, "requestId">
    result: ConversationSetApprovalModeResult
    requestId: true
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_capacity"
      | "conversation_closed"
      | "conversation_configuration_changed"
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
      | "approval_request_conflict"
      | "model_change_uncertain"
      | "approval_mode_not_applied"
      | "model_change_not_applied"
  }
  "conversation.setUsageLimitAutoContinue": {
    params: Omit<ConversationSetUsageLimitAutoContinueParams, "requestId">
    result: ConversationSetUsageLimitAutoContinueResult
    requestId: true
    errors: never
  }
  "conversation.catalogueHead": {
    params: ConversationCatalogueHeadParams
    result: ConversationCatalogueHeadResult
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
  "conversation.catalogueManifest": {
    params: ConversationCatalogueManifestParams
    result: ConversationCatalogueManifestResult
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
  "conversation.catalogueResolve": {
    params: ConversationCatalogueResolveParams
    result: ConversationCatalogueResolveResult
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
  "mcp.callTool": {
    params: Omit<McpCallToolParams, "requestId">
    result: McpCallToolResult
    requestId: true
    errors:
      | "conversation_not_found"
      | "conversation_deleted"
      | "conversation_storage_unavailable"
      | "conversation_state_unreadable"
      | "conversation_configuration_changed"
      | "conversation_capacity"
      | "conversation_closed"
      | "audit_unavailable"
      | "approval_mode_uncertain"
      | "approval_request_conflict"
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
      | "mcp_session_unavailable"
      | "mcp_timed_out"
      | "mcp_result_too_large"
      | "mcp_unreachable"
      | "mcp_unauthorized"
      | "mcp_insufficient_scope"
      | "mcp_remote_error"
  }
  "mcp.readResource": {
    params: Omit<McpReadResourceParams, "requestId">
    result: McpReadResourceResult
    requestId: true
    errors:
      | "conversation_not_found"
      | "conversation_deleted"
      | "conversation_storage_unavailable"
      | "conversation_state_unreadable"
      | "conversation_configuration_changed"
      | "conversation_capacity"
      | "conversation_closed"
      | "audit_unavailable"
      | "approval_mode_uncertain"
      | "approval_request_conflict"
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
      | "mcp_session_unavailable"
      | "mcp_timed_out"
      | "mcp_result_too_large"
      | "mcp_unreachable"
      | "mcp_unauthorized"
      | "mcp_insufficient_scope"
      | "mcp_remote_error"
  }
  "mcp.releaseApp": {
    params: Omit<McpReleaseAppParams, "requestId">
    result: ConversationMutationResult
    requestId: true
    errors:
      | "conversation_not_found"
      | "conversation_deleted"
      | "conversation_storage_unavailable"
      | "conversation_configuration_changed"
  }
  "mcp.sendMessage": {
    params: Omit<McpSendMessageParams, "requestId">
    result: McpSendMessageResult
    requestId: true
    errors:
      | "conversation_not_found"
      | "conversation_deleted"
      | "conversation_storage_unavailable"
      | "conversation_state_unreadable"
      | "conversation_configuration_changed"
      | "conversation_capacity"
      | "conversation_closed"
      | "audit_unavailable"
      | "approval_mode_uncertain"
      | "approval_request_conflict"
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
      | "submission_conflict"
      | "submission_unresolved"
      | "approval_mode_not_applied"
      | "model_change_uncertain"
      | "agent_exited"
      | "context_not_restored"
      | "profile_required"
      | "profile_not_usable"
      | "model_account_missing"
      | "app_limit_reached"
      | "revoked"
  }
  "mcp.updateModelContext": {
    params: Omit<McpUpdateModelContextParams, "requestId">
    result: ConversationMutationResult
    requestId: true
    errors:
      | "conversation_not_found"
      | "conversation_deleted"
      | "conversation_storage_unavailable"
      | "conversation_state_unreadable"
      | "conversation_configuration_changed"
      | "conversation_capacity"
      | "conversation_closed"
      | "audit_unavailable"
      | "approval_mode_uncertain"
      | "approval_request_conflict"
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
    errors:
      | "mcp_servers_not_configured"
      | "mcp_servers_config_invalid"
      | "mcp_servers_config_too_large"
      | "mcp_servers_storage_unavailable"
  }
  "mcpServers.save": {
    params: McpServersSaveParams
    result: McpServersWriteResult
    errors:
      | "mcp_servers_not_configured"
      | "mcp_servers_invalid"
      | "mcp_servers_reserved_name"
      | "mcp_servers_not_found"
      | "mcp_servers_revision_conflict"
      | "mcp_servers_busy"
      | "mcp_servers_config_invalid"
      | "mcp_servers_config_too_large"
      | "mcp_servers_storage_unavailable"
      | "audit_unavailable"
      | "mcp_servers_stopping"
      | "mcp_servers_authorization_held"
  }
  "mcpServers.remove": {
    params: McpServersRemoveParams
    result: McpServersWriteResult
    errors:
      | "mcp_servers_not_configured"
      | "mcp_servers_reserved_name"
      | "mcp_servers_not_found"
      | "mcp_servers_revision_conflict"
      | "mcp_servers_busy"
      | "mcp_servers_config_invalid"
      | "mcp_servers_config_too_large"
      | "mcp_servers_storage_unavailable"
      | "audit_unavailable"
      | "mcp_servers_stopping"
      | "mcp_servers_authorization_held"
  }
  "mcpServers.inspect": {
    params: McpServersInspectParams
    result: McpServersInspectResult
    errors:
      | "mcp_servers_not_configured"
      | "mcp_servers_invalid"
      | "mcp_servers_reserved_name"
      | "mcp_servers_not_found"
      | "mcp_servers_busy"
      | "mcp_servers_config_invalid"
      | "mcp_servers_config_too_large"
      | "mcp_servers_storage_unavailable"
      | "audit_unavailable"
      | "mcp_servers_stopping"
      | "mcp_server_start_failed"
      | "mcp_server_timed_out"
      | "mcp_server_gone"
      | "mcp_server_malformed"
      | "mcp_server_remote_error"
      | "mcp_server_unreachable"
      | "mcp_server_unauthorized"
      | "mcp_server_insufficient_scope"
      | "mcp_server_session_collision"
  }
  "mcpServers.authorize": {
    params: McpServersAuthorizeParams
    result: McpServersAuthorizeResult
    errors:
      | "mcp_servers_not_configured"
      | "mcp_servers_not_found"
      | "mcp_servers_revision_conflict"
      | "mcp_servers_busy"
      | "mcp_servers_config_invalid"
      | "mcp_servers_config_too_large"
      | "mcp_servers_storage_unavailable"
      | "audit_unavailable"
      | "mcp_servers_store_unavailable"
      | "mcp_servers_registration_unsupported"
      | "mcp_servers_discovery_failed"
      | "mcp_servers_authorization_incomplete"
  }
  "mcpServers.revoke": {
    params: McpServersRevokeParams
    result: McpServersRevokeResult
    errors:
      | "mcp_servers_not_configured"
      | "mcp_servers_not_found"
      | "mcp_servers_revision_conflict"
      | "mcp_servers_config_invalid"
      | "mcp_servers_config_too_large"
      | "mcp_servers_storage_unavailable"
  }
  "apps.trusted": {
    params: Record<string, never>
    result: AppsTrustedResult
    errors: never
  }
  "apps.untrust": {
    params: Omit<AppsUntrustParams, "requestId">
    result: AppsUntrustResult
    requestId: true
    errors: never
  }
  "apps.starter": {
    params: AppsStarterParams
    result: AppsPackageResult
    errors:
      | "apps_not_configured"
      | "app_package_invalid"
      | "app_package_too_large"
      | "app_transfer_not_found"
      | "app_transfer_capacity"
      | "apps_storage_unavailable"
  }
  "apps.review": {
    params: AppsReviewParams
    result: AppReview
    errors:
      | "apps_not_configured"
      | "app_package_invalid"
      | "app_package_too_large"
      | "app_transfer_not_found"
      | "apps_storage_unavailable"
  }
  "apps.install": {
    params: Omit<AppsInstallParams, "requestId">
    result: AppsInstallResult
    requestId: true
    errors:
      | "apps_not_configured"
      | "app_package_invalid"
      | "app_package_too_large"
      | "app_transfer_not_found"
      | "app_review_stale"
      | "app_blocked"
      | "app_already_installed"
      | "apps_limit_reached"
      | "app_not_installed"
      | "apps_storage_unavailable"
      | "apps_audit_unavailable"
      | "app_credentials_unavailable"
      | "app_conversations_unavailable"
  }
  "apps.update": {
    params: Omit<AppsUpdateParams, "requestId">
    result: AppsUpdateResult
    requestId: true
    errors:
      | "apps_not_configured"
      | "app_package_invalid"
      | "app_package_too_large"
      | "app_transfer_not_found"
      | "app_review_stale"
      | "app_blocked"
      | "apps_limit_reached"
      | "app_not_installed"
      | "apps_storage_unavailable"
      | "apps_audit_unavailable"
      | "app_credential_conflict"
      | "app_credentials_unavailable"
      | "app_conversations_unavailable"
  }
  "apps.installed": {
    params: Record<string, never>
    result: AppsInstalledResult
    errors: "apps_not_configured" | "apps_storage_unavailable"
  }
  "apps.read": {
    params: AppsReadParams
    result: AppsPackageResult
    errors:
      | "apps_not_configured"
      | "app_not_installed"
      | "app_package_invalid"
      | "app_package_too_large"
      | "app_transfer_capacity"
      | "apps_storage_unavailable"
  }
  "apps.catalogue": {
    params: Record<string, never>
    result: AppsCatalogueResult
    errors: "apps_not_configured" | "apps_storage_unavailable"
  }
  "apps.catalogueRead": {
    params: AppsCatalogueReadParams
    result: AppsPackageResult
    errors:
      | "apps_not_configured"
      | "app_not_installed"
      | "app_package_invalid"
      | "app_package_too_large"
      | "app_transfer_capacity"
      | "apps_storage_unavailable"
  }
  "apps.uninstall": {
    params: Omit<AppsUninstallParams, "requestId">
    result: AppsUninstallResult
    requestId: true
    errors:
      | "apps_not_configured"
      | "app_not_installed"
      | "apps_storage_unavailable"
      | "apps_audit_unavailable"
      | "app_credential_conflict"
      | "app_credentials_unavailable"
      | "app_conversations_unavailable"
  }
  "apps.approveVersion": {
    params: Omit<AppsApproveVersionParams, "requestId">
    result: AppsApproveVersionResult
    requestId: true
    errors:
      | "apps_not_configured"
      | "app_package_invalid"
      | "app_package_too_large"
      | "app_transfer_not_found"
      | "app_review_stale"
      | "app_source_missing"
      | "app_team_rules_full"
      | "apps_storage_unavailable"
      | "apps_audit_unavailable"
  }
  "apps.blockSource": {
    params: Omit<AppsBlockSourceParams, "requestId">
    result: AppsBlockSourceResult
    requestId: true
    errors:
      | "apps_not_configured"
      | "app_team_rules_full"
      | "app_request_conflict"
      | "apps_storage_unavailable"
      | "apps_audit_unavailable"
      | "app_credential_conflict"
      | "app_credentials_unavailable"
      | "app_conversations_unavailable"
  }
  "apps.setMounted": {
    params: Omit<AppsSetMountedParams, "requestId">
    result: AppsSetMountedResult
    requestId: true
    errors:
      | "apps_not_configured"
      | "app_not_installed"
      | "apps_storage_unavailable"
      | "apps_audit_unavailable"
  }
  "apps.permissions": {
    params: AppsPermissionsParams
    result: AppsPermissionsResult
    errors: "apps_not_configured" | "app_not_installed" | "apps_storage_unavailable"
  }
  "apps.setPermission": {
    params: Omit<AppsSetPermissionParams, "requestId">
    result: AppsSetPermissionResult
    requestId: true
    errors:
      | "apps_not_configured"
      | "app_not_installed"
      | "app_permission_not_requested"
      | "apps_storage_unavailable"
      | "apps_audit_unavailable"
      | "app_credential_conflict"
      | "app_credentials_unavailable"
      | "app_conversations_unavailable"
  }
  "apps.issueCredential": {
    params: Omit<AppsIssueCredentialParams, "requestId">
    result: AppsIssueCredentialResult
    requestId: true
    errors:
      | "apps_not_configured"
      | "app_not_installed"
      | "app_blocked"
      | "app_review_stale"
      | "app_requests_nothing"
      | "apps_storage_unavailable"
      | "apps_audit_unavailable"
      | "app_credential_conflict"
      | "app_credentials_unavailable"
      | "app_conversations_unavailable"
  }
  "apps.revokeCredentials": {
    params: Omit<AppsRevokeCredentialsParams, "requestId">
    result: AppsRevokeCredentialsResult
    requestId: true
    errors:
      | "apps_not_configured"
      | "apps_audit_unavailable"
      | "app_credential_conflict"
      | "app_credentials_unavailable"
      | "app_conversations_unavailable"
  }
  "apps.stop": {
    params: Omit<AppsStopParams, "requestId">
    result: AppsStopResult
    requestId: true
    errors:
      | "apps_not_configured"
      | "app_not_installed"
      | "apps_storage_unavailable"
      | "apps_audit_unavailable"
      | "app_credentials_unavailable"
      | "app_conversations_unavailable"
  }
  "apps.transferBegin": {
    params: AppsTransferBeginParams
    result: AppsTransferBeginResult
    errors: "apps_not_configured" | "app_transfer_capacity" | "app_package_too_large"
  }
  "apps.transferWrite": {
    params: AppsTransferWriteParams
    result: AppsTransferWriteResult
    errors: "apps_not_configured" | "app_transfer_not_found" | "app_transfer_mismatch"
  }
  "apps.transferRead": {
    params: AppsTransferReadParams
    result: AppsTransferReadResult
    errors: "apps_not_configured" | "app_transfer_not_found"
  }
  "phone.endpoint": {
    params: PhoneEndpointParams
    result: PhoneDiscovery
    errors: "pairing_not_configured" | "pairing_unavailable"
  }
  "phone.authorize": {
    params: PhoneAuthorizeParams
    result: PhoneAuthorizationStatus
    errors:
      | "pairing_not_configured"
      | "pairing_not_found"
      | "pairing_conflict"
      | "pairing_ineligible"
      | "pairing_busy"
      | "pairing_unavailable"
      | "pairing_capacity"
      | "pairing_slot_occupied"
  }
  "phone.status": {
    params: PhoneStatusParams
    result: PhoneAuthorizationStatus
    errors:
      | "pairing_not_configured"
      | "pairing_not_found"
      | "pairing_conflict"
      | "pairing_ineligible"
      | "pairing_busy"
      | "pairing_unavailable"
  }
  "pairing.create": {
    params: PairingCreateParams
    result: PairingCreateResult
    errors:
      | "pairing_not_configured"
      | "pairing_not_found"
      | "pairing_conflict"
      | "pairing_ineligible"
      | "pairing_busy"
      | "pairing_unavailable"
      | "pairing_capacity"
      | "pairing_slot_occupied"
  }
  "pairing.pending": {
    params: Record<string, never>
    result: PairingPendingResult
    errors:
      | "pairing_not_configured"
      | "pairing_not_found"
      | "pairing_conflict"
      | "pairing_ineligible"
      | "pairing_busy"
      | "pairing_unavailable"
  }
  "pairing.status": {
    params: PairingInvitationParams
    result: PairingOwnerStatus
    errors:
      | "pairing_not_configured"
      | "pairing_not_found"
      | "pairing_conflict"
      | "pairing_ineligible"
      | "pairing_busy"
      | "pairing_unavailable"
  }
  "pairing.approve": {
    params: PairingApproveParams
    result: PairingApproveResult
    errors:
      | "pairing_not_configured"
      | "pairing_not_found"
      | "pairing_conflict"
      | "pairing_ineligible"
      | "pairing_busy"
      | "pairing_unavailable"
  }
  "pairing.deny": {
    params: PairingInvitationParams
    result: PairingOwnerStatus
    errors:
      | "pairing_not_configured"
      | "pairing_not_found"
      | "pairing_conflict"
      | "pairing_ineligible"
      | "pairing_busy"
      | "pairing_unavailable"
  }
  "pairing.cancel": {
    params: PairingInvitationParams
    result: PairingOwnerStatus
    errors:
      | "pairing_not_configured"
      | "pairing_not_found"
      | "pairing_conflict"
      | "pairing_ineligible"
      | "pairing_busy"
      | "pairing_unavailable"
  }
  "pairing.setLinking": {
    params: PairingSetLinkingParams
    result: PairingSetLinkingResult
    errors:
      | "pairing_busy"
      | "pairing_address_in_use"
      | "pairing_unavailable"
      | "pairing_audit_unavailable"
  }
  "pairing.setTunnel": {
    params: PairingSetTunnelParams
    result: PairingSetTunnelResult
    errors:
      | "pairing_busy"
      | "pairing_address_in_use"
      | "pairing_unavailable"
      | "pairing_audit_unavailable"
      | "pairing_linking_off"
      | "pairing_tunnel_incomplete"
  }
  "pairing.tunnel": {
    params: Record<string, never>
    result: PairingTunnelResult
    errors: "pairing_busy" | "pairing_unavailable"
  }
  "github.liveEvents": {
    params: GithubLiveEventsParams
    result: GithubConnection
    errors:
      | "github_not_configured"
      | "vault_locked"
      | "github_live_unavailable"
      | "github_live_capacity"
  }
  "github.status": {
    params: Record<string, never>
    result: GithubConnection
    errors: "github_not_configured" | "vault_locked" | "github_live_unavailable"
  }
  "github.connect": {
    params: Record<string, never>
    result: GithubConnection
    errors:
      | "github_not_configured"
      | "vault_locked"
      | "github_unreachable"
      | "github_rejected"
      | "github_storage_unavailable"
      | "github_audit_unavailable"
      | "github_live_unavailable"
  }
  "devices.list": {
    params: Record<string, never>
    result: DevicesListResult
    errors: never
  }
  "github.cancel": {
    params: Record<string, never>
    result: GithubConnection
    errors:
      | "github_not_configured"
      | "vault_locked"
      | "github_storage_unavailable"
      | "github_audit_unavailable"
      | "github_live_unavailable"
  }
  "github.disconnect": {
    params: Record<string, never>
    result: GithubConnection
    errors:
      | "github_not_configured"
      | "vault_locked"
      | "github_storage_unavailable"
      | "github_audit_unavailable"
      | "github_live_unavailable"
  }
  "github.repositories": {
    params: Record<string, never>
    result: GithubRepositoriesResult
    errors:
      | "github_not_configured"
      | "vault_locked"
      | "github_not_connected"
      | "github_unreachable"
  }
  "github.feed": {
    params: GithubFeedParams
    result: GithubFeedResult
    errors:
      | "github_not_configured"
      | "vault_locked"
      | "github_not_connected"
      | "github_unreachable"
  }
  "github.comments": {
    params: GithubCommentsParams
    result: GithubCommentsResult
    errors:
      | "github_not_configured"
      | "vault_locked"
      | "github_not_connected"
      | "github_unreachable"
  }
  "github.addComment": {
    params: GithubAddCommentParams
    result: GithubAddCommentResult
    errors:
      | "github_not_configured"
      | "vault_locked"
      | "github_not_connected"
      | "github_unreachable"
  }
  "github.reactComment": {
    params: GithubReactCommentParams
    result: GithubReactCommentResult
    errors:
      | "github_not_configured"
      | "vault_locked"
      | "github_not_connected"
      | "github_unreachable"
  }
  "github.unreactComment": {
    params: GithubUnreactCommentParams
    result: GithubUnreactCommentResult
    errors:
      | "github_not_configured"
      | "vault_locked"
      | "github_not_connected"
      | "github_unreachable"
  }
  "peer.enroll": {
    params: PeerEnrollParams
    result: PeerGateway
    errors:
      | "peer_not_configured"
      | "peer_busy"
      | "peer_unreachable"
      | "peer_invitation_refused"
      | "peer_wrong_invitation"
      | "peer_own_gateway"
      | "peer_exists"
      | "peer_capacity"
      | "peer_unavailable"
      | "peer_audit_unavailable"
  }
  "peer.list": {
    params: Record<string, never>
    result: PeerListResult
    errors: "peer_not_configured" | "peer_unavailable"
  }
  "peer.forget": {
    params: PeerForgetParams
    result: PeerGateway
    errors:
      | "peer_not_configured"
      | "peer_busy"
      | "peer_not_found"
      | "peer_unavailable"
      | "peer_audit_unavailable"
  }
  "peer.relay": {
    params: PeerRelayParams
    result: PeerGateway
    errors:
      | "peer_not_configured"
      | "peer_busy"
      | "peer_not_found"
      | "peer_unavailable"
      | "peer_audit_unavailable"
  }
  "peer.follow": {
    params: PeerFollowParams
    result: PeerFollowResult
    errors:
      | "peer_not_configured"
      | "peer_busy"
      | "peer_not_found"
      | "peer_unavailable"
      | "peer_audit_unavailable"
  }
  "remote.list": {
    params: Record<string, never>
    result: RemoteListResult
    errors: "vault_locked"
  }
  "remote.add": {
    params: RemoteAddParams
    result: RemoteGateway
    errors:
      | "vault_locked"
      | "wrongGateway"
      | "remote_already_added"
      | "remote_limit"
      | "remote_no_port"
      | "audit_unavailable"
  }
  "remote.remove": {
    params: RemoteIdParams
    result: RemoteGateway
    errors: "vault_locked" | "remote_not_found" | "audit_unavailable"
  }
  "remote.credential": {
    params: RemoteIdParams
    result: RemoteCredentialResult
    errors: "vault_locked" | "remote_not_found"
  }
  "grants.follow": {
    params: GrantsFollowParams
    result: EmptyResult
    change: GrantFollowed
    errors: "follow_limit_reached"
  }
  "conversation.followView": {
    params: ConversationFollowViewParams
    result: EmptyResult
    change: ConversationViewFollowed
    errors: "follow_limit_reached"
  }
  "conversation.followList": {
    params: ConversationFollowListParams
    result: EmptyResult
    change: ConversationListFollowed
    errors: "follow_limit_reached"
  }
  "conversation.share": {
    params: Omit<ConversationShareParams, "requestId">
    result: ConversationShareResult
    requestId: true
    errors:
      | "capabilities_refused"
      | "conversation_deleted"
      | "conversation_not_found"
      | "conversation_storage_unavailable"
      | "conversations_not_configured"
      | "share_grant_changed"
      | "share_target_not_paired"
  }
  "conversation.unshare": {
    params: Omit<ConversationUnshareParams, "requestId">
    result: ConversationMutationResult
    requestId: true
    errors:
      | "conversation_deleted"
      | "conversation_not_found"
      | "conversation_storage_unavailable"
      | "conversations_not_configured"
      | "share_grant_changed"
  }
  "conversation.shares": {
    params: ConversationSharesParams
    result: ConversationSharesResult
    errors:
      | "conversation_deleted"
      | "conversation_not_found"
      | "conversation_storage_unavailable"
      | "conversations_not_configured"
  }
  "directory.share": {
    params: Omit<DirectoryShareParams, "requestId">
    result: DirectoryShareResult
    requestId: true
    errors:
      | "directory_unavailable"
      | "not_a_file"
      | "not_found"
      | "request_conflict"
      | "share_target_not_paired"
      | "unsupported"
  }
  "directory.revoke": {
    params: Omit<DirectoryRevokeParams, "requestId">
    result: DirectoryRevokeResult
    requestId: true
    errors: "directory_unavailable" | "request_conflict" | "share_target_not_paired"
  }
  "directory.grants": {
    params: DirectoryGrantsParams
    result: DirectoryGrantsResult
    errors: "directory_unavailable"
  }
  "conversation.permissionRules": {
    params: ConversationPermissionRulesParams
    result: ConversationPermissionRulesResult
  }
  "conversation.revokePermissionRule": {
    params: Omit<ConversationRevokePermissionRuleParams, "requestId">
    result: ConversationRevokePermissionRuleResult
    requestId: true
  }
  "workspace.publish": {
    params: WorkspacePublishParams
    result: WorkspacePublishResult
    errors: never
  }
  "workspace.answer": {
    params: WorkspaceAnswerParams
    result: WorkspaceAnswerResult
    errors: never
  }
  "workspace.read": {
    params: Record<string, never>
    result: WorkspaceReadResult
    errors: never
  }
  "workspace.arrange": {
    params: WorkspaceArrangeParams
    result: WorkspaceControlResult
    errors:
      | "conversation_not_found"
      | "window_unavailable"
      | "window_busy"
      | "window_not_answering"
      | "audit_unavailable"
      | "conversation_not_listed"
      | "not_on_screen"
      | "tab_not_found"
      | "no_session_list"
      | "no_chat_focused"
      | "no_room"
      | "covered"
  }
  "workspace.closePane": {
    params: WorkspaceClosePaneParams
    result: WorkspaceControlResult
    errors:
      | "conversation_not_found"
      | "window_unavailable"
      | "window_busy"
      | "window_not_answering"
      | "audit_unavailable"
      | "conversation_not_listed"
      | "not_on_screen"
      | "tab_not_found"
      | "no_session_list"
      | "no_chat_focused"
      | "no_room"
      | "covered"
  }
  "channel.create": {
    params: Omit<ChannelCreateParams, "requestId">
    result: ChannelCreateResult
    requestId: true
    errors:
      | "conversations_not_configured"
      | "owner_required"
      | "channel_storage_unavailable"
      | "channel_folder_not_found"
      | "channel_folder_not_a_directory"
      | "channel_folder_refused"
      | "channel_resource_not_found"
      | "channel_limit_reached"
      | "channel_request_conflict"
      | "channel_issues_source_not_found"
      | "channel_issues_source_not_connected"
      | "channel_issues_source_unauthorized"
      | "channel_issues_source_unreachable"
  }
  "owner.transfer": {
    params: Omit<OwnerTransferParams, "requestId">
    result: OwnerTransferResult
    requestId: true
    errors:
      | "channel_holds_issues"
      | "channel_request_conflict"
      | "channel_storage_unavailable"
      | "conversations_not_configured"
      | "owner_required"
      | "profile_not_usable"
  }
  "owner.choices": {
    params: Record<string, never>
    result: OwnerChoicesResult
    errors: never
  }
  "owner.people": { params: OwnerPeopleParams; result: OwnerPeopleResult; errors: never }
  "channel.list": {
    params: ChannelListParams
    result: ChannelListResult
    errors:
      "conversations_not_configured" | "owner_required" | "channel_storage_unavailable"
  }
  "channel.setCoordinator": {
    params: Omit<ChannelSetCoordinatorParams, "requestId">
    result: ChannelSetCoordinatorResult
    requestId: true
    errors:
      "conversations_not_configured" | "owner_required" | "channel_storage_unavailable"
  }
  "channel.setDefaults": {
    params: Omit<ChannelSetDefaultsParams, "requestId">
    result: ChannelSetDefaultsResult
    requestId: true
    errors:
      "conversations_not_configured" | "owner_required" | "channel_storage_unavailable"
  }
  "channel.setHome": {
    params: Omit<ChannelSetHomeParams, "requestId">
    result: ChannelSetHomeResult
    requestId: true
    errors:
      | "conversations_not_configured"
      | "owner_required"
      | "channel_storage_unavailable"
      | "place_changed"
      | "box_not_found"
  }
  "channel.folderPack": {
    params: Omit<ChannelFolderPackParams, "requestId">
    result: ChannelFolderPackResult
    requestId: true
    errors:
      | "conversations_not_configured"
      | "owner_required"
      | "channel_storage_unavailable"
      | "channel_folder_too_large"
  }
  "channel.folderRead": {
    params: ChannelFolderReadParams
    result: ChannelFolderReadResult
    errors:
      | "conversations_not_configured"
      | "owner_required"
      | "channel_storage_unavailable"
      | "channel_copy_gone"
  }
  "channel.icon": {
    params: ChannelIconParams
    result: ChannelIconResult
    errors:
      "conversations_not_configured" | "owner_required" | "channel_storage_unavailable"
  }
  "channel.folderSeed": {
    params: Omit<ChannelFolderSeedParams, "requestId">
    result: ChannelFolderSeedResult
    requestId: true
    errors:
      | "conversations_not_configured"
      | "owner_required"
      | "channel_storage_unavailable"
      | "channel_folder_too_large"
      | "channel_copy_mismatch"
  }
  "replyStyle.read": { params: ReplyStyleReadParams; result: ReplyStyles }
  "replyStyle.set": { params: ReplyStyleSetParams; result: ReplyStyles }
  "conversation.followEvents": {
    params: ConversationFollowEventsParams
    result: EmptyResult
    change: ConversationEvent
    errors:
      | "follow_limit_reached"
      | "events_unsupported"
      | "event_history_pruned"
      | "event_history_gap"
      | "event_too_large"
  }
  "conversation.readEarlier": {
    params: ConversationReadEarlierParams
    result: ConversationEarlier
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_capacity"
      | "conversation_closed"
      | "conversation_configuration_changed"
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
      | "approval_request_conflict"
      | "model_change_uncertain"
  }
  "conversation.whoami": {
    params: ConversationWhoamiParams
    result: SessionIdentity
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_closed"
      | "conversation_configuration_changed"
      | "agent_operation_failed"
  }
  "conversation.readTranscript": {
    params: ConversationReadTranscriptParams
    result: TranscriptPage
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_closed"
      | "conversation_configuration_changed"
      | "agent_operation_failed"
  }
  "conversation.searchTranscript": {
    params: ConversationSearchTranscriptParams
    result: TranscriptPage
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_closed"
      | "conversation_configuration_changed"
      | "agent_operation_failed"
  }
  "conversation.readAttachment": {
    params: ConversationReadAttachmentParams
    result: TranscriptAttachmentRange
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_closed"
      | "conversation_configuration_changed"
      | "agent_operation_failed"
      | "attachment_not_found"
      | "attachment_unavailable"
      | "attachment_storage_unavailable"
  }
  "conversation.peek": {
    params: ConversationReadParams
    result: ConversationPeekResult
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_capacity"
      | "conversation_closed"
      | "conversation_configuration_changed"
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
      | "approval_request_conflict"
      | "model_change_uncertain"
  }
  "conversation.setModel": {
    params: Omit<ConversationSetModelParams, "requestId">
    result: ConversationSetModelResult
    requestId: true
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_capacity"
      | "conversation_closed"
      | "conversation_configuration_changed"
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
      | "approval_request_conflict"
      | "model_change_uncertain"
      | "selection_changed"
      | "model_change_not_applied"
      | "turn_running"
      | "profile_not_usable"
  }
  "conversation.switchAgent": {
    params: Omit<ConversationSwitchAgentParams, "requestId">
    result: ConversationSwitchAgentResult
    requestId: true
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_capacity"
      | "conversation_closed"
      | "conversation_configuration_changed"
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
      | "approval_request_conflict"
      | "model_change_uncertain"
      | "model_change_not_applied"
      | "turn_running"
      | "profile_not_usable"
  }
  "conversation.startFresh": {
    params: Omit<ConversationStartFreshParams, "requestId">
    result: ConversationMutationResult
    requestId: true
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_capacity"
      | "conversation_closed"
      | "conversation_configuration_changed"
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
      | "approval_request_conflict"
      | "model_change_uncertain"
  }
  "conversation.fork": {
    params: Omit<ConversationForkParams, "requestId">
    result: ConversationCreateResult
    requestId: true
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "conversation_capacity"
      | "conversation_closed"
      | "conversation_configuration_changed"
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
      | "approval_request_conflict"
      | "model_change_uncertain"
      | "submission_conflict"
      | "submission_unresolved"
      | "channel_not_found"
      | "app_limit_reached"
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
  "vault.status": {
    params: Record<string, never>
    result: VaultStatus
    errors: "vault_unavailable"
  }
  "vault.setup": {
    params: VaultPassphraseParams
    result: VaultStatus
    errors:
      | "vault_unavailable"
      | "vault_locked"
      | "vault_session_closed"
      | "vault_session_owned"
      | "vault_audit_unavailable"
      | "vault_passphrase_policy"
      | "vault_busy"
      | "vault_already_configured"
      | "vault_capacity"
      | "vault_migration_unavailable"
      | "vault_device_key_unavailable"
      | "vault_recovery_code_needed"
  }
  "vault.unlock": {
    params: VaultPassphraseParams
    result: VaultStatus
    errors:
      | "vault_unavailable"
      | "vault_locked"
      | "vault_session_closed"
      | "vault_session_owned"
      | "vault_audit_unavailable"
      | "vault_passphrase_policy"
      | "vault_wrong_passphrase"
      | "vault_busy"
      | "vault_cooldown"
      | "vault_migration_unavailable"
      | "vault_device_key_missing"
      | "vault_device_key_unavailable"
  }
  "vault.changePassphrase": {
    params: VaultPassphraseParams
    result: VaultPassphraseChangeStatus
    errors:
      | "vault_unavailable"
      | "vault_locked"
      | "vault_session_closed"
      | "vault_session_owned"
      | "vault_audit_unavailable"
      | "vault_passphrase_policy"
      | "vault_busy"
      | "vault_device_key_unavailable"
      | "vault_recovery_code_needed"
      | "vault_change_unchanged"
      | "vault_change_unchanged_audit_unavailable"
      | "vault_change_not_confirmed"
      | "vault_change_not_confirmed_audit_unavailable"
      | "vault_changed_audit_unavailable"
  }
  "vault.makeRecoveryCode": {
    params: Record<string, never>
    result: VaultRecoveryCode
    errors:
      | "vault_unavailable"
      | "vault_locked"
      | "vault_session_closed"
      | "vault_session_owned"
      | "vault_audit_unavailable"
      | "vault_password_change_needed"
  }
  "vault.confirmRecoveryCode": {
    params: VaultRecoveryCodeParams
    result: VaultStatus
    errors:
      | "vault_unavailable"
      | "vault_locked"
      | "vault_session_closed"
      | "vault_session_owned"
      | "vault_audit_unavailable"
      | "vault_busy"
      | "vault_capacity"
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
      | "vault_unavailable"
      | "vault_locked"
      | "vault_session_closed"
      | "vault_session_owned"
      | "vault_audit_unavailable"
      | "vault_busy"
      | "vault_recovery_code_invalid"
      | "vault_wrong_recovery_code"
  }
  "vault.lock": {
    params: Record<string, never>
    result: VaultStatus
    errors:
      | "vault_unavailable"
      | "vault_session_closed"
      | "vault_session_owned"
      | "vault_audit_unavailable"
  }
  "boat.status": {
    params: Record<string, never>
    result: BoatStatus
    errors: "boat_storage_unavailable" | "boat_unreachable"
  }
  "boat.save": {
    params: BoatSaveParams
    result: BoatStatus
    errors:
      | "vault_locked"
      | "boat_worker_unavailable"
      | "boat_environment_blocks_credentials"
      | "boat_resource_missing"
      | "boat_storage_unavailable"
      | "boat_unreachable"
  }
  "boat.signIn": {
    params: Record<string, never>
    result: BoatStatus
    errors:
      | "vault_locked"
      | "boat_sign_in_unavailable"
      | "boat_storage_unavailable"
      | "boat_unreachable"
  }
  "boat.cancelSignIn": {
    params: Record<string, never>
    result: BoatStatus
    errors: "boat_storage_unavailable" | "boat_unreachable"
  }
  "boat.disconnect": {
    params: Record<string, never>
    result: BoatStatus
    errors: "vault_locked" | "boat_storage_unavailable" | "boat_unreachable"
  }
  "agent37.status": {
    params: Record<string, never>
    result: Agent37Status
    errors: "agent37_storage_unavailable" | "agent37_unavailable"
  }
  "agent37.save": {
    params: Agent37SaveParams
    result: Agent37Status
    errors:
      | "vault_locked"
      | "agent37_not_configured"
      | "agent37_unavailable"
      | "agent37_resource_missing"
      | "agent37_storage_unavailable"
      | "agent37_unreachable"
  }
  "agent37.disconnect": {
    params: Record<string, never>
    result: Agent37Status
    errors: "vault_locked" | "agent37_not_configured" | "agent37_storage_unavailable"
  }
  "cloud.read": {
    params: Record<string, never>
    result: CloudChoice
    errors: "cloud_storage_unavailable"
  }
  "cloud.choose": {
    params: CloudChooseParams
    result: CloudChoice
    errors: "vault_locked" | "cloud_not_configured" | "cloud_storage_unavailable"
  }
  "preview.open": {
    params: PreviewOpenParams
    result: PreviewOpenResult
    errors: "preview_unavailable" | "preview_service_unavailable" | "preview_limit"
  }
  "cloud.aws.profiles": {
    params: Record<string, never>
    result: AwsProfilesResult
    errors: "aws_setup_unavailable"
  }
  "cloud.aws.begin": {
    params: AwsSetupBeginParams
    result: AwsSetupResult
    errors:
      | "aws_setup_unavailable"
      | "aws_profile_unknown"
      | "aws_region_needed"
      | "aws_denied"
      | "aws_unavailable"
      | "aws_stack_stuck"
      | "aws_audit_unavailable"
  }
  "cloud.aws.read": {
    params: Record<string, never>
    result: AwsSetupReadResult
    errors: "aws_setup_unavailable"
  }
  "cloud.aws.plan": {
    params: AwsSetupPlanParams
    result: AwsSetupResult
    errors: "aws_setup_unavailable" | "aws_setup_not_open" | "aws_setup_moved_on"
  }
  "cloud.aws.back": {
    params: AwsSetupPressParams
    result: AwsSetupResult
    errors: "aws_setup_unavailable" | "aws_setup_not_open" | "aws_setup_moved_on"
  }
  "cloud.aws.approve": {
    params: AwsSetupPressParams
    result: AwsSetupResult
    errors: "aws_setup_unavailable" | "aws_setup_not_open" | "aws_setup_moved_on"
  }
  "cloud.aws.remove": {
    params: AwsSetupPressParams
    result: AwsSetupResult
    errors: "aws_setup_unavailable" | "aws_setup_not_open" | "aws_setup_moved_on"
  }
  "cloud.aws.again": {
    params: AwsSetupPressParams
    result: AwsSetupResult
    errors: "aws_setup_unavailable" | "aws_setup_not_open" | "aws_setup_moved_on"
  }
  "cloud.aws.close": {
    params: AwsSetupCloseParams
    result: EmptyResult
    errors: "aws_setup_unavailable" | "aws_audit_unavailable"
  }
  "cloud.aws.gateway": {
    params: AwsSetupGatewayParams
    result: AwsSetupGatewayResult
    errors:
      | "aws_setup_unavailable"
      | "aws_setup_not_open"
      | "aws_setup_moved_on"
      | "aws_denied"
      | "aws_unavailable"
      | "aws_stack_stuck"
  }
  "cloud.boxes.list": {
    params: Record<string, never>
    result: CloudBoxesListResult
    errors: "cloud_box_storage_unavailable"
  }
  "cloud.boxes.create": {
    params: CloudBoxCreateParams
    result: CloudBoxCreateResult
    errors:
      | "vault_locked"
      | "cloud_not_configured"
      | "cloud_box_on_another_account"
      | "cloud_box_not_offered"
      | "cloud_box_held"
      | "cloud_box_sign_in_refused"
      | "cloud_box_no_funds"
      | "cloud_box_account_not_ready"
      | "cloud_box_several_machines"
      | "cloud_box_no_clear_answer"
      | "cloud_box_storage_unavailable"
      | "cloud_box_not_active"
      | "cloud_box_being_removed"
      | "cloud_box_stopping"
      | "cloud_box_not_running"
      | "cloud_box_machine_gone"
      | "cloud_box_another_machine"
      | "cloud_box_lost_its_label"
      | "cloud_box_still_being_set_up"
      | "cloud_box_admission_refused"
      | "cloud_box_bootstrap_failed"
      | "cloud_box_not_found"
      | "cloud_box_already_exists"
      | "cloud_box_image_missing"
  }
  "cloud.boxes.ensure": {
    params: CloudBoxEnsureParams
    result: CloudBoxCreateResult
    errors:
      | "vault_locked"
      | "cloud_not_configured"
      | "cloud_box_on_another_account"
      | "cloud_box_not_offered"
      | "cloud_box_held"
      | "cloud_box_sign_in_refused"
      | "cloud_box_no_funds"
      | "cloud_box_account_not_ready"
      | "cloud_box_several_machines"
      | "cloud_box_no_clear_answer"
      | "cloud_box_storage_unavailable"
      | "cloud_box_not_active"
      | "cloud_box_being_removed"
      | "cloud_box_stopping"
      | "cloud_box_not_running"
      | "cloud_box_machine_gone"
      | "cloud_box_another_machine"
      | "cloud_box_lost_its_label"
      | "cloud_box_still_being_set_up"
      | "cloud_box_admission_refused"
      | "cloud_box_bootstrap_failed"
      | "cloud_box_image_missing"
  }
  "cloud.boxes.wake": {
    params: CloudBoxIdParams
    result: CloudBoxWakeResult
    errors:
      | "vault_locked"
      | "cloud_not_configured"
      | "cloud_box_on_another_account"
      | "cloud_box_not_offered"
      | "cloud_box_held"
      | "cloud_box_sign_in_refused"
      | "cloud_box_no_funds"
      | "cloud_box_account_not_ready"
      | "cloud_box_several_machines"
      | "cloud_box_no_clear_answer"
      | "cloud_box_storage_unavailable"
      | "cloud_box_not_active"
      | "cloud_box_being_removed"
      | "cloud_box_stopping"
      | "cloud_box_not_running"
      | "cloud_box_machine_gone"
      | "cloud_box_another_machine"
      | "cloud_box_lost_its_label"
      | "cloud_box_still_being_set_up"
      | "cloud_box_admission_refused"
      | "cloud_box_bootstrap_failed"
      | "cloud_box_not_found"
  }
  "cloud.boxes.sleep": {
    params: CloudBoxIdParams
    result: CloudBoxResult
    errors:
      | "vault_locked"
      | "cloud_not_configured"
      | "cloud_box_on_another_account"
      | "cloud_box_not_offered"
      | "cloud_box_held"
      | "cloud_box_sign_in_refused"
      | "cloud_box_no_funds"
      | "cloud_box_account_not_ready"
      | "cloud_box_several_machines"
      | "cloud_box_no_clear_answer"
      | "cloud_box_storage_unavailable"
      | "cloud_box_not_found"
      | "cloud_box_not_active"
      | "cloud_box_active_work"
      | "cloud_box_stopping"
      | "cloud_box_still_running"
      | "cloud_box_being_removed"
      | "cloud_box_not_running"
      | "cloud_box_machine_gone"
      | "cloud_box_bootstrap_failed"
  }
  "cloud.boxes.rename": {
    params: CloudBoxRenameParams
    result: CloudBoxResult
    errors:
      "cloud_box_not_found" | "cloud_box_being_removed" | "cloud_box_storage_unavailable"
  }
  "cloud.boxes.delete": {
    params: CloudBoxIdParams
    result: CloudBoxDeleteResult
    errors:
      | "vault_locked"
      | "cloud_not_configured"
      | "cloud_box_on_another_account"
      | "cloud_box_not_offered"
      | "cloud_box_held"
      | "cloud_box_sign_in_refused"
      | "cloud_box_no_funds"
      | "cloud_box_account_not_ready"
      | "cloud_box_several_machines"
      | "cloud_box_no_clear_answer"
      | "cloud_box_storage_unavailable"
      | "cloud_box_not_found"
      | "cloud_box_not_active"
      | "cloud_box_in_use"
      | "cloud_box_being_removed"
      | "cloud_box_machine_gone"
  }
  "cloud.boxes.remove": {
    params: Omit<CloudBoxRemoveParams, "requestId">
    result: CloudBoxRemoveResult
    requestId: true
    errors:
      | "vault_locked"
      | "cloud_box_not_found"
      | "cloud_box_not_active"
      | "cloud_box_in_use"
      | "cloud_box_on_this_account"
      | "cloud_box_not_offered"
      | "cloud_box_held"
      | "cloud_box_sign_in_refused"
      | "cloud_box_no_funds"
      | "cloud_box_account_not_ready"
      | "cloud_box_no_clear_answer"
      | "cloud_box_storage_unavailable"
  }
  "conversation.webhook.cursor": {
    params: ConversationWebhookCursorParams
    result: ConversationWebhookCursorResult
    errors: "conversations_not_configured" | "conversation_not_found"
  }
  "conversation.webhook.reset": {
    params: ConversationWebhookResetParams
    result: ConversationWebhookResetResult
    errors: "conversations_not_configured" | "conversation_not_found"
  }
  "conversation.resetSandbox": {
    params: Omit<ConversationResetSandboxParams, "requestId">
    result: ConversationResetSandboxResult
    requestId: true
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "agent_unsupported"
      | "sandbox_reset_denied"
      | "environment_not_configured"
      | "turn_running"
      | "conversation_configuration_changed"
  }
  "voice.status": {
    params: Record<string, never>
    result: VoiceStatus
    errors: "voice_not_configured" | "vault_locked" | "voice_storage_unavailable"
  }
  "voice.saveKey": {
    params: VoiceSaveKeyParams
    result: VoiceStatus
    errors:
      | "voice_not_configured"
      | "vault_locked"
      | "voice_storage_unavailable"
      | "voice_audit_unavailable"
  }
  "voice.forgetKey": {
    params: Record<string, never>
    result: VoiceStatus
    errors:
      | "voice_not_configured"
      | "vault_locked"
      | "voice_storage_unavailable"
      | "voice_audit_unavailable"
  }
  "voice.startCall": {
    params: VoiceStartCallParams
    result: VoiceCall
    errors:
      | "voice_not_configured"
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "vault_locked"
      | "voice_key_missing"
      | "voice_key_rejected"
      | "voice_unreachable"
      | "voice_storage_unavailable"
      | "voice_audit_unavailable"
  }
  "voice.read": {
    params: VoiceReadParams
    result: VoiceReadResult
    errors:
      | "voice_not_configured"
      | "voice_grant_unknown"
      | "conversation_not_found"
      | "conversation_deleted"
      | "decision_not_waiting"
      | "voice_audit_unavailable"
  }
  "voice.renewCall": {
    params: VoiceCallLeaseParams
    result: VoiceCallLeaseResult
    errors: "voice_not_configured" | "voice_grant_unknown"
  }
  "voice.endCall": {
    params: VoiceCallLeaseParams
    result: EmptyResult
    errors: "voice_not_configured" | "voice_grant_unknown" | "voice_audit_unavailable"
  }
  "terminal.open": {
    params: Omit<TerminalOpenParams, "requestId">
    result: TerminalOpenResult
    requestId: true
    errors:
      | "terminal_unavailable"
      | "channel_not_found"
      | "conversation_not_found"
      | "terminal_folder_missing"
      | "terminal_limit"
      | "terminal_start_failed"
      | "terminal_not_found"
  }
  "terminal.list": {
    params: Record<string, never>
    result: TerminalListResult
    errors: "terminal_unavailable"
  }
  "terminal.attach": {
    params: TerminalViewParams
    result: EmptyResult
    errors: "terminal_unavailable" | "terminal_not_found" | "terminal_limit"
  }
  "terminal.focus": {
    params: TerminalViewParams
    result: EmptyResult
    errors: "terminal_unavailable" | "terminal_not_found"
  }
  "terminal.fit": {
    params: TerminalViewParams
    result: EmptyResult
    errors: "terminal_unavailable" | "terminal_not_found"
  }
  "terminal.detach": {
    params: TerminalDetachParams
    result: EmptyResult
    errors: "terminal_unavailable" | "terminal_not_found"
  }
  "terminal.input": {
    params: TerminalInputParams
    result: EmptyResult
    errors: "terminal_unavailable" | "terminal_not_found"
  }
  "terminal.history": {
    params: TerminalHistoryParams
    result: EmptyResult
    errors: "terminal_unavailable" | "terminal_not_found"
  }
  "terminal.read": {
    params: TerminalReadParams
    result: TerminalReadResult
    errors: "terminal_unavailable" | "terminal_not_found" | "terminal_limit"
  }
  "terminal.close": {
    params: TerminalCloseParams
    result: EmptyResult
    errors:
      | "terminal_unavailable"
      | "terminal_not_found"
      | "terminal_resume_storage_unavailable"
  }
  "terminal.rename": {
    params: TerminalRenameParams
    result: EmptyResult
    errors:
      | "terminal_unavailable"
      | "terminal_not_found"
      | "terminal_closing"
      | "terminal_resume_storage_unavailable"
  }
  "terminal.resumeSettings": {
    params: Record<string, never>
    result: TerminalResumeState
    errors: "terminal_unavailable"
  }
  "terminal.setResumeSettings": {
    params: TerminalResumeSettings
    result: TerminalResumeState
    errors:
      | "terminal_unavailable"
      | "terminal_resume_storage_unavailable"
      | "terminal_resume_rules_limit"
      | "terminal_resume_rule_invalid"
  }
  "terminal.forgetSaved": {
    params: TerminalForgetSavedParams
    result: TerminalResumeState
    errors:
      | "terminal_unavailable"
      | "terminal_not_found"
      | "terminal_resume_storage_unavailable"
  }
  "issue.create": {
    params: IssueCreateParams
    result: IssueCreateResult
    errors:
      | "issue_not_found"
      | "issue_not_permitted"
      | "issues_unavailable"
      | "issue_parent_too_deep"
      | "issue_parent_other_project"
      | "issue_project_external"
      | "issue_too_many_links"
      | "issue_thread_not_found"
      | "issue_thread_not_started"
  }
  "issue.list": {
    params: IssueListParams
    result: IssueListResult
    errors: "issue_not_permitted" | "issues_unavailable"
  }
  "issue.read": {
    params: IssueReadParams
    result: IssueReadResult
    errors: "issue_not_found" | "issue_not_permitted" | "issues_unavailable"
  }
  "issue.slot": {
    params: IssueSlotParams
    result: IssueSlotResult
    errors:
      | "issue_not_found"
      | "issue_not_permitted"
      | "issues_unavailable"
      | "issue_stale"
      | "issue_slot_closed"
      | "issue_slot_capacity"
      | "issue_source_unreachable"
  }
  "issue.slotCall": {
    params: IssueSlotCallParams
    result: IssueSlotCallResult
    errors:
      | "issue_not_found"
      | "issue_not_permitted"
      | "issues_unavailable"
      | "issue_stale"
      | "issue_slot_closed"
      | "issue_source_unreachable"
  }
  "issue.slotClose": { params: IssueSlotCloseParams; result: EmptyResult; errors: never }
  "issue.readText": {
    params: IssueReadTextParams
    result: IssueReadTextResult
    errors: "issue_not_found" | "issue_not_permitted" | "issues_unavailable"
  }
  "issue.update": {
    params: IssueUpdateParams
    result: IssueUpdateResult
    errors:
      | "issue_not_found"
      | "issue_not_permitted"
      | "issues_unavailable"
      | "issue_stale"
      | "issue_unchanged"
      | "issue_mirror_field"
      | "issue_own_parent"
      | "issue_parent_cycle"
      | "issue_parent_too_deep"
      | "issue_parent_other_project"
      | "issue_project_external"
  }
  "issue.setStatus": {
    params: IssueSetStatusParams
    result: IssueSetStatusResult
    errors:
      | "issue_not_found"
      | "issue_not_permitted"
      | "issues_unavailable"
      | "issue_stale"
      | "issue_status_move"
  }
  "issue.handOff": {
    params: IssueHandOffParams
    result: IssueHandOffResult
    errors:
      | "issue_not_found"
      | "issue_not_permitted"
      | "issues_unavailable"
      | "issue_stale"
      | "issue_closed"
      | "issue_already_there"
      | "issue_not_there"
      | "issue_thread_not_found"
      | "issue_thread_not_started"
  }
  "issue.setHelper": {
    params: IssueSetHelperParams
    result: IssueSetHelperResult
    errors:
      | "issue_not_found"
      | "issue_not_permitted"
      | "issues_unavailable"
      | "issue_stale"
      | "issue_closed"
      | "issue_already_there"
      | "issue_not_there"
      | "issue_too_many_helpers"
      | "issue_thread_not_found"
  }
  "issue.comment": {
    params: IssueCommentParams
    result: IssueCommentResult
    errors: "issue_not_found" | "issue_not_permitted" | "issues_unavailable"
  }
  "issue.linkExternal": {
    params: IssueLinkExternalParams
    result: IssueLinkExternalResult
    errors:
      | "issue_not_found"
      | "issue_not_permitted"
      | "issues_unavailable"
      | "issue_stale"
      | "issue_already_there"
      | "issue_not_there"
      | "issue_too_many_links"
      | "issue_mirror_field"
  }
  "changes.read": {
    params: ChangesReadParams
    result: ChangesReadResult
    errors:
      | "conversation_not_found"
      | "changes_unavailable"
      | "changes_git_unavailable"
      | "changes_git_failed"
  }
  "changes.file": {
    params: ChangesFileParams
    result: ChangesFileResult
    errors:
      | "conversation_not_found"
      | "changes_unavailable"
      | "changes_git_unavailable"
      | "changes_git_failed"
  }
  "changes.guide.read": {
    params: ChangesGuideReadParams
    result: ChangesGuideReadResult
    errors:
      | "conversation_not_found"
      | "changes_unavailable"
      | "changes_git_unavailable"
      | "changes_git_failed"
  }
  "changes.guide.set": {
    params: ChangesGuideSetParams
    result: ChangesGuideSetResult
    errors:
      | "conversation_not_found"
      | "changes_unavailable"
      | "changes_git_unavailable"
      | "changes_git_failed"
      | "guide_stale"
      | "guide_unknown_path"
      | "guide_incomplete"
      | "guide_parts_out_of_range"
      | "guide_bad_range"
      | "guide_bad_sequence"
      | "guide_too_large"
  }
  "issue.readSource": {
    params: IssueReadSourceParams
    result: IssueSourceResult
    errors: "issue_not_permitted" | "issues_unavailable"
  }
  "issue.setSource": {
    params: IssueSetSourceParams
    result: IssueSourceResult
    errors:
      | "issue_not_permitted"
      | "issues_unavailable"
      | "issue_source_stale"
      | "issue_source_not_connected"
      | "issue_source_not_found"
      | "issue_source_unauthorized"
      | "issue_source_unreachable"
  }
  "issue.sync": {
    params: IssueSyncParams
    result: IssueSyncResult
    errors:
      | "issue_not_permitted"
      | "issues_unavailable"
      | "issue_project_not_external"
      | "issue_source_pending"
      | "issue_source_stale"
  }
  "issue.readGithub": {
    params: IssueReadGithubParams
    result: IssueReadGithubResult
    errors:
      | "issue_not_found"
      | "issue_not_permitted"
      | "issues_unavailable"
      | "issue_source_not_connected"
      | "issue_source_unauthorized"
      | "issue_source_unreachable"
      | "issue_source_rate_limited"
  }
  "issue.follow": {
    params: IssueFollowParams
    result: EmptyResult
    change: IssueFollowed
    errors: "follow_limit_reached" | "issue_not_permitted"
  }
  "issue.children": {
    params: IssueChildrenParams
    result: IssueChildrenResult
    errors: "issue_not_found" | "issue_not_permitted" | "issues_unavailable"
  }
  "share.grant": {
    params: Omit<ShareGrantParams, "requestId">
    result: ShareChangeResult
    requestId: true
    errors:
      | "share_not_found"
      | "share_subject_not_found"
      | "share_changed"
      | "share_capacity"
      | "share_store_unavailable"
  }
  "share.revoke": {
    params: Omit<ShareRevokeParams, "requestId">
    result: ShareChangeResult
    requestId: true
    errors: "share_not_found" | "share_changed" | "share_store_unavailable"
  }
  "share.list": {
    params: ShareListParams
    result: ShareListResult
    errors: "share_not_found" | "share_store_unavailable"
  }
  "share.received": {
    params: ShareReceivedParams
    result: ShareReceivedResult
    errors: "share_store_unavailable"
  }
  "share.chats": {
    params: ShareChatsParams
    result: ShareChatsResult
    errors: "share_store_unavailable"
  }
  "share.candidates": {
    params: ShareCandidatesParams
    result: ShareCandidatesResult
    errors: "share_store_unavailable"
  }
  "org.keys": { params: Record<string, never>; result: OrgKeysResult; errors: never }
  "org.attestGateway": {
    params: OrgAttestGatewayParams
    result: OrgStatementResult
    errors:
      "gateway_proof_invalid" | "not_a_member" | "offer_capacity" | "org_unavailable"
  }
  "org.attestSession": {
    params: OrgAttestSessionParams
    result: OrgStatementResult
    errors: "no_offer" | "not_a_member" | "offer_capacity" | "org_unavailable"
  }
  "share.offer": {
    params: Omit<ShareOfferParams, "requestId">
    result: ShareOfferResult
    requestId: true
    errors:
      | "not_a_member"
      | "not_registered"
      | "offer_capacity"
      | "org_unavailable"
      | "subject_not_found"
  }
  "share.offerRevoke": {
    params: ShareOfferRevokeParams
    result: EmptyResult
    errors: "not_a_member" | "offer_capacity" | "offer_not_found" | "org_unavailable"
  }
  "share.offers": {
    params: ShareOffersParams
    result: ShareOffersResult
    errors: "not_a_member" | "org_unavailable"
  }
  "org.link": {
    params: OrgLinkParams
    result: OrgLinkStatusResult
    errors:
      | "org_link_changed"
      | "org_link_unavailable"
      | "org_mismatch"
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
  "org.gatewayProof": {
    params: OrgGatewayProofParams
    result: OrgGatewayProofResult
    errors: "org_link_unavailable" | "org_mismatch" | "person_mismatch"
  }
  "org.unlink": {
    params: Record<string, never>
    result: OrgUnlinkResult
    errors: "org_link_unavailable"
  }
  "enterprise.status": {
    params: Record<string, never>
    result: EnterpriseStatusResult
    errors: "enterprise_not_configured" | "enterprise_unavailable"
  }
  "enterprise.leave": {
    params: Record<string, never>
    result: EnterpriseLeaveResult
    errors:
      | "enterprise_not_configured"
      | "enterprise_unavailable"
      | "enterprise_of_one"
      | "enterprise_refused"
      | "enterprise_publication_too_large"
  }
  "enterprise.inspectInvite": {
    params: EnterpriseTokenParams
    result: EnterpriseInspectInviteResult
    errors:
      "enterprise_not_configured" | "enterprise_unavailable" | "invite_token_invalid"
  }
  "enterprise.join": {
    params: EnterpriseTokenParams
    result: EnterpriseJoinResult
    errors:
      | "enterprise_not_configured"
      | "enterprise_unavailable"
      | "invite_token_invalid"
      | "enterprise_refused"
  }
  "enterprise.repin": {
    params: EnterpriseTokenParams
    result: EnterpriseRevisionResult
    errors:
      "enterprise_not_configured" | "enterprise_unavailable" | "invite_token_invalid"
  }
  "enterprise.invites": {
    params: Record<string, never>
    result: EnterpriseInvitesResult
    errors: "enterprise_not_configured" | "enterprise_unavailable"
  }
  "enterprise.prepareAdmin": {
    params: EnterprisePrepareAdminParams
    result: EnterprisePrepareAdminResult
    errors: "enterprise_not_configured" | "enterprise_unavailable"
  }
  "enterprise.invite": {
    params: EnterpriseInviteParams
    result: EnterpriseInviteResult
    errors:
      | "enterprise_not_configured"
      | "enterprise_unavailable"
      | "enterprise_refused"
      | "enterprise_sign_in_required"
  }
  "enterprise.withdrawInvite": {
    params: EnterpriseWithdrawInviteParams
    result: EnterpriseRevisionResult
    errors:
      | "enterprise_not_configured"
      | "enterprise_unavailable"
      | "enterprise_refused"
      | "enterprise_sign_in_required"
  }
  "enterprise.removeOrg": {
    params: EnterpriseRemoveOrgParams
    result: EnterpriseRevisionResult
    errors:
      | "enterprise_not_configured"
      | "enterprise_unavailable"
      | "enterprise_refused"
      | "enterprise_sign_in_required"
  }
  "enterprise.setPolicy": {
    params: EnterpriseSetPolicyParams
    result: EnterpriseRevisionResult
    errors:
      | "enterprise_not_configured"
      | "enterprise_unavailable"
      | "enterprise_refused"
      | "enterprise_sign_in_required"
  }
  "enterprise.setIdentity": {
    params: EnterpriseSetIdentityParams
    result: EnterpriseRevisionResult
    errors:
      | "enterprise_not_configured"
      | "enterprise_unavailable"
      | "enterprise_refused"
      | "enterprise_sign_in_required"
  }
  "enterprise.admins.set": {
    params: EnterpriseAdminsSetParams
    result: EnterpriseRevisionResult
    errors:
      | "enterprise_not_configured"
      | "enterprise_unavailable"
      | "enterprise_refused"
      | "enterprise_sign_in_required"
  }
  "enterprise.person.rename": {
    params: EnterprisePersonRenameParams
    result: EnterpriseRevisionResult
    errors:
      | "enterprise_not_configured"
      | "enterprise_unavailable"
      | "enterprise_refused"
      | "enterprise_sign_in_required"
  }
  "enterprise.person.suspend": {
    params: EnterprisePersonStandingParams
    result: EnterpriseRevisionResult
    errors:
      | "enterprise_not_configured"
      | "enterprise_unavailable"
      | "enterprise_refused"
      | "enterprise_sign_in_required"
  }
  "enterprise.person.remove": {
    params: EnterprisePersonStandingParams
    result: EnterpriseRevisionResult
    errors:
      | "enterprise_not_configured"
      | "enterprise_unavailable"
      | "enterprise_refused"
      | "enterprise_sign_in_required"
  }
  "enterprise.person.restore": {
    params: EnterprisePersonStandingParams
    result: EnterpriseRevisionResult
    errors:
      | "enterprise_not_configured"
      | "enterprise_unavailable"
      | "enterprise_refused"
      | "enterprise_sign_in_required"
  }
  "enterprise.people": {
    params: EnterprisePeopleParams
    result: EnterprisePeopleResult
    errors: "enterprise_not_configured" | "enterprise_unavailable" | "enterprise_refused"
  }
  "org.policy.get": {
    params: Record<string, never>
    result: OrgPolicyGetResult
    errors: "org_policy_unavailable"
  }
  "org.policy.set": {
    params: OrgPolicySetParams
    result: OrgPolicySetResult
    errors: "org_policy_unavailable" | "org_policy_capacity"
  }
  "directory.search": {
    params: DirectorySearchParams
    result: DirectorySearchResult
    errors:
      | "enterprise_not_configured"
      | "enterprise_unavailable"
      | "directory_view_too_old"
      | "directory_cursor_stale"
  }
  "directory.teams": {
    params: DirectoryTeamsParams
    result: DirectoryTeamsResult
    errors:
      "enterprise_not_configured" | "enterprise_unavailable" | "directory_view_too_old"
  }
  "org.linkStatus": {
    params: Record<string, never>
    result: OrgLinkStatusResult
    errors: "org_link_unavailable"
  }
  "guest.refresh": {
    params: GuestRefreshParams
    result: GuestRefreshResult
    errors:
      | "guest_session_ended"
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
  "guest.key": {
    params: Record<string, never>
    result: GuestKeyResult
    errors: "guest_unavailable" | "org_not_linked"
  }
  "guest.dial": {
    params: GuestDialParams
    result: GuestDialResult
    errors:
      | "guest_capacity"
      | "guest_unavailable"
      | "org_not_linked"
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
  "guest.hangUp": {
    params: GuestHangUpParams
    result: EmptyResult
    errors: "guest_unavailable" | "org_not_linked"
  }
  "visitor.statement": {
    params: VisitorStatementParams
    result: VisitorStatementResult
    errors:
      | "not_active_member"
      | "not_person_session"
      | "sharing_in_off"
      | "target_has_no_origin"
      | "target_not_joined"
      | "view_too_old"
  }
  "budget.list": {
    params: Record<string, never>
    result: BudgetListResult
    errors: "budget_store_unavailable"
  }
  "budget.set": {
    params: Omit<BudgetSetParams, "requestId">
    result: BudgetChangeResult
    requestId: true
    errors: "budget_subject_not_found" | "budget_capacity" | "budget_store_unavailable"
  }
  "budget.remove": {
    params: Omit<BudgetRemoveParams, "requestId">
    result: BudgetChangeResult
    requestId: true
    errors: "budget_store_unavailable"
  }
  "modelUsage.list": {
    params: ModelUsageListParams
    result: ModelUsageListResult
    errors: "budget_subject_not_found" | "budget_store_unavailable"
  }
  "usage.summary": {
    params: UsageSummaryParams
    result: UsageSummaryResult
    errors:
      "usage_window_too_long" | "budget_subject_not_found" | "budget_store_unavailable"
  }
  "modelAccount.get": {
    params: ModelAccountParams
    result: ModelAccountView
    errors: "group_not_found" | "model_account_store_unavailable"
  }
  "modelAccount.setKey": {
    params: Omit<ModelAccountSetKeyParams, "requestId">
    result: ModelAccountChangeResult
    requestId: true
    errors:
      | "group_not_found"
      | "model_key_rejected"
      | "model_provider_unanswered"
      | "model_account_store_unavailable"
  }
  "modelAccount.clearKey": {
    params: Omit<ModelAccountClearKeyParams, "requestId">
    result: ModelAccountChangeResult
    requestId: true
    errors: "model_account_store_unavailable"
  }
  "profile.list": {
    params: ProfileListParams
    result: ProfileListResult
    errors: "profile_store_unavailable"
  }
  "profile.save": {
    params: Omit<ProfileSaveParams, "requestId">
    result: ProfileChangeResult
    requestId: true
    errors:
      | "profile_not_found"
      | "profile_owner_not_found"
      | "profile_agent_unsupported"
      | "profile_model_unknown"
      | "profile_capacity"
      | "profile_store_unavailable"
      | "profile_forbidden"
  }
  "profile.remove": {
    params: Omit<ProfileRemoveParams, "requestId">
    result: ProfileChangeResult
    requestId: true
    errors:
      | "profile_not_found"
      | "profile_in_use"
      | "profile_store_unavailable"
      | "profile_forbidden"
  }
  "profile.attachConnector": {
    params: Omit<ProfileConnectorParams, "requestId">
    result: ProfileChangeResult
    requestId: true
    errors:
      | "profile_not_found"
      | "connector_not_found"
      | "connector_not_attachable"
      | "profile_capacity"
      | "profile_store_unavailable"
      | "profile_forbidden"
  }
  "profile.detachConnector": {
    params: Omit<ProfileConnectorParams, "requestId">
    result: ProfileChangeResult
    requestId: true
    errors: "profile_not_found" | "profile_store_unavailable" | "profile_forbidden"
  }
  "connector.list": {
    params: ConnectorListParams
    result: ConnectorListResult
    errors: "connector_store_unavailable"
  }
  "connector.create": {
    params: Omit<ConnectorCreateParams, "requestId">
    result: ConnectorChangeResult
    requestId: true
    errors:
      | "connector_not_found"
      | "connector_owner_not_found"
      | "connector_url_invalid"
      | "connector_capacity"
      | "connector_store_unavailable"
      | "connector_forbidden"
      | "github_app_not_registered"
      | "github_app_unavailable"
      | "github_installation_unknown"
  }
  "connector.remove": {
    params: Omit<ConnectorRefParams, "requestId">
    result: ConnectorChangeResult
    requestId: true
    errors:
      | "connector_not_found"
      | "connector_in_use"
      | "connector_store_unavailable"
      | "connector_forbidden"
  }
  "conversation.setProfile": {
    params: Omit<ConversationSetProfileParams, "requestId">
    result: ConversationMutationResult
    requestId: true
    errors:
      | "conversations_not_configured"
      | "conversation_not_found"
      | "conversation_deleted"
      | "capabilities_refused"
      | "conversation_state_unreadable"
      | "conversation_storage_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "idempotency_conflict"
      | "profile_not_usable"
      | "conversation_configuration_changed"
      | "revoked"
  }
  "connector.authorize": {
    params: Omit<ConnectorRefParams, "requestId">
    result: ConnectorAuthorizeResult
    requestId: true
    errors:
      | "connector_not_found"
      | "connector_registration_unsupported"
      | "connector_discovery_failed"
      | "connector_capacity"
      | "connector_store_unavailable"
      | "connector_forbidden"
  }
  "connector.revoke": {
    params: Omit<ConnectorRefParams, "requestId">
    result: ConnectorChangeResult
    requestId: true
    errors: "connector_not_found" | "connector_store_unavailable" | "connector_forbidden"
  }
  "githubApp.read": {
    params: GithubAppReadParams
    result: GithubAppReadResult
    errors:
      "connector_store_unavailable" | "connector_forbidden" | "github_app_unavailable"
  }
  "githubApp.register": {
    params: Omit<GithubAppRegisterParams, "requestId">
    result: GithubAppRegisterResult
    requestId: true
    errors:
      "connector_store_unavailable" | "connector_forbidden" | "github_app_unavailable"
  }
  "nessaCloud.status": {
    params: Record<string, never>
    result: NessaCloudStatus
    errors:
      "vault_locked" | "nessa_cloud_not_configured" | "nessa_cloud_storage_unavailable"
  }
  "nessaCloud.signIn": {
    params: Record<string, never>
    result: NessaCloudStatus
    errors:
      | "vault_locked"
      | "nessa_cloud_not_configured"
      | "nessa_cloud_storage_unavailable"
      | "nessa_cloud_audit_unavailable"
      | "nessa_cloud_callback_unavailable"
  }
  "nessaCloud.cancelSignIn": {
    params: Record<string, never>
    result: NessaCloudStatus
    errors:
      | "vault_locked"
      | "nessa_cloud_not_configured"
      | "nessa_cloud_storage_unavailable"
      | "nessa_cloud_audit_unavailable"
  }
  "nessaCloud.disconnect": {
    params: Record<string, never>
    result: NessaCloudStatus
    errors:
      | "vault_locked"
      | "nessa_cloud_not_configured"
      | "nessa_cloud_storage_unavailable"
      | "nessa_cloud_audit_unavailable"
  }
  "nessaCloudHooks.list": {
    params: Record<string, never>
    result: NessaCloudHooksListResult
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "nessa_cloud_storage_unavailable"
  }
  "nessaCloudHooks.create": {
    params: NessaCloudHookCreateParams
    result: NessaCloudHookCreateResult
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "nessa_cloud_storage_unavailable"
      | "nessa_cloud_audit_unavailable"
      | "hook_limit_reached"
      | "conversation_not_found"
      | "conversation_forbidden"
      | "webhooks_paused"
  }
  "nessaCloudHooks.setSigningSecret": {
    params: NessaCloudHookSetSigningSecretParams
    result: NessaCloudHooksListResult
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "nessa_cloud_storage_unavailable"
      | "nessa_cloud_audit_unavailable"
      | "hook_limit_reached"
      | "hook_not_found"
  }
  "nessaCloudHooks.revoke": {
    params: NessaCloudHookRevokeParams
    result: NessaCloudHooksListResult
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "nessa_cloud_storage_unavailable"
      | "nessa_cloud_audit_unavailable"
      | "hook_limit_reached"
      | "hook_not_found"
      | "webhooks_paused"
  }
  "nessaCloudHooks.deadLetters": {
    params: Record<string, never>
    result: NessaCloudDeadLettersResult
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "nessa_cloud_storage_unavailable"
  }
  "nessaCloudHooks.dismissDeadLetter": {
    params: NessaCloudDismissDeadLetterParams
    result: NessaCloudDeadLettersResult
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "nessa_cloud_storage_unavailable"
      | "nessa_cloud_audit_unavailable"
      | "dead_letter_not_found"
  }
  "artifact.create": {
    params: Omit<ArtifactCreateParams, "requestId">
    result: ArtifactPlacement
    requestId: true
    errors:
      | "artifact_not_found"
      | "folder_not_found"
      | "project_not_found"
      | "different_owner"
      | "artifact_storage_full"
      | "request_conflict"
      | "library_storage_unavailable"
  }
  "artifact.rename": {
    params: Omit<ArtifactRenameParams, "requestId">
    result: ArtifactPlacement
    requestId: true
    errors:
      | "artifact_not_found"
      | "stale_change"
      | "type_changed"
      | "request_conflict"
      | "library_storage_unavailable"
  }
  "artifact.move": {
    params: Omit<ArtifactMoveParams, "requestId">
    result: ArtifactPlacement
    requestId: true
    errors:
      | "artifact_not_found"
      | "folder_not_found"
      | "project_not_found"
      | "different_owner"
      | "request_conflict"
      | "library_storage_unavailable"
  }
  "artifact.delete": {
    params: Omit<ArtifactDeleteParams, "requestId">
    result: LibraryChangeResult
    requestId: true
    errors: "artifact_not_found" | "library_storage_unavailable"
  }
  "artifact.chats": {
    params: ArtifactChatsParams
    result: ArtifactChatsResult
    errors: "artifact_not_found" | "library_storage_unavailable"
  }
  "artifact.link": {
    params: Omit<ArtifactLinkParams, "requestId">
    result: LibraryChangeResult
    requestId: true
    errors:
      | "artifact_not_found"
      | "conversation_not_found"
      | "links_full"
      | "request_conflict"
      | "library_storage_unavailable"
  }
  "artifact.unlink": {
    params: Omit<ArtifactLinkParams, "requestId">
    result: LibraryChangeResult
    requestId: true
    errors:
      | "artifact_not_found"
      | "conversation_not_found"
      | "request_conflict"
      | "library_storage_unavailable"
  }
  "artifact.follow": {
    params: ArtifactFollowParams
    result: EmptyResult
    change: ArtifactFollowed
    errors: "follow_limit_reached" | "artifact_not_found"
  }
  "folder.list": {
    params: FolderListParams
    result: FolderListResult
    errors: "library_storage_unavailable"
  }
  "folder.create": {
    params: Omit<FolderCreateParams, "requestId">
    result: FolderChangeResult
    requestId: true
    errors:
      | "folder_not_found"
      | "project_not_found"
      | "different_owner"
      | "library_limit_reached"
      | "request_conflict"
      | "library_storage_unavailable"
  }
  "folder.rename": {
    params: Omit<FolderRenameParams, "requestId">
    result: FolderChangeResult
    requestId: true
    errors:
      | "folder_not_found"
      | "stale_change"
      | "request_conflict"
      | "library_storage_unavailable"
  }
  "folder.move": {
    params: Omit<FolderMoveParams, "requestId">
    result: FolderChangeResult
    requestId: true
    errors:
      | "folder_not_found"
      | "project_not_found"
      | "folder_cycle"
      | "different_owner"
      | "library_limit_reached"
      | "request_conflict"
      | "library_storage_unavailable"
  }
  "folder.delete": {
    params: Omit<FolderDeleteParams, "requestId">
    result: LibraryChangeResult
    requestId: true
    errors: "folder_not_found" | "request_conflict" | "library_storage_unavailable"
  }
  "doc.join": {
    params: DocJoinParams
    result: DocJoinResult
    errors:
      | "not_available_yet"
      | "artifact_not_found"
      | "not_a_document"
      | "missing_changes"
      | "invalid_change"
      | "too_large"
      | "live_full"
      | "live_ended"
      | "version_cap"
  }
  "doc.keep": {
    params: DocKeepParams
    result: DocKeepResult
    errors:
      | "not_available_yet"
      | "artifact_not_found"
      | "not_a_document"
      | "too_large"
      | "live_full"
      | "live_ended"
      | "version_cap"
  }
  "doc.personKey": {
    params: Record<string, never>
    result: DocPersonKeyResult
    errors: "not_available_yet"
  }
  "doc.part": {
    params: DocPartParams
    result: DocPartResult
    errors: "not_available_yet" | "live_ended"
  }
  "doc.change": {
    params: DocChangeParams
    result: DocChangeResult
    errors:
      | "not_available_yet"
      | "artifact_not_found"
      | "read_only"
      | "missing_changes"
      | "invalid_change"
      | "too_large"
      | "live_full"
      | "live_ended"
      | "version_cap"
  }
  "doc.presence": {
    params: DocPresenceParams
    result: EmptyResult
    errors:
      | "not_available_yet"
      | "artifact_not_found"
      | "read_only"
      | "too_large"
      | "live_full"
      | "live_ended"
  }
  "doc.done": {
    params: DocDoneParams
    result: DocDoneResult
    errors:
      | "not_available_yet"
      | "artifact_not_found"
      | "read_only"
      | "too_large"
      | "live_ended"
      | "version_cap"
  }
  "doc.leave": {
    params: DocLeaveParams
    result: EmptyResult
    errors: "not_available_yet"
  }
  "page.list": {
    params: PageListParams
    result: PageListResult
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "page_not_found"
      | "not_allowed"
      | "page_storage_unavailable"
  }
  "page.find": {
    params: PageFindParams
    result: PageFindResult
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "page_not_found"
      | "not_allowed"
      | "page_storage_unavailable"
      | "artifact_not_found"
  }
  "page.read": {
    params: PageReadParams
    result: PageResult
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "page_not_found"
      | "not_allowed"
      | "page_storage_unavailable"
  }
  "page.releases": {
    params: PageReleasesParams
    result: PageReleasesResult
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "page_not_found"
      | "not_allowed"
      | "page_storage_unavailable"
  }
  "page.saves": {
    params: PageSavesParams
    result: PageSavesResult
    errors:
      | "not_available_yet"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "page_not_found"
      | "not_allowed"
      | "page_storage_unavailable"
      | "save_not_found"
  }
  "page.visits": {
    params: PageVisitsParams
    result: PageVisitsResult
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "page_not_found"
      | "not_allowed"
      | "page_storage_unavailable"
  }
  "page.publish": {
    params: Omit<PagePublishParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "page_not_found"
      | "not_allowed"
      | "stale_change"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "request_conflict"
      | "publish_unconfirmed"
      | "page_storage_unavailable"
      | "page_audit_unavailable"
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
  "page.restore": {
    params: Omit<PageRestoreParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "page_not_found"
      | "not_allowed"
      | "stale_change"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "request_conflict"
      | "publish_unconfirmed"
      | "page_storage_unavailable"
      | "page_audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "not_publishable"
      | "page_too_large"
      | "release_not_found"
      | "shared_content_stays"
      | "not_live"
  }
  "page.restoreSave": {
    params: Omit<PageRestoreSaveParams, "requestId">
    result: PageRestoreSaveResult
    requestId: true
    errors:
      | "not_available_yet"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "page_not_found"
      | "not_allowed"
      | "stale_change"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "request_conflict"
      | "publish_unconfirmed"
      | "page_storage_unavailable"
      | "page_audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "save_not_found"
  }
  "page.setAccess": {
    params: Omit<PageSetAccessParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "page_not_found"
      | "not_allowed"
      | "stale_change"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "request_conflict"
      | "publish_unconfirmed"
      | "page_storage_unavailable"
      | "page_audit_unavailable"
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
  "page.replaceLink": {
    params: Omit<PageReplaceLinkParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "page_not_found"
      | "not_allowed"
      | "stale_change"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "request_conflict"
      | "publish_unconfirmed"
      | "page_storage_unavailable"
      | "page_audit_unavailable"
      | "not_live"
  }
  "page.setOptions": {
    params: Omit<PageSetOptionsParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "page_not_found"
      | "not_allowed"
      | "stale_change"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "request_conflict"
      | "publish_unconfirmed"
      | "page_storage_unavailable"
      | "page_audit_unavailable"
      | "shared_content_stays"
  }
  "page.setLive": {
    params: Omit<PageSetLiveParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "page_not_found"
      | "not_allowed"
      | "stale_change"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "request_conflict"
      | "publish_unconfirmed"
      | "page_storage_unavailable"
      | "page_audit_unavailable"
      | "artifact_not_found"
  }
  "page.setServerUnlock": {
    params: Omit<PageSetServerUnlockParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors: "not_available_yet"
  }
  "page.takeDown": {
    params: Omit<PageTakeDownParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "page_not_found"
      | "not_allowed"
      | "stale_change"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "request_conflict"
      | "publish_unconfirmed"
      | "page_storage_unavailable"
      | "page_audit_unavailable"
      | "not_live"
  }
  "page.delete": {
    params: Omit<PageDeleteParams, "requestId">
    result: PageDeleteResult
    requestId: true
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "page_not_found"
      | "not_allowed"
      | "stale_change"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "request_conflict"
      | "publish_unconfirmed"
      | "page_storage_unavailable"
      | "page_audit_unavailable"
  }
  "page.invite": {
    params: Omit<PageInviteParams, "requestId">
    result: PagePersonResult
    requestId: true
    errors:
      | "not_available_yet"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "page_not_found"
      | "not_allowed"
      | "stale_change"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "request_conflict"
      | "publish_unconfirmed"
      | "page_storage_unavailable"
      | "page_audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "person_not_found"
      | "already_invited"
  }
  "page.setRole": {
    params: Omit<PageSetRoleParams, "requestId">
    result: PagePersonResult
    requestId: true
    errors:
      | "not_available_yet"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "page_not_found"
      | "not_allowed"
      | "stale_change"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "request_conflict"
      | "publish_unconfirmed"
      | "page_storage_unavailable"
      | "page_audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "person_not_found"
  }
  "page.removePerson": {
    params: Omit<PageRemovePersonParams, "requestId">
    result: PageRemovePersonResult
    requestId: true
    errors:
      | "not_available_yet"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "page_not_found"
      | "not_allowed"
      | "stale_change"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "request_conflict"
      | "publish_unconfirmed"
      | "page_storage_unavailable"
      | "page_audit_unavailable"
      | "account_key_missing"
      | "person_not_found"
  }
  "page.publishDraft": {
    params: Omit<PagePublishDraftParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "not_available_yet"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "page_not_found"
      | "not_allowed"
      | "stale_change"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "request_conflict"
      | "publish_unconfirmed"
      | "page_storage_unavailable"
      | "page_audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "not_publishable"
      | "page_too_large"
      | "draft_not_found"
      | "release_not_found"
      | "person_not_found"
  }
  "page.closeDraft": {
    params: Omit<PageCloseDraftParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "not_available_yet"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "page_not_found"
      | "not_allowed"
      | "stale_change"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "request_conflict"
      | "publish_unconfirmed"
      | "page_storage_unavailable"
      | "page_audit_unavailable"
      | "draft_not_found"
      | "release_not_found"
  }
  "page.people": {
    params: PagePeopleParams
    result: PagePeopleResult
    errors:
      | "not_available_yet"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "page_not_found"
      | "not_allowed"
      | "page_storage_unavailable"
  }
  "page.copy": {
    params: Omit<PageCopyParams, "requestId">
    result: PageArtifactResult
    requestId: true
    errors:
      | "not_available_yet"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "page_not_found"
      | "not_allowed"
      | "stale_change"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "request_conflict"
      | "publish_unconfirmed"
      | "page_storage_unavailable"
      | "page_audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "not_publishable"
      | "page_too_large"
      | "folder_not_found"
      | "project_not_found"
      | "library_limit_reached"
      | "version_cap"
      | "release_not_found"
      | "copies_off"
  }
  "page.checkOut": {
    params: Omit<PageCheckOutParams, "requestId">
    result: PageArtifactResult
    requestId: true
    errors:
      | "not_available_yet"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "page_not_found"
      | "not_allowed"
      | "stale_change"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "request_conflict"
      | "publish_unconfirmed"
      | "page_storage_unavailable"
      | "page_audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "not_publishable"
      | "page_too_large"
      | "folder_not_found"
      | "project_not_found"
      | "library_limit_reached"
      | "version_cap"
      | "unpublished_versions"
      | "release_not_found"
      | "copies_off"
  }
  "page.standing": {
    params: PageStandingParams
    result: PageStandingResult
    errors:
      | "not_available_yet"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "page_not_found"
      | "not_allowed"
      | "page_storage_unavailable"
      | "artifact_not_found"
      | "release_not_found"
      | "stale_change"
  }
  "copies.status": {
    params: Record<string, never>
    result: CopiesStatus
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "copies_storage_unavailable"
  }
  "copies.set": {
    params: Omit<CopiesSetParams, "requestId">
    result: CopiesChangeResult
    requestId: true
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "account_key_missing"
      | "request_conflict"
      | "copies_storage_unavailable"
  }
  "copies.setArtifact": {
    params: Omit<CopiesSetArtifactParams, "requestId">
    result: CopiesChangeResult
    requestId: true
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "not_copyable"
      | "request_conflict"
      | "copies_storage_unavailable"
  }
  "copies.computers": {
    params: CopiesComputersParams
    result: CopiesComputersResult
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "account_key_missing"
      | "copies_storage_unavailable"
  }
  "copies.list": {
    params: CopiesListParams
    result: CopiesListResult
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "account_key_missing"
      | "computer_not_found"
      | "copies_storage_unavailable"
  }
  "copies.find": {
    params: CopiesFindParams
    result: CopiesFindResult
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "copies_storage_unavailable"
  }
  "copies.read": {
    params: CopiesReadParams
    result: CopiesReadResult
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "account_key_missing"
      | "computer_not_found"
      | "copy_not_found"
      | "copy_unreadable"
      | "copies_storage_unavailable"
  }
  "accountKey.status": {
    params: Record<string, never>
    result: AccountKeyStatus
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "account_key_storage_unavailable"
      | "account_key_audit_unavailable"
  }
  "accountKey.create": {
    params: Omit<AccountKeyRequestParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "account_key_missing"
      | "account_key_replaced"
      | "request_conflict"
      | "account_key_storage_unavailable"
      | "account_key_audit_unavailable"
      | "account_key_exists"
      | "recovery_code_missing"
  }
  "accountKey.requestApproval": {
    params: Omit<AccountKeyRequestParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "account_key_missing"
      | "account_key_replaced"
      | "request_conflict"
      | "account_key_storage_unavailable"
      | "account_key_audit_unavailable"
      | "account_key_exists"
      | "approval_not_found"
  }
  "accountKey.confirmRequest": {
    params: Omit<AccountKeyConfirmParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "account_key_missing"
      | "account_key_replaced"
      | "request_conflict"
      | "account_key_storage_unavailable"
      | "account_key_audit_unavailable"
      | "approval_not_found"
      | "approval_number_wrong"
  }
  "accountKey.cancelRequest": {
    params: Omit<AccountKeyRequestParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "account_key_missing"
      | "account_key_replaced"
      | "request_conflict"
      | "account_key_storage_unavailable"
      | "account_key_audit_unavailable"
      | "approval_not_found"
  }
  "accountKey.approvals": {
    params: AccountKeyApprovalsParams
    result: AccountKeyApprovalsResult
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "account_key_missing"
      | "account_key_replaced"
      | "account_key_storage_unavailable"
      | "account_key_audit_unavailable"
  }
  "accountKey.approve": {
    params: Omit<AccountKeyApproveParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "account_key_missing"
      | "account_key_replaced"
      | "request_conflict"
      | "account_key_storage_unavailable"
      | "account_key_audit_unavailable"
      | "approval_not_found"
      | "approval_number_wrong"
      | "recovery_code_needed"
  }
  "accountKey.deny": {
    params: Omit<AccountKeyDenyParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "account_key_missing"
      | "account_key_replaced"
      | "request_conflict"
      | "account_key_storage_unavailable"
      | "account_key_audit_unavailable"
      | "approval_not_found"
      | "recovery_code_needed"
  }
  "accountKey.recover": {
    params: Omit<AccountKeyRecoverParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "account_key_missing"
      | "account_key_replaced"
      | "request_conflict"
      | "account_key_storage_unavailable"
      | "account_key_audit_unavailable"
      | "account_key_exists"
      | "recovery_code_missing"
      | "recovery_code_wrong"
  }
  "accountKey.devices": {
    params: AccountKeyDevicesParams
    result: AccountKeyDevicesResult
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "account_key_storage_unavailable"
      | "account_key_audit_unavailable"
  }
  "accountKey.removeDevice": {
    params: Omit<AccountKeyRemoveDeviceParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "account_key_missing"
      | "account_key_replaced"
      | "request_conflict"
      | "account_key_storage_unavailable"
      | "account_key_audit_unavailable"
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
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "account_key_storage_unavailable"
      | "account_key_audit_unavailable"
  }
  "accountKey.replaceCode": {
    params: Omit<AccountKeyReplaceCodeParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "account_key_missing"
      | "account_key_replaced"
      | "request_conflict"
      | "account_key_storage_unavailable"
      | "account_key_audit_unavailable"
      | "recovery_code_missing"
      | "recovery_code_needed"
      | "recovery_code_wrong"
  }
  "accountKey.acceptReplaced": {
    params: Omit<AccountKeyAcceptReplacedParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "account_key_missing"
      | "account_key_replaced"
      | "request_conflict"
      | "account_key_storage_unavailable"
      | "account_key_audit_unavailable"
      | "account_key_exists"
  }
  "accountKey.setServerAccess": {
    params: Omit<AccountKeySetServerAccessParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
      | "account_key_missing"
      | "account_key_replaced"
      | "request_conflict"
      | "account_key_storage_unavailable"
      | "account_key_audit_unavailable"
      | "not_confirmed"
      | "recovery_code_missing"
  }
  "accountKey.unlocks": {
    params: AccountKeyUnlocksParams
    result: AccountKeyUnlocksResult
    errors: "not_available_yet"
  }
  "nessaCloud.usage": {
    params: Record<string, never>
    result: CloudUsage
    errors:
      | "nessa_cloud_not_configured"
      | "vault_locked"
      | "nessa_cloud_not_connected"
      | "nessa_cloud_upstream_unavailable"
  }
  "compute.accounts": {
    params: Record<string, never>
    result: ComputeAccounts
    errors: "compute_storage_unavailable" | "vault_locked"
  }
  "compute.connect": {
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
  "compute.disconnect": {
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
  "compute.prices": {
    params: Record<string, never>
    result: ComputePrices
    errors: "compute_not_configured"
  }
  "compute.offers": {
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
  "compute.groups": {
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
  "compute.group": {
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
  "compute.start": {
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
  "compute.stop": {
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
  "compute.addresses": {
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
  "compute.run": {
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
  "compute.startJob": {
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
  "compute.readJob": {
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
  "compute.stopJob": {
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
}

/** The codes any method may be refused with. */
export const sharedRefusals = [
  "invalid_request",
  "forbidden",
  "unauthorized",
  "response_too_large",
  "temporarily_unavailable",
  "unknown_method",
  "revision_conflict",
  "request_reused",
] as const
export type SharedRefusal = (typeof sharedRefusals)[number]
