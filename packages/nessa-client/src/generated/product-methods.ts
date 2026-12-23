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
  ArtifactSubscribeParams,
  ArtifactSubscribeResult,
  ArtifactUnsubscribeParams,
  ArtifactVersionsParams,
  ArtifactVersionsResult,
  ArtifactWriteResult,
  AttachmentBeginParams,
  AttachmentBeginResult,
  AttachmentWriteParams,
  AttachmentWriteResult,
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
  CloudBoxRenameParams,
  CloudBoxResult,
  CloudBoxWakeResult,
  CloudBoxesListResult,
  CloudChoice,
  CloudChooseParams,
  CloudUsage,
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
  ConversationForkParams,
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
  ConversationSubscribeEventsParams,
  ConversationSubscribeListParams,
  ConversationSubscribeParams,
  ConversationSubscribeResult,
  ConversationSwitchAgentParams,
  ConversationSwitchAgentResult,
  ConversationUnshareParams,
  ConversationUnsubscribeParams,
  ConversationView,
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
  GrantsPageParams,
  GrantsSubscribeParams,
  GrantsSubscribeResult,
  GrantsUnsubscribeParams,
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
  IssueCommentParams,
  IssueCommentResult,
  IssueCreateParams,
  IssueCreateResult,
  IssueHandOffParams,
  IssueHandOffResult,
  IssueLinkExternalParams,
  IssueLinkExternalResult,
  IssueListParams,
  IssueListResult,
  IssuePageParams,
  IssuePageResult,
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
  IssueSubscribeParams,
  IssueSubscribeResult,
  IssueSyncParams,
  IssueSyncResult,
  IssueUnsubscribeParams,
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
  NessaCloudHooksListResult,
  NessaCloudHooksQuotaResult,
  NessaCloudSignInParams,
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
} from "./product"

/** Every product method by its wire name, with the params it takes and what it answers. */
export interface ProductMethods {
  "session.authenticate": {
    params: SessionAuthenticateParams
    result: ProductSessionReady
  }
  "auth.session": { params: Record<string, never>; result: ProductSessionReady }
  "session.refresh": { params: SessionRefreshParams; result: ProductSessionReady }
  "server.health": { params: Record<string, never>; result: unknown }
  "server.reach": { params: Record<string, never>; result: ServerReachResult }
  "providers.closeIssue": { params: ProviderCloseParams; result: ProviderCloseResult }
  "providers.probe": { params: ProviderProbeParams; result: ProviderProbeResult }
  "server.activity": { params: Record<string, never>; result: ServerActivityResult }
  "server.drain": { params: Record<string, never>; result: ServerDrainResult }
  "server.reopen": { params: Record<string, never>; result: EmptyResult }
  "credential.issue": {
    params: CredentialIssueParams
    result: IssuedCredentialResult | ExistingCredentialResult
  }
  "credential.issueWindow": {
    params: CredentialIssueWindowParams
    result: IssuedCredentialResult
  }
  "credential.list": { params: CredentialListParams; result: CredentialListResult }
  "credential.revoke": { params: CredentialRevokeParams; result: CredentialRevokeResult }
  "group.list": { params: Record<string, never>; result: GroupListResult }
  "group.members": { params: GroupMembersParams; result: GroupMembersResult }
  "group.create": { params: GroupCreateParams; result: GroupChangeResult }
  "person.rename": { params: PersonRenameParams; result: PersonRenameResult }
  "person.membership": { params: Record<string, never>; result: PersonMembershipResult }
  "person.invite": { params: PersonInviteParams; result: PersonInviteResult }
  "person.invites": { params: PersonInvitesParams; result: PersonInvitesResult }
  "person.withdrawInvite": {
    params: PersonWithdrawInviteParams
    result: PersonChangeResult
  }
  "person.remove": { params: PersonRemoveParams; result: PersonChangeResult }
  "person.restore": { params: PersonRestoreParams; result: PersonChangeResult }
  "person.setRole": { params: PersonSetRoleParams; result: PersonChangeResult }
  "group.rename": { params: GroupRenameParams; result: GroupChangeResult }
  "group.move": { params: GroupMoveParams; result: GroupChangeResult }
  "group.delete": { params: GroupDeleteParams; result: GroupChangeResult }
  "group.addMember": { params: GroupMemberParams; result: GroupChangeResult }
  "group.removeMember": { params: GroupMemberParams; result: GroupChangeResult }
  "browser.loginCode": { params: Record<string, never>; result: BrowserLoginCodeResult }
  "conversation.create": {
    params: ConversationCreateParams
    result: ConversationCreateResult
  }
  "conversation.read": { params: ConversationReadParams; result: ConversationView }
  "conversation.recordsHead": {
    params: ConversationRecordsHeadParams
    result: ConversationRecordsHeadResult
  }
  "conversation.recordsPage": {
    params: ConversationRecordsPageParams
    result: ConversationRecordsPageResult
  }
  "conversation.list": { params: ConversationListParams; result: ConversationListResult }
  "conversation.observe": {
    params: ConversationObserveParams
    result: ConversationObserveResult
  }
  "conversation.send": { params: ConversationSendParams; result: ConversationReceipt }
  "conversation.steer": { params: ConversationSendParams; result: ConversationReceipt }
  "conversation.remove": {
    params: ConversationRemoveParams
    result: ConversationMutationResult
  }
  "conversation.stop": {
    params: ConversationStopParams
    result: ConversationCommandReceipt
  }
  "conversation.receipt": {
    params: ConversationReceiptParams
    result: ConversationReceiptResult
  }
  "conversation.message": {
    params: ConversationMessageParams
    result: ConversationMessageReceipt
  }
  "conversation.messageStatus": {
    params: ConversationMessageStatusParams
    result: ConversationMessageStatusResult
  }
  "conversation.answer": {
    params: ConversationAnswerParams
    result: ConversationMutationResult
  }
  "conversation.permissionReview": {
    params: ConversationPermissionReviewParams
    result: ConversationPermissionReviewResult
  }
  "conversation.questionReview": {
    params: ConversationQuestionReviewParams
    result: ConversationQuestionReviewResult
  }
  "conversation.answerQuestion": {
    params: ConversationAnswerQuestionParams
    result: ConversationMutationResult
  }
  "conversation.cancel": {
    params: ConversationCancelParams
    result: ConversationMutationResult
  }
  "conversation.close": {
    params: ConversationCloseParams
    result: ConversationMutationResult
  }
  "conversation.archive": {
    params: ConversationArchiveParams
    result: ConversationMutationResult
  }
  "conversation.unarchive": {
    params: ConversationArchiveParams
    result: ConversationMutationResult
  }
  "conversation.rename": {
    params: ConversationRenameParams
    result: ConversationMutationResult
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
    params: ConversationDeleteParams
    result: ConversationMutationResult
  }
  "conversation.reorder": {
    params: ConversationReorderParams
    result: ConversationReorderResult
  }
  "artifact.read": { params: ArtifactReadParams; result: ArtifactReadResult }
  "artifact.get": { params: ArtifactGetParams; result: ArtifactGetResult }
  "artifact.versions": { params: ArtifactVersionsParams; result: ArtifactVersionsResult }
  "artifact.library": { params: ArtifactLibraryParams; result: ArtifactLibraryResult }
  "artifact.opened": { params: ArtifactOpenedParams; result: ArtifactOpenedResult }
  "artifact.revise": { params: ArtifactReviseParams; result: ArtifactWriteResult }
  "artifact.save": { params: ArtifactSaveParams; result: ArtifactSaveResult }
  "tab.open": { params: TabOpenParams; result: TabOpenResult }
  "record.list": { params: AppRecordListParams; result: AppRecordListResult }
  "record.read": { params: AppRecordReadParams; result: AppRecordReadResult }
  "record.write": { params: AppRecordWriteParams; result: AppRecordWriteResult }
  "record.delete": { params: AppRecordDeleteParams; result: AppRecordDeleteResult }
  "reference.open": { params: ReferenceOpenParams; result: ReferenceOpenResult }
  "artifact.comments": { params: ArtifactCommentsParams; result: ArtifactCommentsResult }
  "artifact.replies": { params: ArtifactRepliesParams; result: ArtifactRepliesResult }
  "artifact.comment": { params: ArtifactCommentParams; result: ArtifactCommentResult }
  "artifact.reply": { params: ArtifactReplyParams; result: ArtifactCommentResult }
  "artifact.resolve": { params: ArtifactResolveParams; result: ArtifactCommentResult }
  "attachment.begin": { params: AttachmentBeginParams; result: AttachmentBeginResult }
  "attachment.write": { params: AttachmentWriteParams; result: AttachmentWriteResult }
  "agentAccount.list": { params: Record<string, never>; result: AgentAccountListResult }
  "agentAccount.add": { params: AgentAccountAddParams; result: AgentAccount }
  "agentAccount.rename": { params: AgentAccountRenameParams; result: AgentAccount }
  "agentAccount.setDefault": { params: AgentAccountSetDefaultParams; result: EmptyResult }
  "agentAccount.setKey": { params: AgentAccountSetKeyParams; result: AgentAccount }
  "agentAccount.remove": { params: AgentAccountRemoveParams; result: AgentAccount }
  "agentAccount.signInCommand": {
    params: AgentAccountSignInCommandParams
    result: AgentAccountSignInCommandResult
  }
  "agents.list": { params: Record<string, never>; result: AgentsListResult }
  "agents.describe": { params: Record<string, never>; result: AgentsDescribeResult }
  "agents.applyLaunchSources": {
    params: AgentsApplyLaunchSourcesParams
    result: AgentsApplyLaunchSourcesResult
  }
  "agents.setLaunchSource": {
    params: AgentsSetLaunchSourceParams
    result: AgentsSetLaunchSourceResult
  }
  "agents.setNativeHooks": {
    params: AgentsSetNativeHooksParams
    result: AgentsSetNativeHooksResult
  }
  "agents.subscribe": {
    params: Record<string, never>
    result: ConversationSubscribeResult
  }
  "agents.unsubscribe": {
    params: ConversationUnsubscribeParams
    result: ConversationSubscribeResult
  }
  "agents.runtimeStatus": {
    params: Record<string, never>
    result: AgentsRuntimeStatusResult
  }
  "agents.recheckRuntimes": {
    params: AgentsRecheckRuntimesParams
    result: AgentsRecheckRuntimesResult
  }
  "agents.setExecutablePath": {
    params: AgentsSetExecutablePathParams
    result: AgentsSetExecutablePathResult
  }
  "agents.setEnabled": { params: AgentsSetEnabledParams; result: AgentsSetEnabledResult }
  "conversation.setApprovalMode": {
    params: ConversationSetApprovalModeParams
    result: ConversationSetApprovalModeResult
  }
  "conversation.setUsageLimitAutoContinue": {
    params: ConversationSetUsageLimitAutoContinueParams
    result: ConversationSetUsageLimitAutoContinueResult
  }
  "conversation.catalogueHead": {
    params: ConversationCatalogueHeadParams
    result: ConversationCatalogueHeadResult
  }
  "conversation.catalogueManifest": {
    params: ConversationCatalogueManifestParams
    result: ConversationCatalogueManifestResult
  }
  "conversation.catalogueResolve": {
    params: ConversationCatalogueResolveParams
    result: ConversationCatalogueResolveResult
  }
  "mcp.callTool": { params: McpCallToolParams; result: McpCallToolResult }
  "mcp.readResource": { params: McpReadResourceParams; result: McpReadResourceResult }
  "mcp.releaseApp": { params: McpReleaseAppParams; result: ConversationMutationResult }
  "mcp.sendMessage": { params: McpSendMessageParams; result: McpSendMessageResult }
  "mcp.updateModelContext": {
    params: McpUpdateModelContextParams
    result: ConversationMutationResult
  }
  "mcpServers.list": { params: Record<string, never>; result: McpServersListResult }
  "mcpServers.save": { params: McpServersSaveParams; result: McpServersWriteResult }
  "mcpServers.remove": { params: McpServersRemoveParams; result: McpServersWriteResult }
  "mcpServers.inspect": {
    params: McpServersInspectParams
    result: McpServersInspectResult
  }
  "mcpServers.authorize": {
    params: McpServersAuthorizeParams
    result: McpServersAuthorizeResult
  }
  "mcpServers.revoke": { params: McpServersRevokeParams; result: McpServersRevokeResult }
  "apps.trusted": { params: Record<string, never>; result: AppsTrustedResult }
  "apps.untrust": { params: AppsUntrustParams; result: AppsUntrustResult }
  "apps.starter": { params: AppsStarterParams; result: AppsPackageResult }
  "apps.review": { params: AppsReviewParams; result: AppReview }
  "apps.install": { params: AppsInstallParams; result: AppsInstallResult }
  "apps.update": { params: AppsUpdateParams; result: AppsUpdateResult }
  "apps.installed": { params: Record<string, never>; result: AppsInstalledResult }
  "apps.read": { params: AppsReadParams; result: AppsPackageResult }
  "apps.catalogue": { params: Record<string, never>; result: AppsCatalogueResult }
  "apps.catalogueRead": { params: AppsCatalogueReadParams; result: AppsPackageResult }
  "apps.uninstall": { params: AppsUninstallParams; result: AppsUninstallResult }
  "apps.approveVersion": {
    params: AppsApproveVersionParams
    result: AppsApproveVersionResult
  }
  "apps.blockSource": { params: AppsBlockSourceParams; result: AppsBlockSourceResult }
  "apps.setMounted": { params: AppsSetMountedParams; result: AppsSetMountedResult }
  "apps.permissions": { params: AppsPermissionsParams; result: AppsPermissionsResult }
  "apps.setPermission": {
    params: AppsSetPermissionParams
    result: AppsSetPermissionResult
  }
  "apps.issueCredential": {
    params: AppsIssueCredentialParams
    result: AppsIssueCredentialResult
  }
  "apps.revokeCredentials": {
    params: AppsRevokeCredentialsParams
    result: AppsRevokeCredentialsResult
  }
  "apps.stop": { params: AppsStopParams; result: AppsStopResult }
  "apps.transferBegin": {
    params: AppsTransferBeginParams
    result: AppsTransferBeginResult
  }
  "apps.transferWrite": {
    params: AppsTransferWriteParams
    result: AppsTransferWriteResult
  }
  "apps.transferRead": { params: AppsTransferReadParams; result: AppsTransferReadResult }
  "phone.endpoint": { params: PhoneEndpointParams; result: PhoneDiscovery }
  "phone.authorize": { params: PhoneAuthorizeParams; result: PhoneAuthorizationStatus }
  "phone.status": { params: PhoneStatusParams; result: PhoneAuthorizationStatus }
  "pairing.create": { params: PairingCreateParams; result: PairingCreateResult }
  "pairing.pending": { params: Record<string, never>; result: PairingPendingResult }
  "pairing.status": { params: PairingInvitationParams; result: PairingOwnerStatus }
  "pairing.approve": { params: PairingApproveParams; result: PairingApproveResult }
  "pairing.deny": { params: PairingInvitationParams; result: PairingOwnerStatus }
  "pairing.cancel": { params: PairingInvitationParams; result: PairingOwnerStatus }
  "pairing.setLinking": {
    params: PairingSetLinkingParams
    result: PairingSetLinkingResult
  }
  "pairing.setTunnel": { params: PairingSetTunnelParams; result: PairingSetTunnelResult }
  "pairing.tunnel": { params: Record<string, never>; result: PairingTunnelResult }
  "github.liveEvents": { params: GithubLiveEventsParams; result: GithubConnection }
  "github.status": { params: Record<string, never>; result: GithubConnection }
  "github.connect": { params: Record<string, never>; result: GithubConnection }
  "devices.list": { params: Record<string, never>; result: DevicesListResult }
  "github.cancel": { params: Record<string, never>; result: GithubConnection }
  "github.disconnect": { params: Record<string, never>; result: GithubConnection }
  "github.repositories": {
    params: Record<string, never>
    result: GithubRepositoriesResult
  }
  "github.feed": { params: GithubFeedParams; result: GithubFeedResult }
  "github.comments": { params: GithubCommentsParams; result: GithubCommentsResult }
  "github.addComment": { params: GithubAddCommentParams; result: GithubAddCommentResult }
  "github.reactComment": {
    params: GithubReactCommentParams
    result: GithubReactCommentResult
  }
  "github.unreactComment": {
    params: GithubUnreactCommentParams
    result: GithubUnreactCommentResult
  }
  "peer.enroll": { params: PeerEnrollParams; result: PeerGateway }
  "peer.list": { params: Record<string, never>; result: PeerListResult }
  "peer.forget": { params: PeerForgetParams; result: PeerGateway }
  "peer.relay": { params: PeerRelayParams; result: PeerGateway }
  "peer.follow": { params: PeerFollowParams; result: PeerFollowResult }
  "remote.list": { params: Record<string, never>; result: RemoteListResult }
  "remote.add": { params: RemoteAddParams; result: RemoteGateway }
  "remote.remove": { params: RemoteIdParams; result: RemoteGateway }
  "remote.credential": { params: RemoteIdParams; result: RemoteCredentialResult }
  "grants.subscribe": { params: GrantsSubscribeParams; result: GrantsSubscribeResult }
  "grants.page": { params: GrantsPageParams; result: unknown }
  "grants.unsubscribe": {
    params: GrantsUnsubscribeParams
    result: ConversationSubscribeResult
  }
  "conversation.subscribe": {
    params: ConversationSubscribeParams
    result: ConversationSubscribeResult
  }
  "conversation.subscribeList": {
    params: ConversationSubscribeListParams
    result: ConversationSubscribeResult
  }
  "conversation.unsubscribe": {
    params: ConversationUnsubscribeParams
    result: ConversationSubscribeResult
  }
  "conversation.share": {
    params: ConversationShareParams
    result: ConversationShareResult
  }
  "conversation.unshare": {
    params: ConversationUnshareParams
    result: ConversationMutationResult
  }
  "conversation.shares": {
    params: ConversationSharesParams
    result: ConversationSharesResult
  }
  "directory.share": { params: DirectoryShareParams; result: DirectoryShareResult }
  "directory.revoke": { params: DirectoryRevokeParams; result: DirectoryRevokeResult }
  "directory.grants": { params: DirectoryGrantsParams; result: DirectoryGrantsResult }
  "conversation.permissionRules": {
    params: ConversationPermissionRulesParams
    result: ConversationPermissionRulesResult
  }
  "conversation.revokePermissionRule": {
    params: ConversationRevokePermissionRuleParams
    result: ConversationRevokePermissionRuleResult
  }
  "workspace.publish": { params: WorkspacePublishParams; result: WorkspacePublishResult }
  "workspace.answer": { params: WorkspaceAnswerParams; result: WorkspaceAnswerResult }
  "workspace.arrange": { params: WorkspaceArrangeParams; result: WorkspaceControlResult }
  "workspace.closePane": {
    params: WorkspaceClosePaneParams
    result: WorkspaceControlResult
  }
  "channel.create": { params: ChannelCreateParams; result: ChannelCreateResult }
  "owner.transfer": { params: OwnerTransferParams; result: OwnerTransferResult }
  "owner.choices": { params: Record<string, never>; result: OwnerChoicesResult }
  "owner.people": { params: OwnerPeopleParams; result: OwnerPeopleResult }
  "channel.list": { params: ChannelListParams; result: ChannelListResult }
  "channel.setCoordinator": {
    params: ChannelSetCoordinatorParams
    result: ChannelSetCoordinatorResult
  }
  "channel.setDefaults": {
    params: ChannelSetDefaultsParams
    result: ChannelSetDefaultsResult
  }
  "channel.setHome": { params: ChannelSetHomeParams; result: ChannelSetHomeResult }
  "channel.folderPack": {
    params: ChannelFolderPackParams
    result: ChannelFolderPackResult
  }
  "channel.folderRead": {
    params: ChannelFolderReadParams
    result: ChannelFolderReadResult
  }
  "channel.icon": { params: ChannelIconParams; result: ChannelIconResult }
  "channel.folderSeed": {
    params: ChannelFolderSeedParams
    result: ChannelFolderSeedResult
  }
  "replyStyle.read": { params: ReplyStyleReadParams; result: ReplyStyles }
  "replyStyle.set": { params: ReplyStyleSetParams; result: ReplyStyles }
  "conversation.subscribeEvents": {
    params: ConversationSubscribeEventsParams
    result: ConversationSubscribeResult
  }
  "conversation.readEarlier": {
    params: ConversationReadEarlierParams
    result: ConversationEarlier
  }
  "conversation.whoami": { params: ConversationWhoamiParams; result: SessionIdentity }
  "conversation.readTranscript": {
    params: ConversationReadTranscriptParams
    result: TranscriptPage
  }
  "conversation.searchTranscript": {
    params: ConversationSearchTranscriptParams
    result: TranscriptPage
  }
  "conversation.readAttachment": {
    params: ConversationReadAttachmentParams
    result: TranscriptAttachmentRange
  }
  "conversation.peek": { params: ConversationReadParams; result: ConversationPeekResult }
  "conversation.setModel": {
    params: ConversationSetModelParams
    result: ConversationSetModelResult
  }
  "conversation.switchAgent": {
    params: ConversationSwitchAgentParams
    result: ConversationSwitchAgentResult
  }
  "conversation.startFresh": {
    params: ConversationStartFreshParams
    result: ConversationMutationResult
  }
  "conversation.fork": {
    params: ConversationForkParams
    result: ConversationCreateResult
  }
  "vault.status": { params: Record<string, never>; result: VaultStatus }
  "vault.setup": { params: VaultPassphraseParams; result: VaultStatus }
  "vault.unlock": { params: VaultPassphraseParams; result: VaultStatus }
  "vault.changePassphrase": {
    params: VaultPassphraseParams
    result: VaultPassphraseChangeStatus
  }
  "vault.makeRecoveryCode": { params: Record<string, never>; result: VaultRecoveryCode }
  "vault.confirmRecoveryCode": { params: VaultRecoveryCodeParams; result: VaultStatus }
  "vault.unlockWithRecoveryCode": { params: VaultRecoveryCodeParams; result: VaultStatus }
  "vault.lock": { params: Record<string, never>; result: VaultStatus }
  "boat.status": { params: Record<string, never>; result: BoatStatus }
  "boat.save": { params: BoatSaveParams; result: BoatStatus }
  "boat.signIn": { params: Record<string, never>; result: BoatStatus }
  "boat.cancelSignIn": { params: Record<string, never>; result: BoatStatus }
  "boat.disconnect": { params: Record<string, never>; result: BoatStatus }
  "agent37.status": { params: Record<string, never>; result: Agent37Status }
  "agent37.save": { params: Agent37SaveParams; result: Agent37Status }
  "agent37.disconnect": { params: Record<string, never>; result: Agent37Status }
  "cloud.read": { params: Record<string, never>; result: CloudChoice }
  "cloud.choose": { params: CloudChooseParams; result: CloudChoice }
  "preview.open": { params: PreviewOpenParams; result: unknown }
  "cloud.aws.profiles": { params: Record<string, never>; result: AwsProfilesResult }
  "cloud.aws.begin": { params: AwsSetupBeginParams; result: AwsSetupResult }
  "cloud.aws.read": { params: Record<string, never>; result: AwsSetupReadResult }
  "cloud.aws.plan": { params: AwsSetupPlanParams; result: AwsSetupResult }
  "cloud.aws.back": { params: AwsSetupPressParams; result: AwsSetupResult }
  "cloud.aws.approve": { params: AwsSetupPressParams; result: AwsSetupResult }
  "cloud.aws.remove": { params: AwsSetupPressParams; result: AwsSetupResult }
  "cloud.aws.again": { params: AwsSetupPressParams; result: AwsSetupResult }
  "cloud.aws.close": { params: AwsSetupCloseParams; result: unknown }
  "cloud.aws.gateway": { params: AwsSetupGatewayParams; result: AwsSetupGatewayResult }
  "cloud.boxes.list": { params: Record<string, never>; result: CloudBoxesListResult }
  "cloud.boxes.create": { params: CloudBoxCreateParams; result: CloudBoxCreateResult }
  "cloud.boxes.ensure": { params: CloudBoxEnsureParams; result: CloudBoxCreateResult }
  "cloud.boxes.wake": { params: CloudBoxIdParams; result: CloudBoxWakeResult }
  "cloud.boxes.sleep": { params: CloudBoxIdParams; result: CloudBoxResult }
  "cloud.boxes.rename": { params: CloudBoxRenameParams; result: CloudBoxResult }
  "cloud.boxes.delete": { params: CloudBoxIdParams; result: CloudBoxDeleteResult }
  "conversation.webhook.cursor": {
    params: ConversationWebhookCursorParams
    result: ConversationWebhookCursorResult
  }
  "conversation.webhook.reset": {
    params: ConversationWebhookResetParams
    result: ConversationWebhookResetResult
  }
  "conversation.resetSandbox": {
    params: ConversationResetSandboxParams
    result: ConversationResetSandboxResult
  }
  "voice.status": { params: Record<string, never>; result: VoiceStatus }
  "voice.saveKey": { params: VoiceSaveKeyParams; result: VoiceStatus }
  "voice.forgetKey": { params: Record<string, never>; result: VoiceStatus }
  "voice.startCall": { params: VoiceStartCallParams; result: VoiceCall }
  "voice.read": { params: VoiceReadParams; result: VoiceReadResult }
  "voice.renewCall": { params: VoiceCallLeaseParams; result: VoiceCallLeaseResult }
  "voice.endCall": { params: VoiceCallLeaseParams; result: EmptyResult }
  "terminal.open": { params: TerminalOpenParams; result: TerminalOpenResult }
  "terminal.list": { params: Record<string, never>; result: TerminalListResult }
  "terminal.attach": { params: TerminalViewParams; result: EmptyResult }
  "terminal.focus": { params: TerminalViewParams; result: EmptyResult }
  "terminal.fit": { params: TerminalViewParams; result: EmptyResult }
  "terminal.detach": { params: TerminalDetachParams; result: EmptyResult }
  "terminal.input": { params: TerminalInputParams; result: EmptyResult }
  "terminal.history": { params: TerminalHistoryParams; result: EmptyResult }
  "terminal.close": { params: TerminalCloseParams; result: EmptyResult }
  "terminal.rename": { params: TerminalRenameParams; result: EmptyResult }
  "terminal.resumeSettings": {
    params: Record<string, never>
    result: TerminalResumeState
  }
  "terminal.setResumeSettings": {
    params: TerminalResumeSettings
    result: TerminalResumeState
  }
  "terminal.forgetSaved": {
    params: TerminalForgetSavedParams
    result: TerminalResumeState
  }
  "issue.create": { params: IssueCreateParams; result: IssueCreateResult }
  "issue.list": { params: IssueListParams; result: IssueListResult }
  "issue.read": { params: IssueReadParams; result: IssueReadResult }
  "issue.slot": { params: IssueSlotParams; result: IssueSlotResult }
  "issue.slotCall": { params: IssueSlotCallParams; result: IssueSlotCallResult }
  "issue.slotClose": { params: IssueSlotCloseParams; result: EmptyResult }
  "issue.readText": { params: IssueReadTextParams; result: IssueReadTextResult }
  "issue.update": { params: IssueUpdateParams; result: IssueUpdateResult }
  "issue.setStatus": { params: IssueSetStatusParams; result: IssueSetStatusResult }
  "issue.handOff": { params: IssueHandOffParams; result: IssueHandOffResult }
  "issue.setHelper": { params: IssueSetHelperParams; result: IssueSetHelperResult }
  "issue.comment": { params: IssueCommentParams; result: IssueCommentResult }
  "issue.linkExternal": {
    params: IssueLinkExternalParams
    result: IssueLinkExternalResult
  }
  "changes.read": { params: ChangesReadParams; result: ChangesReadResult }
  "changes.file": { params: ChangesFileParams; result: ChangesFileResult }
  "changes.guide.read": { params: ChangesGuideReadParams; result: ChangesGuideReadResult }
  "changes.guide.set": { params: ChangesGuideSetParams; result: ChangesGuideSetResult }
  "issue.readSource": { params: IssueReadSourceParams; result: IssueSourceResult }
  "issue.setSource": { params: IssueSetSourceParams; result: IssueSourceResult }
  "issue.sync": { params: IssueSyncParams; result: IssueSyncResult }
  "issue.readGithub": { params: IssueReadGithubParams; result: IssueReadGithubResult }
  "issue.subscribe": { params: IssueSubscribeParams; result: IssueSubscribeResult }
  "issue.page": { params: IssuePageParams; result: IssuePageResult }
  "issue.unsubscribe": {
    params: IssueUnsubscribeParams
    result: ConversationSubscribeResult
  }
  "share.grant": { params: ShareGrantParams; result: ShareChangeResult }
  "share.revoke": { params: ShareRevokeParams; result: ShareChangeResult }
  "share.list": { params: ShareListParams; result: ShareListResult }
  "share.received": { params: ShareReceivedParams; result: ShareReceivedResult }
  "share.chats": { params: ShareChatsParams; result: ShareChatsResult }
  "share.candidates": { params: ShareCandidatesParams; result: ShareCandidatesResult }
  "org.keys": { params: Record<string, never>; result: OrgKeysResult }
  "org.attestGateway": { params: OrgAttestGatewayParams; result: OrgStatementResult }
  "org.attestSession": { params: OrgAttestSessionParams; result: OrgStatementResult }
  "share.offer": { params: ShareOfferParams; result: ShareOfferResult }
  "share.offerRevoke": { params: ShareOfferRevokeParams; result: EmptyResult }
  "share.offers": { params: ShareOffersParams; result: ShareOffersResult }
  "org.link": { params: OrgLinkParams; result: OrgLinkStatusResult }
  "org.gatewayProof": { params: OrgGatewayProofParams; result: OrgGatewayProofResult }
  "org.unlink": { params: Record<string, never>; result: OrgUnlinkResult }
  "enterprise.status": { params: Record<string, never>; result: EnterpriseStatusResult }
  "enterprise.leave": { params: Record<string, never>; result: EnterpriseLeaveResult }
  "enterprise.inspectInvite": {
    params: EnterpriseTokenParams
    result: EnterpriseInspectInviteResult
  }
  "enterprise.join": { params: EnterpriseTokenParams; result: EnterpriseJoinResult }
  "enterprise.repin": { params: EnterpriseTokenParams; result: EnterpriseRevisionResult }
  "enterprise.invites": { params: Record<string, never>; result: EnterpriseInvitesResult }
  "enterprise.prepareAdmin": {
    params: EnterprisePrepareAdminParams
    result: EnterprisePrepareAdminResult
  }
  "enterprise.invite": { params: EnterpriseInviteParams; result: EnterpriseInviteResult }
  "enterprise.withdrawInvite": {
    params: EnterpriseWithdrawInviteParams
    result: EnterpriseRevisionResult
  }
  "enterprise.removeOrg": {
    params: EnterpriseRemoveOrgParams
    result: EnterpriseRevisionResult
  }
  "enterprise.setPolicy": {
    params: EnterpriseSetPolicyParams
    result: EnterpriseRevisionResult
  }
  "enterprise.setIdentity": {
    params: EnterpriseSetIdentityParams
    result: EnterpriseRevisionResult
  }
  "enterprise.admins.set": {
    params: EnterpriseAdminsSetParams
    result: EnterpriseRevisionResult
  }
  "enterprise.person.rename": {
    params: EnterprisePersonRenameParams
    result: EnterpriseRevisionResult
  }
  "enterprise.person.suspend": {
    params: EnterprisePersonStandingParams
    result: EnterpriseRevisionResult
  }
  "enterprise.person.remove": {
    params: EnterprisePersonStandingParams
    result: EnterpriseRevisionResult
  }
  "enterprise.person.restore": {
    params: EnterprisePersonStandingParams
    result: EnterpriseRevisionResult
  }
  "enterprise.people": { params: EnterprisePeopleParams; result: EnterprisePeopleResult }
  "org.policy.get": { params: Record<string, never>; result: OrgPolicyGetResult }
  "org.policy.set": { params: OrgPolicySetParams; result: OrgPolicySetResult }
  "directory.search": { params: DirectorySearchParams; result: DirectorySearchResult }
  "directory.teams": { params: DirectoryTeamsParams; result: DirectoryTeamsResult }
  "org.linkStatus": { params: Record<string, never>; result: OrgLinkStatusResult }
  "guest.refresh": { params: GuestRefreshParams; result: GuestRefreshResult }
  "guest.key": { params: Record<string, never>; result: GuestKeyResult }
  "guest.dial": { params: GuestDialParams; result: GuestDialResult }
  "guest.hangUp": { params: GuestHangUpParams; result: EmptyResult }
  "visitor.statement": { params: VisitorStatementParams; result: VisitorStatementResult }
  "budget.list": { params: Record<string, never>; result: BudgetListResult }
  "budget.set": { params: BudgetSetParams; result: BudgetChangeResult }
  "budget.remove": { params: BudgetRemoveParams; result: BudgetChangeResult }
  "modelUsage.list": { params: ModelUsageListParams; result: ModelUsageListResult }
  "usage.summary": { params: UsageSummaryParams; result: UsageSummaryResult }
  "modelAccount.get": { params: ModelAccountParams; result: ModelAccountView }
  "modelAccount.setKey": {
    params: ModelAccountSetKeyParams
    result: ModelAccountChangeResult
  }
  "modelAccount.clearKey": {
    params: ModelAccountClearKeyParams
    result: ModelAccountChangeResult
  }
  "profile.list": { params: ProfileListParams; result: ProfileListResult }
  "profile.save": { params: ProfileSaveParams; result: ProfileChangeResult }
  "profile.remove": { params: ProfileRemoveParams; result: ProfileChangeResult }
  "profile.attachConnector": {
    params: ProfileConnectorParams
    result: ProfileChangeResult
  }
  "profile.detachConnector": {
    params: ProfileConnectorParams
    result: ProfileChangeResult
  }
  "connector.list": { params: ConnectorListParams; result: ConnectorListResult }
  "connector.create": { params: ConnectorCreateParams; result: ConnectorChangeResult }
  "connector.remove": { params: ConnectorRefParams; result: ConnectorChangeResult }
  "conversation.setProfile": {
    params: ConversationSetProfileParams
    result: ConversationMutationResult
  }
  "connector.authorize": { params: ConnectorRefParams; result: ConnectorAuthorizeResult }
  "connector.revoke": { params: ConnectorRefParams; result: ConnectorChangeResult }
  "githubApp.read": { params: GithubAppReadParams; result: GithubAppReadResult }
  "githubApp.register": {
    params: GithubAppRegisterParams
    result: GithubAppRegisterResult
  }
  "nessaCloud.status": { params: Record<string, never>; result: NessaCloudStatus }
  "nessaCloud.signIn": { params: NessaCloudSignInParams; result: NessaCloudStatus }
  "nessaCloud.cancelSignIn": { params: Record<string, never>; result: NessaCloudStatus }
  "nessaCloud.disconnect": { params: Record<string, never>; result: NessaCloudStatus }
  "nessaCloudHooks.list": {
    params: Record<string, never>
    result: NessaCloudHooksListResult
  }
  "nessaCloudHooks.create": {
    params: NessaCloudHookCreateParams
    result: NessaCloudHookCreateResult
  }
  "nessaCloudHooks.revoke": {
    params: NessaCloudHookRevokeParams
    result: NessaCloudHooksListResult
  }
  "nessaCloudHooks.quota": {
    params: Record<string, never>
    result: NessaCloudHooksQuotaResult
  }
  "nessaCloudHooks.deadLetters": {
    params: Record<string, never>
    result: NessaCloudDeadLettersResult
  }
  "nessaCloudHooks.dismissDeadLetter": {
    params: NessaCloudDismissDeadLetterParams
    result: NessaCloudDeadLettersResult
  }
  "artifact.create": { params: ArtifactCreateParams; result: ArtifactPlacement }
  "artifact.rename": { params: ArtifactRenameParams; result: ArtifactPlacement }
  "artifact.move": { params: ArtifactMoveParams; result: ArtifactPlacement }
  "artifact.delete": { params: ArtifactDeleteParams; result: LibraryChangeResult }
  "artifact.chats": { params: ArtifactChatsParams; result: ArtifactChatsResult }
  "artifact.link": { params: ArtifactLinkParams; result: LibraryChangeResult }
  "artifact.unlink": { params: ArtifactLinkParams; result: LibraryChangeResult }
  "artifact.subscribe": {
    params: ArtifactSubscribeParams
    result: ArtifactSubscribeResult
  }
  "artifact.unsubscribe": {
    params: ArtifactUnsubscribeParams
    result: ConversationSubscribeResult
  }
  "folder.list": { params: FolderListParams; result: FolderListResult }
  "folder.create": { params: FolderCreateParams; result: FolderChangeResult }
  "folder.rename": { params: FolderRenameParams; result: FolderChangeResult }
  "folder.move": { params: FolderMoveParams; result: FolderChangeResult }
  "folder.delete": { params: FolderDeleteParams; result: LibraryChangeResult }
  "doc.join": { params: DocJoinParams; result: DocJoinResult }
  "doc.keep": { params: DocKeepParams; result: DocKeepResult }
  "doc.personKey": { params: Record<string, never>; result: DocPersonKeyResult }
  "doc.part": { params: DocPartParams; result: DocPartResult }
  "doc.change": { params: DocChangeParams; result: DocChangeResult }
  "doc.presence": { params: DocPresenceParams; result: EmptyResult }
  "doc.done": { params: DocDoneParams; result: DocDoneResult }
  "doc.leave": { params: DocLeaveParams; result: EmptyResult }
  "page.list": { params: PageListParams; result: PageListResult }
  "page.find": { params: PageFindParams; result: PageFindResult }
  "page.read": { params: PageReadParams; result: PageResult }
  "page.releases": { params: PageReleasesParams; result: PageReleasesResult }
  "page.saves": { params: PageSavesParams; result: PageSavesResult }
  "page.visits": { params: PageVisitsParams; result: PageVisitsResult }
  "page.publish": { params: PagePublishParams; result: PageChangeResult }
  "page.restore": { params: PageRestoreParams; result: PageChangeResult }
  "page.restoreSave": { params: PageRestoreSaveParams; result: PageRestoreSaveResult }
  "page.setAccess": { params: PageSetAccessParams; result: PageChangeResult }
  "page.setOptions": { params: PageSetOptionsParams; result: PageChangeResult }
  "page.setLive": { params: PageSetLiveParams; result: PageChangeResult }
  "page.setServerUnlock": { params: PageSetServerUnlockParams; result: PageChangeResult }
  "page.takeDown": { params: PageTakeDownParams; result: PageChangeResult }
  "page.delete": { params: PageDeleteParams; result: PageDeleteResult }
  "page.invite": { params: PageInviteParams; result: PagePersonResult }
  "page.setRole": { params: PageSetRoleParams; result: PagePersonResult }
  "page.removePerson": { params: PageRemovePersonParams; result: PageRemovePersonResult }
  "page.publishDraft": { params: PagePublishDraftParams; result: PageChangeResult }
  "page.closeDraft": { params: PageCloseDraftParams; result: PageChangeResult }
  "page.people": { params: PagePeopleParams; result: PagePeopleResult }
  "page.copy": { params: PageCopyParams; result: PageArtifactResult }
  "page.checkOut": { params: PageCheckOutParams; result: PageArtifactResult }
  "page.standing": { params: PageStandingParams; result: PageStandingResult }
  "copies.status": { params: Record<string, never>; result: CopiesStatus }
  "copies.set": { params: CopiesSetParams; result: CopiesChangeResult }
  "copies.setArtifact": { params: CopiesSetArtifactParams; result: CopiesChangeResult }
  "copies.computers": { params: CopiesComputersParams; result: CopiesComputersResult }
  "copies.list": { params: CopiesListParams; result: CopiesListResult }
  "copies.find": { params: CopiesFindParams; result: CopiesFindResult }
  "copies.read": { params: CopiesReadParams; result: CopiesReadResult }
  "accountKey.status": { params: Record<string, never>; result: AccountKeyStatus }
  "accountKey.create": { params: AccountKeyRequestParams; result: AccountKeyChangeResult }
  "accountKey.requestApproval": {
    params: AccountKeyRequestParams
    result: AccountKeyChangeResult
  }
  "accountKey.confirmRequest": {
    params: AccountKeyConfirmParams
    result: AccountKeyChangeResult
  }
  "accountKey.cancelRequest": {
    params: AccountKeyRequestParams
    result: AccountKeyChangeResult
  }
  "accountKey.approvals": {
    params: AccountKeyApprovalsParams
    result: AccountKeyApprovalsResult
  }
  "accountKey.approve": {
    params: AccountKeyApproveParams
    result: AccountKeyChangeResult
  }
  "accountKey.deny": { params: AccountKeyDenyParams; result: AccountKeyChangeResult }
  "accountKey.recover": {
    params: AccountKeyRecoverParams
    result: AccountKeyChangeResult
  }
  "accountKey.devices": {
    params: AccountKeyDevicesParams
    result: AccountKeyDevicesResult
  }
  "accountKey.removeDevice": {
    params: AccountKeyRemoveDeviceParams
    result: AccountKeyChangeResult
  }
  "accountKey.replaceCode": {
    params: AccountKeyReplaceCodeParams
    result: AccountKeyChangeResult
  }
  "accountKey.acceptReplaced": {
    params: AccountKeyAcceptReplacedParams
    result: AccountKeyChangeResult
  }
  "accountKey.setServerAccess": {
    params: AccountKeySetServerAccessParams
    result: AccountKeyChangeResult
  }
  "accountKey.unlocks": {
    params: AccountKeyUnlocksParams
    result: AccountKeyUnlocksResult
  }
  "nessaCloud.usage": { params: Record<string, never>; result: CloudUsage }
}

/** The codes any method may be refused with. */
export const sharedRefusals = [
  "invalid_request",
  "forbidden",
  "unauthorized",
  "response_too_large",
  "temporarily_unavailable",
  "method_unavailable",
  "revision_conflict",
  "request_reused",
] as const
export type SharedRefusal = (typeof sharedRefusals)[number]
