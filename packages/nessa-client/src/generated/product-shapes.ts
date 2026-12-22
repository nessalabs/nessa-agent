/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
/** The name of a schema definition in productShapeSources. */
export type ProductShapeName =
  | "AccountApproval"
  | "AccountApprovalId"
  | "AccountDevice"
  | "AccountDeviceKind"
  | "AccountKeyAcceptReplacedParams"
  | "AccountKeyApprovalsParams"
  | "AccountKeyApprovalsResult"
  | "AccountKeyApproveParams"
  | "AccountKeyChangeResult"
  | "AccountKeyConfirmParams"
  | "AccountKeyDenyParams"
  | "AccountKeyDevicesParams"
  | "AccountKeyDevicesResult"
  | "AccountKeyErrorCode"
  | "AccountKeyRecoverParams"
  | "AccountKeyRemoveDeviceParams"
  | "AccountKeyReplaceCodeParams"
  | "AccountKeyRequest"
  | "AccountKeyRequestParams"
  | "AccountKeySetServerAccessParams"
  | "AccountKeyState"
  | "AccountKeyStatus"
  | "AccountKeyUnlock"
  | "AccountKeyUnlocksParams"
  | "AccountKeyUnlocksResult"
  | "Agent37ErrorCode"
  | "Agent37SaveParams"
  | "Agent37Status"
  | "AgentAccount"
  | "AgentAccountAddParams"
  | "AgentAccountId"
  | "AgentAccountKind"
  | "AgentAccountListResult"
  | "AgentAccountRemoveParams"
  | "AgentAccountRenameParams"
  | "AgentAccountSetDefaultParams"
  | "AgentAccountSetKeyParams"
  | "AgentAccountSignIn"
  | "AgentAccountSignInCommandParams"
  | "AgentAccountSignInCommandResult"
  | "AgentAccountState"
  | "AgentAccountVariable"
  | "AgentCatalogStatus"
  | "AgentDescription"
  | "AgentExecutableInvalidDetails"
  | "AgentLaunch"
  | "AgentLaunchSource"
  | "AgentLaunchSourceChoice"
  | "AgentModelOption"
  | "AgentOption"
  | "AgentProfile"
  | "AgentRuntimeCommandErrorCode"
  | "AgentRuntimeGeneration"
  | "AgentRuntimeInvalidReason"
  | "AgentRuntimeNote"
  | "AgentRuntimeNoteKind"
  | "AgentRuntimeRateLimitedDetails"
  | "AgentRuntimeState"
  | "AgentRuntimeStatus"
  | "AgentStartedSource"
  | "AgentsApplyLaunchSourcesParams"
  | "AgentsApplyLaunchSourcesResult"
  | "AgentsDescribeResult"
  | "AgentsListResult"
  | "AgentsListed"
  | "AgentsNativeHooks"
  | "AgentsRecheckRuntimesParams"
  | "AgentsRecheckRuntimesResult"
  | "AgentsRuntimeStatusResult"
  | "AgentsSetEnabledParams"
  | "AgentsSetEnabledResult"
  | "AgentsSetExecutablePathParams"
  | "AgentsSetExecutablePathResult"
  | "AgentsSetLaunchSourceParams"
  | "AgentsSetLaunchSourceResult"
  | "AgentsSetNativeHooksParams"
  | "AgentsSetNativeHooksResult"
  | "AppCapability"
  | "AppCatalogueEntry"
  | "AppCatalogueTrust"
  | "AppCommand"
  | "AppDesktopRequest"
  | "AppDigest"
  | "AppPackage"
  | "AppPackageAsset"
  | "AppRecord"
  | "AppRecordConflict"
  | "AppRecordCursor"
  | "AppRecordDeleteParams"
  | "AppRecordDeleteResult"
  | "AppRecordErrorCode"
  | "AppRecordListParams"
  | "AppRecordListResult"
  | "AppRecordReadParams"
  | "AppRecordReadResult"
  | "AppRecordWriteParams"
  | "AppRecordWriteResult"
  | "AppReview"
  | "AppServer"
  | "AppServerRuntime"
  | "AppSetupView"
  | "AppSource"
  | "AppTransfer"
  | "AppTrust"
  | "AppView"
  | "AppViewOpens"
  | "AppViewPlace"
  | "ApprovalMode"
  | "ApprovalModeChange"
  | "ApprovalModeChoice"
  | "AppsApproveVersionParams"
  | "AppsApproveVersionResult"
  | "AppsBlockSourceParams"
  | "AppsBlockSourceResult"
  | "AppsCatalogueReadParams"
  | "AppsCatalogueResult"
  | "AppsErrorCode"
  | "AppsInstallParams"
  | "AppsInstallResult"
  | "AppsInstalledResult"
  | "AppsIssueCredentialParams"
  | "AppsIssueCredentialResult"
  | "AppsPackageResult"
  | "AppsPermissionsParams"
  | "AppsPermissionsResult"
  | "AppsReadParams"
  | "AppsReviewParams"
  | "AppsRevokeCredentialsParams"
  | "AppsRevokeCredentialsResult"
  | "AppsSetMountedParams"
  | "AppsSetMountedResult"
  | "AppsSetPermissionParams"
  | "AppsSetPermissionResult"
  | "AppsStarterParams"
  | "AppsStopParams"
  | "AppsStopResult"
  | "AppsTransferBeginParams"
  | "AppsTransferBeginResult"
  | "AppsTransferReadParams"
  | "AppsTransferReadResult"
  | "AppsTransferWriteParams"
  | "AppsTransferWriteResult"
  | "AppsTrustedResult"
  | "AppsUninstallParams"
  | "AppsUninstallResult"
  | "AppsUntrustParams"
  | "AppsUntrustResult"
  | "AppsUpdateParams"
  | "AppsUpdateResult"
  | "ArtifactActor"
  | "ArtifactActorKind"
  | "ArtifactAnchor"
  | "ArtifactChangeKind"
  | "ArtifactChanged"
  | "ArtifactChat"
  | "ArtifactChatsParams"
  | "ArtifactChatsResult"
  | "ArtifactComment"
  | "ArtifactCommentCursor"
  | "ArtifactCommentId"
  | "ArtifactCommentParams"
  | "ArtifactCommentReply"
  | "ArtifactCommentResult"
  | "ArtifactCommentsParams"
  | "ArtifactCommentsResult"
  | "ArtifactCopy"
  | "ArtifactCopyState"
  | "ArtifactCreateParams"
  | "ArtifactDeleteParams"
  | "ArtifactFolder"
  | "ArtifactFolderId"
  | "ArtifactGetParams"
  | "ArtifactGetResult"
  | "ArtifactId"
  | "ArtifactKind"
  | "ArtifactLibraryCursor"
  | "ArtifactLibraryParams"
  | "ArtifactLibraryResult"
  | "ArtifactLibraryRow"
  | "ArtifactLibrarySort"
  | "ArtifactLinkParams"
  | "ArtifactMoveParams"
  | "ArtifactOpenedParams"
  | "ArtifactOpenedResult"
  | "ArtifactPlace"
  | "ArtifactPlacement"
  | "ArtifactReach"
  | "ArtifactReadParams"
  | "ArtifactReadResult"
  | "ArtifactRenameParams"
  | "ArtifactRepliesParams"
  | "ArtifactRepliesResult"
  | "ArtifactReplyParams"
  | "ArtifactResolveParams"
  | "ArtifactReviseParams"
  | "ArtifactSaveParams"
  | "ArtifactSaveResult"
  | "ArtifactSource"
  | "ArtifactSourceKind"
  | "ArtifactSubscribeParams"
  | "ArtifactSubscribeResult"
  | "ArtifactUnsubscribeParams"
  | "ArtifactUpload"
  | "ArtifactVersion"
  | "ArtifactVersionsParams"
  | "ArtifactVersionsResult"
  | "ArtifactWriteResult"
  | "AttachmentBeginParams"
  | "AttachmentBeginResult"
  | "AttachmentWriteParams"
  | "AttachmentWriteResult"
  | "AuthorizeParameter"
  | "AwsChange"
  | "AwsChangeAction"
  | "AwsProfile"
  | "AwsProfileKind"
  | "AwsProfilesResult"
  | "AwsSetupBeginParams"
  | "AwsSetupCloseParams"
  | "AwsSetupErrorCode"
  | "AwsSetupForm"
  | "AwsSetupGatewayParams"
  | "AwsSetupGatewayResult"
  | "AwsSetupOffer"
  | "AwsSetupPlanParams"
  | "AwsSetupPressParams"
  | "AwsSetupReadResult"
  | "AwsSetupResult"
  | "AwsSetupStep"
  | "AwsSetupTrouble"
  | "AwsSetupView"
  | "BoatErrorCode"
  | "BoatRuntimeSelection"
  | "BoatSaveParams"
  | "BoatSignInState"
  | "BoatStatus"
  | "BrowserLoginCodeResult"
  | "BudgetChangeResult"
  | "BudgetErrorCode"
  | "BudgetLimitView"
  | "BudgetListResult"
  | "BudgetPeriod"
  | "BudgetRemoveParams"
  | "BudgetRevisionConflictDetails"
  | "BudgetScopeRef"
  | "BudgetSetParams"
  | "CatalogSnapshotId"
  | "CatalogueDescriptor"
  | "CatalogueEntryKey"
  | "CatalogueManifestRequest"
  | "CataloguePass"
  | "CatalogueReadErrorCode"
  | "ChangeFlow"
  | "ChangeGuide"
  | "ChangeOverview"
  | "ChangeSmaller"
  | "ChangeSmallerGroup"
  | "ChangeSmallerRest"
  | "ChangedFile"
  | "ChangedStatus"
  | "ChangesErrorCode"
  | "ChangesFileParams"
  | "ChangesFileResult"
  | "ChangesGuideReadParams"
  | "ChangesGuideReadResult"
  | "ChangesGuideSetParams"
  | "ChangesGuideSetResult"
  | "ChangesPath"
  | "ChangesReadPage"
  | "ChangesReadParams"
  | "ChangesReadResult"
  | "ChangesRepository"
  | "ChangesTotals"
  | "ChangesVersion"
  | "Channel"
  | "ChannelCreateParams"
  | "ChannelCreateResult"
  | "ChannelErrorCode"
  | "ChannelFolderPack"
  | "ChannelFolderPackParams"
  | "ChannelFolderPackResult"
  | "ChannelFolderReadParams"
  | "ChannelFolderReadResult"
  | "ChannelFolderSeedParams"
  | "ChannelFolderSeedResult"
  | "ChannelIcon"
  | "ChannelIconParams"
  | "ChannelIconResult"
  | "ChannelListParams"
  | "ChannelListResult"
  | "ChannelPlace"
  | "ChannelSetCoordinatorParams"
  | "ChannelSetCoordinatorResult"
  | "ChannelSetDefaultsParams"
  | "ChannelSetDefaultsResult"
  | "ChannelSetHomeParams"
  | "ChannelSetHomeResult"
  | "ChannelTwin"
  | "ChannelTwinOf"
  | "Cloud"
  | "CloudBoxCreateParams"
  | "CloudBoxCreateResult"
  | "CloudBoxDeleteResult"
  | "CloudBoxEnsureParams"
  | "CloudBoxErrorCode"
  | "CloudBoxIdParams"
  | "CloudBoxRenameParams"
  | "CloudBoxResult"
  | "CloudBoxState"
  | "CloudBoxSummary"
  | "CloudBoxWakeResult"
  | "CloudBoxesListResult"
  | "CloudChoice"
  | "CloudChooseParams"
  | "CloudDeviceId"
  | "CloudErrorCode"
  | "CloudPageId"
  | "CloudReleaseId"
  | "CloudUsage"
  | "CloudUsageAmount"
  | "CloudUsageErrorCode"
  | "CompactionReportingSupport"
  | "ConnectorAuthorizeResult"
  | "ConnectorChangeResult"
  | "ConnectorCreateParams"
  | "ConnectorErrorCode"
  | "ConnectorKind"
  | "ConnectorListParams"
  | "ConnectorListResult"
  | "ConnectorRefParams"
  | "ConnectorRevisionConflictDetails"
  | "ConnectorStatus"
  | "ConversationAgentExit"
  | "ConversationAgentFeatures"
  | "ConversationAgentPlan"
  | "ConversationAgentSource"
  | "ConversationAnswerOption"
  | "ConversationAnswerParams"
  | "ConversationAnswerQuestionParams"
  | "ConversationArchiveParams"
  | "ConversationArtifact"
  | "ConversationArtifactReference"
  | "ConversationAsked"
  | "ConversationAttachmentEvidenceFailure"
  | "ConversationBrowserAsk"
  | "ConversationBrowserStep"
  | "ConversationBrowserStepKind"
  | "ConversationBrowserTab"
  | "ConversationBrowserTool"
  | "ConversationBudgetExhausted"
  | "ConversationCancelParams"
  | "ConversationCapabilities"
  | "ConversationCapability"
  | "ConversationCarriedTurn"
  | "ConversationCatalogueHeadParams"
  | "ConversationCatalogueHeadResult"
  | "ConversationCatalogueManifestParams"
  | "ConversationCatalogueManifestResult"
  | "ConversationCatalogueResolveParams"
  | "ConversationCatalogueResolveResult"
  | "ConversationCloseParams"
  | "ConversationCommandOperation"
  | "ConversationCommandOutcome"
  | "ConversationCommandReceipt"
  | "ConversationCommandStage"
  | "ConversationCreateParams"
  | "ConversationCreateResult"
  | "ConversationDecisionsParams"
  | "ConversationDecisionsResult"
  | "ConversationDeleteParams"
  | "ConversationDisposition"
  | "ConversationEarlier"
  | "ConversationErrorCode"
  | "ConversationEvent"
  | "ConversationEventCursor"
  | "ConversationEventKind"
  | "ConversationEvents"
  | "ConversationExpectedSelection"
  | "ConversationForkParams"
  | "ConversationHandoff"
  | "ConversationHandoffAgent"
  | "ConversationLease"
  | "ConversationLifecycle"
  | "ConversationLifecyclePhase"
  | "ConversationListParams"
  | "ConversationListResult"
  | "ConversationListed"
  | "ConversationMcpTool"
  | "ConversationMessage"
  | "ConversationMessageApp"
  | "ConversationMessageDelivery"
  | "ConversationMessageParams"
  | "ConversationMessageReceipt"
  | "ConversationMessageRetiredReason"
  | "ConversationMessageState"
  | "ConversationMessageStatus"
  | "ConversationMessageStatusParams"
  | "ConversationMessageStatusResult"
  | "ConversationMutationResult"
  | "ConversationNote"
  | "ConversationNoteAuthor"
  | "ConversationNoteAuthorKind"
  | "ConversationNoticeKind"
  | "ConversationObserveCursor"
  | "ConversationObserveParams"
  | "ConversationObserveResult"
  | "ConversationPart"
  | "ConversationPartPosition"
  | "ConversationPauseAutoPickParams"
  | "ConversationPauseAutoPickResult"
  | "ConversationPeekResult"
  | "ConversationPending"
  | "ConversationPendingMode"
  | "ConversationPermission"
  | "ConversationPermissionAnswerErrorDetails"
  | "ConversationPermissionAsk"
  | "ConversationPermissionDeadline"
  | "ConversationPermissionOption"
  | "ConversationPermissionOptionEffect"
  | "ConversationPermissionOrigin"
  | "ConversationPermissionOriginKind"
  | "ConversationPermissionReviewParams"
  | "ConversationPermissionReviewResult"
  | "ConversationPermissionRulesParams"
  | "ConversationPermissionRulesResult"
  | "ConversationPermissionSelectionState"
  | "ConversationPlanProgress"
  | "ConversationPlanStep"
  | "ConversationPoint"
  | "ConversationPublishAsk"
  | "ConversationQuestion"
  | "ConversationQuestionChoice"
  | "ConversationQuestionEntry"
  | "ConversationQuestionReviewParams"
  | "ConversationQuestionReviewResult"
  | "ConversationReadAttachmentParams"
  | "ConversationReadEarlierParams"
  | "ConversationReadParams"
  | "ConversationReadTranscriptParams"
  | "ConversationReceipt"
  | "ConversationReceiptParams"
  | "ConversationReceiptResult"
  | "ConversationRecordsHeadParams"
  | "ConversationRecordsHeadResult"
  | "ConversationRecordsPageParams"
  | "ConversationRecordsPageResult"
  | "ConversationRemoveParams"
  | "ConversationRenameParams"
  | "ConversationReorderOutcome"
  | "ConversationReorderParams"
  | "ConversationReorderResult"
  | "ConversationResetSandboxParams"
  | "ConversationResetSandboxResult"
  | "ConversationReviewEntry"
  | "ConversationRevokePermissionRuleParams"
  | "ConversationRevokePermissionRuleResult"
  | "ConversationRuntime"
  | "ConversationSandbox"
  | "ConversationSearchTranscriptParams"
  | "ConversationSelectionErrorDetails"
  | "ConversationSelectionOutcome"
  | "ConversationSendParams"
  | "ConversationSetApprovalModeParams"
  | "ConversationSetApprovalModeResult"
  | "ConversationSetModelParams"
  | "ConversationSetModelResult"
  | "ConversationSetProfileParams"
  | "ConversationSetUsageLimitAutoContinueParams"
  | "ConversationSetUsageLimitAutoContinueResult"
  | "ConversationSetup"
  | "ConversationSetupStep"
  | "ConversationShare"
  | "ConversationShareParams"
  | "ConversationShareResult"
  | "ConversationSharesCursor"
  | "ConversationSharesParams"
  | "ConversationSharesResult"
  | "ConversationStartFreshParams"
  | "ConversationStartupFailure"
  | "ConversationStartupFailureCode"
  | "ConversationStopParams"
  | "ConversationSubscribeEventsParams"
  | "ConversationSubscribeListParams"
  | "ConversationSubscribeParams"
  | "ConversationSubscribeResult"
  | "ConversationSubscriptionEndReason"
  | "ConversationSubscriptionEnded"
  | "ConversationSubscriptionErrorCode"
  | "ConversationSubscriptionId"
  | "ConversationSummary"
  | "ConversationSwitchAgentParams"
  | "ConversationSwitchAgentResult"
  | "ConversationTool"
  | "ConversationToolChange"
  | "ConversationToolPolicy"
  | "ConversationToolPreset"
  | "ConversationToolStep"
  | "ConversationTurnFacts"
  | "ConversationUnreadable"
  | "ConversationUnshareParams"
  | "ConversationUnsubscribeParams"
  | "ConversationUsageLimit"
  | "ConversationView"
  | "ConversationViewCursor"
  | "ConversationViewed"
  | "ConversationWebhookCursorParams"
  | "ConversationWebhookCursorResult"
  | "ConversationWebhookResetParams"
  | "ConversationWebhookResetResult"
  | "ConversationWhoamiParams"
  | "CopiesChangeResult"
  | "CopiesComputersParams"
  | "CopiesComputersResult"
  | "CopiesErrorCode"
  | "CopiesFindParams"
  | "CopiesFindResult"
  | "CopiesListParams"
  | "CopiesListResult"
  | "CopiesReadParams"
  | "CopiesReadResult"
  | "CopiesSetArtifactParams"
  | "CopiesSetParams"
  | "CopiesState"
  | "CopiesStatus"
  | "CopyComputer"
  | "CopyRow"
  | "CostMicros"
  | "CredentialIssueParams"
  | "CredentialIssueWindowParams"
  | "CredentialListParams"
  | "CredentialListResult"
  | "CredentialRevokeParams"
  | "CredentialRevokeResult"
  | "DecisionAgentGuess"
  | "DecisionChangeNote"
  | "DecisionDayBucket"
  | "DecisionExplainParams"
  | "DecisionExplainResult"
  | "DecisionForgetNoteParams"
  | "DecisionForgetNoteResult"
  | "DecisionHelperAnswered"
  | "DecisionHelperChange"
  | "DecisionHelperFlags"
  | "DecisionHelperNote"
  | "DecisionHelperQueueParams"
  | "DecisionHelperQueueResult"
  | "DecisionHelperReturn"
  | "DecisionHelperSettingsParams"
  | "DecisionHelperSettingsState"
  | "DecisionLogParams"
  | "DecisionLogResult"
  | "DecisionLogRow"
  | "DecisionOverviewParams"
  | "DecisionOverviewResult"
  | "DecisionOverviewTotals"
  | "DecisionProjectSummary"
  | "DecisionRecentActor"
  | "DecisionRecentRow"
  | "DecisionRuleQuestion"
  | "DecisionSetHelperParams"
  | "DecisionSetHelperResult"
  | "DecisionShowAnywayParams"
  | "DecisionShowAnywayResult"
  | "DeviceDisk"
  | "DeviceMachine"
  | "DevicesListResult"
  | "DirectoryCapability"
  | "DirectoryErrorCode"
  | "DirectoryGrant"
  | "DirectoryGrantsParams"
  | "DirectoryGrantsResult"
  | "DirectoryOrganization"
  | "DirectoryPerson"
  | "DirectoryRevokeParams"
  | "DirectoryRevokeResult"
  | "DirectorySearchParams"
  | "DirectorySearchResult"
  | "DirectoryShareParams"
  | "DirectoryShareResult"
  | "DirectoryTeam"
  | "DirectoryTeamsParams"
  | "DirectoryTeamsResult"
  | "DocChangeParams"
  | "DocChangeResult"
  | "DocChanged"
  | "DocDoneParams"
  | "DocDoneResult"
  | "DocEndReason"
  | "DocEnded"
  | "DocErrorCode"
  | "DocJoinParams"
  | "DocJoinResult"
  | "DocLeaveParams"
  | "DocLiveId"
  | "DocPartParams"
  | "DocPartResult"
  | "DocPerson"
  | "DocPersonKind"
  | "DocPresence"
  | "DocPresenceParams"
  | "ElicitationForwardingSupport"
  | "EmptyResult"
  | "EnterpriseAdminErrorCode"
  | "EnterpriseAdminsSetParams"
  | "EnterpriseErrorCode"
  | "EnterpriseIdentitySource"
  | "EnterpriseInspectInviteResult"
  | "EnterpriseInviteIssuer"
  | "EnterpriseInviteParams"
  | "EnterpriseInviteResult"
  | "EnterpriseInvitesResult"
  | "EnterpriseJoinErrorCode"
  | "EnterpriseJoinResult"
  | "EnterpriseLeaveErrorCode"
  | "EnterpriseLeaveResult"
  | "EnterpriseMembershipSource"
  | "EnterpriseOpenInvite"
  | "EnterpriseOrganization"
  | "EnterprisePeopleOrg"
  | "EnterprisePeopleParams"
  | "EnterprisePeoplePerson"
  | "EnterprisePeopleResult"
  | "EnterprisePersonRenameParams"
  | "EnterprisePersonStandingParams"
  | "EnterprisePrepareAdminParams"
  | "EnterprisePrepareAdminPayload"
  | "EnterprisePrepareAdminResult"
  | "EnterpriseRemoveOrgParams"
  | "EnterpriseRevisionResult"
  | "EnterpriseRole"
  | "EnterpriseSetIdentityParams"
  | "EnterpriseSetPolicyParams"
  | "EnterpriseStatusResult"
  | "EnterpriseTokenParams"
  | "EnterpriseViewAge"
  | "EnterpriseWithdrawInviteParams"
  | "ExistingCredentialResult"
  | "FileLines"
  | "FileRef"
  | "FolderChangeResult"
  | "FolderCreateParams"
  | "FolderDeleteParams"
  | "FolderListParams"
  | "FolderListResult"
  | "FolderMoveParams"
  | "FolderPlacement"
  | "FolderRenameParams"
  | "GatewayEpoch"
  | "GithubAccount"
  | "GithubAddCommentParams"
  | "GithubAddCommentResult"
  | "GithubAppReadParams"
  | "GithubAppReadResult"
  | "GithubAppRegisterParams"
  | "GithubAppRegisterResult"
  | "GithubCode"
  | "GithubCommentsParams"
  | "GithubCommentsResult"
  | "GithubConnectEnd"
  | "GithubConnectState"
  | "GithubConnection"
  | "GithubErrorCode"
  | "GithubFeedCheckRun"
  | "GithubFeedComment"
  | "GithubFeedIssue"
  | "GithubFeedParams"
  | "GithubFeedPull"
  | "GithubFeedResult"
  | "GithubLiveEvents"
  | "GithubLiveEventsParams"
  | "GithubReactCommentParams"
  | "GithubReactCommentResult"
  | "GithubRepositoriesResult"
  | "GithubRepository"
  | "GithubUnreactCommentParams"
  | "GithubUnreactCommentResult"
  | "GrantFrameEntry"
  | "GrantStreamCursor"
  | "GrantsChanged"
  | "GrantsPageParams"
  | "GrantsSubscribeParams"
  | "GrantsSubscribeResult"
  | "GrantsUnsubscribeParams"
  | "GroupChangeResult"
  | "GroupCreateParams"
  | "GroupDeleteParams"
  | "GroupErrorCode"
  | "GroupListResult"
  | "GroupMemberParams"
  | "GroupMemberView"
  | "GroupMembersParams"
  | "GroupMembersResult"
  | "GroupMoveParams"
  | "GroupRenameParams"
  | "GroupRevisionConflictDetails"
  | "GroupView"
  | "GuestDialErrorCode"
  | "GuestDialParams"
  | "GuestDialResult"
  | "GuestErrorCode"
  | "GuestHangUpParams"
  | "GuestKeyResult"
  | "GuestRefreshParams"
  | "GuestRefreshResult"
  | "GuidePart"
  | "IdentityProviderDiscovery"
  | "ImageAttachment"
  | "IncomingElicitationSupport"
  | "InstalledApp"
  | "Issue"
  | "IssueActor"
  | "IssueAssignment"
  | "IssueCard"
  | "IssueChanged"
  | "IssueCommentParams"
  | "IssueCommentResult"
  | "IssueCounts"
  | "IssueCreateParams"
  | "IssueCreateResult"
  | "IssueCursor"
  | "IssueDecision"
  | "IssueEntry"
  | "IssueEntryAck"
  | "IssueErrorCode"
  | "IssueEvent"
  | "IssueExternal"
  | "IssueGithubChanged"
  | "IssueGithubCheck"
  | "IssueGithubIssue"
  | "IssueGithubPull"
  | "IssueGithubRefresh"
  | "IssueHandOffParams"
  | "IssueHandOffResult"
  | "IssueIntent"
  | "IssueLinkExternalParams"
  | "IssueLinkExternalResult"
  | "IssueListParams"
  | "IssueListResult"
  | "IssueOpenedValues"
  | "IssuePageCursor"
  | "IssuePageParams"
  | "IssuePageResult"
  | "IssuePriority"
  | "IssueProjectCount"
  | "IssueReadGithubParams"
  | "IssueReadGithubResult"
  | "IssueReadParams"
  | "IssueReadResult"
  | "IssueReadSourceParams"
  | "IssueReadTextParams"
  | "IssueReadTextResult"
  | "IssueSetHelperParams"
  | "IssueSetHelperResult"
  | "IssueSetSourceParams"
  | "IssueSetStatusParams"
  | "IssueSetStatusResult"
  | "IssueSlotCall"
  | "IssueSlotCallParams"
  | "IssueSlotCallResult"
  | "IssueSlotCloseParams"
  | "IssueSlotName"
  | "IssueSlotPage"
  | "IssueSlotParams"
  | "IssueSlotReactionTarget"
  | "IssueSlotResult"
  | "IssueSource"
  | "IssueSourceChanged"
  | "IssueSourceResult"
  | "IssueSourceView"
  | "IssueStartLead"
  | "IssueStatus"
  | "IssueSubscribeParams"
  | "IssueSubscribeResult"
  | "IssueSyncParams"
  | "IssueSyncResult"
  | "IssueSyncStatus"
  | "IssueUnsubscribeParams"
  | "IssueUpdateParams"
  | "IssueUpdateResult"
  | "IssuedCredentialResult"
  | "LibraryChangeResult"
  | "LibraryErrorCode"
  | "LinkedFile"
  | "ListCursor"
  | "McpAppReference"
  | "McpAuthorizationPhase"
  | "McpCallToolParams"
  | "McpCallToolResult"
  | "McpInspectedTool"
  | "McpInspectedUi"
  | "McpReadResourceParams"
  | "McpReadResourceResult"
  | "McpReleaseAppParams"
  | "McpRemoteErrorDetails"
  | "McpRemoteObservation"
  | "McpSendMessageParams"
  | "McpSendMessageResult"
  | "McpServerAuthorization"
  | "McpServerEnvEntry"
  | "McpServerInput"
  | "McpServerKind"
  | "McpServerListEntry"
  | "McpServerProblemCode"
  | "McpServersAuditUnavailableDetails"
  | "McpServersAuthorizationHeldDetails"
  | "McpServersAuthorizeParams"
  | "McpServersAuthorizeResult"
  | "McpServersConfigTooLargeDetails"
  | "McpServersErrorCode"
  | "McpServersInspectCut"
  | "McpServersInspectParams"
  | "McpServersInspectResult"
  | "McpServersInvalidDetails"
  | "McpServersListResult"
  | "McpServersRemoveParams"
  | "McpServersRevisionConflictDetails"
  | "McpServersRevokeParams"
  | "McpServersRevokeResult"
  | "McpServersSaveParams"
  | "McpServersStorageUnavailableDetails"
  | "McpServersWriteResult"
  | "McpUiCsp"
  | "McpUiPermissions"
  | "McpUpdateModelContextParams"
  | "MembershipRole"
  | "MembershipSource"
  | "MembershipState"
  | "ModelAccountChangeResult"
  | "ModelAccountClearKeyParams"
  | "ModelAccountErrorCode"
  | "ModelAccountParams"
  | "ModelAccountRevisionConflictDetails"
  | "ModelAccountSetKeyParams"
  | "ModelAccountView"
  | "ModelChange"
  | "ModelChangeEffect"
  | "ModelProviderName"
  | "ModelSwitchReportingSupport"
  | "ModelUsageListParams"
  | "ModelUsageListResult"
  | "ModelUsageOutcome"
  | "ModelUsageRow"
  | "ModelUsageTokens"
  | "NativeHookSuppressionSupport"
  | "NativeHooksAgent"
  | "NativeHooksChoice"
  | "NessaCloudAccount"
  | "NessaCloudDeadLetter"
  | "NessaCloudDeadLetterReason"
  | "NessaCloudDeadLettersResult"
  | "NessaCloudDirectoryState"
  | "NessaCloudDismissDeadLetterParams"
  | "NessaCloudErrorCode"
  | "NessaCloudHookCreateParams"
  | "NessaCloudHookCreateResult"
  | "NessaCloudHookProvider"
  | "NessaCloudHookRevokeParams"
  | "NessaCloudHookSummary"
  | "NessaCloudHooksErrorCode"
  | "NessaCloudHooksListResult"
  | "NessaCloudHooksQuotaResult"
  | "NessaCloudHooksStreamState"
  | "NessaCloudProvider"
  | "NessaCloudSignInCause"
  | "NessaCloudSignInParams"
  | "NessaCloudSignInState"
  | "NessaCloudStatus"
  | "NessaCloudTier"
  | "OfferSubject"
  | "OrgAttestGatewayParams"
  | "OrgAttestSessionParams"
  | "OrgDirectoryListing"
  | "OrgErrorCode"
  | "OrgGatewayProofParams"
  | "OrgGatewayProofResult"
  | "OrgKeysResult"
  | "OrgLinkErrorCode"
  | "OrgLinkParams"
  | "OrgLinkStatusResult"
  | "OrgLinkView"
  | "OrgPolicyErrorCode"
  | "OrgPolicyGetResult"
  | "OrgPolicySetParams"
  | "OrgPolicySetResult"
  | "OrgRule"
  | "OrgStatementResult"
  | "OrgUnlinkResult"
  | "OwnerAsk"
  | "OwnerAskAccess"
  | "OwnerAskAssumption"
  | "OwnerAskChoice"
  | "OwnerAskRuleRef"
  | "OwnerChoice"
  | "OwnerChoicesResult"
  | "OwnerDecision"
  | "OwnerDecisionOutcome"
  | "OwnerDecisionState"
  | "OwnerPeopleParams"
  | "OwnerPeopleResult"
  | "OwnerPerson"
  | "OwnerTransferParams"
  | "OwnerTransferResult"
  | "Page"
  | "PageAccess"
  | "PageAccessFixed"
  | "PageAnyoneRole"
  | "PageArtifactResult"
  | "PageChangeResult"
  | "PageChangedDetails"
  | "PageCheckOutParams"
  | "PageCloseDraftParams"
  | "PageCopyParams"
  | "PageDeleteParams"
  | "PageDeleteResult"
  | "PageDraft"
  | "PageErrorCode"
  | "PageFindParams"
  | "PageFindResult"
  | "PageFirst"
  | "PageInviteParams"
  | "PageInviteRole"
  | "PageKind"
  | "PageListParams"
  | "PageListResult"
  | "PageLive"
  | "PageLiveRelease"
  | "PageOptions"
  | "PagePeopleParams"
  | "PagePeopleResult"
  | "PagePerson"
  | "PagePersonId"
  | "PagePersonResult"
  | "PagePersonState"
  | "PagePublishDraftParams"
  | "PagePublishParams"
  | "PageReadParams"
  | "PageRelease"
  | "PageReleasesParams"
  | "PageReleasesResult"
  | "PageRemovePersonParams"
  | "PageRemovePersonResult"
  | "PageRestoreParams"
  | "PageRestoreSaveParams"
  | "PageRestoreSaveResult"
  | "PageResult"
  | "PageRole"
  | "PageSave"
  | "PageSaveId"
  | "PageSavesParams"
  | "PageSavesResult"
  | "PageSetAccessParams"
  | "PageSetLiveParams"
  | "PageSetOptionsParams"
  | "PageSetRoleParams"
  | "PageSetServerUnlockParams"
  | "PageStandingParams"
  | "PageStandingResult"
  | "PageState"
  | "PageSummary"
  | "PageTakeDownParams"
  | "PageVisitDay"
  | "PageVisitsParams"
  | "PageVisitsResult"
  | "PairingActivationStop"
  | "PairingApproveParams"
  | "PairingApproveResult"
  | "PairingCreateParams"
  | "PairingCreateResult"
  | "PairingEnrollee"
  | "PairingErrorCode"
  | "PairingInitiator"
  | "PairingInitiatorKind"
  | "PairingIntroduction"
  | "PairingInvitationParams"
  | "PairingLinkingApply"
  | "PairingOwnerPhase"
  | "PairingOwnerStatus"
  | "PairingPendingResult"
  | "PairingReceiver"
  | "PairingSetLinkingParams"
  | "PairingSetLinkingResult"
  | "PairingSetTunnelParams"
  | "PairingSetTunnelResult"
  | "PairingTerminal"
  | "PairingTerminalCause"
  | "PairingTunnelMode"
  | "PairingTunnelResult"
  | "PairingTunnelStatus"
  | "PairingWaiting"
  | "PeerEnrollParams"
  | "PeerErrorCode"
  | "PeerFollowParams"
  | "PeerFollowResult"
  | "PeerForgetParams"
  | "PeerGateway"
  | "PeerListResult"
  | "PeerPhase"
  | "PeerRelayParams"
  | "PeerSync"
  | "PeerSyncState"
  | "PermissionDeferralSupport"
  | "PermissionDenialSupport"
  | "PermissionReviewNotice"
  | "PermissionReviewWaiting"
  | "PermissionRule"
  | "PermissionRuleEffect"
  | "PersonChangeResult"
  | "PersonErrorCode"
  | "PersonInvite"
  | "PersonInviteParams"
  | "PersonInviteResult"
  | "PersonInvitesParams"
  | "PersonInvitesResult"
  | "PersonMembershipResult"
  | "PersonName"
  | "PersonRemoveParams"
  | "PersonRenameParams"
  | "PersonRenameResult"
  | "PersonRestoreParams"
  | "PersonSetRoleParams"
  | "PersonWithdrawInviteParams"
  | "PhoneAuthorizationStatus"
  | "PhoneAuthorizeParams"
  | "PhoneConsent"
  | "PhoneDiscovery"
  | "PhoneEndpointParams"
  | "PhoneOriginal"
  | "PhoneOwnerSource"
  | "PhoneStatusParams"
  | "PolicyCloseSessionSupport"
  | "PolicyEndTurnSupport"
  | "PreToolPolicySupport"
  | "PreviewOpenParams"
  | "PrincipalKind"
  | "ProductClientMetadata"
  | "ProductCredentialMetadata"
  | "ProductGrant"
  | "ProductMembership"
  | "ProductPrincipal"
  | "ProductResource"
  | "ProductSessionReady"
  | "ProductSurface"
  | "ProductSurfaceKind"
  | "ProfileChangeResult"
  | "ProfileConnectorParams"
  | "ProfileErrorCode"
  | "ProfileListParams"
  | "ProfileListResult"
  | "ProfileRemoveParams"
  | "ProfileRevisionConflictDetails"
  | "ProfileSaveParams"
  | "ProjectRuleHistoryEntry"
  | "ProjectRuleProposal"
  | "ProjectRuleRecord"
  | "ProjectRuleSource"
  | "ProjectRulesParams"
  | "ProjectRulesResult"
  | "ProviderBoard"
  | "ProviderBoardCard"
  | "ProviderCloseOutcome"
  | "ProviderCloseParams"
  | "ProviderCloseResult"
  | "ProviderIssueComment"
  | "ProviderIssueDiscussion"
  | "ProviderProbeParams"
  | "ProviderProbeResult"
  | "ProviderProjectBinding"
  | "ProviderReviewDiscussion"
  | "ProviderReviewFile"
  | "ProviderReviewLifecycle"
  | "ProviderReviewLine"
  | "ProviderReviewRevision"
  | "ProviderReviewSide"
  | "ProviderReviewSummary"
  | "RecordPageRequest"
  | "RecordReadErrorCode"
  | "RecordScope"
  | "RecordWireRecord"
  | "ReferenceKind"
  | "ReferenceOpenParams"
  | "ReferenceOpenResult"
  | "RemoteAddParams"
  | "RemoteCredentialResult"
  | "RemoteGateway"
  | "RemoteIdParams"
  | "RemoteListResult"
  | "ReplyStyleChoice"
  | "ReplyStyleEffective"
  | "ReplyStyleMode"
  | "ReplyStyleReadParams"
  | "ReplyStyleRole"
  | "ReplyStyleRoles"
  | "ReplyStyleSelection"
  | "ReplyStyleSetParams"
  | "ReplyStyles"
  | "RuleChangeAction"
  | "RuleChangeParams"
  | "RuleChangeResult"
  | "RuleChanged"
  | "Sequence"
  | "SequenceActor"
  | "SequenceStep"
  | "ServerActivityResult"
  | "ServerDrainResult"
  | "ServerReachResult"
  | "SessionAuthenticateParams"
  | "SessionChallenge"
  | "SessionChild"
  | "SessionCloseReason"
  | "SessionIdentity"
  | "SessionRefreshParams"
  | "SessionTermination"
  | "ShareAccessLevel"
  | "ShareCandidateTeam"
  | "ShareCandidatesParams"
  | "ShareCandidatesResult"
  | "ShareChangeResult"
  | "ShareChatsParams"
  | "ShareChatsResult"
  | "ShareErrorCode"
  | "ShareGrantParams"
  | "ShareListParams"
  | "ShareListResult"
  | "ShareOfferParams"
  | "ShareOfferResult"
  | "ShareOfferRevokeParams"
  | "ShareOfferView"
  | "ShareOffersParams"
  | "ShareOffersResult"
  | "ShareReceivedCursor"
  | "ShareReceivedParams"
  | "ShareReceivedResult"
  | "ShareRevokeParams"
  | "ShareSubjectRef"
  | "ShareView"
  | "SharedResourceRef"
  | "TabErrorCode"
  | "TabKind"
  | "TabOpenParams"
  | "TabOpenResult"
  | "TeamConnector"
  | "TerminalCloseParams"
  | "TerminalDetachParams"
  | "TerminalForgetSavedParams"
  | "TerminalHistoryParams"
  | "TerminalId"
  | "TerminalInputParams"
  | "TerminalListResult"
  | "TerminalListed"
  | "TerminalOpenParams"
  | "TerminalOpenResult"
  | "TerminalOutput"
  | "TerminalProgramStatus"
  | "TerminalRenameParams"
  | "TerminalResumeRule"
  | "TerminalResumeSettings"
  | "TerminalResumeState"
  | "TerminalSavedProgram"
  | "TerminalSummary"
  | "TerminalViewId"
  | "TerminalViewParams"
  | "TranscriptAttachment"
  | "TranscriptAttachmentRange"
  | "TranscriptPage"
  | "TranscriptTool"
  | "TranscriptTurn"
  | "UploadedFileAttachment"
  | "UsageRow"
  | "UsageSummaryParams"
  | "UsageSummaryResult"
  | "VaultErrorCode"
  | "VaultPassphraseChangeState"
  | "VaultPassphraseChangeStatus"
  | "VaultPassphraseParams"
  | "VaultRecoveryCode"
  | "VaultRecoveryCodeParams"
  | "VaultState"
  | "VaultStatus"
  | "VisitorStatementParams"
  | "VisitorStatementResult"
  | "VmLifetimeMode"
  | "VmLifetimeSeconds"
  | "VoiceCall"
  | "VoiceCallLeaseParams"
  | "VoiceCallLeaseResult"
  | "VoiceCallPlace"
  | "VoiceErrorCode"
  | "VoiceReadArguments"
  | "VoiceReadParams"
  | "VoiceReadResult"
  | "VoiceReadTool"
  | "VoiceSaveKeyParams"
  | "VoiceStartCallParams"
  | "VoiceStatus"
  | "VoiceToolName"
  | "VoiceTransport"
  | "WorkOwner"
  | "WorkspaceAction"
  | "WorkspaceActionKind"
  | "WorkspaceAnswerOutcome"
  | "WorkspaceAnswerParams"
  | "WorkspaceAnswerResult"
  | "WorkspaceAppView"
  | "WorkspaceArrangeAction"
  | "WorkspaceArrangeKind"
  | "WorkspaceArrangeParams"
  | "WorkspaceArrangement"
  | "WorkspaceClosePaneParams"
  | "WorkspaceColumn"
  | "WorkspaceCommand"
  | "WorkspaceCommandRefusal"
  | "WorkspaceControlResult"
  | "WorkspaceOpenPlace"
  | "WorkspacePane"
  | "WorkspacePaneItem"
  | "WorkspacePaneKind"
  | "WorkspacePanel"
  | "WorkspacePublishParams"
  | "WorkspacePublishResult"
  | "WorkspaceShowing"
  | "WorkspaceView"
  | "WorkspaceWidget"
  | "WorkspaceWindow"
/** A keyword the client's answer checker reads (protocol/product-shape.ts). */
export type ProductShapeKeyword =
  | "$ref"
  | "type"
  | "const"
  | "enum"
  | "properties"
  | "required"
  | "additionalProperties"
  | "items"
  | "minItems"
  | "maxItems"
  | "uniqueItems"
  | "minLength"
  | "maxLength"
  | "pattern"
  | "x-utf8MaxBytes"
  | "minimum"
  | "maximum"
  | "allOf"
  | "anyOf"
  | "oneOf"
  | "not"
  | "if"
  | "then"
  | "else"
/** The schema definitions each product method answers with, or null when no definition describes its answer. */
export const productMethodResults: Readonly<Record<string, readonly string[] | null>> = {
  "session.authenticate": ["ProductSessionReady"],
  "auth.session": ["ProductSessionReady"],
  "session.refresh": ["ProductSessionReady"],
  "server.health": null,
  "server.reach": ["ServerReachResult"],
  "providers.closeIssue": ["ProviderCloseResult"],
  "providers.probe": ["ProviderProbeResult"],
  "server.activity": ["ServerActivityResult"],
  "server.drain": ["ServerDrainResult"],
  "server.reopen": ["EmptyResult"],
  "credential.issue": ["IssuedCredentialResult", "ExistingCredentialResult"],
  "credential.issueWindow": ["IssuedCredentialResult"],
  "credential.list": ["CredentialListResult"],
  "credential.revoke": ["CredentialRevokeResult"],
  "group.list": ["GroupListResult"],
  "group.members": ["GroupMembersResult"],
  "group.create": ["GroupChangeResult"],
  "person.rename": ["PersonRenameResult"],
  "person.membership": ["PersonMembershipResult"],
  "person.invite": ["PersonInviteResult"],
  "person.invites": ["PersonInvitesResult"],
  "person.withdrawInvite": ["PersonChangeResult"],
  "person.remove": ["PersonChangeResult"],
  "person.restore": ["PersonChangeResult"],
  "person.setRole": ["PersonChangeResult"],
  "group.rename": ["GroupChangeResult"],
  "group.move": ["GroupChangeResult"],
  "group.delete": ["GroupChangeResult"],
  "group.addMember": ["GroupChangeResult"],
  "group.removeMember": ["GroupChangeResult"],
  "browser.loginCode": ["BrowserLoginCodeResult"],
  "conversation.create": ["ConversationCreateResult"],
  "conversation.read": ["ConversationView"],
  "conversation.recordsHead": ["ConversationRecordsHeadResult"],
  "conversation.recordsPage": ["ConversationRecordsPageResult"],
  "conversation.list": ["ConversationListResult"],
  "conversation.observe": ["ConversationObserveResult"],
  "conversation.send": ["ConversationReceipt"],
  "conversation.steer": ["ConversationReceipt"],
  "conversation.remove": ["ConversationMutationResult"],
  "conversation.stop": ["ConversationCommandReceipt"],
  "conversation.receipt": ["ConversationReceiptResult"],
  "conversation.message": ["ConversationMessageReceipt"],
  "conversation.messageStatus": ["ConversationMessageStatusResult"],
  "conversation.answer": ["ConversationMutationResult"],
  "conversation.permissionReview": ["ConversationPermissionReviewResult"],
  "conversation.questionReview": ["ConversationQuestionReviewResult"],
  "conversation.answerQuestion": ["ConversationMutationResult"],
  "conversation.cancel": ["ConversationMutationResult"],
  "conversation.close": ["ConversationMutationResult"],
  "conversation.archive": ["ConversationMutationResult"],
  "conversation.unarchive": ["ConversationMutationResult"],
  "conversation.rename": ["ConversationMutationResult"],
  "conversation.decisions": ["ConversationDecisionsResult"],
  "conversation.pauseAutoPick": ["ConversationPauseAutoPickResult"],
  "decision.explain": ["DecisionExplainResult"],
  "decision.log": ["DecisionLogResult"],
  "decision.overview": ["DecisionOverviewResult"],
  "decision.helperSettings": ["DecisionHelperSettingsState"],
  "decision.setHelper": ["DecisionSetHelperResult"],
  "decision.helperQueue": ["DecisionHelperQueueResult"],
  "decision.showAnyway": ["DecisionShowAnywayResult"],
  "decision.forgetNote": ["DecisionForgetNoteResult"],
  "project.rules": ["ProjectRulesResult"],
  "rule.change": ["RuleChangeResult"],
  "conversation.delete": ["ConversationMutationResult"],
  "conversation.reorder": ["ConversationReorderResult"],
  "artifact.read": ["ArtifactReadResult"],
  "artifact.get": ["ArtifactGetResult"],
  "artifact.versions": ["ArtifactVersionsResult"],
  "artifact.library": ["ArtifactLibraryResult"],
  "artifact.opened": ["ArtifactOpenedResult"],
  "artifact.revise": ["ArtifactWriteResult"],
  "artifact.save": ["ArtifactSaveResult"],
  "tab.open": ["TabOpenResult"],
  "record.list": ["AppRecordListResult"],
  "record.read": ["AppRecordReadResult"],
  "record.write": ["AppRecordWriteResult"],
  "record.delete": ["AppRecordDeleteResult"],
  "reference.open": ["ReferenceOpenResult"],
  "artifact.comments": ["ArtifactCommentsResult"],
  "artifact.replies": ["ArtifactRepliesResult"],
  "artifact.comment": ["ArtifactCommentResult"],
  "artifact.reply": ["ArtifactCommentResult"],
  "artifact.resolve": ["ArtifactCommentResult"],
  "attachment.begin": ["AttachmentBeginResult"],
  "attachment.write": ["AttachmentWriteResult"],
  "agentAccount.list": ["AgentAccountListResult"],
  "agentAccount.add": ["AgentAccount"],
  "agentAccount.rename": ["AgentAccount"],
  "agentAccount.setDefault": ["EmptyResult"],
  "agentAccount.setKey": ["AgentAccount"],
  "agentAccount.remove": ["AgentAccount"],
  "agentAccount.signInCommand": ["AgentAccountSignInCommandResult"],
  "agents.list": ["AgentsListResult"],
  "agents.describe": ["AgentsDescribeResult"],
  "agents.applyLaunchSources": ["AgentsApplyLaunchSourcesResult"],
  "agents.setLaunchSource": ["AgentsSetLaunchSourceResult"],
  "agents.setNativeHooks": ["AgentsSetNativeHooksResult"],
  "agents.subscribe": ["ConversationSubscribeResult"],
  "agents.unsubscribe": ["ConversationSubscribeResult"],
  "agents.runtimeStatus": ["AgentsRuntimeStatusResult"],
  "agents.recheckRuntimes": ["AgentsRecheckRuntimesResult"],
  "agents.setExecutablePath": ["AgentsSetExecutablePathResult"],
  "agents.setEnabled": ["AgentsSetEnabledResult"],
  "conversation.setApprovalMode": ["ConversationSetApprovalModeResult"],
  "conversation.setUsageLimitAutoContinue": [
    "ConversationSetUsageLimitAutoContinueResult",
  ],
  "conversation.catalogueHead": ["ConversationCatalogueHeadResult"],
  "conversation.catalogueManifest": ["ConversationCatalogueManifestResult"],
  "conversation.catalogueResolve": ["ConversationCatalogueResolveResult"],
  "mcp.callTool": ["McpCallToolResult"],
  "mcp.readResource": ["McpReadResourceResult"],
  "mcp.releaseApp": ["ConversationMutationResult"],
  "mcp.sendMessage": ["McpSendMessageResult"],
  "mcp.updateModelContext": ["ConversationMutationResult"],
  "mcpServers.list": ["McpServersListResult"],
  "mcpServers.save": ["McpServersWriteResult"],
  "mcpServers.remove": ["McpServersWriteResult"],
  "mcpServers.inspect": ["McpServersInspectResult"],
  "mcpServers.authorize": ["McpServersAuthorizeResult"],
  "mcpServers.revoke": ["McpServersRevokeResult"],
  "apps.trusted": ["AppsTrustedResult"],
  "apps.untrust": ["AppsUntrustResult"],
  "apps.starter": ["AppsPackageResult"],
  "apps.review": ["AppReview"],
  "apps.install": ["AppsInstallResult"],
  "apps.update": ["AppsUpdateResult"],
  "apps.installed": ["AppsInstalledResult"],
  "apps.read": ["AppsPackageResult"],
  "apps.catalogue": ["AppsCatalogueResult"],
  "apps.catalogueRead": ["AppsPackageResult"],
  "apps.uninstall": ["AppsUninstallResult"],
  "apps.approveVersion": ["AppsApproveVersionResult"],
  "apps.blockSource": ["AppsBlockSourceResult"],
  "apps.setMounted": ["AppsSetMountedResult"],
  "apps.permissions": ["AppsPermissionsResult"],
  "apps.setPermission": ["AppsSetPermissionResult"],
  "apps.issueCredential": ["AppsIssueCredentialResult"],
  "apps.revokeCredentials": ["AppsRevokeCredentialsResult"],
  "apps.stop": ["AppsStopResult"],
  "apps.transferBegin": ["AppsTransferBeginResult"],
  "apps.transferWrite": ["AppsTransferWriteResult"],
  "apps.transferRead": ["AppsTransferReadResult"],
  "phone.endpoint": ["PhoneDiscovery"],
  "phone.authorize": ["PhoneAuthorizationStatus"],
  "phone.status": ["PhoneAuthorizationStatus"],
  "pairing.create": ["PairingCreateResult"],
  "pairing.pending": ["PairingPendingResult"],
  "pairing.status": ["PairingOwnerStatus"],
  "pairing.approve": ["PairingApproveResult"],
  "pairing.deny": ["PairingOwnerStatus"],
  "pairing.cancel": ["PairingOwnerStatus"],
  "pairing.setLinking": ["PairingSetLinkingResult"],
  "pairing.setTunnel": ["PairingSetTunnelResult"],
  "pairing.tunnel": ["PairingTunnelResult"],
  "github.liveEvents": ["GithubConnection"],
  "github.status": ["GithubConnection"],
  "github.connect": ["GithubConnection"],
  "devices.list": ["DevicesListResult"],
  "github.cancel": ["GithubConnection"],
  "github.disconnect": ["GithubConnection"],
  "github.repositories": ["GithubRepositoriesResult"],
  "github.feed": ["GithubFeedResult"],
  "github.comments": ["GithubCommentsResult"],
  "github.addComment": ["GithubAddCommentResult"],
  "github.reactComment": ["GithubReactCommentResult"],
  "github.unreactComment": ["GithubUnreactCommentResult"],
  "peer.enroll": ["PeerGateway"],
  "peer.list": ["PeerListResult"],
  "peer.forget": ["PeerGateway"],
  "peer.relay": ["PeerGateway"],
  "peer.follow": ["PeerFollowResult"],
  "remote.list": ["RemoteListResult"],
  "remote.add": ["RemoteGateway"],
  "remote.remove": ["RemoteGateway"],
  "remote.credential": ["RemoteCredentialResult"],
  "grants.subscribe": ["GrantsSubscribeResult"],
  "grants.page": null,
  "grants.unsubscribe": ["ConversationSubscribeResult"],
  "conversation.subscribe": ["ConversationSubscribeResult"],
  "conversation.subscribeList": ["ConversationSubscribeResult"],
  "conversation.unsubscribe": ["ConversationSubscribeResult"],
  "conversation.share": ["ConversationShareResult"],
  "conversation.unshare": ["ConversationMutationResult"],
  "conversation.shares": ["ConversationSharesResult"],
  "directory.share": ["DirectoryShareResult"],
  "directory.revoke": ["DirectoryRevokeResult"],
  "directory.grants": ["DirectoryGrantsResult"],
  "conversation.permissionRules": ["ConversationPermissionRulesResult"],
  "conversation.revokePermissionRule": ["ConversationRevokePermissionRuleResult"],
  "workspace.publish": ["WorkspacePublishResult"],
  "workspace.answer": ["WorkspaceAnswerResult"],
  "workspace.arrange": ["WorkspaceControlResult"],
  "workspace.closePane": ["WorkspaceControlResult"],
  "channel.create": ["ChannelCreateResult"],
  "owner.transfer": ["OwnerTransferResult"],
  "owner.choices": ["OwnerChoicesResult"],
  "owner.people": ["OwnerPeopleResult"],
  "channel.list": ["ChannelListResult"],
  "channel.setCoordinator": ["ChannelSetCoordinatorResult"],
  "channel.setDefaults": ["ChannelSetDefaultsResult"],
  "channel.setHome": ["ChannelSetHomeResult"],
  "channel.folderPack": ["ChannelFolderPackResult"],
  "channel.folderRead": ["ChannelFolderReadResult"],
  "channel.icon": ["ChannelIconResult"],
  "channel.folderSeed": ["ChannelFolderSeedResult"],
  "replyStyle.read": ["ReplyStyles"],
  "replyStyle.set": ["ReplyStyles"],
  "conversation.subscribeEvents": ["ConversationSubscribeResult"],
  "conversation.readEarlier": ["ConversationEarlier"],
  "conversation.whoami": ["SessionIdentity"],
  "conversation.readTranscript": ["TranscriptPage"],
  "conversation.searchTranscript": ["TranscriptPage"],
  "conversation.readAttachment": ["TranscriptAttachmentRange"],
  "conversation.peek": ["ConversationPeekResult"],
  "conversation.setModel": ["ConversationSetModelResult"],
  "conversation.switchAgent": ["ConversationSwitchAgentResult"],
  "conversation.startFresh": ["ConversationMutationResult"],
  "conversation.fork": ["ConversationCreateResult"],
  "vault.status": ["VaultStatus"],
  "vault.setup": ["VaultStatus"],
  "vault.unlock": ["VaultStatus"],
  "vault.changePassphrase": ["VaultPassphraseChangeStatus"],
  "vault.makeRecoveryCode": ["VaultRecoveryCode"],
  "vault.confirmRecoveryCode": ["VaultStatus"],
  "vault.unlockWithRecoveryCode": ["VaultStatus"],
  "vault.lock": ["VaultStatus"],
  "boat.status": ["BoatStatus"],
  "boat.save": ["BoatStatus"],
  "boat.signIn": ["BoatStatus"],
  "boat.cancelSignIn": ["BoatStatus"],
  "boat.disconnect": ["BoatStatus"],
  "agent37.status": ["Agent37Status"],
  "agent37.save": ["Agent37Status"],
  "agent37.disconnect": ["Agent37Status"],
  "cloud.read": ["CloudChoice"],
  "cloud.choose": ["CloudChoice"],
  "preview.open": null,
  "cloud.aws.profiles": ["AwsProfilesResult"],
  "cloud.aws.begin": ["AwsSetupResult"],
  "cloud.aws.read": ["AwsSetupReadResult"],
  "cloud.aws.plan": ["AwsSetupResult"],
  "cloud.aws.back": ["AwsSetupResult"],
  "cloud.aws.approve": ["AwsSetupResult"],
  "cloud.aws.remove": ["AwsSetupResult"],
  "cloud.aws.again": ["AwsSetupResult"],
  "cloud.aws.close": null,
  "cloud.aws.gateway": ["AwsSetupGatewayResult"],
  "cloud.boxes.list": ["CloudBoxesListResult"],
  "cloud.boxes.create": ["CloudBoxCreateResult"],
  "cloud.boxes.ensure": ["CloudBoxCreateResult"],
  "cloud.boxes.wake": ["CloudBoxWakeResult"],
  "cloud.boxes.sleep": ["CloudBoxResult"],
  "cloud.boxes.rename": ["CloudBoxResult"],
  "cloud.boxes.delete": ["CloudBoxDeleteResult"],
  "conversation.webhook.cursor": ["ConversationWebhookCursorResult"],
  "conversation.webhook.reset": ["ConversationWebhookResetResult"],
  "conversation.resetSandbox": ["ConversationResetSandboxResult"],
  "voice.status": ["VoiceStatus"],
  "voice.saveKey": ["VoiceStatus"],
  "voice.forgetKey": ["VoiceStatus"],
  "voice.startCall": ["VoiceCall"],
  "voice.read": ["VoiceReadResult"],
  "voice.renewCall": ["VoiceCallLeaseResult"],
  "voice.endCall": ["EmptyResult"],
  "terminal.open": ["TerminalOpenResult"],
  "terminal.list": ["TerminalListResult"],
  "terminal.attach": ["EmptyResult"],
  "terminal.focus": ["EmptyResult"],
  "terminal.fit": ["EmptyResult"],
  "terminal.detach": ["EmptyResult"],
  "terminal.input": ["EmptyResult"],
  "terminal.history": ["EmptyResult"],
  "terminal.close": ["EmptyResult"],
  "terminal.rename": ["EmptyResult"],
  "terminal.resumeSettings": ["TerminalResumeState"],
  "terminal.setResumeSettings": ["TerminalResumeState"],
  "terminal.forgetSaved": ["TerminalResumeState"],
  "issue.create": ["IssueCreateResult"],
  "issue.list": ["IssueListResult"],
  "issue.read": ["IssueReadResult"],
  "issue.slot": ["IssueSlotResult"],
  "issue.slotCall": ["IssueSlotCallResult"],
  "issue.slotClose": ["EmptyResult"],
  "issue.readText": ["IssueReadTextResult"],
  "issue.update": ["IssueUpdateResult"],
  "issue.setStatus": ["IssueSetStatusResult"],
  "issue.handOff": ["IssueHandOffResult"],
  "issue.setHelper": ["IssueSetHelperResult"],
  "issue.comment": ["IssueCommentResult"],
  "issue.linkExternal": ["IssueLinkExternalResult"],
  "changes.read": ["ChangesReadResult"],
  "changes.file": ["ChangesFileResult"],
  "changes.guide.read": ["ChangesGuideReadResult"],
  "changes.guide.set": ["ChangesGuideSetResult"],
  "issue.readSource": ["IssueSourceResult"],
  "issue.setSource": ["IssueSourceResult"],
  "issue.sync": ["IssueSyncResult"],
  "issue.readGithub": ["IssueReadGithubResult"],
  "issue.subscribe": ["IssueSubscribeResult"],
  "issue.page": ["IssuePageResult"],
  "issue.unsubscribe": ["ConversationSubscribeResult"],
  "share.grant": ["ShareChangeResult"],
  "share.revoke": ["ShareChangeResult"],
  "share.list": ["ShareListResult"],
  "share.received": ["ShareReceivedResult"],
  "share.chats": ["ShareChatsResult"],
  "share.candidates": ["ShareCandidatesResult"],
  "org.keys": ["OrgKeysResult"],
  "org.attestGateway": ["OrgStatementResult"],
  "org.attestSession": ["OrgStatementResult"],
  "share.offer": ["ShareOfferResult"],
  "share.offerRevoke": ["EmptyResult"],
  "share.offers": ["ShareOffersResult"],
  "org.link": ["OrgLinkStatusResult"],
  "org.gatewayProof": ["OrgGatewayProofResult"],
  "org.unlink": ["OrgUnlinkResult"],
  "enterprise.status": ["EnterpriseStatusResult"],
  "enterprise.leave": ["EnterpriseLeaveResult"],
  "enterprise.inspectInvite": ["EnterpriseInspectInviteResult"],
  "enterprise.join": ["EnterpriseJoinResult"],
  "enterprise.repin": ["EnterpriseRevisionResult"],
  "enterprise.invites": ["EnterpriseInvitesResult"],
  "enterprise.prepareAdmin": ["EnterprisePrepareAdminResult"],
  "enterprise.invite": ["EnterpriseInviteResult"],
  "enterprise.withdrawInvite": ["EnterpriseRevisionResult"],
  "enterprise.removeOrg": ["EnterpriseRevisionResult"],
  "enterprise.setPolicy": ["EnterpriseRevisionResult"],
  "enterprise.setIdentity": ["EnterpriseRevisionResult"],
  "enterprise.admins.set": ["EnterpriseRevisionResult"],
  "enterprise.person.rename": ["EnterpriseRevisionResult"],
  "enterprise.person.suspend": ["EnterpriseRevisionResult"],
  "enterprise.person.remove": ["EnterpriseRevisionResult"],
  "enterprise.person.restore": ["EnterpriseRevisionResult"],
  "enterprise.people": ["EnterprisePeopleResult"],
  "org.policy.get": ["OrgPolicyGetResult"],
  "org.policy.set": ["OrgPolicySetResult"],
  "directory.search": ["DirectorySearchResult"],
  "directory.teams": ["DirectoryTeamsResult"],
  "org.linkStatus": ["OrgLinkStatusResult"],
  "guest.refresh": ["GuestRefreshResult"],
  "guest.key": ["GuestKeyResult"],
  "guest.dial": ["GuestDialResult"],
  "guest.hangUp": ["EmptyResult"],
  "visitor.statement": ["VisitorStatementResult"],
  "budget.list": ["BudgetListResult"],
  "budget.set": ["BudgetChangeResult"],
  "budget.remove": ["BudgetChangeResult"],
  "modelUsage.list": ["ModelUsageListResult"],
  "usage.summary": ["UsageSummaryResult"],
  "modelAccount.get": ["ModelAccountView"],
  "modelAccount.setKey": ["ModelAccountChangeResult"],
  "modelAccount.clearKey": ["ModelAccountChangeResult"],
  "profile.list": ["ProfileListResult"],
  "profile.save": ["ProfileChangeResult"],
  "profile.remove": ["ProfileChangeResult"],
  "profile.attachConnector": ["ProfileChangeResult"],
  "profile.detachConnector": ["ProfileChangeResult"],
  "connector.list": ["ConnectorListResult"],
  "connector.create": ["ConnectorChangeResult"],
  "connector.remove": ["ConnectorChangeResult"],
  "conversation.setProfile": ["ConversationMutationResult"],
  "connector.authorize": ["ConnectorAuthorizeResult"],
  "connector.revoke": ["ConnectorChangeResult"],
  "githubApp.read": ["GithubAppReadResult"],
  "githubApp.register": ["GithubAppRegisterResult"],
  "nessaCloud.status": ["NessaCloudStatus"],
  "nessaCloud.signIn": ["NessaCloudStatus"],
  "nessaCloud.cancelSignIn": ["NessaCloudStatus"],
  "nessaCloud.disconnect": ["NessaCloudStatus"],
  "nessaCloudHooks.list": ["NessaCloudHooksListResult"],
  "nessaCloudHooks.create": ["NessaCloudHookCreateResult"],
  "nessaCloudHooks.revoke": ["NessaCloudHooksListResult"],
  "nessaCloudHooks.quota": ["NessaCloudHooksQuotaResult"],
  "nessaCloudHooks.deadLetters": ["NessaCloudDeadLettersResult"],
  "nessaCloudHooks.dismissDeadLetter": ["NessaCloudDeadLettersResult"],
  "artifact.create": ["ArtifactPlacement"],
  "artifact.rename": ["ArtifactPlacement"],
  "artifact.move": ["ArtifactPlacement"],
  "artifact.delete": ["LibraryChangeResult"],
  "artifact.chats": ["ArtifactChatsResult"],
  "artifact.link": ["LibraryChangeResult"],
  "artifact.unlink": ["LibraryChangeResult"],
  "artifact.subscribe": ["ArtifactSubscribeResult"],
  "artifact.unsubscribe": ["EmptyResult"],
  "folder.list": ["FolderListResult"],
  "folder.create": ["FolderChangeResult"],
  "folder.rename": ["FolderChangeResult"],
  "folder.move": ["FolderChangeResult"],
  "folder.delete": ["LibraryChangeResult"],
  "doc.join": ["DocJoinResult"],
  "doc.part": ["DocPartResult"],
  "doc.change": ["DocChangeResult"],
  "doc.presence": ["EmptyResult"],
  "doc.done": ["DocDoneResult"],
  "doc.leave": ["EmptyResult"],
  "page.list": ["PageListResult"],
  "page.find": ["PageFindResult"],
  "page.read": ["PageResult"],
  "page.releases": ["PageReleasesResult"],
  "page.saves": ["PageSavesResult"],
  "page.visits": ["PageVisitsResult"],
  "page.publish": ["PageChangeResult"],
  "page.restore": ["PageChangeResult"],
  "page.restoreSave": ["PageRestoreSaveResult"],
  "page.setAccess": ["PageChangeResult"],
  "page.setOptions": ["PageChangeResult"],
  "page.setLive": ["PageChangeResult"],
  "page.setServerUnlock": ["PageChangeResult"],
  "page.takeDown": ["PageChangeResult"],
  "page.delete": ["PageDeleteResult"],
  "page.invite": ["PagePersonResult"],
  "page.setRole": ["PagePersonResult"],
  "page.removePerson": ["PageRemovePersonResult"],
  "page.publishDraft": ["PageChangeResult"],
  "page.closeDraft": ["PageChangeResult"],
  "page.people": ["PagePeopleResult"],
  "page.copy": ["PageArtifactResult"],
  "page.checkOut": ["PageArtifactResult"],
  "page.standing": ["PageStandingResult"],
  "copies.status": ["CopiesStatus"],
  "copies.set": ["CopiesChangeResult"],
  "copies.setArtifact": ["CopiesChangeResult"],
  "copies.computers": ["CopiesComputersResult"],
  "copies.list": ["CopiesListResult"],
  "copies.find": ["CopiesFindResult"],
  "copies.read": ["CopiesReadResult"],
  "accountKey.status": ["AccountKeyStatus"],
  "accountKey.create": ["AccountKeyChangeResult"],
  "accountKey.requestApproval": ["AccountKeyChangeResult"],
  "accountKey.confirmRequest": ["AccountKeyChangeResult"],
  "accountKey.cancelRequest": ["AccountKeyChangeResult"],
  "accountKey.approvals": ["AccountKeyApprovalsResult"],
  "accountKey.approve": ["AccountKeyChangeResult"],
  "accountKey.deny": ["AccountKeyChangeResult"],
  "accountKey.recover": ["AccountKeyChangeResult"],
  "accountKey.devices": ["AccountKeyDevicesResult"],
  "accountKey.removeDevice": ["AccountKeyChangeResult"],
  "accountKey.replaceCode": ["AccountKeyChangeResult"],
  "accountKey.acceptReplaced": ["AccountKeyChangeResult"],
  "accountKey.setServerAccess": ["AccountKeyChangeResult"],
  "accountKey.unlocks": ["AccountKeyUnlocksResult"],
  "nessaCloud.usage": ["CloudUsage"],
}
/** The schema definition each product event carries. */
export const productEventPayloads: Readonly<Record<string, readonly string[] | null>> = {
  "session.challenge": ["SessionChallenge"],
  "session.terminated": ["SessionTermination"],
  "conversation.view": ["ConversationViewed"],
  "conversation.listed": ["ConversationListed"],
  "agents.listed": ["AgentsListed"],
  "conversation.subscriptionEnded": ["ConversationSubscriptionEnded"],
  "grants.changed": ["GrantsChanged"],
  "grants.subscriptionEnded": ["ConversationSubscriptionEnded"],
  "issue.changed": ["IssueChanged"],
  "issue.sourceChanged": ["IssueSourceChanged"],
  "issue.counts": ["IssueCounts"],
  "issue.githubChanged": ["IssueGithubChanged"],
  "issue.subscriptionEnded": ["ConversationSubscriptionEnded"],
  "permission.reviewWaiting": ["PermissionReviewWaiting"],
  "pairing.waiting": ["PairingWaiting"],
  "workspace.command": ["WorkspaceCommand"],
  "conversation.events": ["ConversationEvents"],
  "artifact.changed": ["ArtifactChanged"],
  "terminal.output": ["TerminalOutput"],
  "terminal.listed": ["TerminalListed"],
  "rule.changed": ["RuleChanged"],
  "doc.changed": ["DocChanged"],
  "doc.presence": ["DocPresence"],
  "doc.ended": ["DocEnded"],
}
/** Every schema definition as its JSON text, annotations left out; references name a definition. Parsed on first use (protocol/product-shape.ts). */
export const productShapeSources: Readonly<Record<ProductShapeName, string>> = {
  AccountApproval:
    '{"type":["object"],"additionalProperties":false,"properties":{"approvalId":{"$ref":"AccountApprovalId"},"deviceName":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"kind":{"$ref":"AccountDeviceKind"},"number":{"type":["string"],"minLength":6,"maxLength":6,"pattern":"^[0-9]{6}$"},"askedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"expiresAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["approvalId","deviceName","kind","number","askedAt","expiresAt"]}',
  AccountApprovalId:
    '{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"}',
  AccountDevice:
    '{"type":["object"],"additionalProperties":false,"properties":{"deviceId":{"$ref":"CloudDeviceId"},"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"kind":{"$ref":"AccountDeviceKind"},"thisDevice":{"type":["boolean"]},"addedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["deviceId","name","kind","thisDevice"]}',
  AccountDeviceKind: '{"type":["string"],"enum":["computer","server","phone"]}',
  AccountKeyAcceptReplacedParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"version":{"type":["integer"],"minimum":1,"maximum":4294967295}},"required":["requestId","version"]}',
  AccountKeyApprovalsParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"cursor":{"$ref":"ListCursor"}},"required":[]}',
  AccountKeyApprovalsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"approvals":{"type":["array"],"maxItems":50,"items":{"$ref":"AccountApproval"}},"next":{"$ref":"ListCursor"}},"required":["approvals"]}',
  AccountKeyApproveParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"approvalId":{"$ref":"AccountApprovalId"},"number":{"type":["string"],"minLength":6,"maxLength":6,"pattern":"^[0-9]{6}$"}},"required":["requestId","approvalId","number"]}',
  AccountKeyChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"status":{"$ref":"AccountKeyStatus"}},"required":["requestId","status"]}',
  AccountKeyConfirmParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"approvalId":{"$ref":"AccountApprovalId"},"number":{"type":["string"],"minLength":6,"maxLength":6,"pattern":"^[0-9]{6}$"}},"required":["requestId","approvalId","number"]}',
  AccountKeyDenyParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"approvalId":{"$ref":"AccountApprovalId"}},"required":["requestId","approvalId"]}',
  AccountKeyDevicesParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"cursor":{"$ref":"ListCursor"}},"required":[]}',
  AccountKeyDevicesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"devices":{"type":["array"],"maxItems":50,"items":{"$ref":"AccountDevice"}},"next":{"$ref":"ListCursor"}},"required":["devices"]}',
  AccountKeyErrorCode:
    '{"type":["string"],"enum":["not_available_yet","invalid_request","vault_locked","nessa_cloud_not_configured","nessa_cloud_not_connected","nessa_cloud_upstream_unavailable","account_key_exists","account_key_missing","account_key_replaced","approval_not_found","approval_number_wrong","recovery_code_missing","recovery_code_needed","recovery_code_wrong","device_not_found","last_device","not_confirmed","request_conflict","account_key_storage_unavailable","account_key_audit_unavailable"]}',
  AccountKeyRecoverParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"recoveryCode":{"type":["string"],"minLength":16,"maxLength":64,"pattern":"^[A-Za-z0-9 -]+$"}},"required":["requestId","recoveryCode"]}',
  AccountKeyRemoveDeviceParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"deviceId":{"$ref":"CloudDeviceId"},"code":{"type":["string"],"minLength":16,"maxLength":64,"pattern":"^[A-Za-z0-9 -]+$"}},"required":["requestId","deviceId"]}',
  AccountKeyReplaceCodeParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"code":{"type":["string"],"minLength":16,"maxLength":64,"pattern":"^[A-Za-z0-9 -]+$"}},"required":["requestId"]}',
  AccountKeyRequest:
    '{"type":["object"],"additionalProperties":false,"properties":{"approvalId":{"$ref":"AccountApprovalId"},"number":{"type":["string"],"minLength":6,"maxLength":6,"pattern":"^[0-9]{6}$"},"confirmed":{"type":["boolean"]},"expiresAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["approvalId","confirmed","expiresAt"]}',
  AccountKeyRequestParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["requestId"]}',
  AccountKeySetServerAccessParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"on":{"type":["boolean"]},"confirmed":{"type":["boolean"]}},"required":["requestId","on","confirmed"]}',
  AccountKeyState:
    '{"type":["string"],"enum":["none","missing","waiting","ready","changing","replaced"]}',
  AccountKeyStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"AccountKeyState"},"serverAccess":{"type":["boolean"]},"request":{"$ref":"AccountKeyRequest"},"version":{"type":["integer"],"minimum":1,"maximum":4294967295},"newCodeWaiting":{"type":["boolean"]}},"required":["state","serverAccess"]}',
  AccountKeyUnlock:
    '{"type":["object"],"additionalProperties":false,"properties":{"at":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"what":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"task":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"allowed":{"type":["boolean"]}},"required":["at","what","task","allowed"]}',
  AccountKeyUnlocksParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"cursor":{"$ref":"ListCursor"}},"required":[]}',
  AccountKeyUnlocksResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"unlocks":{"type":["array"],"maxItems":50,"items":{"$ref":"AccountKeyUnlock"}},"next":{"$ref":"ListCursor"}},"required":["unlocks"]}',
  Agent37ErrorCode:
    '{"type":["string"],"enum":["vault_locked","agent37_not_configured","invalid_request","agent37_storage_unavailable","agent37_resource_missing","agent37_unreachable","agent37_unavailable","agent37_provisioning_uncertain","agent37_cleanup_uncertain"]}',
  Agent37SaveParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"type":["string"],"minLength":1,"maxLength":512}},"required":["key"]}',
  Agent37Status:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["locked","disconnected","connected"]},"template":{"type":["string"]}},"required":["state"]}',
  AgentAccount:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"$ref":"AgentAccountId"},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"label":{"type":["string"],"minLength":1,"maxLength":40,"x-utf8MaxBytes":160},"kind":{"$ref":"AgentAccountKind"},"state":{"$ref":"AgentAccountState"},"signIn":{"$ref":"AgentAccountSignIn"},"loginExpiresAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"isDefault":{"type":["boolean"]},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"keySet":{"type":["boolean"]}},"required":["id","agent","label","kind","state","signIn","isDefault","revision","keySet"]}',
  AgentAccountAddParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"label":{"type":["string"],"minLength":1,"maxLength":40,"x-utf8MaxBytes":160},"kind":{"$ref":"AgentAccountKind"}},"required":["requestId","agent","label","kind"]}',
  AgentAccountId:
    '{"type":["string"],"pattern":"^(default|acct_[a-z2-7]{10})$","minLength":7,"maxLength":15,"x-utf8MaxBytes":15}',
  AgentAccountKind: '{"type":["string"],"enum":["default","folder","apiKey"]}',
  AgentAccountListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"accounts":{"type":["array"],"items":{"$ref":"AgentAccount"},"maxItems":256}},"required":["accounts"]}',
  AgentAccountRemoveParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"$ref":"AgentAccountId"},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"expectedRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["id","agent","expectedRevision"]}',
  AgentAccountRenameParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"$ref":"AgentAccountId"},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"label":{"type":["string"],"minLength":1,"maxLength":40,"x-utf8MaxBytes":160},"expectedRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["id","agent","label","expectedRevision"]}',
  AgentAccountSetDefaultParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"$ref":"AgentAccountId"},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32}},"required":["id","agent"]}',
  AgentAccountSetKeyParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"id":{"$ref":"AgentAccountId"},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"key":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"expectedRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["requestId","id","agent","key","expectedRevision"]}',
  AgentAccountSignIn: '{"type":["string"],"enum":["signedIn","signedOut","unknown"]}',
  AgentAccountSignInCommandParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"$ref":"AgentAccountId"},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32}},"required":["id","agent"]}',
  AgentAccountSignInCommandResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"program":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"args":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"maxItems":16},"environment":{"type":["array"],"items":{"$ref":"AgentAccountVariable"},"maxItems":8}},"required":["program","args","environment"]}',
  AgentAccountState: '{"type":["string"],"enum":["active","removing"]}',
  AgentAccountVariable:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"value":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096}},"required":["name","value"]}',
  AgentCatalogStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"source":{"type":["string"],"enum":["baseline","remote"]},"overrideState":{"type":["string"],"enum":["none","applied","invalid"]},"overrideProblem":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512}},"required":["revision","source","overrideState"]}',
  AgentDescription:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"kind":{"type":["string"],"enum":["compiled","standard-acp"]},"displayName":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"needsSignIn":{"type":["boolean"]},"accountKinds":{"type":["array"],"items":{"$ref":"AgentAccountKind"},"minItems":1,"maxItems":3,"uniqueItems":true},"credential":{"type":["string"],"enum":["native","kept"]},"nativeHooks":{"type":["boolean"]},"hasMock":{"type":["boolean"]},"ownSignIn":{"type":["boolean"]},"terminalSignIn":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"usageLimits":{"type":["boolean"]},"offeredAtSetup":{"type":["boolean"]},"catalogProvider":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"modelMaker":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"runsTeamProfiles":{"type":["boolean"]},"mark":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"figure":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"signInArt":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"keyHint":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"terminalApps":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"maxItems":8,"uniqueItems":true},"bundledEntry":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"bundledModel":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"folderVariable":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"composerDefaultModel":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"enabled":{"type":["boolean"]},"launch":{"$ref":"AgentLaunch"}},"required":["name","kind","enabled","displayName","needsSignIn","accountKinds","credential","nativeHooks","hasMock","ownSignIn","terminalSignIn","usageLimits","offeredAtSetup","catalogProvider","modelMaker","runsTeamProfiles","mark","signInArt","terminalApps"]}',
  AgentExecutableInvalidDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"reason":{"$ref":"AgentRuntimeInvalidReason"}},"required":["reason"]}',
  AgentLaunch:
    '{"type":["object"],"additionalProperties":false,"properties":{"program":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"arguments":{"type":["array"],"maxItems":8,"items":{"type":["string"],"maxLength":128,"x-utf8MaxBytes":128}},"launchDigest":{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"}},"required":["program","arguments","launchDigest"]}',
  AgentLaunchSource: '{"type":["string"],"enum":["default","mock"]}',
  AgentLaunchSourceChoice:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"source":{"$ref":"AgentLaunchSource"}},"required":["agent","source"]}',
  AgentModelOption:
    '{"type":["object"],"additionalProperties":false,"properties":{"modelId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"displayName":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"maxContextWindowTokens":{"type":["integer"],"minimum":1,"maximum":4294967295},"reasoning":{"type":["boolean"]},"imageInput":{"type":["boolean"]},"approvalModes":{"type":["array"],"items":{"$ref":"ApprovalModeChoice"},"maxItems":3},"effortLevels":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"maxItems":16},"fastMode":{"type":["boolean"]}},"required":["modelId","displayName","maxContextWindowTokens","reasoning","imageInput","approvalModes","effortLevels","fastMode"]}',
  AgentOption:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"defaultModel":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"models":{"type":["array"],"items":{"$ref":"AgentModelOption"},"maxItems":256},"launchSource":{"$ref":"AgentStartedSource"}},"required":["agent","defaultModel","models","launchSource"]}',
  AgentProfile:
    '{"type":["object"],"additionalProperties":false,"properties":{"profileId":{"type":["string"],"pattern":"^pf_[a-z2-7]{10}$","minLength":13,"maxLength":13},"ownerId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":80},"agent":{"type":["string"],"enum":["claude","codex"]},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"approvalMode":{"$ref":"ApprovalMode"},"connectorIds":{"type":["array"],"maxItems":32,"uniqueItems":true,"items":{"type":["string"],"pattern":"^cn_[a-z2-7]{10}$","minLength":13,"maxLength":13}},"boundConversations":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["profileId","ownerId","name","agent","model","approvalMode","connectorIds","boundConversations"]}',
  AgentRuntimeCommandErrorCode:
    '{"type":["string"],"enum":["request_reused","agent_executable_invalid","rate_limited","agent_runtime_managed","agent_runtime_storage_failed","agent_runtime_audit_failed","conversations_not_configured","temporarily_unavailable","not_a_catalog_agent","launch_changed"]}',
  AgentRuntimeGeneration:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["agent","generation"]}',
  AgentRuntimeInvalidReason:
    '{"type":["string"],"enum":["pinned_missing","not_regular_file","not_executable","unsafe_folder","temporary_folder","unsupported_shim","version_unreadable"]}',
  AgentRuntimeNote:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"AgentRuntimeNoteKind"},"names":{"type":["array"],"minItems":1,"maxItems":8,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}}},"required":["kind","names"]}',
  AgentRuntimeNoteKind:
    '{"type":["string"],"enum":["anthropic_model_in_settings","provider_credentials_in_shell"]}',
  AgentRuntimeRateLimitedDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"retryAfterMs":{"type":["integer"],"minimum":1,"maximum":60000}},"required":["retryAfterMs"]}',
  AgentRuntimeState:
    '{"type":["string"],"enum":["resolving","ready","missing","unresolved","outdated","blocked","shadowed","invalid","managed"]}',
  AgentRuntimeStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"state":{"$ref":"AgentRuntimeState"},"provisional":{"type":["boolean"]},"pinned":{"type":["boolean"]},"path":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"version":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"required":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"newerPath":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"invalidReason":{"$ref":"AgentRuntimeInvalidReason"},"installCommand":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"updateCommand":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"notes":{"type":["array"],"maxItems":4,"items":{"$ref":"AgentRuntimeNote"}},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["agent","state","provisional","pinned","generation"]}',
  AgentStartedSource: '{"type":["string"],"enum":["default","mock","mockMissing"]}',
  AgentsApplyLaunchSourcesParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["requestId"]}',
  AgentsApplyLaunchSourcesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"restarting":{"type":["boolean"]}},"required":["restarting"]}',
  AgentsDescribeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"agents":{"type":["array"],"items":{"$ref":"AgentDescription"},"maxItems":64},"snapshotId":{"$ref":"CatalogSnapshotId"},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["agents","snapshotId","gatewayEpoch"]}',
  AgentsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"agents":{"type":["array"],"items":{"$ref":"AgentOption"},"maxItems":64},"defaultAgent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"nativeHooks":{"$ref":"AgentsNativeHooks"},"launchSources":{"type":["array"],"items":{"$ref":"AgentLaunchSourceChoice"},"maxItems":64},"runtimes":{"type":["array"],"items":{"$ref":"AgentRuntimeStatus"},"maxItems":64},"catalog":{"$ref":"AgentCatalogStatus"},"snapshotId":{"$ref":"CatalogSnapshotId"},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["agents","defaultAgent","nativeHooks","launchSources","runtimes","catalog","snapshotId","gatewayEpoch"]}',
  AgentsListed:
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"catalog":{"$ref":"AgentsListResult"}},"required":["subscriptionId","catalog"]}',
  AgentsNativeHooks:
    '{"type":["object"],"additionalProperties":false,"properties":{"claude":{"$ref":"NativeHooksChoice"},"codex":{"$ref":"NativeHooksChoice"}},"required":["claude","codex"]}',
  AgentsRecheckRuntimesParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["requestId"]}',
  AgentsRecheckRuntimesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"generations":{"type":["array"],"items":{"$ref":"AgentRuntimeGeneration"},"maxItems":64},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["generations","gatewayEpoch"]}',
  AgentsRuntimeStatusResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"agents":{"type":["array"],"items":{"$ref":"AgentRuntimeStatus"},"maxItems":64},"snapshotId":{"$ref":"CatalogSnapshotId"},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["agents","snapshotId","gatewayEpoch"]}',
  AgentsSetEnabledParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"enabled":{"type":["boolean"]},"launchDigest":{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["agent","enabled","requestId"]}',
  AgentsSetEnabledResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"enabled":{"type":["boolean"]},"snapshotId":{"$ref":"CatalogSnapshotId"},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["agent","enabled","snapshotId","gatewayEpoch"]}',
  AgentsSetExecutablePathParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"path":{"type":["string","null"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096,"pattern":"^/[^\\\\u0000-\\\\u001f\\\\u007f-\\\\u009f]*$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["agent","path","requestId"]}',
  AgentsSetExecutablePathResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"status":{"$ref":"AgentRuntimeStatus"},"snapshotId":{"$ref":"CatalogSnapshotId"},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["status","snapshotId","gatewayEpoch"]}',
  AgentsSetLaunchSourceParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"source":{"$ref":"AgentLaunchSource"}},"required":["requestId","agent","source"]}',
  AgentsSetLaunchSourceResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"applied":{"type":["boolean"]}},"required":["applied"]}',
  AgentsSetNativeHooksParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"agent":{"$ref":"NativeHooksAgent"},"enabled":{"type":["boolean"]}},"required":["requestId","agent","enabled"]}',
  AgentsSetNativeHooksResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"agent":{"$ref":"NativeHooksAgent"},"enabled":{"type":["boolean"]}},"required":["requestId","agent","enabled"]}',
  AppCapability:
    '{"type":["string"],"enum":["list","read","create","subscribe","stop","send","issues","allIssues","artifacts","tabs","readOthers","allChats","github","records"]}',
  AppCatalogueEntry:
    '{"type":["object"],"additionalProperties":false,"properties":{"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"packageVersion":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"digest":{"$ref":"AppDigest"},"description":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"trust":{"$ref":"AppCatalogueTrust"},"requestedCapabilities":{"type":["array"],"items":{"$ref":"AppCapability"},"maxItems":14,"uniqueItems":true},"desktop":{"type":["array"],"items":{"$ref":"AppDesktopRequest"},"maxItems":3,"uniqueItems":true},"replaces":{"$ref":"AppDigest"}},"required":["appId","name","packageVersion","digest","trust","requestedCapabilities","desktop"]}',
  AppCatalogueTrust: '{"type":["string"],"enum":["nessa","team"]}',
  AppCommand:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"title":{"type":["string"],"minLength":1,"maxLength":40},"on":{"type":["array"],"items":{"$ref":"ReferenceKind"},"minItems":1,"maxItems":1,"uniqueItems":true},"view":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32,"pattern":"^[a-z0-9][a-z0-9_-]*$"}},"required":["id","title","on","view"]}',
  AppDesktopRequest: '{"type":["string"],"enum":["localCode","notifications","tray"]}',
  AppDigest: '{"type":["string"],"pattern":"^[0-9a-f]{64}$"}',
  AppPackage:
    '{"type":["object"],"additionalProperties":false,"properties":{"manifest":{"type":["string"],"maxLength":2796204,"pattern":"^[A-Za-z0-9+/]*={0,2}$"},"assets":{"type":["array"],"maxItems":8,"items":{"$ref":"AppPackageAsset"}}},"required":["manifest","assets"]}',
  AppPackageAsset:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"bytes":{"type":["string"],"maxLength":2796204,"pattern":"^[A-Za-z0-9+/]*={0,2}$"}},"required":["path","bytes"]}',
  AppRecord:
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"type":["string"],"minLength":1,"maxLength":256,"pattern":"^[A-Za-z0-9._-]+(/[A-Za-z0-9._-]+)*$"},"json":{"type":["string"],"minLength":1,"maxLength":24576,"x-utf8MaxBytes":24576},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["key","json","revision"]}',
  AppRecordConflict:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["revision"]}',
  AppRecordCursor:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"deletions":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["revision","deletions"]}',
  AppRecordDeleteParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"type":["string"],"minLength":1,"maxLength":256,"pattern":"^[A-Za-z0-9._-]+(/[A-Za-z0-9._-]+)*$"},"ifRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["key"]}',
  AppRecordDeleteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"deleted":{"type":["boolean"]}},"required":["deleted"]}',
  AppRecordErrorCode:
    '{"type":["string"],"enum":["app_record_conflict","app_records_full"]}',
  AppRecordListParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"prefix":{"type":["string"],"maxLength":257,"pattern":"^([A-Za-z0-9._-]+/)*$"},"after":{"$ref":"AppRecordCursor"}},"required":[]}',
  AppRecordListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"records":{"type":["array"],"maxItems":100,"items":{"$ref":"AppRecord"}},"cursor":{"$ref":"AppRecordCursor"},"more":{"type":["boolean"]},"restarted":{"type":["boolean"]}},"required":["records","cursor","more","restarted"]}',
  AppRecordReadParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"type":["string"],"minLength":1,"maxLength":256,"pattern":"^[A-Za-z0-9._-]+(/[A-Za-z0-9._-]+)*$"}},"required":["key"]}',
  AppRecordReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"record":{"$ref":"AppRecord"}},"required":[]}',
  AppRecordWriteParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"type":["string"],"minLength":1,"maxLength":256,"pattern":"^[A-Za-z0-9._-]+(/[A-Za-z0-9._-]+)*$"},"json":{"type":["string"],"minLength":1,"maxLength":24576,"x-utf8MaxBytes":24576},"ifRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["key","json"]}',
  AppRecordWriteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["revision"]}',
  AppReview:
    '{"type":["object"],"additionalProperties":false,"properties":{"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"packageVersion":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"entrypoint":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"assetCount":{"type":["integer"],"minimum":1,"maximum":8},"digest":{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"},"requestedCapabilities":{"type":["array"],"items":{"$ref":"AppCapability"},"maxItems":14,"uniqueItems":true},"server":{"$ref":"AppServer"},"desktop":{"type":["array"],"items":{"$ref":"AppDesktopRequest"},"maxItems":3,"uniqueItems":true},"trust":{"$ref":"AppTrust"},"source":{"$ref":"AppSource"},"views":{"type":["array"],"items":{"$ref":"AppView"},"maxItems":4}},"required":["appId","packageVersion","entrypoint","assetCount","digest","requestedCapabilities","desktop","views","trust"]}',
  AppServer:
    '{"type":["object"],"additionalProperties":false,"properties":{"entry":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"runtime":{"$ref":"AppServerRuntime"}},"required":["entry","runtime"]}',
  AppServerRuntime: '{"type":["string"],"enum":["node","bun"]}',
  AppSetupView:
    '{"type":["object"],"additionalProperties":false,"properties":{"step":{"type":["string"],"enum":["row","project","live"]},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"trust":{"$ref":"AppTrust"}},"required":["step","trust"]}',
  AppSource:
    '{"type":["string"],"minLength":3,"maxLength":253,"x-utf8MaxBytes":253,"pattern":"^([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\\\\.)+[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?$"}',
  AppTransfer:
    '{"type":["object"],"additionalProperties":false,"properties":{"transferId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"size":{"type":["integer"],"minimum":1,"maximum":3145728},"digest":{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"}},"required":["transferId","size","digest"]}',
  AppTrust: '{"type":["string"],"enum":["nessa","team","local","blocked"]}',
  AppView:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"title":{"type":["string"],"minLength":1,"maxLength":40},"places":{"type":["array"],"items":{"$ref":"AppViewPlace"},"minItems":1,"maxItems":2,"uniqueItems":true},"opens":{"$ref":"AppViewOpens"}},"required":["id","places","opens"]}',
  AppViewOpens: '{"type":["string"],"enum":["here","beside"]}',
  AppViewPlace: '{"type":["string"],"enum":["sidebar","pane"]}',
  ApprovalMode: '{"type":["string"],"enum":["ask","auto","full"]}',
  ApprovalModeChange:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"requestedMode":{"$ref":"ApprovalMode"},"status":{"type":["string"],"enum":["changing","recovery_required"]}},"required":["requestId","requestedMode","status"]}',
  ApprovalModeChoice:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"$ref":"ApprovalMode"},"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"description":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512}},"required":["id","name","description"]}',
  AppsApproveVersionParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"digest":{"$ref":"AppDigest"},"approved":{"type":["boolean"]},"package":{"$ref":"AppPackage"},"transfer":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["requestId","appId","digest","approved"]}',
  AppsApproveVersionResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"changed":{"type":["boolean"]}},"required":["requestId","changed"]}',
  AppsBlockSourceParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"source":{"$ref":"AppSource"},"blocked":{"type":["boolean"]}},"required":["requestId","source","blocked"]}',
  AppsBlockSourceResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"ended":{"type":["array"],"maxItems":256,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"}}},"required":["requestId","ended"]}',
  AppsCatalogueReadParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"digest":{"$ref":"AppDigest"}},"required":["appId","digest"]}',
  AppsCatalogueResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"entries":{"type":["array"],"maxItems":264,"items":{"$ref":"AppCatalogueEntry"}}},"required":["entries"]}',
  AppsErrorCode:
    '{"type":["string"],"enum":["apps_not_configured","app_package_invalid","app_package_too_large","app_review_stale","app_already_installed","apps_limit_reached","app_not_installed","apps_storage_unavailable","apps_audit_unavailable","app_requests_nothing","app_credential_conflict","app_credentials_unavailable","app_conversations_unavailable","app_transfer_not_found","app_transfer_mismatch","app_transfer_capacity","app_blocked","app_team_rules_full","app_source_missing","app_request_conflict","app_permission_not_requested"]}',
  AppsInstallParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"package":{"$ref":"AppPackage"},"transfer":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"reviewedDigest":{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"},"turnedOff":{"type":["array"],"maxItems":14,"uniqueItems":true,"items":{"$ref":"AppCapability"}},"mountedSidebar":{"type":["boolean"]}},"required":["requestId","reviewedDigest"]}',
  AppsInstallResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"app":{"$ref":"InstalledApp"}},"required":["requestId","app"]}',
  AppsInstalledResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"apps":{"type":["array"],"maxItems":256,"items":{"$ref":"InstalledApp"}}},"required":["apps"]}',
  AppsIssueCredentialParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"digest":{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"}},"required":["requestId","appId"]}',
  AppsIssueCredentialResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"credentialId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"credential":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"expiresAt":{"type":["integer"],"minimum":0},"capabilities":{"type":["array"],"items":{"$ref":"AppCapability"},"minItems":1,"maxItems":14,"uniqueItems":true}},"required":["requestId","appId","credentialId","credential","expiresAt","capabilities"]}',
  AppsPackageResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"package":{"$ref":"AppPackage"},"transfer":{"$ref":"AppTransfer"},"review":{"$ref":"AppReview"}},"required":["review"]}',
  AppsPermissionsParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"}},"required":["appId"]}',
  AppsPermissionsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requested":{"type":["array"],"maxItems":14,"uniqueItems":true,"items":{"$ref":"AppCapability"}},"turnedOff":{"type":["array"],"maxItems":14,"uniqueItems":true,"items":{"$ref":"AppCapability"}}},"required":["requested","turnedOff"]}',
  AppsReadParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"}},"required":["appId"]}',
  AppsReviewParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"package":{"$ref":"AppPackage"},"transfer":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":[]}',
  AppsRevokeCredentialsParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"}},"required":["requestId","appId"]}',
  AppsRevokeCredentialsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"revoked":{"type":["integer"],"minimum":0}},"required":["requestId","appId","revoked"]}',
  AppsSetMountedParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"sidebar":{"type":["boolean"]}},"required":["requestId","appId","sidebar"]}',
  AppsSetMountedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"app":{"$ref":"InstalledApp"}},"required":["requestId","app"]}',
  AppsSetPermissionParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"permission":{"$ref":"AppCapability"},"on":{"type":["boolean"]}},"required":["requestId","appId","permission","on"]}',
  AppsSetPermissionResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"turnedOff":{"type":["array"],"maxItems":14,"items":{"$ref":"AppCapability"}}},"required":["requestId","turnedOff"]}',
  AppsStarterParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"packageVersion":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"server":{"$ref":"AppServerRuntime"},"page":{"type":["string"],"minLength":4,"maxLength":2796204,"pattern":"^[A-Za-z0-9+/]*={0,2}$"},"pageTransfer":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["appId","packageVersion"]}',
  AppsStopParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"}},"required":["requestId","appId"]}',
  AppsStopResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"stopped":{"type":["integer"],"minimum":0}},"required":["requestId","appId","stopped"]}',
  AppsTransferBeginParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"size":{"type":["integer"],"minimum":1,"maximum":3145728},"digest":{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"}},"required":["size","digest"]}',
  AppsTransferBeginResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"transferId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["transferId"]}',
  AppsTransferReadParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"transferId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"offset":{"type":["integer"],"minimum":0,"maximum":3145728},"maxBytes":{"type":["integer"],"minimum":1,"maximum":32768}},"required":["transferId","offset","maxBytes"]}',
  AppsTransferReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0,"maximum":3145728},"data":{"type":["string"],"maxLength":43692,"pattern":"^[A-Za-z0-9+/]*={0,2}$"}},"required":["offset","data"]}',
  AppsTransferWriteParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"transferId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"offset":{"type":["integer"],"minimum":0,"maximum":3145728},"data":{"type":["string"],"maxLength":43692,"pattern":"^[A-Za-z0-9+/]*={0,2}$"},"last":{"type":["boolean"]}},"required":["transferId","offset","data","last"]}',
  AppsTransferWriteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"received":{"type":["integer"],"minimum":0,"maximum":3145728},"complete":{"type":["boolean"]}},"required":["received","complete"]}',
  AppsTrustedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"servers":{"type":["array"],"maxItems":256,"items":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}},"required":["servers"]}',
  AppsUninstallParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"}},"required":["requestId","appId"]}',
  AppsUninstallResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"}},"required":["requestId","appId"]}',
  AppsUntrustParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"server":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["requestId","server"]}',
  AppsUntrustResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]}},"required":["requestId","applied"]}',
  AppsUpdateParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"package":{"$ref":"AppPackage"},"transfer":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"reviewedDigest":{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"},"turnedOff":{"type":["array"],"maxItems":14,"uniqueItems":true,"items":{"$ref":"AppCapability"}}},"required":["requestId"]}',
  AppsUpdateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"review":{"$ref":"AppReview"},"app":{"$ref":"InstalledApp"},"turnedOff":{"type":["array"],"maxItems":14,"uniqueItems":true,"items":{"$ref":"AppCapability"}},"added":{"type":["array"],"maxItems":14,"uniqueItems":true,"items":{"$ref":"AppCapability"}}},"required":["requestId","review"]}',
  ArtifactActor:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ArtifactActorKind"},"person":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"surface":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"personName":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":256},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["kind","person","surface"]}',
  ArtifactActorKind: '{"type":["string"],"enum":["person","agent"]}',
  ArtifactAnchor:
    '{"type":["object"],"additionalProperties":false,"properties":{"quote":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048,"pattern":"^[^\\\\u0000]+$"},"prefix":{"type":["string"],"maxLength":32,"pattern":"^[^\\\\u0000]*$"},"suffix":{"type":["string"],"maxLength":32,"pattern":"^[^\\\\u0000]*$"}},"required":["quote","prefix","suffix"]}',
  ArtifactChangeKind: '{"type":["string"],"enum":["version","comments","unpublished"]}',
  ArtifactChanged:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"artifactId":{"$ref":"ArtifactId"},"kind":{"$ref":"ArtifactChangeKind"},"version":{"$ref":"ArtifactVersion"},"change":{"type":["integer"],"minimum":1}},"required":["conversationId","artifactId","kind","change"]}',
  ArtifactChat:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"made":{"type":["boolean"]},"linkedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["conversationId","made","linkedAt"]}',
  ArtifactChatsParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"cursor":{"$ref":"ListCursor"}},"required":["artifactId"]}',
  ArtifactChatsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"chats":{"type":["array"],"maxItems":50,"items":{"$ref":"ArtifactChat"}},"next":{"$ref":"ListCursor"}},"required":["artifactId","chats"]}',
  ArtifactComment:
    '{"type":["object"],"additionalProperties":false,"properties":{"commentId":{"$ref":"ArtifactCommentId"},"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"anchor":{"$ref":"ArtifactAnchor"},"outdated":{"type":["boolean"]},"author":{"$ref":"ArtifactActor"},"text":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096,"pattern":"^[^\\\\u0000]*[^\\\\s\\\\u0000][^\\\\u0000]*$"},"createdAt":{"type":["integer"],"minimum":0},"replies":{"type":["array"],"maxItems":50,"items":{"$ref":"ArtifactCommentReply"}},"replyCount":{"type":["integer"],"minimum":0,"maximum":50},"earlier":{"$ref":"ArtifactCommentCursor"},"resolved":{"type":["boolean"]}},"required":["commentId","artifactId","version","outdated","author","text","createdAt","replies","replyCount","resolved"]}',
  ArtifactCommentCursor:
    '{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^[0-9]{1,20}$"}',
  ArtifactCommentId:
    '{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"}',
  ArtifactCommentParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"anchor":{"$ref":"ArtifactAnchor"},"text":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096,"pattern":"^[^\\\\u0000]*[^\\\\s\\\\u0000][^\\\\u0000]*$"}},"required":["requestId","artifactId","version","text"]}',
  ArtifactCommentReply:
    '{"type":["object"],"additionalProperties":false,"properties":{"replyId":{"$ref":"ArtifactCommentId"},"author":{"$ref":"ArtifactActor"},"text":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096,"pattern":"^[^\\\\u0000]*[^\\\\s\\\\u0000][^\\\\u0000]*$"},"createdAt":{"type":["integer"],"minimum":0}},"required":["replyId","author","text","createdAt"]}',
  ArtifactCommentResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"comment":{"$ref":"ArtifactComment"},"change":{"type":["integer"],"minimum":1}},"required":["requestId","comment","change"]}',
  ArtifactCommentsParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"artifactId":{"$ref":"ArtifactId"},"cursor":{"$ref":"ArtifactCommentCursor"}},"required":["artifactId"]}',
  ArtifactCommentsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"comments":{"type":["array"],"maxItems":32,"items":{"$ref":"ArtifactComment"}},"next":{"$ref":"ArtifactCommentCursor"},"change":{"type":["integer"],"minimum":1}},"required":["artifactId","comments","change"]}',
  ArtifactCopy:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"state":{"$ref":"ArtifactCopyState"}},"required":["artifactId","state"]}',
  ArtifactCopyState:
    '{"type":["string"],"enum":["off","only_here","waiting","copied","failed","not_copyable"]}',
  ArtifactCreateParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f/]+$"},"place":{"$ref":"ArtifactPlace"}},"required":["requestId","name","place"]}',
  ArtifactDeleteParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"artifactId":{"$ref":"ArtifactId"}},"required":["requestId","artifactId"]}',
  ArtifactFolder:
    '{"type":["object"],"additionalProperties":false,"properties":{"folderId":{"$ref":"ArtifactFolderId"},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f/]+$"},"place":{"$ref":"ArtifactPlace"},"channelId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"reach":{"$ref":"ArtifactReach"},"change":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["folderId","name","place","reach","change"]}',
  ArtifactFolderId:
    '{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"}',
  ArtifactGetParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"artifactId":{"$ref":"ArtifactId"}},"required":["artifactId"]}',
  ArtifactGetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifact":{"$ref":"ConversationArtifact"},"change":{"type":["integer"],"minimum":1}},"required":["artifact","change"]}',
  ArtifactId:
    '{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"}',
  ArtifactKind:
    '{"type":["string"],"enum":["document","page","dashboard","text","word","spreadsheet","slides","pdf","image","video","audio","code","data","archive","other"]}',
  ArtifactLibraryCursor:
    '{"type":["object"],"additionalProperties":false,"properties":{"incarnation":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"seq":{"type":["integer"],"minimum":1},"at":{"type":["integer"],"minimum":0}},"required":["incarnation","seq"]}',
  ArtifactLibraryParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"sort":{"$ref":"ArtifactLibrarySort"},"cursor":{"$ref":"ArtifactLibraryCursor"},"limit":{"type":["integer"],"minimum":1,"maximum":200},"channelId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"folderId":{"$ref":"ArtifactFolderId"},"reach":{"$ref":"ArtifactReach"},"kind":{"$ref":"ArtifactKind"},"app":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"query":{"type":["string"],"minLength":1,"maxLength":128}},"required":["sort"]}',
  ArtifactLibraryResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"rows":{"type":["array"],"maxItems":200,"items":{"$ref":"ArtifactLibraryRow"}},"next":{"$ref":"ArtifactLibraryCursor"},"whole":{"type":["boolean"]},"kinds":{"type":["array"],"maxItems":15,"uniqueItems":true,"items":{"$ref":"ArtifactKind"}},"apps":{"type":["array"],"maxItems":64,"uniqueItems":true,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"}}},"required":["rows","whole"]}',
  ArtifactLibraryRow:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"artifactId":{"$ref":"ArtifactId"},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"mimeType":{"type":["string"],"minLength":3,"maxLength":127,"x-utf8MaxBytes":127},"kind":{"$ref":"ArtifactKind"},"size":{"type":["integer"],"minimum":1,"maximum":67108864},"version":{"$ref":"ArtifactVersion"},"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"recordedAt":{"type":["integer"],"minimum":0},"publisher":{"$ref":"ArtifactActorKind"},"app":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"reach":{"$ref":"ArtifactReach"},"channelId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"place":{"$ref":"ArtifactPlace"},"change":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"chatTitle":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"openedAt":{"type":["integer"],"minimum":0},"recentAt":{"type":["integer"],"minimum":0}},"required":["artifactId","name","mimeType","kind","size","version","digest","recordedAt","publisher","reach","change"]}',
  ArtifactLibrarySort: '{"type":["string"],"enum":["newest","recent"]}',
  ArtifactLinkParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"artifactId":{"$ref":"ArtifactId"},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["requestId","artifactId","conversationId"]}',
  ArtifactMoveParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"artifactId":{"$ref":"ArtifactId"},"place":{"$ref":"ArtifactPlace"}},"required":["requestId","artifactId","place"]}',
  ArtifactOpenedParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"artifactId":{"$ref":"ArtifactId"}},"required":["artifactId"]}',
  ArtifactOpenedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"marked":{"type":["boolean"]}},"required":["marked"]}',
  ArtifactPlace:
    '{"type":["object"],"additionalProperties":false,"properties":{"folderId":{"$ref":"ArtifactFolderId"},"channelId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"}},"required":[]}',
  ArtifactPlacement:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"artifactId":{"$ref":"ArtifactId"},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f/]+$"},"place":{"$ref":"ArtifactPlace"},"change":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["requestId","artifactId","name","place","change"]}',
  ArtifactReach: '{"type":["string"],"enum":["own","group","share"]}',
  ArtifactReadParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"artifactId":{"$ref":"ArtifactId"},"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mimeType":{"type":["string"],"minLength":3,"maxLength":127,"pattern":"^[a-z0-9][a-z0-9!#$&^_.+-]*/[a-z0-9][a-z0-9!#$&^_.+-]*$"},"size":{"type":["integer"],"minimum":1,"maximum":67108864},"offset":{"type":["integer"],"minimum":0,"maximum":67108863},"maxBytes":{"type":["integer"],"minimum":1,"maximum":32768}},"required":["digest","mimeType","size","offset","maxBytes"]}',
  ArtifactReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0},"data":{"type":["string"],"maxLength":43692}},"required":["offset","data"]}',
  ArtifactRenameParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"artifactId":{"$ref":"ArtifactId"},"expectedName":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f/]+$"},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f/]+$"}},"required":["requestId","artifactId","expectedName","name"]}',
  ArtifactRepliesParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"artifactId":{"$ref":"ArtifactId"},"commentId":{"$ref":"ArtifactCommentId"},"before":{"$ref":"ArtifactCommentCursor"}},"required":["artifactId","commentId","before"]}',
  ArtifactRepliesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"commentId":{"$ref":"ArtifactCommentId"},"replies":{"type":["array"],"maxItems":50,"items":{"$ref":"ArtifactCommentReply"}},"earlier":{"$ref":"ArtifactCommentCursor"},"change":{"type":["integer"],"minimum":1}},"required":["artifactId","commentId","replies","change"]}',
  ArtifactReplyParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"artifactId":{"$ref":"ArtifactId"},"commentId":{"$ref":"ArtifactCommentId"},"text":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096,"pattern":"^[^\\\\u0000]*[^\\\\s\\\\u0000][^\\\\u0000]*$"}},"required":["requestId","artifactId","commentId","text"]}',
  ArtifactResolveParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"artifactId":{"$ref":"ArtifactId"},"commentId":{"$ref":"ArtifactCommentId"},"resolved":{"type":["boolean"]}},"required":["requestId","artifactId","commentId","resolved"]}',
  ArtifactReviseParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"artifactId":{"$ref":"ArtifactId"},"baseVersion":{"$ref":"ArtifactVersion"},"upload":{"$ref":"ArtifactUpload"},"replace":{"type":["boolean"]}},"required":["conversationId","requestId","artifactId","baseVersion","upload","replace"]}',
  ArtifactSaveParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"mediaType":{"type":["string"],"enum":["text/markdown","text/plain"]},"content":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192}},"required":["projectId","requestId","name","mediaType","content"]}',
  ArtifactSaveResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"}},"required":["requestId","conversationId","artifactId","version"]}',
  ArtifactSource:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ArtifactSourceKind"},"lease":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"app":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"required":["kind"]}',
  ArtifactSourceKind: '{"type":["string"],"enum":["lease","person","app"]}',
  ArtifactSubscribeParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"}},"required":["artifactId"]}',
  ArtifactSubscribeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"artifactId":{"$ref":"ArtifactId"},"change":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["subscriptionId","artifactId","change"]}',
  ArtifactUnsubscribeParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"}},"required":["subscriptionId"]}',
  ArtifactUpload:
    '{"type":["object"],"additionalProperties":false,"properties":{"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"size":{"type":["integer"],"minimum":1,"maximum":67108864}},"required":["digest","size"]}',
  ArtifactVersion: '{"type":["integer"],"minimum":1,"maximum":200}',
  ArtifactVersionsParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"artifactId":{"$ref":"ArtifactId"}},"required":["artifactId"]}',
  ArtifactVersionsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"versions":{"type":["array"],"minItems":1,"maxItems":200,"items":{"$ref":"ConversationArtifact"}},"change":{"type":["integer"],"minimum":1}},"required":["artifactId","versions","change"]}',
  ArtifactWriteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"change":{"type":["integer"],"minimum":1}},"required":["requestId","artifactId","version","change"]}',
  AttachmentBeginParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mimeType":{"type":["string"],"minLength":3,"maxLength":127,"pattern":"^[a-z0-9][a-z0-9!#$&^_.+-]*/[a-z0-9][a-z0-9!#$&^_.+-]*$"},"size":{"type":["integer"],"minimum":1,"maximum":67108864}},"required":["conversationId","requestId","digest","mimeType","size"]}',
  AttachmentBeginResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"state":{"type":["string"],"enum":["stored","upload_required"]},"ticket":{"type":["string","null"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"},"expiresAtMs":{"type":["integer","null"],"minimum":0},"digest":{"type":["string","null"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mimeType":{"type":["string","null"],"minLength":3,"maxLength":127},"size":{"type":["integer","null"],"minimum":1}},"required":["requestId","state","ticket","expiresAtMs","digest","mimeType","size"]}',
  AttachmentWriteParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"ticket":{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"},"offset":{"type":["integer"],"minimum":0,"maximum":67108864},"data":{"type":["string"],"maxLength":43692},"last":{"type":["boolean"]}},"required":["ticket","offset","data","last"]}',
  AttachmentWriteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"received":{"type":["integer"],"minimum":0},"digest":{"type":["string","null"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mimeType":{"type":["string","null"],"minLength":3,"maxLength":127},"size":{"type":["integer","null"],"minimum":1}},"required":["received","digest","mimeType","size"]}',
  AuthorizeParameter:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":64},"value":{"type":["string"],"minLength":1,"maxLength":256}},"required":["name","value"]}',
  AwsChange:
    '{"type":["object"],"additionalProperties":false,"properties":{"action":{"$ref":"AwsChangeAction"},"logicalId":{"type":["string"]},"kind":{"type":["string"]},"replaces":{"type":["boolean"]}},"required":["action","logicalId","kind","replaces"]}',
  AwsChangeAction: '{"type":["string"],"enum":["add","modify","remove"]}',
  AwsProfile:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":128},"region":{"type":["string"],"minLength":5,"maxLength":32},"kind":{"$ref":"AwsProfileKind"}},"required":["name","kind"]}',
  AwsProfileKind:
    '{"type":["string"],"enum":["keys","singleSignOn","assumedRole","process","other"]}',
  AwsProfilesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"profiles":{"type":["array"],"items":{"$ref":"AwsProfile"},"maxItems":64},"truncated":{"type":["boolean"]}},"required":["profiles","truncated"]}',
  AwsSetupBeginParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"profile":{"type":["string"],"minLength":1,"maxLength":128},"region":{"type":["string"],"minLength":5,"maxLength":32}},"required":["profile"]}',
  AwsSetupCloseParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"setup":{"type":["integer"],"minimum":0}},"required":["setup"]}',
  AwsSetupErrorCode:
    '{"type":["string"],"enum":["invalid_request","aws_setup_unavailable","aws_setup_not_open","aws_setup_moved_on","aws_profile_unknown","aws_region_needed","aws_denied","aws_unavailable","aws_stack_stuck","aws_audit_unavailable"]}',
  AwsSetupForm:
    '{"type":["object"],"additionalProperties":false,"properties":{"gatewayAddress":{"type":["string"],"minLength":1,"maxLength":253},"adminEmail":{"type":["string"],"minLength":3,"maxLength":254}},"required":["gatewayAddress","adminEmail"]}',
  AwsSetupGatewayParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"setup":{"type":["integer"],"minimum":0}},"required":["setup"]}',
  AwsSetupGatewayResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"origin":{"type":["string"],"minLength":1,"maxLength":512},"pointAt":{"type":["string"],"minLength":7,"maxLength":15},"recorded":{"type":["boolean"]}},"required":["recorded"]}',
  AwsSetupOffer: '{"type":["string"],"enum":["create","update"]}',
  AwsSetupPlanParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"setup":{"type":["integer"],"minimum":0},"run":{"type":["integer"],"minimum":0},"form":{"$ref":"AwsSetupForm"}},"required":["setup","run"]}',
  AwsSetupPressParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"setup":{"type":["integer"],"minimum":0},"run":{"type":["integer"],"minimum":0}},"required":["setup","run"]}',
  AwsSetupReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"setup":{"$ref":"AwsSetupView"}},"required":[]}',
  AwsSetupResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"setup":{"$ref":"AwsSetupView"}},"required":["setup"]}',
  AwsSetupStep:
    '{"type":["string"],"enum":["looking","foreign","offering","planning","shown","executing","following","protecting","verifying","removable","removing","ready","undone","notServing"]}',
  AwsSetupTrouble:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"]},"message":{"type":["string"]}},"required":["code","message"]}',
  AwsSetupView:
    '{"type":["object"],"additionalProperties":false,"properties":{"setup":{"type":["integer"],"minimum":0},"run":{"type":["integer"],"minimum":0},"profile":{"type":["string"]},"region":{"type":["string"]},"release":{"type":["string"]},"step":{"$ref":"AwsSetupStep"},"offer":{"$ref":"AwsSetupOffer"},"changes":{"type":["array"],"items":{"$ref":"AwsChange"},"maxItems":256},"truncated":{"type":["boolean"]},"trouble":{"$ref":"AwsSetupTrouble"}},"required":["setup","run","profile","region","release","step","changes","truncated"]}',
  BoatErrorCode:
    '{"type":["string"],"enum":["vault_locked","boat_not_configured","invalid_request","boat_storage_unavailable","boat_resource_missing","boat_unreachable","boat_worker_unavailable","boat_environment_blocks_credentials","boat_provisioning_uncertain","boat_cleanup_uncertain","boat_sign_in_unavailable"]}',
  BoatRuntimeSelection: '{"type":["string"],"enum":["default","never","after"]}',
  BoatSaveParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"token":{"type":["string"],"minLength":1,"maxLength":4096}},"required":["token"]}',
  BoatSignInState:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["waiting","failed"]},"url":{"type":["string"],"maxLength":4096},"cause":{"type":["string"],"maxLength":64}},"required":["state"]}',
  BoatStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["locked","disconnected","connected"]},"environment":{"type":["string"]},"image":{"type":["string"]},"via":{"type":["string"],"enum":["signIn","token"]},"login":{"type":["string"],"maxLength":256},"signInAvailable":{"type":["boolean"]},"signIn":{"$ref":"BoatSignInState"}},"required":["state"]}',
  BrowserLoginCodeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"],"pattern":"^[0-9a-f]{64}$"},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"expiresAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["code","credentialId","expiresAt"]}',
  BudgetChangeResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  BudgetErrorCode:
    '{"type":["string"],"enum":["invalid_request","revision_conflict","budget_subject_not_found","budget_capacity","budget_store_unavailable","usage_window_too_long"]}',
  BudgetLimitView:
    '{"type":["object"],"additionalProperties":false,"required":["scope","period","limitMicros","spentMicros","reservedMicros","periodEndMs","revision"],"properties":{"scope":{"$ref":"BudgetScopeRef"},"period":{"$ref":"BudgetPeriod"},"limitMicros":{"$ref":"CostMicros"},"spentMicros":{"$ref":"CostMicros"},"reservedMicros":{"$ref":"CostMicros"},"periodEndMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"setBy":{"type":["string"]},"setAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  BudgetListResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","limits"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"limits":{"type":["array"],"maxItems":1024,"items":{"$ref":"BudgetLimitView"}}}}',
  BudgetPeriod: '{"type":["string"],"enum":["day","month"]}',
  BudgetRemoveParams:
    '{"type":["object"],"additionalProperties":false,"required":["requestId","revision","scope","period"],"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"scope":{"$ref":"BudgetScopeRef"},"period":{"$ref":"BudgetPeriod"}}}',
  BudgetRevisionConflictDetails:
    '{"type":["object"],"additionalProperties":false,"required":["revision"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  BudgetScopeRef:
    '{"type":["object"],"additionalProperties":false,"required":["kind"],"properties":{"kind":{"type":["string"],"enum":["organization","team","person"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  BudgetSetParams:
    '{"type":["object"],"additionalProperties":false,"required":["requestId","revision","scope","period","limitMicros"],"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"scope":{"$ref":"BudgetScopeRef"},"period":{"$ref":"BudgetPeriod"},"limitMicros":{"$ref":"CostMicros"}}}',
  CatalogSnapshotId: '{"type":["integer"],"minimum":1,"maximum":9007199254740991}',
  CatalogueDescriptor:
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"$ref":"CatalogueEntryKey"},"revision":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"deleted":{"type":["boolean"]}},"required":["key","revision","deleted"]}',
  CatalogueEntryKey:
    '{"type":["object"],"additionalProperties":false,"properties":{"creation":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"id":{"type":["string"],"minLength":1,"x-utf8MaxBytes":128}},"required":["creation","id"]}',
  CatalogueManifestRequest:
    '{"type":["object"],"additionalProperties":false,"properties":{"pass":{"$ref":"CataloguePass"},"maxEntries":{"type":["integer"],"minimum":1,"maximum":256}},"required":["pass","maxEntries"]}',
  CataloguePass:
    '{"type":["object"],"additionalProperties":false,"properties":{"scope":{"$ref":"RecordScope"},"completed":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"boundary":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"cursor":{"$ref":"CatalogueEntryKey"},"generation":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"}},"required":["scope","completed","boundary","generation"]}',
  CatalogueReadErrorCode:
    '{"type":["string"],"enum":["invalid_request","unauthorized","forbidden","wrong_owner","wrong_receiver","stale_epoch","unverifiable","identity_changed","source_unavailable","oversized_entry","read_timeout","response_too_large","server_busy"]}',
  ChangeFlow:
    '{"type":["object"],"additionalProperties":false,"properties":{"before":{"$ref":"Sequence"},"after":{"$ref":"Sequence"},"unchanged":{"type":["string"],"minLength":1,"maxLength":600,"x-utf8MaxBytes":600}},"required":[],"allOf":[{"oneOf":[{"required":["before","after"],"not":{"required":["unchanged"]}},{"required":["unchanged"],"not":{"anyOf":[{"required":["before"]},{"required":["after"]}]}}]}]}',
  ChangeGuide:
    '{"type":["object"],"additionalProperties":false,"properties":{"overview":{"$ref":"ChangeOverview"},"parts":{"type":["array"],"items":{"$ref":"GuidePart"},"maxItems":64},"smaller":{"$ref":"ChangeSmaller"}},"required":["overview","parts"]}',
  ChangeOverview:
    '{"type":["object"],"additionalProperties":false,"properties":{"title":{"type":["string"],"minLength":1,"maxLength":80,"x-utf8MaxBytes":320},"summary":{"type":["string"],"minLength":1,"maxLength":600,"x-utf8MaxBytes":2400},"points":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":800},"maxItems":5,"minItems":3},"flow":{"$ref":"ChangeFlow"}},"required":["title","summary","points","flow"]}',
  ChangeSmaller:
    '{"type":["object"],"additionalProperties":false,"properties":{"summary":{"type":["string"],"minLength":1,"maxLength":600,"x-utf8MaxBytes":2400},"groups":{"type":["array"],"items":{"$ref":"ChangeSmallerGroup"},"maxItems":16,"minItems":0},"rest":{"$ref":"ChangeSmallerRest"}},"required":["summary","groups"],"allOf":[{"if":{"not":{"required":["rest"]}},"then":{"properties":{"groups":{"minItems":1}}}}]}',
  ChangeSmallerGroup:
    '{"type":["object"],"additionalProperties":false,"properties":{"label":{"type":["string"],"minLength":1,"maxLength":80,"x-utf8MaxBytes":320},"files":{"type":["array"],"items":{"$ref":"FileRef"},"maxItems":2000,"minItems":1}},"required":["label","files"]}',
  ChangeSmallerRest:
    '{"type":["object"],"additionalProperties":false,"properties":{"label":{"type":["string"],"minLength":1,"maxLength":80,"x-utf8MaxBytes":320}},"required":["label"]}',
  ChangedFile:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"$ref":"ChangesPath"},"oldPath":{"type":["string","null"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024,"pattern":"^(?!\\\\.{1,2}(?:/|$))[^/\\\\u0000]+(?:/(?!\\\\.{1,2}(?:/|$))[^/\\\\u0000]+)*$"},"status":{"$ref":"ChangedStatus"},"additions":{"type":["integer"],"minimum":0},"deletions":{"type":["integer"],"minimum":0},"binary":{"type":["boolean"]},"newBlob":{"type":["string","null"],"minLength":40,"maxLength":64,"pattern":"^([0-9a-f]{40}|[0-9a-f]{64})$"},"oldBlob":{"type":["string","null"],"minLength":40,"maxLength":64,"pattern":"^([0-9a-f]{40}|[0-9a-f]{64})$"},"largeStamp":{"type":["string","null"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[0-9]+:[0-9]+$"}},"required":["path","oldPath","status","additions","deletions","binary","newBlob","oldBlob","largeStamp"],"allOf":[{"if":{"properties":{"status":{"const":"renamed"}},"required":["status"]},"then":{"properties":{"oldPath":{"type":["string"]}}},"else":{"if":{"properties":{"status":{"const":"submodule"}},"required":["status"]},"else":{"properties":{"oldPath":{"type":["null"]}}}}},{"if":{"properties":{"status":{"const":"added"}},"required":["status"]},"then":{"properties":{"oldBlob":{"type":["null"]}}},"else":{"if":{"properties":{"status":{"enum":["modified","deleted","renamed"]}},"required":["status"]},"then":{"properties":{"oldBlob":{"type":["string"]}}}}},{"if":{"properties":{"status":{"const":"deleted"}},"required":["status"]},"then":{"properties":{"newBlob":{"type":["null"]},"largeStamp":{"type":["null"]}}},"else":{"if":{"properties":{"status":{"const":"submodule"}},"required":["status"]},"then":{"properties":{"largeStamp":{"type":["null"]}}}}},{"oneOf":[{"properties":{"largeStamp":{"type":["null"]}}},{"properties":{"largeStamp":{"type":["string"]},"newBlob":{"type":["null"]},"status":{"enum":["added","modified"]}}}]},{"if":{"properties":{"status":{"enum":["added","modified","renamed"]}},"required":["status"]},"then":{"not":{"properties":{"newBlob":{"type":["null"]},"largeStamp":{"type":["null"]}}}}}]}',
  ChangedStatus:
    '{"type":["string"],"enum":["added","modified","deleted","renamed","submodule"]}',
  ChangesErrorCode:
    '{"type":["string"],"enum":["invalid_request","conversation_not_found","changes_unavailable","changes_git_unavailable","changes_git_failed","guide_stale","guide_unknown_path","guide_incomplete","guide_parts_out_of_range","guide_bad_range","guide_bad_sequence","guide_too_large"]}',
  ChangesFileParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"version":{"$ref":"ChangesVersion"},"path":{"$ref":"ChangesPath"},"side":{"type":["string"],"enum":["old","new"]},"oldBlob":{"type":["string","null"],"minLength":40,"maxLength":64,"pattern":"^([0-9a-f]{40}|[0-9a-f]{64})$"},"newBlob":{"type":["string","null"],"minLength":40,"maxLength":64,"pattern":"^([0-9a-f]{40}|[0-9a-f]{64})$"},"offset":{"type":["integer"],"minimum":0,"maximum":524287},"maxBytes":{"type":["integer"],"minimum":1,"maximum":32768}},"required":["conversationId","version","path","side","oldBlob","newBlob","offset","maxBytes"]}',
  ChangesFileResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["ready","binary","tooLarge","changed","missing","moved"]},"size":{"type":["integer"],"minimum":0,"maximum":524288},"offset":{"type":["integer"],"minimum":0,"maximum":524287},"data":{"type":["string"],"maxLength":43692},"limit":{"type":["integer"],"const":524288}},"required":["state"],"allOf":[{"if":{"properties":{"state":{"const":"ready"}},"required":["state"]},"then":{"required":["size","offset","data"]},"else":{"not":{"anyOf":[{"required":["size"]},{"required":["offset"]},{"required":["data"]}]}}},{"if":{"properties":{"state":{"const":"tooLarge"}},"required":["state"]},"then":{"required":["limit"]},"else":{"not":{"anyOf":[{"required":["limit"]}]}}}]}',
  ChangesGuideReadParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["conversationId"]}',
  ChangesGuideReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"root":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"guide":{"$ref":"ChangeGuide"},"version":{"$ref":"ChangesVersion"}},"required":[],"allOf":[{"oneOf":[{"required":["root","guide","version"]},{"not":{"anyOf":[{"required":["guide"]},{"required":["version"]}]}}]}]}',
  ChangesGuideSetParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"version":{"$ref":"ChangesVersion"},"guide":{"$ref":"ChangeGuide"}},"required":["conversationId","version","guide"]}',
  ChangesGuideSetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"root":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"version":{"$ref":"ChangesVersion"}},"required":["root","version"]}',
  ChangesPath:
    '{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024,"pattern":"^(?!\\\\.{1,2}(?:/|$))[^/\\\\u0000]+(?:/(?!\\\\.{1,2}(?:/|$))[^/\\\\u0000]+)*$"}',
  ChangesReadPage:
    '{"type":["object"],"additionalProperties":false,"properties":{"version":{"$ref":"ChangesVersion"},"offset":{"type":["integer"],"minimum":1,"maximum":1999}},"required":["version","offset"]}',
  ChangesReadParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"page":{"$ref":"ChangesReadPage"}},"required":["conversationId"]}',
  ChangesReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["ready","moved","notRepository","elsewhere","folderMissing"]},"version":{"$ref":"ChangesVersion"},"root":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"repository":{"$ref":"ChangesRepository"},"files":{"type":["array"],"items":{"$ref":"ChangedFile"},"maxItems":256},"offset":{"type":["integer"],"minimum":0,"maximum":1999},"next":{"type":["integer"],"minimum":1,"maximum":1999},"totals":{"$ref":"ChangesTotals"},"truncated":{"type":["boolean"]}},"required":["state"],"allOf":[{"if":{"properties":{"state":{"const":"ready"}},"required":["state"]},"then":{"required":["version","root","repository","files","offset","totals","truncated"]},"else":{"not":{"anyOf":[{"required":["version"]},{"required":["root"]},{"required":["repository"]},{"required":["files"]},{"required":["offset"]},{"required":["next"]},{"required":["totals"]},{"required":["truncated"]}]}}}]}',
  ChangesRepository:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"branch":{"type":["string","null"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"baseRef":{"type":["string","null"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"baseCommit":{"type":["string","null"],"minLength":40,"maxLength":64,"pattern":"^([0-9a-f]{40}|[0-9a-f]{64})$"}},"required":["name","branch","baseRef","baseCommit"]}',
  ChangesTotals:
    '{"type":["object"],"additionalProperties":false,"properties":{"files":{"type":["integer"],"minimum":0},"additions":{"type":["integer"],"minimum":0},"deletions":{"type":["integer"],"minimum":0}},"required":["files","additions","deletions"]}',
  ChangesVersion:
    '{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"}',
  Channel:
    '{"type":["object"],"additionalProperties":false,"properties":{"owner":{"$ref":"WorkOwner"},"channelId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"name":{"type":["string"],"minLength":1,"maxLength":80,"x-utf8MaxBytes":320},"folder":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"folderMade":{"type":["boolean"]},"agent":{"type":["string","null"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"approvalMode":{"$ref":"ApprovalMode"},"notes":{"type":["string"],"maxLength":8192,"x-utf8MaxBytes":8192},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"coordinatorConversationId":{"type":["string","null"]},"coordinatorOn":{"type":["boolean"]},"place":{"$ref":"ChannelPlace"},"twinOf":{"anyOf":[{"$ref":"ChannelTwinOf"},{"type":["null"]}]}},"required":["channelId","name","folder","folderMade","agent","model","approvalMode","notes","createdAtMs","coordinatorConversationId","coordinatorOn","place","twinOf","owner"]}',
  ChannelCreateParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":320,"x-utf8MaxBytes":320},"folder":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"approvalMode":{"$ref":"ApprovalMode"},"notes":{"type":["string"],"maxLength":8192,"x-utf8MaxBytes":8192},"resources":{"type":["array"],"maxItems":32,"items":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096}},"coordinator":{"type":["boolean"]},"issues":{"$ref":"IssueSource"},"twinOf":{"$ref":"ChannelTwinOf"},"owner":{"$ref":"WorkOwner"}},"required":["requestId","name","agent","model"]}',
  ChannelCreateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"channel":{"$ref":"Channel"},"issues":{"$ref":"IssueSourceView"}},"required":["channel"]}',
  ChannelErrorCode:
    '{"type":["string"],"enum":["invalid_request","forbidden","conversations_not_configured","channel_folder_not_found","channel_folder_not_a_directory","channel_folder_refused","channel_resource_not_found","channel_limit_reached","channel_request_conflict","channel_storage_unavailable","temporarily_unavailable","channel_issues_source_not_found","channel_issues_source_not_connected","channel_issues_source_unauthorized","channel_issues_source_unreachable","place_changed","box_not_found","channel_folder_too_large","channel_copy_gone","channel_copy_mismatch","channel_holds_issues","owner_required","profile_not_usable"]}',
  ChannelFolderPack:
    '{"type":["object"],"additionalProperties":false,"properties":{"size":{"type":["integer"],"minimum":1,"maximum":67108864},"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"history":{"type":["boolean"]}},"required":["size","digest","history"]}',
  ChannelFolderPackParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"channelId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"}},"required":["requestId","channelId"]}',
  ChannelFolderPackResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"pack":{"$ref":"ChannelFolderPack"}},"required":["pack"]}',
  ChannelFolderReadParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"channelId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"offset":{"type":["integer"],"minimum":0,"maximum":67108864}},"required":["channelId","digest","offset"]}',
  ChannelFolderReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"data":{"type":["string"],"maxLength":43692}},"required":["data"]}',
  ChannelFolderSeedParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"channelId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"size":{"type":["integer"],"minimum":1,"maximum":67108864},"offset":{"type":["integer"],"minimum":0,"maximum":67108864},"data":{"type":["string"],"maxLength":43692}},"required":["requestId","channelId","digest","size","offset","data"]}',
  ChannelFolderSeedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"received":{"type":["integer"],"minimum":0,"maximum":67108864},"seeded":{"type":["boolean"]}},"required":["received","seeded"]}',
  ChannelIcon:
    '{"type":["object"],"additionalProperties":false,"properties":{"mediaType":{"type":["string"],"enum":["image/png","image/jpeg","image/svg+xml"]},"data":{"type":["string"],"maxLength":87384}},"required":["mediaType","data"]}',
  ChannelIconParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"channelId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"}},"required":["channelId"]}',
  ChannelIconResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"icon":{"anyOf":[{"$ref":"ChannelIcon"},{"type":["null"]}]}},"required":["icon"]}',
  ChannelListParams:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"after":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"}}}',
  ChannelListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"channels":{"type":["array"],"minItems":0,"maxItems":1001,"items":{"$ref":"Channel"}},"complete":{"type":["boolean"]},"cursor":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"}},"required":["channels","complete"]}',
  ChannelPlace:
    '{"type":["object"],"additionalProperties":false,"properties":{"version":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"homeBox":{"type":["string","null"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"twins":{"type":["array"],"minItems":0,"maxItems":32,"items":{"$ref":"ChannelTwin"}}},"required":["version","homeBox","twins"]}',
  ChannelSetCoordinatorParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"channelId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"on":{"type":["boolean"]}},"required":["requestId","channelId","on"]}',
  ChannelSetCoordinatorResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"channel":{"$ref":"Channel"}},"required":["channel"]}',
  ChannelSetDefaultsParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"channelId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["requestId","channelId","agent","model"]}',
  ChannelSetDefaultsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"channel":{"$ref":"Channel"}},"required":["channel"]}',
  ChannelSetHomeParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"channelId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"expectedVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"home":{"anyOf":[{"$ref":"ChannelTwin"},{"type":["null"]}]}},"required":["requestId","channelId","expectedVersion","home"]}',
  ChannelSetHomeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"channel":{"$ref":"Channel"}},"required":["channel"]}',
  ChannelTwin:
    '{"type":["object"],"additionalProperties":false,"properties":{"box":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"channel":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"}},"required":["box","channel"]}',
  ChannelTwinOf:
    '{"type":["object"],"additionalProperties":false,"properties":{"gateway":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"channel":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"coordinator":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["gateway","channel"]}',
  Cloud: '{"type":["string"],"enum":["boat","agent37"]}',
  CloudBoxCreateParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"boxId":{"type":["string"],"minLength":1},"name":{"type":["string"],"minLength":1,"maxLength":64},"cloud":{"$ref":"Cloud"}},"required":["boxId","name","cloud"]}',
  CloudBoxCreateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"cloudBox":{"$ref":"CloudBoxSummary"},"credential":{"type":["string"]}},"required":["cloudBox","credential"]}',
  CloudBoxDeleteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"boxId":{"type":["string"]},"deleted":{"type":["boolean"]}},"required":["boxId","deleted"]}',
  CloudBoxEnsureParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"cloud":{"$ref":"Cloud"}},"required":["cloud"]}',
  CloudBoxErrorCode:
    '{"type":["string"],"enum":["invalid_request","vault_locked","cloud_not_configured","cloud_box_not_found","cloud_box_already_exists","cloud_box_not_active","cloud_box_active_work","cloud_box_in_use","cloud_box_stopping","cloud_box_admission_refused","cloud_box_bootstrap_failed","cloud_box_provider_failed","cloud_box_storage_unavailable"]}',
  CloudBoxIdParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"boxId":{"type":["string"],"minLength":1}},"required":["boxId"]}',
  CloudBoxRenameParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"boxId":{"type":["string"],"minLength":1},"name":{"type":["string"],"minLength":1,"maxLength":64}},"required":["boxId","name"]}',
  CloudBoxResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"cloudBox":{"$ref":"CloudBoxSummary"}},"required":["cloudBox"]}',
  CloudBoxState:
    '{"type":["string"],"enum":["provisioning","running","sleeping","refused","deleted"]}',
  CloudBoxSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"boxId":{"type":["string"]},"name":{"type":["string"]},"cloud":{"$ref":"Cloud"},"vm":{"type":["string"]},"url":{"type":["string"]},"state":{"$ref":"CloudBoxState"},"createdAtMs":{"type":["integer"],"minimum":0},"updatedAtMs":{"type":["integer"],"minimum":0}},"required":["boxId","name","cloud","vm","url","state","createdAtMs","updatedAtMs"]}',
  CloudBoxWakeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"boxId":{"type":["string"]},"url":{"type":["string"]}},"required":["boxId","url"]}',
  CloudBoxesListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"complete":{"type":["boolean"],"const":true},"boxes":{"type":["array"],"items":{"$ref":"CloudBoxSummary"}}},"required":["complete","boxes"]}',
  CloudChoice:
    '{"type":["object"],"additionalProperties":false,"properties":{"cloud":{"$ref":"Cloud"}},"required":["cloud"]}',
  CloudChooseParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"cloud":{"$ref":"Cloud"}},"required":["cloud"]}',
  CloudDeviceId:
    '{"type":["string"],"minLength":39,"maxLength":39,"pattern":"^device_[0-9a-f]{32}$"}',
  CloudErrorCode:
    '{"type":["string"],"enum":["vault_locked","cloud_not_configured","invalid_request","cloud_storage_unavailable"]}',
  CloudPageId:
    '{"type":["string"],"minLength":37,"maxLength":37,"pattern":"^page_[0-9a-f]{32}$"}',
  CloudReleaseId:
    '{"type":["string"],"minLength":40,"maxLength":40,"pattern":"^release_[0-9a-f]{32}$"}',
  CloudUsage:
    '{"type":["object"],"additionalProperties":false,"properties":{"account":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"tier":{"$ref":"NessaCloudTier"},"publishing":{"type":["string"],"enum":["allowed","paused"]},"pages":{"$ref":"CloudUsageAmount"},"liveSeconds":{"$ref":"CloudUsageAmount"},"copiedBytes":{"$ref":"CloudUsageAmount"},"publishesToday":{"$ref":"CloudUsageAmount"},"liveBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"pageBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"readAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["account","tier","publishing","pages","liveSeconds","copiedBytes","publishesToday","liveBytes","pageBytes","readAt"]}',
  CloudUsageAmount:
    '{"type":["object"],"additionalProperties":false,"properties":{"used":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"limit":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["used"]}',
  CloudUsageErrorCode:
    '{"type":["string"],"enum":["invalid_request","vault_locked","nessa_cloud_not_configured","nessa_cloud_not_connected","nessa_cloud_upstream_unavailable"]}',
  CompactionReportingSupport:
    '{"type":["string"],"enum":["unsupported_not_implemented","supported_with_invocation_correlation"]}',
  ConnectorAuthorizeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"status":{"type":["string"],"enum":["not_required","pending_consent","ready"]},"attemptId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"consentUrl":{"type":["string"],"maxLength":4096},"deadlineMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["status"]}',
  ConnectorChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"connectorId":{"type":["string"],"pattern":"^cn_[a-z2-7]{10}$","minLength":13,"maxLength":13}},"required":["requestId","applied","revision","connectorId"]}',
  ConnectorCreateParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"ownerId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"kind":{"$ref":"ConnectorKind"},"name":{"type":["string"],"minLength":1,"maxLength":80},"url":{"type":["string"],"maxLength":2048},"installationId":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["requestId","revision","ownerId","kind","name"]}',
  ConnectorErrorCode:
    '{"type":["string"],"enum":["invalid_request","revision_conflict","connector_not_found","connector_owner_not_found","connector_in_use","connector_url_invalid","connector_registration_unsupported","connector_discovery_failed","connector_busy","connector_capacity","connector_store_unavailable","audit_unavailable","connector_forbidden","github_app_not_registered","github_app_unavailable","github_installation_unknown"]}',
  ConnectorKind: '{"type":["string"],"enum":["remote_mcp","github_app"]}',
  ConnectorListParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"ownerId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":[]}',
  ConnectorListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"connectors":{"type":["array"],"maxItems":256,"items":{"$ref":"TeamConnector"}}},"required":["revision","connectors"]}',
  ConnectorRefParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"connectorId":{"type":["string"],"pattern":"^cn_[a-z2-7]{10}$","minLength":13,"maxLength":13}},"required":["requestId","revision","connectorId"]}',
  ConnectorRevisionConflictDetails:
    '{"type":["object"],"additionalProperties":false,"required":["revision"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  ConnectorStatus:
    '{"type":["string"],"enum":["ready","needs_consent","consent_pending","not_required","unavailable"]}',
  ConversationAgentExit:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["integer"],"minimum":-2147483648,"maximum":2147483647},"signal":{"type":["integer"],"minimum":1,"maximum":2147483647}},"required":[]}',
  ConversationAgentFeatures:
    '{"type":["object"],"additionalProperties":false,"properties":{"permissionDenial":{"$ref":"PermissionDenialSupport"},"nativeHookSuppression":{"$ref":"NativeHookSuppressionSupport"},"nativeHooks":{"$ref":"NativeHooksChoice"},"compactionReporting":{"$ref":"CompactionReportingSupport"},"modelSwitchReporting":{"$ref":"ModelSwitchReportingSupport"},"permissionDeferral":{"$ref":"PermissionDeferralSupport"},"elicitationForwarding":{"$ref":"ElicitationForwardingSupport"},"preToolPolicy":{"$ref":"PreToolPolicySupport"},"policyEndTurn":{"$ref":"PolicyEndTurnSupport"},"policyCloseSession":{"$ref":"PolicyCloseSessionSupport"},"incomingElicitation":{"$ref":"IncomingElicitationSupport"}},"required":["permissionDenial","nativeHookSuppression","nativeHooks","compactionReporting","modelSwitchReporting","permissionDeferral","elicitationForwarding","preToolPolicy","policyEndTurn","policyCloseSession","incomingElicitation"]}',
  ConversationAgentPlan:
    '{"type":["object"],"additionalProperties":false,"properties":{"version":{"type":["string"],"minLength":3,"maxLength":513,"x-utf8MaxBytes":513},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"steps":{"type":["array"],"items":{"$ref":"ConversationPlanStep"},"minItems":1,"maxItems":64},"running":{"type":["boolean"]}},"required":["version","executionId","steps","running"]}',
  ConversationAgentSource:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["conversationId","executionId"]}',
  ConversationAnswerOption:
    '{"type":["object"],"additionalProperties":false,"properties":{"value":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"label":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"description":{"type":["string","null"],"maxLength":1024,"x-utf8MaxBytes":1024}},"required":["value","label"]}',
  ConversationAnswerParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"review":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"permissionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"optionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["conversationId","requestId","executionId","review","permissionId","optionId"]}',
  ConversationAnswerQuestionParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"question":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"questionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"choices":{"type":["array","null"],"maxItems":16,"items":{"$ref":"ConversationQuestionChoice"}}},"required":["conversationId","requestId","executionId","question","questionId"]}',
  ConversationArchiveParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["conversationId","requestId"]}',
  ConversationArtifact:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"source":{"$ref":"ArtifactSource"},"actor":{"$ref":"ArtifactActor"},"recordedAt":{"type":["integer"],"minimum":0},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mimeType":{"type":["string"],"minLength":3,"maxLength":127,"x-utf8MaxBytes":127},"size":{"type":["integer"],"minimum":1,"maximum":67108864},"commentId":{"$ref":"ArtifactCommentId"}},"required":["artifactId","version","source","actor","recordedAt","name","digest","mimeType","size"]}',
  ConversationArtifactReference:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"quote":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"commentId":{"$ref":"ArtifactCommentId"}},"required":["artifactId","version"]}',
  ConversationAsked:
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"prompt":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"header":{"type":["string","null"],"maxLength":1024,"x-utf8MaxBytes":1024},"multiSelect":{"type":["boolean"]},"freeText":{"type":["boolean"]},"required":{"type":["boolean"]},"options":{"type":["array"],"maxItems":32,"items":{"$ref":"ConversationAnswerOption"}}},"required":["key","prompt","multiSelect","freeText","required","options"]}',
  ConversationAttachmentEvidenceFailure:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"],"const":"audit"},"message":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048}},"required":["code","message"]}',
  ConversationBrowserAsk:
    '{"type":["object"],"additionalProperties":false,"properties":{"tool":{"$ref":"ConversationBrowserTool"},"site":{"type":["string"],"minLength":1,"maxLength":253,"x-utf8MaxBytes":253},"sites":{"type":["array"],"maxItems":64,"items":{"type":["string"],"minLength":1,"maxLength":253,"x-utf8MaxBytes":253}},"tab":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"document":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"request":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"url":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"steps":{"type":["array"],"maxItems":16,"items":{"$ref":"ConversationBrowserStep"}},"tabs":{"type":["array"],"maxItems":16,"items":{"$ref":"ConversationBrowserTab"}},"tabsOmitted":{"type":["integer"],"minimum":1,"maximum":4294967295}},"required":["tool"]}',
  ConversationBrowserStep:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ConversationBrowserStepKind"},"element":{"type":["integer"],"minimum":1,"maximum":4294967295},"text":{"type":["string"],"maxLength":480,"x-utf8MaxBytes":480},"omitted":{"type":["integer"],"minimum":1,"maximum":4294967295},"key":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"deltaY":{"type":["integer"],"minimum":-2147483648,"maximum":2147483647}},"required":["kind"]}',
  ConversationBrowserStepKind:
    '{"type":["string"],"enum":["click","type","press","scroll","select","waitForLoad"]}',
  ConversationBrowserTab:
    '{"type":["object"],"additionalProperties":false,"properties":{"title":{"type":["string"],"maxLength":480,"x-utf8MaxBytes":480},"site":{"type":["string"],"minLength":1,"maxLength":253,"x-utf8MaxBytes":253}},"required":["title","site"]}',
  ConversationBrowserTool:
    '{"type":["string"],"enum":["browser_tabs","browser_read","browser_screenshot","browser_navigate","browser_act"]}',
  ConversationBudgetExhausted:
    '{"type":["object"],"additionalProperties":false,"required":["scope","period","periodEndMs"],"properties":{"scope":{"type":["string"],"enum":["organization","team","person"]},"period":{"$ref":"BudgetPeriod"},"periodEndMs":{"type":["integer"],"minimum":1704067200000,"maximum":4102444800000}}}',
  ConversationCancelParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"review":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"permissionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"reason":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024}},"required":["conversationId","requestId","executionId","review","permissionId","reason"]}',
  ConversationCapabilities:
    '{"type":["object"],"additionalProperties":false,"properties":{"queue":{"type":["boolean"]},"steer":{"type":["boolean"]},"resume":{"type":["boolean"]},"permissions":{"type":["boolean"]},"imageInput":{"type":["boolean"]},"agentFeatures":{"$ref":"ConversationAgentFeatures"}},"required":["queue","steer","resume","permissions","imageInput","agentFeatures"]}',
  ConversationCapability: '{"type":["string"],"enum":["read","comment","drive"]}',
  ConversationCarriedTurn:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"$ref":"ConversationAgentSource"},"plugin":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"said":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192},"reply":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192}},"required":[]}',
  ConversationCatalogueHeadParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"receiverId":{"type":["string"],"minLength":1,"x-utf8MaxBytes":128},"accessEpoch":{"type":["string"],"pattern":"^[1-9][0-9]{0,19}$","maxLength":20}},"required":["receiverId","accessEpoch"]}',
  ConversationCatalogueHeadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"scope":{"$ref":"RecordScope"},"head":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"}},"required":["scope","head"]}',
  ConversationCatalogueManifestParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"request":{"$ref":"CatalogueManifestRequest"},"accessEpoch":{"type":["string"],"pattern":"^[1-9][0-9]{0,19}$","maxLength":20}},"required":["request","accessEpoch"]}',
  ConversationCatalogueManifestResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"request":{"$ref":"CatalogueManifestRequest"},"entries":{"type":["array"],"items":{"$ref":"CatalogueDescriptor"},"maxItems":256},"hasMore":{"type":["boolean"]}},"required":["request","entries","hasMore"]}',
  ConversationCatalogueResolveParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"pass":{"$ref":"CataloguePass"},"descriptor":{"$ref":"CatalogueDescriptor"},"maxPayloadBytes":{"type":["integer"],"minimum":1,"maximum":1048576},"accessEpoch":{"type":["string"],"pattern":"^[1-9][0-9]{0,19}$","maxLength":20}},"required":["pass","descriptor","maxPayloadBytes","accessEpoch"]}',
  ConversationCatalogueResolveResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"pass":{"$ref":"CataloguePass"},"descriptor":{"$ref":"CatalogueDescriptor"},"entry":{"$ref":"CatalogueDescriptor"},"payload":{"type":["string"],"pattern":"^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$","maxLength":1398104}},"required":["pass","descriptor","entry","payload"]}',
  ConversationCloseParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["conversationId","requestId"]}',
  ConversationCommandOperation:
    '{"type":["string"],"enum":["create","submit","steer","stop"]}',
  ConversationCommandOutcome:
    '{"type":["string"],"enum":["dispatched","withdrawn","cancelled","already_final","no_effect","refused_after_save","unavailable_after_save"]}',
  ConversationCommandReceipt:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"stage":{"$ref":"ConversationCommandStage"},"outcome":{"$ref":"ConversationCommandOutcome"}},"required":["requestId","stage"]}',
  ConversationCommandStage:
    '{"type":["string"],"enum":["accepted","attempted","ready","settled"]}',
  ConversationCreateParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"approvalMode":{"$ref":"ApprovalMode"},"environment":{"type":["string"],"minLength":1,"maxLength":253,"x-utf8MaxBytes":253},"channelId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"}},"required":["conversationId","requestId"]}',
  ConversationCreateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["conversationId"]}',
  ConversationDecisionsParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["conversationId"]}',
  ConversationDecisionsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"decisions":{"type":["array"],"maxItems":100,"items":{"$ref":"OwnerDecision"}},"complete":{"type":["boolean"]}},"required":["decisions","complete"]}',
  ConversationDeleteParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"deleteArtifacts":{"type":["boolean"]}},"required":["conversationId","requestId"]}',
  ConversationDisposition: '{"type":["string"],"enum":["queued","injected","settled"]}',
  ConversationEarlier:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"messages":{"type":["array"],"items":{"$ref":"ConversationMessage"},"maxItems":128},"tools":{"type":["array"],"items":{"$ref":"ConversationTool"},"maxItems":128},"handoffs":{"type":["array"],"items":{"$ref":"ConversationHandoff"},"maxItems":256},"more":{"type":["boolean"]},"truncated":{"type":["boolean"]}},"required":["conversationId","messages","tools","handoffs","more","truncated"]}',
  ConversationErrorCode:
    '{"type":["string"],"enum":["agent_not_configured","agent_unsupported","sandbox_unavailable","environment_not_configured","environment_unavailable","model_unavailable","model_not_offered_by_provider","approval_mode_unavailable","approval_mode_not_applied","approval_mode_uncertain","model_change_not_applied","model_change_uncertain","agent_sign_in_required","agent_unavailable","approval_request_conflict","turn_running","conversations_not_configured","unknown_method","invalid_request","conversation_not_found","conversation_capacity","conversation_closed","conversation_configuration_changed","conversation_state_unreadable","deferred_source_unavailable","deferred_source_changed","conversation_storage_unavailable","temporarily_unavailable","audit_unavailable","submission_conflict","submission_unresolved","stale_permission","agent_startup_deadline","agent_operation_failed","steering_unconfirmed","image_input_unsupported","attachment_not_found","attachment_unavailable","attachment_capacity","attachment_storage_unavailable","attachment_cleanup_unavailable","upload_ticket_invalid","upload_failed","unsupported_image","image_too_large","conversation_deleted","conversation_erasure_incomplete","mcp_app_unknown","mcp_server_mismatch","mcp_tool_not_for_app","mcp_session_unavailable","mcp_approval_denied","mcp_approval_expired","mcp_cancelled","mcp_request_too_large","mcp_result_too_large","mcp_timed_out","mcp_remote_error","mcp_unauthorized","mcp_unreachable","mcp_insufficient_scope","capabilities_refused","share_target_not_paired","share_grant_changed","share_comment_only","idempotency_conflict","message_quota_exceeded","drive_policy_unenforceable","revoked","revoked_after_save","unavailable_after_save","channel_not_found","app_limit_reached","profile_required","profile_not_usable","owner_required","sandbox_reset_denied","model_account_missing","method_unavailable","artifact_not_found","stale_version","replace_required","edit_not_found","edit_ambiguous","not_a_document","version_cap","quota","outputs_full","comment_target_gone","rate_limited","context_not_restored","agent_exited","selection_changed","explain_window_expired","ask_not_settled","rule_not_found","rule_stale","stale_rule_basis","rule_limit_reached","rule_question_not_allowed","ask_not_returned"]}',
  ConversationEvent:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"$ref":"ConversationEventCursor"},"cursor":{"$ref":"ConversationEventCursor"},"kind":{"$ref":"ConversationEventKind"},"executionId":{"type":["string"],"minLength":1,"maxLength":256},"toolId":{"type":["string"],"minLength":1,"maxLength":256},"name":{"type":["string"],"minLength":1,"maxLength":1024},"status":{"type":["string"],"minLength":1,"maxLength":256},"outcome":{"type":["string"],"minLength":1,"maxLength":256,"enum":["completed","output_limit","request_limit","refused","cancelled","failed"]}},"required":["id","cursor","kind"],"allOf":[{"if":{"properties":{"kind":{"const":"turn.accepted"}}},"then":{"required":["executionId","status"],"properties":{"status":{"const":"accepted"}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]},{"required":["outcome"]}]}}},{"if":{"properties":{"kind":{"const":"turn.started"}}},"then":{"required":["executionId","status"],"properties":{"status":{"const":"running"}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]},{"required":["outcome"]}]}}},{"if":{"properties":{"kind":{"const":"turn.ended"}}},"then":{"required":["executionId","status","outcome"],"properties":{"status":{"const":"settled"}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]}]}}},{"if":{"properties":{"kind":{"const":"tool.updated"}}},"then":{"required":["executionId","toolId"],"properties":{"status":{"enum":["pending","running","completed","failed"]}},"not":{"anyOf":[{"required":["outcome"]}]}}},{"if":{"properties":{"kind":{"const":"state.changed"}}},"then":{"oneOf":[{"required":["status"],"properties":{"status":{"const":"opened"}},"not":{"anyOf":[{"required":["executionId"]},{"required":["toolId"]},{"required":["name"]},{"required":["outcome"]}]}},{"required":["executionId","status","outcome"],"properties":{"status":{"const":"settlement_updated"}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]}]}},{"required":["executionId","status"],"properties":{"status":{"enum":["queued","injected","settled","cancelled","not_resumed","waiting_permission","permission_cancelled","permission_declined","permission_deadline_answered","waiting_question","question_closed","stop_requested"]}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]},{"required":["outcome"]}]}}]}}]}',
  ConversationEventCursor: '{"type":["string"],"minLength":1,"maxLength":4096}',
  ConversationEventKind:
    '{"type":["string"],"enum":["turn.accepted","turn.started","turn.ended","tool.updated","state.changed"]}',
  ConversationEvents:
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"cursor":{"$ref":"ConversationEventCursor"},"events":{"type":["array"],"items":{"$ref":"ConversationEvent"},"maxItems":64}},"required":["subscriptionId","cursor","events"]}',
  ConversationExpectedSelection:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["agent","model"]}',
  ConversationForkParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"sourceConversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["conversationId","requestId","sourceConversationId"]}',
  ConversationHandoff:
    '{"type":["object"],"additionalProperties":false,"properties":{"handoffId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"kind":{"type":["string"],"enum":["switch","restart","fork"]},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"afterExecutionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"from":{"$ref":"ConversationHandoffAgent"},"to":{"$ref":"ConversationHandoffAgent"},"turns":{"type":["array"],"items":{"$ref":"ConversationCarriedTurn"},"maxItems":256},"omittedTurns":{"type":["integer"],"minimum":0,"maximum":4294967295}},"required":["handoffId","kind","atMs"]}',
  ConversationHandoffAgent:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["model"]}',
  ConversationLease:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["live","ending","ended","interrupted","refused","unreadable"]},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"environment":{"type":["string"],"enum":["here","ssh","peer","boat","org_sandbox"]},"host":{"type":["string"],"minLength":1,"maxLength":253,"x-utf8MaxBytes":253},"sandbox":{"type":["string"],"enum":["harness_default","none"]},"cause":{"type":["string"],"enum":["stopped","closed","revoked","expired","lost","idle"]},"cleanup":{"type":["string"],"enum":["confirmed","forced","not_held"]},"refusal":{"type":["string"],"enum":["sandbox_unavailable","environment_unreachable","environment_version_mismatch","environment_busy","agent_unavailable","environment_platform_unsupported","environment_install_failed"]},"droppedEvents":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"commands":{"type":["integer"],"minimum":1,"maximum":4}},"required":["state","droppedEvents"]}',
  ConversationLifecycle:
    '{"type":["object"],"additionalProperties":false,"properties":{"phase":{"$ref":"ConversationLifecyclePhase"},"failure":{"$ref":"ConversationStartupFailure"},"evidenceFailure":{"$ref":"ConversationAttachmentEvidenceFailure"}},"required":["phase"],"allOf":[{"if":{"properties":{"phase":{"const":"failed"}},"required":["phase"]},"then":{"required":["failure"]},"else":{"not":{"required":["failure"]}}}]}',
  ConversationLifecyclePhase:
    '{"type":["string"],"enum":["absent","starting","attached","failed"]}',
  ConversationListParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"archived":{"type":["boolean"]}},"required":[]}',
  ConversationListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversations":{"type":["array"],"items":{"$ref":"ConversationSummary"},"maxItems":500},"complete":{"type":["boolean"]},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sharedConversationIds":{"type":["array"],"items":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"maxItems":256,"uniqueItems":true}},"required":["conversations","complete","serverNowMs"]}',
  ConversationListed:
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"replace":{"type":["boolean"]},"conversations":{"type":["array"],"items":{"$ref":"ConversationSummary"},"maxItems":500},"removed":{"type":["array"],"items":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"maxItems":1500},"complete":{"type":["boolean"]},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["subscriptionId","replace","conversations","removed","complete","serverNowMs"]}',
  ConversationMcpTool:
    '{"type":["object"],"additionalProperties":false,"properties":{"server":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"tool":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"resourceUri":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"argumentsJson":{"type":["string"],"maxLength":32768,"x-utf8MaxBytes":32768}},"required":["server","tool"]}',
  ConversationMessage:
    '{"type":["object"],"additionalProperties":false,"properties":{"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"turn":{"type":["integer"],"minimum":0,"maximum":4294967295},"userText":{"type":["string"],"minLength":0,"maxLength":65536,"x-utf8MaxBytes":65536},"retried":{"type":["boolean"]},"resumedFrom":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"resumeAttempt":{"type":["integer"],"minimum":1,"maximum":255},"retryOwed":{"type":["boolean"]},"retryAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"attachments":{"type":["array"],"maxItems":10,"items":{"$ref":"ImageAttachment"}},"uploads":{"type":["array"],"maxItems":10,"items":{"$ref":"UploadedFileAttachment"}},"files":{"type":["array"],"maxItems":10,"items":{"$ref":"LinkedFile"}},"artifact":{"$ref":"ConversationArtifactReference"},"app":{"$ref":"ConversationMessageApp"},"agent":{"$ref":"ConversationAgentSource"},"plugin":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"status":{"$ref":"ConversationMessageStatus"},"error":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"authenticationRequired":{"type":["boolean"]},"requiredWorkFailed":{"type":["boolean"]},"usageLimit":{"$ref":"ConversationUsageLimit"},"budgetExhausted":{"$ref":"ConversationBudgetExhausted"},"turnFacts":{"$ref":"ConversationTurnFacts"},"steeringTarget":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"parts":{"type":["array"],"maxItems":4096,"items":{"$ref":"ConversationPart"}},"steeringOffset":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"startsAt":{"$ref":"ConversationPartPosition"},"plan":{"$ref":"ConversationAgentPlan"}},"required":["executionId","turn","userText","attachments","files","status","parts"]}',
  ConversationMessageApp:
    '{"type":["object"],"additionalProperties":false,"properties":{"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"toolId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"server":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"tool":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}},"required":["executionId","toolId","server","tool"]}',
  ConversationMessageDelivery: '{"type":["string"],"enum":["record_only","next_turn"]}',
  ConversationMessageParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"text":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192},"delivery":{"$ref":"ConversationMessageDelivery"}},"required":["conversationId","requestId","text","delivery"]}',
  ConversationMessageReceipt:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"messageId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"acceptedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"deliveryState":{"$ref":"ConversationMessageState"},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"retiredReason":{"$ref":"ConversationMessageRetiredReason"}},"required":["requestId","messageId","acceptedAtMs","deliveryState"]}',
  ConversationMessageRetiredReason:
    '{"type":["string"],"enum":["expired","permission_lost","withdrawn"]}',
  ConversationMessageState:
    '{"type":["string"],"enum":["recorded","pending","assigned","retired"]}',
  ConversationMessageStatus:
    '{"type":["string"],"enum":["queued","running","completed","cancelled","failed","injected","unresolved"]}',
  ConversationMessageStatusParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["conversationId","requestId"]}',
  ConversationMessageStatusResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"found":{"type":["boolean"]},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"messageId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"acceptedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"deliveryState":{"$ref":"ConversationMessageState"},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"retiredReason":{"$ref":"ConversationMessageRetiredReason"}},"required":["found","requestId"]}',
  ConversationMutationResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]}},"required":["requestId","applied"]}',
  ConversationNote:
    '{"type":["object"],"additionalProperties":false,"properties":{"messageId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"text":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192},"acceptedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"delivery":{"$ref":"ConversationMessageDelivery"},"deliveryState":{"$ref":"ConversationMessageState"},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"retiredReason":{"$ref":"ConversationMessageRetiredReason"},"afterExecutionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"author":{"$ref":"ConversationNoteAuthor"}},"required":["messageId","text","acceptedAtMs","delivery","deliveryState","author"]}',
  ConversationNoteAuthor:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ConversationNoteAuthorKind"},"surface":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"person":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"personName":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":256},"you":{"type":["boolean"]},"agent":{"$ref":"ConversationAgentSource"}},"required":["kind","surface"]}',
  ConversationNoteAuthorKind: '{"type":["string"],"enum":["owner","grant","agent"]}',
  ConversationNoticeKind: '{"type":["string"],"enum":["review","hook","deadline"]}',
  ConversationObserveCursor:
    '{"type":["object"],"additionalProperties":false,"properties":{"incarnation":{"type":["string"],"minLength":1,"x-utf8MaxBytes":128},"boundary":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"creation":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"id":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"owner":{"$ref":"WorkOwner"}},"required":["incarnation","boundary","creation","id"]}',
  ConversationObserveParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"archived":{"type":["boolean"]},"cursor":{"$ref":"ConversationObserveCursor"}},"required":[]}',
  ConversationObserveResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversations":{"type":["array"],"items":{"$ref":"ConversationSummary"},"maxItems":256},"complete":{"type":["boolean"]},"cursor":{"$ref":"ConversationObserveCursor"}},"required":["conversations","complete"]}',
  ConversationPart:
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"kind":{"type":["string"],"enum":["text","thought","tool","local_notice"]},"text":{"type":["string"],"maxLength":65536,"x-utf8MaxBytes":65536},"toolId":{"type":["string"],"maxLength":256,"x-utf8MaxBytes":256},"noticeId":{"type":["string"],"maxLength":20,"x-utf8MaxBytes":20,"pattern":"^[1-9][0-9]{0,19}$|^$"},"noticeKind":{"$ref":"ConversationNoticeKind"},"messageId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["offset","kind","text","toolId","noticeId"]}',
  ConversationPartPosition:
    '{"type":["object"],"additionalProperties":false,"properties":{"part":{"type":["integer"],"minimum":0,"maximum":4294967295},"byte":{"type":["integer"],"minimum":0,"maximum":4294967295}},"required":["part","byte"]}',
  ConversationPauseAutoPickParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"paused":{"type":["boolean"]}},"required":["conversationId","askId","paused"]}',
  ConversationPauseAutoPickResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"applied":{"type":["boolean"]}},"required":["applied"]}',
  ConversationPeekResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"executionId":{"type":["string","null"],"minLength":1,"maxLength":256}},"required":["conversationId","executionId"]}',
  ConversationPending:
    '{"type":["object"],"additionalProperties":false,"properties":{"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"text":{"type":["string"],"minLength":0,"maxLength":8192,"x-utf8MaxBytes":8192},"attachments":{"type":["array"],"maxItems":10,"items":{"$ref":"ImageAttachment"}},"uploads":{"type":["array"],"maxItems":10,"items":{"$ref":"UploadedFileAttachment"}},"files":{"type":["array"],"maxItems":10,"items":{"$ref":"LinkedFile"}},"app":{"$ref":"ConversationMessageApp"},"agent":{"$ref":"ConversationAgentSource"},"plugin":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"mode":{"$ref":"ConversationPendingMode"}},"required":["executionId","text","attachments","files","mode"]}',
  ConversationPendingMode: '{"type":["string"],"enum":["queued","steering"]}',
  ConversationPermission:
    '{"type":["object"],"additionalProperties":false,"properties":{"review":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"permissionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"toolId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"minLength":0,"maxLength":2048,"x-utf8MaxBytes":2048},"options":{"type":["array"],"items":{"$ref":"ConversationPermissionOption"},"maxItems":64,"minItems":1},"toolName":{"type":["string"],"maxLength":256,"x-utf8MaxBytes":256},"origin":{"$ref":"ConversationPermissionOrigin"},"ask":{"$ref":"ConversationPermissionAsk"},"argumentsJson":{"type":["string"],"maxLength":33554432,"x-utf8MaxBytes":33554432},"deadline":{"$ref":"ConversationPermissionDeadline"},"browser":{"$ref":"ConversationBrowserAsk"},"publish":{"$ref":"ConversationPublishAsk"}},"required":["review","executionId","permissionId","toolId","title","options","toolName","argumentsJson","origin","ask"]}',
  ConversationPermissionAnswerErrorDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"selectionState":{"$ref":"ConversationPermissionSelectionState"}},"required":["selectionState"]}',
  ConversationPermissionAsk: '{"type":["string"],"enum":["tool","message"]}',
  ConversationPermissionDeadline:
    '{"type":["object"],"additionalProperties":false,"properties":{"waitMs":{"type":["integer"],"minimum":1,"maximum":86400000},"dueAtMs":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"effect":{"$ref":"ConversationPermissionOptionEffect"},"reason":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f-\\\\u009f]*[^\\\\s\\\\u0000-\\\\u001f\\\\u007f-\\\\u009f][^\\\\u0000-\\\\u001f\\\\u007f-\\\\u009f]*$"},"stopsTurn":{"type":["boolean"]}},"required":["waitMs","dueAtMs","effect","reason","stopsTurn"],"allOf":[{"if":{"properties":{"effect":{"const":"allow"}},"required":["effect"]},"then":{"properties":{"stopsTurn":{"const":false}}}}]}',
  ConversationPermissionOption:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"label":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"effect":{"$ref":"ConversationPermissionOptionEffect"},"remembers":{"type":["boolean"]}},"required":["id","label","effect","remembers"]}',
  ConversationPermissionOptionEffect: '{"type":["string"],"enum":["allow","deny"]}',
  ConversationPermissionOrigin:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ConversationPermissionOriginKind"},"server":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"tool":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}},"required":["kind"]}',
  ConversationPermissionOriginKind: '{"type":["string"],"enum":["harness","app"]}',
  ConversationPermissionReviewParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"review":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"offset":{"type":["integer"],"minimum":0,"maximum":268435455},"maxBytes":{"type":["integer"],"minimum":1,"maximum":32768}},"required":["conversationId","review","offset","maxBytes"]}',
  ConversationPermissionReviewResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0},"totalBytes":{"type":["integer"],"minimum":0,"maximum":268435456},"data":{"type":["string"],"maxLength":43692}},"required":["offset","totalBytes","data"]}',
  ConversationPermissionRulesParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["requestId"]}',
  ConversationPermissionRulesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"rules":{"type":["array"],"maxItems":256,"items":{"$ref":"PermissionRule"}}},"required":["requestId","rules"]}',
  ConversationPermissionSelectionState:
    '{"type":["string"],"enum":["pending","consumed","unknown"]}',
  ConversationPlanProgress:
    '{"type":["object"],"additionalProperties":false,"properties":{"completed":{"type":["integer"],"minimum":0,"maximum":256},"inProgress":{"type":["integer"],"minimum":0,"maximum":256},"total":{"type":["integer"],"minimum":1,"maximum":256}},"required":["completed","inProgress","total"]}',
  ConversationPlanStep:
    '{"type":["object"],"additionalProperties":false,"properties":{"text":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":800},"status":{"type":["string"],"enum":["pending","in_progress","done","failed","skipped"]},"note":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":800}},"required":["text","status"]}',
  ConversationPoint:
    '{"type":["object"],"additionalProperties":false,"properties":{"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"at":{"$ref":"ConversationPartPosition"}},"required":["executionId"]}',
  ConversationPublishAsk:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"title":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"kind":{"$ref":"PageKind"},"access":{"$ref":"PageAccess"},"name":{"type":["string"],"minLength":1,"maxLength":30,"pattern":"^[a-z0-9]+(-[a-z0-9]+)*$"},"together":{"type":["boolean"]},"pageId":{"$ref":"CloudPageId"},"url":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024,"pattern":"^https?://[^\\\\s\\"\\\\\\\\<>\\\\u0000-\\\\u001f\\\\u007f]+$"},"takenDown":{"type":["boolean"]},"note":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["artifactId","version","title","kind","access","together","takenDown"]}',
  ConversationQuestion:
    '{"type":["object"],"additionalProperties":false,"properties":{"question":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"questionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"message":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"questions":{"type":["array"],"maxItems":16,"items":{"$ref":"ConversationAsked"}}},"required":["question","executionId","questionId","message","questions"]}',
  ConversationQuestionChoice:
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"values":{"type":["array"],"maxItems":32,"items":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024}},"ownWords":{"type":["string","null"],"maxLength":1024,"x-utf8MaxBytes":1024}},"required":["key","values"]}',
  ConversationQuestionEntry:
    '{"type":["object"],"additionalProperties":false,"properties":{"question":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"message":{"type":["string"],"minLength":1,"maxLength":48,"x-utf8MaxBytes":48}},"required":["question","message"]}',
  ConversationQuestionReviewParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"question":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"offset":{"type":["integer"],"minimum":0,"maximum":268435455},"maxBytes":{"type":["integer"],"minimum":1,"maximum":32768}},"required":["conversationId","question","offset","maxBytes"]}',
  ConversationQuestionReviewResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0},"totalBytes":{"type":["integer"],"minimum":0,"maximum":268435456},"data":{"type":["string"],"maxLength":43692}},"required":["offset","totalBytes","data"]}',
  ConversationReadAttachmentParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"attachmentId":{"type":["string"],"maxLength":71,"minLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"offset":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["conversationId","attachmentId"]}',
  ConversationReadEarlierParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"before":{"$ref":"ConversationPoint"},"beforeTurn":{"type":["integer"],"minimum":0,"maximum":4294967295},"after":{"$ref":"ConversationPoint"},"fromTurn":{"type":["integer"],"minimum":0,"maximum":4294967295}},"required":["conversationId"]}',
  ConversationReadParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["conversationId"]}',
  ConversationReadTranscriptParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"before":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"limit":{"type":["integer"],"minimum":1,"maximum":50},"includeTools":{"type":["boolean"]}},"required":["conversationId"]}',
  ConversationReceipt:
    '{"type":["object"],"additionalProperties":false,"properties":{"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"disposition":{"$ref":"ConversationDisposition"}},"required":["executionId","disposition"]}',
  ConversationReceiptParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"operation":{"$ref":"ConversationCommandOperation"},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"expectedAskId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"returnsAsk":{"type":["boolean"],"const":true},"followUpOf":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"text":{"type":["string"],"minLength":0,"maxLength":8192,"x-utf8MaxBytes":8192},"attachments":{"type":["array"],"maxItems":10,"items":{"$ref":"ImageAttachment"}},"uploads":{"type":["array"],"maxItems":10,"items":{"$ref":"UploadedFileAttachment"}},"files":{"type":["array"],"maxItems":10,"items":{"$ref":"LinkedFile"}},"artifact":{"$ref":"ConversationArtifactReference"},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"approvalMode":{"$ref":"ApprovalMode"},"environment":{"type":["string"],"minLength":1,"maxLength":253,"x-utf8MaxBytes":253},"channelId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"}},"required":["conversationId","requestId","operation"]}',
  ConversationReceiptResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"found":{"type":["boolean"]},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"stage":{"$ref":"ConversationCommandStage"},"outcome":{"$ref":"ConversationCommandOutcome"}},"required":["found","requestId"]}',
  ConversationRecordsHeadParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"accessEpoch":{"type":["string"],"pattern":"^[1-9][0-9]{0,19}$","maxLength":20},"receiverId":{"type":["string"],"x-utf8MaxBytes":128}},"required":["conversationId","accessEpoch","receiverId"]}',
  ConversationRecordsHeadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"scope":{"$ref":"RecordScope"},"head":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20}},"required":["scope","head"]}',
  ConversationRecordsPageParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"accessEpoch":{"type":["string"],"pattern":"^[1-9][0-9]{0,19}$","maxLength":20},"request":{"$ref":"RecordPageRequest"}},"required":["conversationId","accessEpoch","request"]}',
  ConversationRecordsPageResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"request":{"$ref":"RecordPageRequest"},"records":{"type":["array"],"minItems":1,"maxItems":16,"items":{"$ref":"RecordWireRecord"}}},"required":["request","records"]}',
  ConversationRemoveParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["conversationId","requestId","executionId"]}',
  ConversationRenameParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"minLength":1,"maxLength":48,"x-utf8MaxBytes":192}},"required":["conversationId","requestId","title"]}',
  ConversationReorderOutcome:
    '{"type":["string"],"enum":["applied","unchanged","queue_changed","priority_conflict"]}',
  ConversationReorderParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"executionIds":{"type":["array"],"maxItems":64,"uniqueItems":true,"items":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}},"required":["conversationId","requestId","executionIds"]}',
  ConversationReorderResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"outcome":{"$ref":"ConversationReorderOutcome"}},"required":["requestId","outcome"]}',
  ConversationResetSandboxParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"expectedLease":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["conversationId","requestId"]}',
  ConversationResetSandboxResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"sandbox":{"$ref":"ConversationSandbox"}},"required":["requestId","sandbox"]}',
  ConversationReviewEntry:
    '{"type":["object"],"additionalProperties":false,"properties":{"review":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"origin":{"type":["string"],"enum":["harness","app"]},"toolName":{"type":["string"],"maxLength":64,"x-utf8MaxBytes":64}},"required":["review","origin","toolName"]}',
  ConversationRevokePermissionRuleParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"ruleId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["requestId","ruleId"]}',
  ConversationRevokePermissionRuleResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]}},"required":["requestId","applied"]}',
  ConversationRuntime:
    '{"type":["object"],"additionalProperties":false,"properties":{"model":{"type":["string"],"maxLength":4096,"x-utf8MaxBytes":4096},"provider":{"type":["string"],"maxLength":4096,"x-utf8MaxBytes":4096},"workspace":{"type":["string"],"maxLength":4096,"x-utf8MaxBytes":4096},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"modelName":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"contextWindowTokens":{"type":["integer"],"minimum":1,"maximum":4294967295},"reasoning":{"type":["boolean"]}},"required":["model","provider","workspace","agent","modelName","contextWindowTokens","reasoning"]}',
  ConversationSandbox:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["asleep","waking","awake","sleeping","unavailable"]},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sinceMs":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"wakeBudgetMs":{"type":["integer"],"minimum":1,"maximum":600000}},"required":["state","generation","sinceMs"]}',
  ConversationSearchTranscriptParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"before":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"limit":{"type":["integer"],"minimum":1,"maximum":50},"query":{"type":["string"],"maxLength":512,"minLength":1}},"required":["conversationId","query"]}',
  ConversationSelectionErrorDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"selectionOutcome":{"$ref":"ConversationSelectionOutcome"}},"required":["selectionOutcome"]}',
  ConversationSelectionOutcome: '{"type":["string"],"enum":["notApplied"]}',
  ConversationSendParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifact":{"$ref":"ConversationArtifactReference"},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"text":{"type":["string"],"minLength":0,"maxLength":8192,"x-utf8MaxBytes":8192},"attachments":{"type":["array"],"maxItems":10,"items":{"$ref":"ImageAttachment"}},"uploads":{"type":["array"],"maxItems":10,"items":{"$ref":"UploadedFileAttachment"}},"files":{"type":["array"],"maxItems":10,"items":{"$ref":"LinkedFile"}},"spoken":{"type":["boolean"]},"expectedAskId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"returnsAsk":{"type":["boolean"],"const":true},"followUpOf":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"voiceGrantId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"expectedSelection":{"$ref":"ConversationExpectedSelection"}},"required":["conversationId","requestId","executionId","text","attachments","files"]}',
  ConversationSetApprovalModeParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"mode":{"$ref":"ApprovalMode"}},"required":["conversationId","requestId","mode"]}',
  ConversationSetApprovalModeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"mode":{"$ref":"ApprovalMode"}},"required":["requestId","mode"]}',
  ConversationSetModelParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32}},"required":["conversationId","requestId","model"]}',
  ConversationSetModelResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"approvalMode":{"$ref":"ApprovalMode"},"effect":{"$ref":"ModelChangeEffect"}},"required":["requestId","model","approvalMode","effect"]}',
  ConversationSetProfileParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"profileId":{"type":["string"],"pattern":"^pf_[a-z2-7]{10}$","minLength":13,"maxLength":13},"ifUnbound":{"type":["boolean"]}},"required":["conversationId","requestId","profileId"]}',
  ConversationSetUsageLimitAutoContinueParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"enabled":{"type":["boolean"]}},"required":["requestId","enabled"]}',
  ConversationSetUsageLimitAutoContinueResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"enabled":{"type":["boolean"]}},"required":["requestId","enabled"]}',
  ConversationSetup:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["running","ready","failed"]},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"steps":{"type":["array"],"minItems":1,"maxItems":8,"items":{"$ref":"ConversationSetupStep"}}},"required":["state","steps"]}',
  ConversationSetupStep:
    '{"type":["object"],"additionalProperties":false,"properties":{"step":{"type":["string"],"enum":["creating","waking","installing","connecting","starting"]},"startedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"endedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["step","startedAtMs"]}',
  ConversationShare:
    '{"type":["object"],"additionalProperties":false,"properties":{"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"capabilities":{"type":["array"],"minItems":1,"maxItems":3,"uniqueItems":true,"items":{"$ref":"ConversationCapability"}},"policy":{"$ref":"ConversationToolPolicy"},"policyRevision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"grantedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["credentialId","capabilities","policyRevision","grantedAtMs"]}',
  ConversationShareParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"capabilities":{"type":["array"],"minItems":1,"maxItems":3,"uniqueItems":true,"items":{"$ref":"ConversationCapability"}},"policy":{"$ref":"ConversationToolPolicy"},"expectedPolicyRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["conversationId","requestId","credentialId","capabilities"]}',
  ConversationShareResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]},"policyRevision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["requestId","applied","policyRevision"]}',
  ConversationSharesCursor:
    '{"type":["object"],"additionalProperties":false,"properties":{"grantedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"credentialId":{"type":["string"],"minLength":1,"maxLength":256}},"required":["grantedAtMs","credentialId"]}',
  ConversationSharesParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"cursor":{"$ref":"ConversationSharesCursor"},"pageSize":{"type":["integer"],"minimum":1,"maximum":8}},"required":["conversationId","pageSize"]}',
  ConversationSharesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"ConversationShare"},"maxItems":8},"changeRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"cursor":{"$ref":"ConversationSharesCursor"}},"required":["items","changeRevision"]}',
  ConversationStartFreshParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["conversationId","requestId"]}',
  ConversationStartupFailure:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"$ref":"ConversationStartupFailureCode"},"message":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"exit":{"$ref":"ConversationAgentExit"}},"required":["code","message"]}',
  ConversationStartupFailureCode:
    '{"type":["string"],"enum":["audit","provider","storage","cleanup","agent_unavailable","context_not_restored","agent_exited"]}',
  ConversationStopParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["conversationId","requestId","executionId"]}',
  ConversationSubscribeEventsParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"after":{"$ref":"ConversationEventCursor"},"replay":{"type":["boolean"]},"kinds":{"type":["array"],"items":{"$ref":"ConversationEventKind"},"minItems":1,"maxItems":5,"uniqueItems":true}},"required":["conversationId"],"not":{"required":["after","replay"]}}',
  ConversationSubscribeListParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"archived":{"type":["boolean"]}},"required":[]}',
  ConversationSubscribeParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"after":{"$ref":"ConversationViewCursor"}},"required":["conversationId"]}',
  ConversationSubscribeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"}},"required":["subscriptionId"]}',
  ConversationSubscriptionEndReason:
    '{"type":["string"],"enum":["lagging","refused","source_closed","too_large"]}',
  ConversationSubscriptionEnded:
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"reason":{"$ref":"ConversationSubscriptionEndReason"},"code":{"type":["string"],"minLength":1,"maxLength":64},"lastEventCursor":{"$ref":"ConversationEventCursor"},"lastDelivered":{"$ref":"ConversationViewCursor"}},"required":["subscriptionId","reason"]}',
  ConversationSubscriptionErrorCode:
    '{"type":["string"],"enum":["subscription_capacity","subscription_duplicate","unknown_subscription","cursor_ahead","incarnation_changed","grant_log_floor"]}',
  ConversationSubscriptionId:
    '{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^[1-9][0-9]{0,19}$"}',
  ConversationSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"title":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"preview":{"type":["string","null"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"running":{"type":["boolean"]},"runningSinceMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"plan":{"$ref":"ConversationPlanProgress"},"archived":{"type":["boolean"]},"channelId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"ask":{"$ref":"OwnerAsk"},"questions":{"type":["array"],"maxItems":16,"items":{"$ref":"ConversationQuestionEntry"}}},"required":["conversationId","title","preview","createdAtMs","updatedAtMs","running","archived"]}',
  ConversationSwitchAgentParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["conversationId","requestId","agent","model"]}',
  ConversationSwitchAgentResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]},"approvalMode":{"$ref":"ApprovalMode"}},"required":["requestId","applied"],"if":{"properties":{"applied":{"const":true}}},"then":{"required":["approvalMode"]},"else":{"not":{"required":["approvalMode"]}}}',
  ConversationTool:
    '{"type":["object"],"additionalProperties":false,"properties":{"backgroundTaskId":{"type":["string"],"minLength":1,"maxLength":128,"pattern":"^[A-Za-z0-9_-]+$"},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"toolId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"minLength":0,"maxLength":2048,"x-utf8MaxBytes":2048},"kind":{"type":["string"],"enum":["","read","edit","search","fetch","execute","think","delete","move","switch_mode","other"]},"status":{"type":["string"],"minLength":0,"maxLength":64,"x-utf8MaxBytes":64},"details":{"type":["string"],"maxLength":16384,"x-utf8MaxBytes":16384},"input":{"type":["string"],"maxLength":32768,"x-utf8MaxBytes":32768},"mcp":{"$ref":"ConversationMcpTool"},"structuredContent":{"type":["string"],"maxLength":16384,"x-utf8MaxBytes":16384},"nativeHooks":{"$ref":"NativeHooksChoice"},"startedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"endedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"changes":{"type":["array"],"maxItems":16,"items":{"$ref":"ConversationToolChange"}},"changesCut":{"type":["boolean"]},"steps":{"type":["array"],"maxItems":32,"items":{"$ref":"ConversationToolStep"}},"stepsCut":{"type":["boolean"]}},"required":["executionId","toolId","title","kind","status","details","input"]}',
  ConversationToolChange:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"before":{"type":["string"],"maxLength":7000,"x-utf8MaxBytes":7000},"after":{"type":["string"],"maxLength":7000,"x-utf8MaxBytes":7000},"cut":{"type":["boolean"]}},"required":["path","after","cut"]}',
  ConversationToolPolicy:
    '{"type":["object"],"additionalProperties":false,"properties":{"preset":{"$ref":"ConversationToolPreset"},"allow":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":48,"x-utf8MaxBytes":48}},"deny":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":48,"x-utf8MaxBytes":48}}},"required":[]}',
  ConversationToolPreset:
    '{"type":["string"],"enum":["read_only_tools","no_shell","ask_everything","all"]}',
  ConversationToolStep:
    '{"type":["object"],"additionalProperties":false,"properties":{"toolId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"minLength":0,"maxLength":2048,"x-utf8MaxBytes":2048},"kind":{"type":["string"],"enum":["","read","edit","search","fetch","execute","think","delete","move","switch_mode","other"]},"status":{"type":["string"],"minLength":0,"maxLength":64,"x-utf8MaxBytes":64},"startedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"endedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["toolId","title","kind","status"]}',
  ConversationTurnFacts:
    '{"type":["object"],"additionalProperties":false,"properties":{"initiatorId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"owningGroupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"payerKind":{"type":["string"],"enum":["team","organization"]},"payerId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"payerFallback":{"type":["boolean"]},"profileId":{"type":["string"],"pattern":"^pf_[a-z2-7]{10}$","minLength":13,"maxLength":13},"profileRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["initiatorId","owningGroupId","payerKind","payerId","payerFallback","profileId","profileRevision"]}',
  ConversationUnreadable:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]*)$"},"afterExecutionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["id"]}',
  ConversationUnshareParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"expectedPolicyRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["conversationId","requestId","credentialId"]}',
  ConversationUnsubscribeParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"}},"required":["subscriptionId"]}',
  ConversationUsageLimit:
    '{"type":["object"],"additionalProperties":false,"properties":{"provider":{"type":["string"],"enum":["claude","codex","antigravity"]},"recovery":{"type":["string"],"enum":["timed_reset","user_action","unknown"]},"resetsAtMs":{"type":["integer"],"minimum":1704067200000,"maximum":4102444800000},"autoResuming":{"type":["boolean"]},"planName":{"type":["string"],"minLength":1,"maxLength":80},"upgradeUrl":{"type":["string"],"maxLength":512,"x-utf8MaxBytes":512,"pattern":"^https://[A-Za-z0-9.-]+(?::[0-9]{1,5})?(?:[/?#][!-~]*)?$"}},"required":["provider","recovery"]}',
  ConversationView:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"revision":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"serverNowMs":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"messages":{"type":["array"],"items":{"$ref":"ConversationMessage"},"maxItems":128},"pending":{"type":["array"],"items":{"$ref":"ConversationPending"},"maxItems":128},"permissions":{"type":["array"],"items":{"$ref":"ConversationReviewEntry"},"maxItems":144},"tools":{"type":["array"],"items":{"$ref":"ConversationTool"},"maxItems":128},"plan":{"$ref":"ConversationAgentPlan"},"capabilities":{"$ref":"ConversationCapabilities"},"lifecycle":{"$ref":"ConversationLifecycle"},"truncated":{"type":["boolean"]},"earlier":{"type":["boolean"]},"interactionViewError":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"queueComplete":{"type":["boolean"]},"transcriptState":{"type":["string"],"enum":["not_loaded","partial","complete_empty","complete","stale","unknown"]},"runtime":{"$ref":"ConversationRuntime"},"setup":{"type":["array"],"maxItems":2,"items":{"$ref":"ConversationSetup"}},"lease":{"$ref":"ConversationLease"},"artifacts":{"type":["array"],"items":{"$ref":"ConversationArtifact"},"maxItems":64},"artifactsTotal":{"type":["integer"],"minimum":0,"maximum":4294967295},"artifactsUnread":{"type":["boolean"]},"notes":{"type":["array"],"items":{"$ref":"ConversationNote"},"maxItems":64},"handoffs":{"type":["array"],"items":{"$ref":"ConversationHandoff"},"maxItems":256},"unreadable":{"type":["array"],"items":{"$ref":"ConversationUnreadable"},"maxItems":32},"unreadableTruncated":{"type":["boolean"]},"title":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"questions":{"type":["array"],"maxItems":8,"items":{"$ref":"ConversationQuestionEntry"}},"approvalMode":{"$ref":"ApprovalMode"},"approvalModes":{"type":["array"],"items":{"$ref":"ApprovalModeChoice"},"maxItems":3},"approvalModeChange":{"$ref":"ApprovalModeChange"},"modelChange":{"$ref":"ModelChange"},"usageLimitAutoContinue":{"type":["boolean"]},"modelChangeEffect":{"$ref":"ModelChangeEffect"},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"sandbox":{"$ref":"ConversationSandbox"}},"required":["conversationId","revision","serverNowMs","messages","pending","permissions","tools","capabilities","lifecycle","truncated","earlier","queueComplete","transcriptState","title","questions","artifacts","artifactsTotal","notes","handoffs","unreadable","unreadableTruncated","approvalMode","approvalModes","model"]}',
  ConversationViewCursor:
    '{"type":["object"],"additionalProperties":false,"properties":{"incarnation":{"type":["string"],"minLength":1,"maxLength":128},"position":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20}},"required":["incarnation","position"]}',
  ConversationViewed:
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"cursor":{"$ref":"ConversationViewCursor"},"view":{"$ref":"ConversationView"}},"required":["subscriptionId","cursor","view"]}',
  ConversationWebhookCursorParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"includeSourceHead":{"type":["boolean"]}},"required":["conversationId","credentialId"]}',
  ConversationWebhookCursorResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"scope":{"$ref":"RecordScope"},"position":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20},"resetRequired":{"type":["boolean"]},"requestId":{"type":["string","null"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"observedSourceHead":{"$ref":"ConversationRecordsHeadResult"}},"required":["scope","position","resetRequired","requestId"]}',
  ConversationWebhookResetParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"requestId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["conversationId","credentialId","requestId"]}',
  ConversationWebhookResetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"receiptId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"scope":{"$ref":"RecordScope"},"position":{"type":["string"],"const":"0"},"appliedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["requestId","receiptId","scope","position","appliedAtMs"]}',
  ConversationWhoamiParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["conversationId"]}',
  CopiesChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"status":{"$ref":"CopiesStatus"}},"required":["requestId","status"]}',
  CopiesComputersParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"cursor":{"$ref":"ListCursor"}},"required":[]}',
  CopiesComputersResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"computers":{"type":["array"],"maxItems":50,"items":{"$ref":"CopyComputer"}},"next":{"$ref":"ListCursor"}},"required":["computers"]}',
  CopiesErrorCode:
    '{"type":["string"],"enum":["not_available_yet","invalid_request","vault_locked","nessa_cloud_not_configured","nessa_cloud_not_connected","nessa_cloud_upstream_unavailable","account_key_missing","artifact_not_found","computer_not_found","copy_not_found","not_copyable","request_conflict","copy_unreadable","copies_storage_unavailable","copies_audit_unavailable"]}',
  CopiesFindParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactIds":{"type":["array"],"minItems":1,"maxItems":100,"uniqueItems":true,"items":{"$ref":"ArtifactId"}}},"required":["artifactIds"]}',
  CopiesFindResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"copies":{"type":["array"],"maxItems":100,"items":{"$ref":"ArtifactCopy"}}},"required":["copies"]}',
  CopiesListParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"computerId":{"$ref":"CloudDeviceId"},"cursor":{"$ref":"ListCursor"}},"required":["computerId"]}',
  CopiesListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"copies":{"type":["array"],"maxItems":50,"items":{"$ref":"CopyRow"}},"unreadable":{"type":["integer"],"minimum":0,"maximum":50},"next":{"$ref":"ListCursor"}},"required":["copies","unreadable"]}',
  CopiesReadParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"computerId":{"$ref":"CloudDeviceId"},"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"offset":{"type":["integer"],"minimum":0,"maximum":67108863}},"required":["computerId","artifactId","version","offset"]}',
  CopiesReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"data":{"type":["string"],"minLength":0,"maxLength":43692}},"required":["data"]}',
  CopiesSetArtifactParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"artifactId":{"$ref":"ArtifactId"},"copy":{"type":["boolean"]}},"required":["requestId","artifactId","copy"]}',
  CopiesSetParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"on":{"type":["boolean"]}},"required":["requestId","on"]}',
  CopiesState:
    '{"type":["string"],"enum":["off","starting","copying","up_to_date","waiting","full","stopping"]}',
  CopiesStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"CopiesState"},"waiting":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"copied":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"onlyHere":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"failed":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastCopiedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["state","waiting","copied","onlyHere","failed"]}',
  CopyComputer:
    '{"type":["object"],"additionalProperties":false,"properties":{"computerId":{"$ref":"CloudDeviceId"},"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"copies":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastCopiedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["computerId","name","copies"]}',
  CopyRow:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f/]+$"},"mimeType":{"type":["string"],"minLength":3,"maxLength":127,"x-utf8MaxBytes":127},"kind":{"$ref":"ArtifactKind"},"size":{"type":["integer"],"minimum":0,"maximum":67108864},"version":{"$ref":"ArtifactVersion"},"recordedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"copiedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["artifactId","name","mimeType","kind","size","version","recordedAt","copiedAt"]}',
  CostMicros: '{"type":["integer"],"minimum":0,"maximum":9007199254740991}',
  CredentialIssueParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256},"principal":{"$ref":"ProductPrincipal"},"membership":{"$ref":"ProductMembership"},"expiresAt":{"type":["integer","null"],"minimum":0,"maximum":9007199254740991},"grants":{"type":["array"],"items":{"$ref":"ProductGrant"},"minItems":1,"maxItems":16}},"required":["requestId","principal","membership","grants"]}',
  CredentialIssueWindowParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"client":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9-]+$"}},"required":["client"]}',
  CredentialListParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"after":{"type":["string"],"minLength":1,"maxLength":256}},"required":[]}',
  CredentialListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"credentials":{"type":["array"],"items":{"$ref":"ProductCredentialMetadata"},"maxItems":1000},"next":{"type":["string"],"minLength":1,"maxLength":256}},"required":["credentials"]}',
  CredentialRevokeParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256},"credentialId":{"type":["string"],"minLength":1,"maxLength":256}},"required":["requestId","credentialId"]}',
  CredentialRevokeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["credentialId","revision"]}',
  DecisionAgentGuess:
    '{"type":["object"],"additionalProperties":false,"properties":{"text":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"count":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["text","count"]}',
  DecisionChangeNote:
    '{"type":["object"],"additionalProperties":false,"properties":{"text":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["text","atMs"]}',
  DecisionDayBucket:
    '{"type":["object"],"additionalProperties":false,"properties":{"dayMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"byYou":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"byHelper":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["dayMs","byYou","byHelper"]}',
  DecisionExplainParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"reason":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["askId","reason"]}',
  DecisionExplainResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"reason":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"explainedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["askId","reason","explainedAtMs"]}',
  DecisionForgetNoteParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"noteId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"required":["noteId"]}',
  DecisionForgetNoteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"deleted":{"type":["boolean"]}},"required":["deleted"]}',
  DecisionHelperAnswered:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"question":{"type":["string"],"minLength":1,"maxLength":160,"x-utf8MaxBytes":160},"choice":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"reason":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["conversationId","askId","question","choice","reason","atMs"]}',
  DecisionHelperChange:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"type":["string"],"enum":["set","setEasyChoices","inherit","own","setModel","clearModel"]},"key":{"type":["string"],"enum":["screen","sendBack","askWhy","ruleQuestions"]},"value":{"type":["boolean"]},"easyChoices":{"type":["string"],"enum":["you","wait","helper"]},"easyAfterSeconds":{"type":["integer"],"minimum":60,"maximum":86400},"agent":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"model":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}},"required":["kind"]}',
  DecisionHelperFlags:
    '{"type":["object"],"additionalProperties":false,"properties":{"screen":{"type":["boolean"]},"sendBack":{"type":["boolean"]},"easyChoices":{"type":["string"],"enum":["you","wait","helper"]},"easyAfterSeconds":{"type":["integer"],"minimum":60,"maximum":86400},"askWhy":{"type":["boolean"]},"ruleQuestions":{"type":["boolean"]},"agent":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"model":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}},"required":["screen","sendBack","easyChoices","easyAfterSeconds","askWhy","ruleQuestions"]}',
  DecisionHelperNote:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"text":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"source":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"projectId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"ruleId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"ruleRev":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["id","text","source"]}',
  DecisionHelperQueueParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"projectId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}},"required":[]}',
  DecisionHelperQueueResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"screening":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"returned":{"type":["array"],"maxItems":64,"items":{"$ref":"DecisionHelperReturn"}},"answered":{"type":["array"],"maxItems":64,"items":{"$ref":"DecisionHelperAnswered"}},"truncated":{"type":["boolean"]}},"required":["screening","returned","answered","truncated"]}',
  DecisionHelperReturn:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"question":{"type":["string"],"minLength":1,"maxLength":160,"x-utf8MaxBytes":160},"why":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["conversationId","askId","question","why","atMs"]}',
  DecisionHelperSettingsParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"projectId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}},"required":[]}',
  DecisionHelperSettingsState:
    '{"type":["object"],"additionalProperties":false,"properties":{"defaults":{"$ref":"DecisionHelperFlags"},"own":{"$ref":"DecisionHelperFlags"},"rev":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["defaults","rev"]}',
  DecisionLogParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"projectId":{"type":["string"],"minLength":1,"maxLength":128},"cursor":{"type":["string"],"minLength":1,"maxLength":128},"limit":{"type":["integer"],"minimum":1,"maximum":100}},"required":[]}',
  DecisionLogResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"rows":{"type":["array"],"maxItems":100,"items":{"$ref":"DecisionLogRow"}},"cursor":{"type":["string"],"minLength":1,"maxLength":128}},"required":["rows"]}',
  DecisionLogRow:
    '{"type":["object"],"additionalProperties":false,"properties":{"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"projectId":{"type":["string"],"minLength":1,"maxLength":128},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"ask":{"$ref":"OwnerAsk"},"outcome":{"$ref":"OwnerDecisionOutcome"},"againstRecommendation":{"type":["boolean"]},"reason":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"explainedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"helperReason":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"changes":{"type":["array"],"maxItems":16,"items":{"$ref":"DecisionChangeNote"}},"askedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"shownAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"decidedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["askId","projectId","ask","againstRecommendation","changes","askedAtMs"]}',
  DecisionOverviewParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"projectId":{"type":["string"],"minLength":1,"maxLength":128}},"required":[]}',
  DecisionOverviewResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"projectId":{"type":["string"],"minLength":1,"maxLength":128},"days":{"type":["array"],"maxItems":14,"items":{"$ref":"DecisionDayBucket"}},"totals":{"$ref":"DecisionOverviewTotals"},"projects":{"type":["array"],"maxItems":256,"items":{"$ref":"DecisionProjectSummary"}},"recent":{"type":["array"],"maxItems":20,"items":{"$ref":"DecisionRecentRow"}},"proposals":{"type":["array"],"maxItems":64,"items":{"$ref":"ProjectRuleProposal"}},"guesses":{"type":["array"],"maxItems":20,"items":{"$ref":"DecisionAgentGuess"}},"nextQuestion":{"$ref":"DecisionRuleQuestion"},"helper":{"$ref":"DecisionHelperSettingsState"},"notes":{"type":["array"],"maxItems":64,"items":{"$ref":"DecisionHelperNote"}},"truncated":{"type":["boolean"]},"notesTruncated":{"type":["boolean"]}},"required":["days","totals","projects","recent","proposals","guesses","helper","notes","truncated","notesTruncated"]}',
  DecisionOverviewTotals:
    '{"type":["object"],"additionalProperties":false,"properties":{"decided":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"byYou":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"byHelper":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"against":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sentBack":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"guessed":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"predicted":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"rules":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["decided","byYou","byHelper","against","sentBack","guessed","predicted","rules"]}',
  DecisionProjectSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"projectId":{"type":["string"],"minLength":1,"maxLength":128},"name":{"type":["string"],"minLength":1,"maxLength":128},"totals":{"$ref":"DecisionOverviewTotals"},"vision":{"type":["boolean"]}},"required":["projectId","name","totals","vision"]}',
  DecisionRecentActor: '{"type":["string"],"enum":["you","helper","sent-back"]}',
  DecisionRecentRow:
    '{"type":["object"],"additionalProperties":false,"properties":{"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"question":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"answer":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"by":{"$ref":"DecisionRecentActor"},"against":{"type":["boolean"]},"taught":{"type":["string"],"minLength":1,"maxLength":1088,"x-utf8MaxBytes":1088},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"canShowAnyway":{"type":["boolean"]}},"required":["askId","question","answer","by","against","canShowAnyway"]}',
  DecisionRuleQuestion:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"askId":{"type":["string"],"pattern":"^[0-9a-f]{32}$"},"question":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240}},"required":["conversationId","askId","question"]}',
  DecisionSetHelperParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"projectId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"change":{"$ref":"DecisionHelperChange"},"baseRev":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["change","baseRev"]}',
  DecisionSetHelperResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"helper":{"$ref":"DecisionHelperSettingsState"}},"required":["helper"]}',
  DecisionShowAnywayParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"}},"required":["conversationId","askId"]}',
  DecisionShowAnywayResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"ask":{"$ref":"OwnerAsk"}},"required":["ask"]}',
  DeviceDisk:
    '{"type":["object"],"additionalProperties":false,"required":["mount","totalBytes","usedBytes"],"properties":{"mount":{"type":["string"],"maxLength":128},"totalBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"usedBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  DeviceMachine:
    '{"type":["object"],"additionalProperties":false,"required":["hostname","os","osVersion","arch","cpus","cpuPermille","memoryTotalBytes","memoryUsedBytes","diskTotalBytes","diskUsedBytes"],"properties":{"hostname":{"type":["string"],"maxLength":128},"os":{"type":["string"],"maxLength":128},"osVersion":{"type":["string"],"maxLength":128},"arch":{"type":["string"],"maxLength":128},"cpus":{"type":["integer"],"minimum":0,"maximum":4294967295},"cpuPermille":{"type":["integer"],"minimum":0,"maximum":1000},"memoryTotalBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"memoryUsedBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"diskTotalBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"diskUsedBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"disks":{"type":["array"],"items":{"$ref":"DeviceDisk"},"maxItems":16}}}',
  DevicesListResult:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"hub":{"$ref":"DeviceMachine"},"listening":{"type":["string"],"maxLength":64}}}',
  DirectoryCapability: '{"type":["string"],"enum":["read","write"]}',
  DirectoryErrorCode:
    '{"type":["string"],"enum":["invalid_request","enterprise_not_configured","enterprise_unavailable","directory_view_too_old","directory_cursor_stale"]}',
  DirectoryGrant:
    '{"type":["object"],"additionalProperties":false,"properties":{"receiverId":{"type":["string"],"minLength":1,"maxLength":256},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"path":{"type":["string"],"minLength":1,"maxLength":4096},"capabilities":{"type":["array"],"maxItems":2,"items":{"$ref":"DirectoryCapability"}}},"required":["receiverId","revision","capabilities"]}',
  DirectoryGrantsParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"after":{"type":["string"],"minLength":1,"maxLength":258}},"required":[]}',
  DirectoryGrantsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"grants":{"type":["array"],"maxItems":1000,"items":{"$ref":"DirectoryGrant"}},"next":{"type":["string"],"minLength":1,"maxLength":258}},"required":["grants"]}',
  DirectoryOrganization:
    '{"type":["object"],"additionalProperties":false,"required":["organization","name"],"properties":{"organization":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":64}}}',
  DirectoryPerson:
    '{"type":["object"],"additionalProperties":false,"required":["person","name","email","standing","organizations"],"properties":{"person":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"name":{"type":["string"],"minLength":1,"maxLength":64},"email":{"type":["string","null"],"minLength":1,"maxLength":254},"standing":{"type":["string"],"enum":["active","suspended"]},"organizations":{"type":["array"],"maxItems":32,"items":{"$ref":"DirectoryOrganization"}}}}',
  DirectoryRevokeParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"credentialId":{"type":["string"],"minLength":1,"maxLength":256}},"required":["requestId","credentialId"]}',
  DirectoryRevokeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":[]}',
  DirectorySearchParams:
    '{"type":["object"],"additionalProperties":false,"required":["query"],"properties":{"query":{"type":["string"],"maxLength":128},"after":{"type":["string","null"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024}}}',
  DirectorySearchResult:
    '{"type":["object"],"additionalProperties":false,"required":["people","after"],"properties":{"people":{"type":["array"],"maxItems":32,"items":{"$ref":"DirectoryPerson"}},"after":{"type":["string","null"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024}}}',
  DirectoryShareParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"path":{"type":["string"],"minLength":1,"maxLength":4096},"capabilities":{"type":["array"],"minItems":1,"maxItems":2,"uniqueItems":true,"items":{"$ref":"DirectoryCapability"}}},"required":["requestId","credentialId","path","capabilities"]}',
  DirectoryShareResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["revision"]}',
  DirectoryTeam:
    '{"type":["object"],"additionalProperties":false,"required":["group","name","members"],"properties":{"group":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":80},"members":{"type":["array","null"],"items":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}}}}',
  DirectoryTeamsParams:
    '{"type":["object"],"additionalProperties":false,"required":["organization"],"properties":{"organization":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  DirectoryTeamsResult:
    '{"type":["object"],"additionalProperties":false,"required":["teams","complete"],"properties":{"teams":{"type":["array"],"maxItems":1000,"items":{"$ref":"DirectoryTeam"}},"complete":{"type":["boolean"]}}}',
  DocChangeParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"liveId":{"$ref":"DocLiveId"},"data":{"type":["string"],"minLength":0,"maxLength":43692},"piece":{"type":["integer"],"minimum":0,"maximum":511},"more":{"type":["boolean"]}},"required":["liveId","data","piece"]}',
  DocChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"seq":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":[]}',
  DocChanged:
    '{"type":["object"],"additionalProperties":false,"properties":{"liveId":{"$ref":"DocLiveId"},"seq":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"data":{"type":["string"],"minLength":0,"maxLength":43692},"more":{"type":["boolean"]},"by":{"$ref":"DocPerson"}},"required":["liveId","seq","data","by"]}',
  DocDoneParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"liveId":{"$ref":"DocLiveId"}},"required":["liveId"]}',
  DocDoneResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"version":{"$ref":"ArtifactVersion"}},"required":["version"]}',
  DocEndReason: '{"type":["string"],"enum":["access_ended","removed","behind","reload"]}',
  DocEnded:
    '{"type":["object"],"additionalProperties":false,"properties":{"liveId":{"$ref":"DocLiveId"},"reason":{"$ref":"DocEndReason"}},"required":["liveId","reason"]}',
  DocErrorCode:
    '{"type":["string"],"enum":["not_available_yet","invalid_request","artifact_not_found","not_a_document","read_only","missing_changes","invalid_change","too_large","live_full","live_ended","version_cap","temporarily_unavailable","audit_unavailable"]}',
  DocJoinParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"have":{"type":["string"],"minLength":0,"maxLength":43692}},"required":["artifactId"]}',
  DocJoinResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"liveId":{"$ref":"DocLiveId"},"writerId":{"type":["integer"],"minimum":0,"maximum":4294967295},"canWrite":{"type":["boolean"]},"head":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"parts":{"type":["integer"],"minimum":0,"maximum":512}},"required":["liveId","writerId","canWrite","head","parts"]}',
  DocLeaveParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"liveId":{"$ref":"DocLiveId"}},"required":["liveId"]}',
  DocLiveId:
    '{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"}',
  DocPartParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"liveId":{"$ref":"DocLiveId"},"part":{"type":["integer"],"minimum":0,"maximum":511}},"required":["liveId","part"]}',
  DocPartResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"data":{"type":["string"],"minLength":0,"maxLength":43692}},"required":["data"]}',
  DocPerson:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"DocPersonKind"},"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":256},"person":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["kind","name"]}',
  DocPersonKind: '{"type":["string"],"enum":["person","agent","invited","guest"]}',
  DocPresence:
    '{"type":["object"],"additionalProperties":false,"properties":{"liveId":{"$ref":"DocLiveId"},"writerId":{"type":["integer"],"minimum":0,"maximum":4294967295},"by":{"$ref":"DocPerson"},"here":{"type":["boolean"]},"data":{"type":["string"],"minLength":0,"maxLength":1368}},"required":["liveId","writerId","by","here"]}',
  DocPresenceParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"liveId":{"$ref":"DocLiveId"},"data":{"type":["string"],"minLength":0,"maxLength":1368}},"required":["liveId","data"]}',
  ElicitationForwardingSupport:
    '{"type":["string"],"enum":["unknown","unsupported","supported_with_correlated_round_trip"]}',
  EmptyResult:
    '{"type":["object"],"additionalProperties":false,"properties":{},"required":[]}',
  EnterpriseAdminErrorCode:
    '{"type":["string"],"enum":["enterprise_refused","enterprise_sign_in_required","revision_conflict"]}',
  EnterpriseAdminsSetParams:
    '{"type":["object"],"additionalProperties":false,"required":["admins","expectedRevision"],"properties":{"admins":{"type":["array"],"minItems":1,"maxItems":64,"items":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}},"expectedRevision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"idToken":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192}}}',
  EnterpriseErrorCode:
    '{"type":["string"],"enum":["enterprise_not_configured","enterprise_unavailable"]}',
  EnterpriseIdentitySource:
    '{"type":["object"],"additionalProperties":false,"required":["issuer","client","membership"],"properties":{"issuer":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"client":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"membership":{"$ref":"EnterpriseMembershipSource"}}}',
  EnterpriseInspectInviteResult:
    '{"type":["object"],"additionalProperties":false,"required":["enterprise","enterpriseName","organizationName","expiresAtMs","authorityOrigin","fingerprint"],"properties":{"enterprise":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"enterpriseName":{"type":["string"],"minLength":1,"maxLength":64},"organizationName":{"type":["string"],"minLength":1,"maxLength":64},"expiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"authorityOrigin":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"fingerprint":{"type":["string"],"minLength":19,"maxLength":19}}}',
  EnterpriseInviteIssuer:
    '{"type":["object"],"additionalProperties":false,"required":["person","name"],"properties":{"person":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"name":{"type":["string"],"minLength":1,"maxLength":128}}}',
  EnterpriseInviteParams:
    '{"type":["object"],"additionalProperties":false,"required":["organizationName","expiresAtMs","expectedRevision"],"properties":{"organizationName":{"type":["string"],"minLength":1,"maxLength":64},"expiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"expectedRevision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"idToken":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192}}}',
  EnterpriseInviteResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","invite","token","fingerprint","expiresAtMs"],"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"invite":{"type":["string"],"minLength":26,"maxLength":26},"token":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"fingerprint":{"type":["string"],"minLength":19,"maxLength":19},"expiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  EnterpriseInvitesResult:
    '{"type":["object"],"additionalProperties":false,"required":["invites","complete"],"properties":{"invites":{"type":["array"],"maxItems":256,"items":{"$ref":"EnterpriseOpenInvite"}},"complete":{"type":["boolean"]}}}',
  EnterpriseJoinErrorCode:
    '{"type":["string"],"enum":["invite_token_invalid","enterprise_refused"]}',
  EnterpriseJoinResult:
    '{"type":["object"],"additionalProperties":false,"required":["state","enterprise","revision"],"properties":{"state":{"type":["string"],"enum":["joined"]},"enterprise":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}}}',
  EnterpriseLeaveErrorCode:
    '{"type":["string"],"enum":["enterprise_of_one","enterprise_refused","enterprise_publication_too_large"]}',
  EnterpriseLeaveResult:
    '{"type":["object"],"additionalProperties":false,"required":["state"],"properties":{"state":{"type":["string"],"enum":["leaving"]}}}',
  EnterpriseMembershipSource:
    '{"type":["string"],"enum":["token_claim","roster","feed","listing"]}',
  EnterpriseOpenInvite:
    '{"type":["object"],"additionalProperties":false,"required":["invite","organizationName","issuedBy","expiresAtMs"],"properties":{"invite":{"type":["string"],"minLength":26,"maxLength":26},"organizationName":{"type":["string"],"minLength":1,"maxLength":64},"issuedBy":{"anyOf":[{"$ref":"EnterpriseInviteIssuer"},{"type":["null"]}]},"expiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  EnterpriseOrganization:
    '{"type":["object"],"additionalProperties":false,"required":["organizationId","name","state","yours"],"properties":{"organizationId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":64},"state":{"type":["string"],"enum":["joined","leaving","left"]},"yours":{"type":["boolean"]}}}',
  EnterprisePeopleOrg:
    '{"type":["object"],"additionalProperties":false,"required":["organization","name"],"properties":{"organization":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":64}}}',
  EnterprisePeopleParams:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"query":{"type":["string"],"maxLength":256,"x-utf8MaxBytes":256},"after":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"standing":{"type":["string"],"enum":["active","suspended","removed"]}}}',
  EnterprisePeoplePerson:
    '{"type":["object"],"additionalProperties":false,"required":["person","name","email","standing","organizations"],"properties":{"person":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"name":{"type":["string"],"minLength":1,"maxLength":64},"email":{"type":["string","null"],"minLength":1,"maxLength":254,"x-utf8MaxBytes":254},"standing":{"type":["string"],"enum":["active","suspended","removed"]},"organizations":{"type":["array"],"items":{"$ref":"EnterprisePeopleOrg"}}}}',
  EnterprisePeopleResult:
    '{"type":["object"],"additionalProperties":false,"required":["people","after"],"properties":{"people":{"type":["array"],"maxItems":32,"items":{"$ref":"EnterprisePeoplePerson"}},"after":{"type":["string","null"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}}}',
  EnterprisePersonRenameParams:
    '{"type":["object"],"additionalProperties":false,"required":["person","displayName","expectedRevision"],"properties":{"person":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"displayName":{"type":["string"],"minLength":1,"maxLength":64},"expectedRevision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"idToken":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192}}}',
  EnterprisePersonStandingParams:
    '{"type":["object"],"additionalProperties":false,"required":["person","expectedRevision"],"properties":{"person":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"expectedRevision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"idToken":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192}}}',
  EnterprisePrepareAdminParams:
    '{"type":["object"],"additionalProperties":false,"required":["method","params"],"properties":{"method":{"type":["string"],"enum":["enterprise.invite","enterprise.withdrawInvite","enterprise.removeOrg","enterprise.setPolicy","enterprise.setIdentity","enterprise.admins.set","enterprise.person.rename","enterprise.person.suspend","enterprise.person.remove","enterprise.person.restore"]},"params":{"$ref":"EnterprisePrepareAdminPayload"}}}',
  EnterprisePrepareAdminPayload:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"organizationName":{"type":["string"],"minLength":1,"maxLength":64},"expiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"invite":{"type":["string"],"minLength":26,"maxLength":26},"organization":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"policy":{"$ref":"OrgRule"},"identity":{"$ref":"EnterpriseIdentitySource"},"admins":{"type":["array"],"minItems":1,"maxItems":64,"items":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}},"person":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"displayName":{"type":["string"],"minLength":1,"maxLength":64}}}',
  EnterprisePrepareAdminResult:
    '{"type":["object"],"additionalProperties":false,"required":["expectedRevision","nonce","issuer","clientId"],"properties":{"expectedRevision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"nonce":{"type":["string","null"],"minLength":43,"maxLength":43},"issuer":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"clientId":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255}}}',
  EnterpriseRemoveOrgParams:
    '{"type":["object"],"additionalProperties":false,"required":["organization","expectedRevision"],"properties":{"organization":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"expectedRevision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"idToken":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192}}}',
  EnterpriseRevisionResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision"],"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}}}',
  EnterpriseRole: '{"type":["string"],"enum":["admin","member"]}',
  EnterpriseSetIdentityParams:
    '{"type":["object"],"additionalProperties":false,"required":["identity","expectedRevision"],"properties":{"identity":{"$ref":"EnterpriseIdentitySource"},"expectedRevision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"idToken":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192}}}',
  EnterpriseSetPolicyParams:
    '{"type":["object"],"additionalProperties":false,"required":["policy","expectedRevision"],"properties":{"policy":{"$ref":"OrgRule"},"expectedRevision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"idToken":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192}}}',
  EnterpriseStatusResult:
    '{"type":["object"],"additionalProperties":false,"required":["enterpriseId","name","ofOne","role","organizations","complete","view"],"properties":{"enterpriseId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"name":{"type":["string"],"minLength":1,"maxLength":64},"ofOne":{"type":["boolean"]},"role":{"anyOf":[{"$ref":"EnterpriseRole"},{"type":["null"]}]},"organizations":{"type":["array"],"maxItems":1000,"items":{"$ref":"EnterpriseOrganization"}},"complete":{"type":["boolean"]},"view":{"$ref":"EnterpriseViewAge"}}}',
  EnterpriseTokenParams:
    '{"type":["object"],"additionalProperties":false,"required":["token"],"properties":{"token":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096}}}',
  EnterpriseViewAge:
    '{"type":["object"],"additionalProperties":false,"required":["revision","issuedAtMs","ageMs","maxAgeMs","fresh"],"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"issuedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"ageMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"maxAgeMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"fresh":{"type":["boolean"]}}}',
  EnterpriseWithdrawInviteParams:
    '{"type":["object"],"additionalProperties":false,"required":["invite","expectedRevision"],"properties":{"invite":{"type":["string"],"minLength":26,"maxLength":26},"expectedRevision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"idToken":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192}}}',
  ExistingCredentialResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"credential":{"$ref":"ProductCredentialMetadata"},"secretUnavailable":{"type":["boolean"],"const":true}},"required":["credential","secretUnavailable"]}',
  FileLines:
    '{"type":["object"],"additionalProperties":false,"properties":{"start":{"type":["integer"],"minimum":1},"end":{"type":["integer"],"minimum":1}},"required":["start","end"]}',
  FileRef:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"$ref":"ChangesPath"},"lines":{"$ref":"FileLines"}},"required":["path"]}',
  FolderChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"folder":{"$ref":"FolderPlacement"}},"required":["requestId","folder"]}',
  FolderCreateParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f/]+$"},"place":{"$ref":"ArtifactPlace"}},"required":["requestId","name","place"]}',
  FolderDeleteParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"folderId":{"$ref":"ArtifactFolderId"}},"required":["requestId","folderId"]}',
  FolderListParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"channelId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"cursor":{"$ref":"ListCursor"}},"required":[]}',
  FolderListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"folders":{"type":["array"],"maxItems":50,"items":{"$ref":"ArtifactFolder"}},"next":{"$ref":"ListCursor"}},"required":["folders"]}',
  FolderMoveParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"folderId":{"$ref":"ArtifactFolderId"},"place":{"$ref":"ArtifactPlace"}},"required":["requestId","folderId","place"]}',
  FolderPlacement:
    '{"type":["object"],"additionalProperties":false,"properties":{"folderId":{"$ref":"ArtifactFolderId"},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f/]+$"},"place":{"$ref":"ArtifactPlace"},"change":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["folderId","name","place","change"]}',
  FolderRenameParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"folderId":{"$ref":"ArtifactFolderId"},"expectedName":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f/]+$"},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f/]+$"}},"required":["requestId","folderId","expectedName","name"]}',
  GatewayEpoch:
    '{"type":["string"],"pattern":"^[0-9a-f]{32}$","minLength":32,"maxLength":32,"x-utf8MaxBytes":32}',
  GithubAccount:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["integer"],"minimum":0},"login":{"type":["string"],"minLength":1,"maxLength":256}},"required":["id","login"]}',
  GithubAddCommentParams:
    '{"type":["object"],"additionalProperties":false,"required":["repository","number","body"],"properties":{"repository":{"type":["string"],"minLength":3,"maxLength":140,"pattern":"^[A-Za-z0-9][A-Za-z0-9-]{0,38}/[A-Za-z0-9._-]{1,100}$"},"number":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"body":{"type":["string"],"minLength":1,"maxLength":8192}}}',
  GithubAddCommentResult:
    '{"type":["object"],"additionalProperties":false,"required":["comment"],"properties":{"comment":{"$ref":"GithubFeedComment"}}}',
  GithubAppReadParams: '{"type":["object"],"additionalProperties":false,"properties":{}}',
  GithubAppReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"registered":{"type":["boolean"]},"appId":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"slug":{"type":["string"],"minLength":1,"maxLength":100},"owner":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"installUrl":{"type":["string"],"maxLength":4096}},"required":["registered"]}',
  GithubAppRegisterParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"githubOrganization":{"type":["string"],"pattern":"^[A-Za-z0-9](?:[A-Za-z0-9-]{0,38})$"}},"required":["requestId"]}',
  GithubAppRegisterResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"status":{"type":["string"],"enum":["pending","registered"]},"startUrl":{"type":["string"],"maxLength":4096},"deadlineMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["status"]}',
  GithubCode:
    '{"type":["object"],"additionalProperties":false,"properties":{"userCode":{"type":["string"],"minLength":1,"maxLength":64},"verificationUri":{"type":["string"],"minLength":1,"maxLength":2048},"expiresInSeconds":{"type":["integer"],"minimum":0}},"required":["userCode","verificationUri","expiresInSeconds"]}',
  GithubCommentsParams:
    '{"type":["object"],"additionalProperties":false,"required":["repository","number"],"properties":{"repository":{"type":["string"],"minLength":3,"maxLength":140,"pattern":"^[A-Za-z0-9][A-Za-z0-9-]{0,38}/[A-Za-z0-9._-]{1,100}$"},"number":{"type":["integer"],"minimum":1,"maximum":9007199254740991}}}',
  GithubCommentsResult:
    '{"type":["object"],"additionalProperties":false,"required":["comments","truncated"],"properties":{"comments":{"type":["array"],"maxItems":100,"items":{"$ref":"GithubFeedComment"}},"truncated":{"type":["boolean"]}}}',
  GithubConnectEnd:
    '{"type":["string"],"enum":["expired","denied","cancelled","rejected","unreachable","store_unavailable","audit_unavailable"]}',
  GithubConnectState:
    '{"type":["string"],"enum":["signed_out","connecting","connected"]}',
  GithubConnection:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"GithubConnectState"},"liveEvents":{"$ref":"GithubLiveEvents"},"account":{"$ref":"GithubAccount"},"code":{"$ref":"GithubCode"},"last":{"$ref":"GithubConnectEnd"},"unrecorded":{"type":["boolean"],"const":true},"installUrl":{"type":["string"],"minLength":1,"maxLength":2048}},"required":["state","installUrl"]}',
  GithubErrorCode:
    '{"type":["string"],"enum":["github_not_configured","github_unreachable","github_rejected","github_storage_unavailable","github_audit_unavailable","github_live_unavailable","github_live_capacity","vault_locked","github_not_connected"]}',
  GithubFeedCheckRun:
    '{"type":["object"],"additionalProperties":false,"required":["name","status","detail"],"properties":{"name":{"type":["string"],"minLength":1,"maxLength":256},"status":{"type":["string"],"enum":["pass","fail","pending"]},"detail":{"type":["string"],"maxLength":512},"durationSeconds":{"type":["integer"],"minimum":0,"maximum":864000},"url":{"type":["string"],"minLength":1,"maxLength":2048}}}',
  GithubFeedComment:
    '{"type":["object"],"additionalProperties":false,"required":["id","author","body","createdAtMs","updatedAtMs","url"],"properties":{"id":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"author":{"type":["string"],"minLength":1,"maxLength":256},"authorAvatarUrl":{"type":["string"],"minLength":1,"maxLength":2048},"body":{"type":["string"],"maxLength":8192},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"url":{"type":["string"],"minLength":1,"maxLength":2048},"likesCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  GithubFeedIssue:
    '{"type":["object"],"additionalProperties":false,"required":["number","repository","title","body","state","labels","author","comments","createdAtMs","updatedAtMs","url"],"properties":{"number":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"repository":{"type":["string"],"minLength":3,"maxLength":140},"title":{"type":["string"],"minLength":1,"maxLength":512},"body":{"type":["string"],"maxLength":4096},"state":{"type":["string"],"enum":["open","closed"]},"labels":{"type":["array"],"maxItems":32,"items":{"type":["string"],"minLength":1,"maxLength":100}},"assignee":{"type":["string"],"minLength":1,"maxLength":256},"author":{"type":["string"],"minLength":1,"maxLength":256},"comments":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"linkedPr":{"type":["string"],"minLength":5,"maxLength":160},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"url":{"type":["string"],"minLength":1,"maxLength":2048}}}',
  GithubFeedParams:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"repositories":{"type":["array"],"maxItems":64,"items":{"type":["string"],"minLength":3,"maxLength":140,"pattern":"^[A-Za-z0-9][A-Za-z0-9-]{0,38}/[A-Za-z0-9._-]{1,100}$"}}}}',
  GithubFeedPull:
    '{"type":["object"],"additionalProperties":false,"required":["number","repository","title","body","state","review","reviewers","checks","checkRuns","author","branch","base","additions","deletions","hasConflicts","comments","labels","createdAtMs","updatedAtMs","url"],"properties":{"number":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"repository":{"type":["string"],"minLength":3,"maxLength":140},"title":{"type":["string"],"minLength":1,"maxLength":512},"body":{"type":["string"],"maxLength":4096},"state":{"type":["string"],"enum":["open","draft","merged","closed"]},"review":{"type":["string"],"enum":["required","changes","approved"]},"reviewers":{"type":["array"],"maxItems":32,"items":{"type":["string"],"minLength":1,"maxLength":256}},"checks":{"type":["string"],"enum":["pass","fail","pending"]},"checkRuns":{"type":["array"],"maxItems":64,"items":{"$ref":"GithubFeedCheckRun"}},"author":{"type":["string"],"minLength":1,"maxLength":256},"branch":{"type":["string"],"minLength":1,"maxLength":256},"base":{"type":["string"],"minLength":1,"maxLength":256},"additions":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"deletions":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"linkedIssue":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"hasConflicts":{"type":["boolean"]},"comments":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"labels":{"type":["array"],"maxItems":32,"items":{"type":["string"],"minLength":1,"maxLength":100}},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"url":{"type":["string"],"minLength":1,"maxLength":2048}}}',
  GithubFeedResult:
    '{"type":["object"],"additionalProperties":false,"required":["viewerLogin","repositories","issues","pullRequests","truncated","fetchedAtMs"],"properties":{"viewerLogin":{"type":["string"],"minLength":1,"maxLength":256},"repositories":{"type":["array"],"maxItems":64,"items":{"type":["string"],"minLength":3,"maxLength":140}},"issues":{"type":["array"],"maxItems":300,"items":{"$ref":"GithubFeedIssue"}},"pullRequests":{"type":["array"],"maxItems":300,"items":{"$ref":"GithubFeedPull"}},"truncated":{"type":["boolean"]},"fetchedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  GithubLiveEvents:
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"repositories":{"type":["integer"],"minimum":0,"maximum":16},"gaps":{"type":["integer"],"minimum":0,"maximum":16}},"required":["enabled","repositories","gaps"]}',
  GithubLiveEventsParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"acceptGaps":{"type":["boolean"]}},"required":["enabled"]}',
  GithubReactCommentParams:
    '{"type":["object"],"additionalProperties":false,"required":["repository","commentId","content"],"properties":{"repository":{"type":["string"],"minLength":3,"maxLength":140,"pattern":"^[A-Za-z0-9][A-Za-z0-9-]{0,38}/[A-Za-z0-9._-]{1,100}$"},"commentId":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"content":{"type":["string"],"enum":["+1","-1","laugh","confused","heart","hooray","rocket","eyes"]}}}',
  GithubReactCommentResult:
    '{"type":["object"],"additionalProperties":false,"required":["id","content","created"],"properties":{"id":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"content":{"type":["string"],"minLength":1,"maxLength":32},"created":{"type":["boolean"]}}}',
  GithubRepositoriesResult:
    '{"type":["object"],"additionalProperties":false,"required":["repositories","complete","installUrl"],"properties":{"repositories":{"type":["array"],"maxItems":1000,"items":{"$ref":"GithubRepository"}},"complete":{"type":["boolean"]},"installUrl":{"type":["string"],"minLength":1,"maxLength":2048}}}',
  GithubRepository:
    '{"type":["object"],"additionalProperties":false,"required":["id","fullName","private","archived"],"properties":{"id":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"fullName":{"type":["string"],"minLength":3,"maxLength":140,"pattern":"^[A-Za-z0-9][A-Za-z0-9-]{0,38}/[A-Za-z0-9._-]{1,100}$"},"private":{"type":["boolean"]},"archived":{"type":["boolean"]}}}',
  GithubUnreactCommentParams:
    '{"type":["object"],"additionalProperties":false,"required":["repository","commentId","reactionId"],"properties":{"repository":{"type":["string"],"minLength":3,"maxLength":140,"pattern":"^[A-Za-z0-9][A-Za-z0-9-]{0,38}/[A-Za-z0-9._-]{1,100}$"},"commentId":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"reactionId":{"type":["integer"],"minimum":1,"maximum":9007199254740991}}}',
  GithubUnreactCommentResult:
    '{"type":["object"],"additionalProperties":false,"required":["removed"],"properties":{"removed":{"type":["boolean"]}}}',
  GrantFrameEntry:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"absent":{"type":["boolean"]},"capabilities":{"type":["string"],"enum":["read","comment","use"]},"policyRevision":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20}},"required":["conversationId","absent"]}',
  GrantStreamCursor:
    '{"type":["object"],"additionalProperties":false,"properties":{"incarnation":{"type":["string"],"minLength":1,"maxLength":128},"position":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20}},"required":["incarnation","position"]}',
  GrantsChanged:
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"cursor":{"$ref":"GrantStreamCursor"},"complete":{"type":["boolean"]},"replaces":{"type":["boolean"]},"snapshotId":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^[1-9][0-9]{0,19}$"},"grants":{"type":["array"],"items":{"$ref":"GrantFrameEntry"}}},"required":["subscriptionId","cursor","complete","replaces","grants"]}',
  GrantsPageParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"snapshotId":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^[1-9][0-9]{0,19}$"},"after":{"$ref":"GrantStreamCursor"}},"required":["subscriptionId","snapshotId"]}',
  GrantsSubscribeParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"after":{"$ref":"GrantStreamCursor"},"requestLivePage":{"type":["boolean"]}},"required":[]}',
  GrantsSubscribeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"livePage":{"type":["boolean"]}},"required":["subscriptionId"]}',
  GrantsUnsubscribeParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"}},"required":["subscriptionId"]}',
  GroupChangeResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","groupId"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  GroupCreateParams:
    '{"type":["object"],"additionalProperties":false,"required":["revision","parentId","name"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"parentId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":80}}}',
  GroupDeleteParams:
    '{"type":["object"],"additionalProperties":false,"required":["revision","groupId"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  GroupErrorCode:
    '{"type":["string"],"enum":["invalid_request","revision_conflict","group_not_found","group_parent_not_found","group_root_fixed","group_cycle","group_too_deep","group_has_children","group_owns_resources","group_has_shares","group_member_not_found","group_already_member","group_not_member","group_capacity","group_store_unavailable"]}',
  GroupListResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","groups"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"groups":{"type":["array"],"maxItems":64,"items":{"$ref":"GroupView"}}}}',
  GroupMemberParams:
    '{"type":["object"],"additionalProperties":false,"required":["revision","groupId","membershipId"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"membershipId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  GroupMemberView:
    '{"type":["object"],"additionalProperties":false,"required":["membershipId","principalId"],"properties":{"membershipId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"principalId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"displayName":{"$ref":"PersonName"}}}',
  GroupMembersParams:
    '{"type":["object"],"additionalProperties":false,"required":["groupId"],"properties":{"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  GroupMembersResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","groupId","members"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"members":{"type":["array"],"maxItems":32,"items":{"$ref":"GroupMemberView"}}}}',
  GroupMoveParams:
    '{"type":["object"],"additionalProperties":false,"required":["revision","groupId","parentId"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"parentId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  GroupRenameParams:
    '{"type":["object"],"additionalProperties":false,"required":["revision","groupId","name"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":80}}}',
  GroupRevisionConflictDetails:
    '{"type":["object"],"additionalProperties":false,"required":["revision"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  GroupView:
    '{"type":["object"],"additionalProperties":false,"required":["id","parentId","name","memberCount"],"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"parentId":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":80},"memberCount":{"type":["integer"],"minimum":0,"maximum":32}}}',
  GuestDialErrorCode:
    '{"type":["string"],"enum":["invalid_request","org_not_linked","guest_capacity","guest_unavailable","statement_malformed","statement_bad_signature","statement_wrong_kind","statement_unknown_signer","statement_other_organization","statement_other_gateway","statement_other_key","statement_not_yet_valid","statement_expired","statement_too_long"]}',
  GuestDialParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"gatewayKey":{"type":["string"],"pattern":"^[0-9a-f]{64}$"},"statement":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384}},"required":["gatewayKey","statement"]}',
  GuestDialResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"type":["string"],"pattern":"^/guest/[0-9a-f]{64}/session$"}},"required":["path"]}',
  GuestErrorCode:
    '{"type":["string"],"enum":["invalid_request","not_a_guest","guest_session_ended","statement_malformed","statement_bad_signature","statement_wrong_kind","statement_unknown_signer","statement_other_organization","statement_other_gateway","statement_other_key","statement_not_yet_valid","statement_expired","statement_too_long","statement_older"]}',
  GuestHangUpParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"gatewayKey":{"type":["string"],"pattern":"^[0-9a-f]{64}$"}},"required":["gatewayKey"]}',
  GuestKeyResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"guestKey":{"type":["string"],"pattern":"^[0-9a-f]{64}$"}},"required":["guestKey"]}',
  GuestRefreshParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"statement":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384}},"required":["statement"]}',
  GuestRefreshResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"untilMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["untilMs"]}',
  GuidePart:
    '{"type":["object"],"additionalProperties":false,"properties":{"title":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":480},"body":{"type":["string"],"minLength":1,"maxLength":4000,"x-utf8MaxBytes":16000},"files":{"type":["array"],"items":{"$ref":"FileRef"},"maxItems":2000,"minItems":1}},"required":["title","body","files"]}',
  IdentityProviderDiscovery:
    '{"type":["object"],"additionalProperties":false,"properties":{"issuer":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"clientId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"audience":{"type":["string"],"minLength":1,"maxLength":63,"pattern":"^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$"},"scopes":{"type":["array"],"minItems":1,"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":128}},"authorizeParameters":{"type":["array"],"maxItems":8,"items":{"$ref":"AuthorizeParameter"}},"presentedToken":{"type":["string"],"enum":["id_token","access_token"]}},"required":["issuer","clientId","audience","scopes","presentedToken"]}',
  ImageAttachment:
    '{"type":["object"],"additionalProperties":false,"properties":{"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mimeType":{"type":["string"],"enum":["image/png","image/jpeg","image/gif","image/webp"]},"size":{"type":["integer"],"minimum":1,"maximum":5242880}},"required":["digest","mimeType","size"]}',
  IncomingElicitationSupport:
    '{"type":["string"],"enum":["unknown","unsupported","supported_with_correlated_round_trip"]}',
  InstalledApp:
    '{"type":["object"],"additionalProperties":false,"properties":{"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"packageVersion":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"digest":{"$ref":"AppDigest"},"source":{"$ref":"AppSource"},"views":{"type":["array"],"items":{"$ref":"AppView"},"maxItems":4},"commands":{"type":["array"],"items":{"$ref":"AppCommand"},"maxItems":8},"conversations":{"type":["integer"],"minimum":0},"running":{"type":["integer"],"minimum":0},"mountedSidebar":{"type":["boolean"]},"setup":{"$ref":"AppSetupView"}},"required":["appId","packageVersion","digest","views","commands"]}',
  Issue:
    '{"type":["object"],"additionalProperties":false,"required":["issueId","number","projectId","title","description","status","priority","labels","external","createdBy","createdAt","updatedAt","version","helpers","changeSeq","childCount","doneChildren","entryCount","lastEntryAt"],"properties":{"issueId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"number":{"type":["integer"],"minimum":1,"maximum":4294967295},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"description":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"descriptionCut":{"type":["boolean"],"enum":[true]},"descriptionSourceBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"status":{"$ref":"IssueStatus"},"priority":{"$ref":"IssuePriority"},"labels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"parentId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"external":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueExternal"}},"mirrorOf":{"$ref":"IssueExternal"},"createdBy":{"$ref":"IssueActor"},"createdAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"version":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"changeSeq":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lead":{"$ref":"IssueAssignment"},"helpers":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueAssignment"}},"childCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"doneChildren":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"entryCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastEntryAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueActor:
    '{"type":["object"],"additionalProperties":false,"required":["kind","id"],"properties":{"kind":{"type":["string"],"enum":["person","app","thread","tracker"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"person":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"allOf":[{"if":{"properties":{"kind":{"const":"app"}},"required":["kind"]},"then":{"required":["person"]},"else":{"not":{"required":["person"]}}}]}',
  IssueAssignment:
    '{"type":["object"],"additionalProperties":false,"required":["threadId","startedAt"],"properties":{"threadId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"startedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueCard:
    '{"type":["object"],"additionalProperties":false,"required":["issueId","number","projectId","title","status","priority","labels","external","createdBy","createdAt","updatedAt","version","helpers","changeSeq","childCount","doneChildren","descriptionBytes","helperCount","entryCount","lastEntryAt"],"properties":{"issueId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"number":{"type":["integer"],"minimum":1,"maximum":4294967295},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"descriptionBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"status":{"$ref":"IssueStatus"},"priority":{"$ref":"IssuePriority"},"labels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"parentId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"external":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueExternal"}},"mirrorOf":{"$ref":"IssueExternal"},"createdBy":{"$ref":"IssueActor"},"createdAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"version":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"changeSeq":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lead":{"$ref":"IssueAssignment"},"helpers":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueAssignment"}},"childCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"doneChildren":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"helperCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"entryCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastEntryAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueChanged:
    '{"type":["object"],"additionalProperties":false,"required":["subscriptionId","after","cursor","issues"],"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"after":{"$ref":"IssueCursor"},"cursor":{"$ref":"IssueCursor"},"issues":{"type":["array"],"minItems":1,"maxItems":64,"items":{"$ref":"IssueCard"}}}}',
  IssueCommentParams:
    '{"type":["object"],"additionalProperties":false,"required":["issue","body"],"properties":{"owner":{"$ref":"WorkOwner"},"issue":{"type":["string"],"minLength":1,"maxLength":36,"pattern":"^(iss_[0-9a-f]{32}|[1-9][0-9]{0,8})$"},"body":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"intent":{"$ref":"IssueIntent"}}}',
  IssueCommentResult:
    '{"type":["object"],"additionalProperties":false,"required":["entryId","issueId","at"],"properties":{"entryId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^ent_[0-9a-f]{32}$"},"issueId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"at":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueCounts:
    '{"type":["object"],"additionalProperties":false,"required":["subscriptionId","projects"],"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"projects":{"type":["array"],"maxItems":1024,"items":{"$ref":"IssueProjectCount"}}}}',
  IssueCreateParams:
    '{"type":["object"],"additionalProperties":false,"required":["projectId","title"],"properties":{"owner":{"$ref":"WorkOwner"},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"description":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"priority":{"$ref":"IssuePriority"},"labels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"parent":{"type":["string"],"minLength":1,"maxLength":36,"pattern":"^(iss_[0-9a-f]{32}|[1-9][0-9]{0,8})$"},"external":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueExternal"}},"leadThreadId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"startLead":{"$ref":"IssueStartLead"}}}',
  IssueCreateResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  IssueCursor:
    '{"type":["object"],"additionalProperties":false,"required":["incarnation","changeSeq"],"properties":{"incarnation":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]{1,64}$"},"changeSeq":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueDecision:
    '{"type":["object"],"additionalProperties":false,"required":["threadId","decisionId"],"properties":{"threadId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"decisionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  IssueEntry:
    '{"type":["object"],"additionalProperties":false,"required":["entryId","at","author","kind"],"properties":{"entryId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^ent_[0-9a-f]{32}$"},"at":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"author":{"$ref":"IssueActor"},"kind":{"type":["string"],"enum":["comment","event"]},"body":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"bodyBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"bodyCut":{"type":["boolean"],"enum":[true]},"intent":{"$ref":"IssueIntent"},"decision":{"$ref":"IssueDecision"},"event":{"$ref":"IssueEvent"}}}',
  IssueEntryAck:
    '{"type":["object"],"additionalProperties":false,"required":["entryId","issueId","at"],"properties":{"entryId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^ent_[0-9a-f]{32}$"},"issueId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"at":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueErrorCode:
    '{"type":["string"],"enum":["invalid_request","issue_not_found","issue_stale","issue_closed","issue_status_move","issue_already_there","issue_not_there","issue_unchanged","issue_own_parent","issue_too_many_links","issue_thread_not_found","issue_project_external","issue_project_not_external","issue_source_not_connected","issue_source_not_found","issue_source_unauthorized","issue_source_unreachable","issue_not_permitted","issues_unavailable","issue_parent_cycle","issue_parent_too_deep","issue_parent_other_project","issue_too_many_helpers","issue_mirror_field","issue_source_stale","issue_source_changed","issue_link_taken","issue_link_from_source","issue_source_pending","issue_source_rate_limited","issue_thread_not_started","issue_slot_closed","issue_slot_capacity"]}',
  IssueEvent:
    '{"type":["object"],"additionalProperties":false,"required":["change"],"properties":{"change":{"type":["string"],"enum":["opened","statusChanged","priorityChanged","titleChanged","descriptionChanged","labelsChanged","parentChanged","handedTo","leadRemoved","helperAdded","helperRemoved","linked","unlinked","subIssueOpened"]},"from":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"to":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"fromBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"toBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"fromCut":{"type":["boolean"],"enum":[true]},"toCut":{"type":["boolean"],"enum":[true]},"fromLabels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"toLabels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"threadId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"source":{"type":["string"],"enum":["github","provider"]},"reference":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"childId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"childNumber":{"type":["integer"],"minimum":1,"maximum":4294967295},"opened":{"$ref":"IssueOpenedValues"}}}',
  IssueExternal:
    '{"type":["object"],"additionalProperties":false,"required":["source","reference"],"properties":{"source":{"type":["string"],"enum":["github","provider"]},"reference":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  IssueGithubChanged:
    '{"type":["object"],"additionalProperties":false,"required":["subscriptionId","issueId"],"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"issueId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"}}}',
  IssueGithubCheck:
    '{"type":["object"],"additionalProperties":false,"required":["name","state"],"properties":{"name":{"type":["string"],"maxLength":256,"x-utf8MaxBytes":256,"minLength":1},"state":{"type":["string"],"enum":["passed","failed","running","queued","skipped"]},"seconds":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueGithubIssue:
    '{"type":["object"],"additionalProperties":false,"required":["reference","title","closed"],"properties":{"reference":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"maxLength":1024,"x-utf8MaxBytes":1024},"closed":{"type":["boolean"]}}}',
  IssueGithubPull:
    '{"type":["object"],"additionalProperties":false,"required":["reference","title","state","roll","commits","base","reviewers","review","checks","checksTruncated","checking"],"properties":{"reference":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"maxLength":1024,"x-utf8MaxBytes":1024},"state":{"type":["string"],"enum":["open","draft","merged","closed"]},"roll":{"type":["string"],"enum":["merged","failed","passed","running","noChecks"]},"commits":{"type":["integer"],"minimum":0,"maximum":1000000},"base":{"type":["string"],"maxLength":256,"x-utf8MaxBytes":256},"mergedBy":{"type":["string"],"minLength":1,"maxLength":39,"x-utf8MaxBytes":39},"conflicts":{"type":["boolean"]},"reviewers":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":39,"x-utf8MaxBytes":39}},"review":{"type":["string"],"enum":["none","commented","approved","changesRequested","unknown"]},"checks":{"type":["array"],"maxItems":50,"items":{"$ref":"IssueGithubCheck"}},"checksTruncated":{"type":["boolean"]},"checking":{"type":["boolean"]}}}',
  IssueGithubRefresh: '{"type":["string"],"enum":["cached","now"]}',
  IssueHandOffParams:
    '{"type":["object"],"additionalProperties":false,"required":["issue","version"],"properties":{"owner":{"$ref":"WorkOwner"},"issue":{"type":["string"],"minLength":1,"maxLength":36,"pattern":"^(iss_[0-9a-f]{32}|[1-9][0-9]{0,8})$"},"version":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"threadId":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"startLead":{"$ref":"IssueStartLead"}}}',
  IssueHandOffResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  IssueIntent:
    '{"type":["string"],"enum":["note","plan","update","question","review","done"]}',
  IssueLinkExternalParams:
    '{"type":["object"],"additionalProperties":false,"required":["issue","version","external","linked"],"properties":{"owner":{"$ref":"WorkOwner"},"issue":{"type":["string"],"minLength":1,"maxLength":36,"pattern":"^(iss_[0-9a-f]{32}|[1-9][0-9]{0,8})$"},"version":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"external":{"$ref":"IssueExternal"},"linked":{"type":["boolean"]}}}',
  IssueLinkExternalResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  IssueListParams:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"providerReviewsFor":{"type":["string"],"minLength":1},"providerDiscussionFor":{"type":["string"],"minLength":1},"providerSourceVersion":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"owner":{"$ref":"WorkOwner"},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"status":{"$ref":"IssueStatus"},"includeClosed":{"type":["boolean"]},"before":{"$ref":"IssueCursor"}}}',
  IssueListResult:
    '{"type":["object"],"additionalProperties":false,"required":["issues","head","more"],"properties":{"providerBoard":{"$ref":"ProviderBoard"},"issues":{"type":["array"],"maxItems":256,"items":{"$ref":"IssueCard"}},"before":{"$ref":"IssueCursor"},"head":{"$ref":"IssueCursor"},"more":{"type":["boolean"]},"restarted":{"type":["boolean"],"enum":[true]}}}',
  IssueOpenedValues:
    '{"type":["object"],"additionalProperties":false,"required":["title","description","descriptionBytes","status","priority","labels","external"],"properties":{"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"description":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"descriptionBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"descriptionCut":{"type":["boolean"],"enum":[true]},"status":{"$ref":"IssueStatus"},"priority":{"$ref":"IssuePriority"},"labels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"parentId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"external":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueExternal"}},"leadThreadId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  IssuePageCursor:
    '{"type":["object"],"additionalProperties":false,"required":["number"],"properties":{"number":{"type":["integer"],"minimum":1,"maximum":4294967295}}}',
  IssuePageParams:
    '{"type":["object"],"additionalProperties":false,"required":["subscriptionId"],"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"cursor":{"$ref":"IssuePageCursor"},"closedSince":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"parent":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"}}}',
  IssuePageResult:
    '{"type":["object"],"additionalProperties":false,"required":["issues","complete"],"properties":{"issues":{"type":["array"],"maxItems":256,"items":{"$ref":"IssueCard"}},"complete":{"type":["boolean"]},"cursor":{"$ref":"IssuePageCursor"}}}',
  IssuePriority: '{"type":["string"],"enum":["none","urgent","high","medium","low"]}',
  IssueProjectCount:
    '{"type":["object"],"additionalProperties":false,"required":["projectId","open"],"properties":{"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"open":{"type":["integer"],"minimum":0,"maximum":4294967295}}}',
  IssueReadGithubParams:
    '{"type":["object"],"additionalProperties":false,"required":["issue","refresh"],"properties":{"owner":{"$ref":"WorkOwner"},"issue":{"type":["string"],"minLength":1,"maxLength":36,"pattern":"^(iss_[0-9a-f]{32}|[1-9][0-9]{0,8})$"},"refresh":{"$ref":"IssueGithubRefresh"}}}',
  IssueReadGithubResult:
    '{"type":["object"],"additionalProperties":false,"required":["issueId","readAt","fresh","pullRequests","issues","truncated"],"properties":{"issueId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"readAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"fresh":{"type":["boolean"]},"retryAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"pullRequests":{"type":["array"],"maxItems":10,"items":{"$ref":"IssueGithubPull"}},"issues":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueGithubIssue"}},"truncated":{"type":["boolean"]}}}',
  IssueReadParams:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"owner":{"$ref":"WorkOwner"},"issue":{"type":["string"],"minLength":1,"maxLength":36,"pattern":"^(iss_[0-9a-f]{32}|[1-9][0-9]{0,8})$"},"before":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^ent_[0-9a-f]{32}$"}}}',
  IssueReadResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue","entries","moreEntries"],"properties":{"issue":{"$ref":"Issue"},"entries":{"type":["array"],"maxItems":100,"items":{"$ref":"IssueEntry"}},"moreEntries":{"type":["boolean"]}}}',
  IssueReadSourceParams:
    '{"type":["object"],"additionalProperties":false,"required":["projectId"],"properties":{"owner":{"$ref":"WorkOwner"},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"}}}',
  IssueReadTextParams:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"owner":{"$ref":"WorkOwner"},"issue":{"type":["string"],"minLength":1,"maxLength":36,"pattern":"^(iss_[0-9a-f]{32}|[1-9][0-9]{0,8})$"},"entryId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^ent_[0-9a-f]{32}$"},"field":{"type":["string"],"enum":["description","body","from","to"]}}}',
  IssueReadTextResult:
    '{"type":["object"],"additionalProperties":false,"required":["text","bytes"],"properties":{"text":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"bytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueSetHelperParams:
    '{"type":["object"],"additionalProperties":false,"required":["issue","version","threadId","helping"],"properties":{"owner":{"$ref":"WorkOwner"},"issue":{"type":["string"],"minLength":1,"maxLength":36,"pattern":"^(iss_[0-9a-f]{32}|[1-9][0-9]{0,8})$"},"version":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"threadId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"helping":{"type":["boolean"]}}}',
  IssueSetHelperResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  IssueSetSourceParams:
    '{"type":["object"],"additionalProperties":false,"required":["projectId","source"],"properties":{"owner":{"$ref":"WorkOwner"},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"source":{"$ref":"IssueSource"},"sourceVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueSetStatusParams:
    '{"type":["object"],"additionalProperties":false,"required":["issue","version","action"],"properties":{"owner":{"$ref":"WorkOwner"},"issue":{"type":["string"],"minLength":1,"maxLength":36,"pattern":"^(iss_[0-9a-f]{32}|[1-9][0-9]{0,8})$"},"version":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"action":{"type":["string"],"enum":["close","cancel","reopen","park","unpark"]}}}',
  IssueSetStatusResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  IssueSlotCall:
    '{"type":["object"],"additionalProperties":false,"required":["tool"],"properties":{"tool":{"type":["string"],"enum":["provider_comment","provider_react"]},"body":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"target":{"$ref":"IssueSlotReactionTarget"},"reaction":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32,"pattern":"^[a-z0-9_+-]{1,32}$"},"on":{"type":["boolean"]}}}',
  IssueSlotCallParams:
    '{"type":["object"],"additionalProperties":false,"required":["page","call"],"properties":{"owner":{"$ref":"WorkOwner"},"page":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"call":{"$ref":"IssueSlotCall"}}}',
  IssueSlotCallResult:
    '{"type":["object"],"additionalProperties":false,"required":["outcome"],"properties":{"outcome":{"type":["string"],"enum":["applied","pending","unknown"]},"comment":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512}}}',
  IssueSlotCloseParams:
    '{"type":["object"],"additionalProperties":false,"required":["page"],"properties":{"owner":{"$ref":"WorkOwner"},"page":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}}}',
  IssueSlotName: '{"type":["string"],"enum":["issue.details"]}',
  IssueSlotPage:
    '{"type":["object"],"additionalProperties":false,"required":["uri","html","inputJson"],"properties":{"uri":{"type":["string"],"minLength":7,"maxLength":2048,"x-utf8MaxBytes":2048,"pattern":"^ui://[^\\\\s]+$"},"html":{"type":["string"],"minLength":1,"maxLength":1048576,"x-utf8MaxBytes":1048576},"inputJson":{"type":["string"],"minLength":2,"maxLength":1048576,"x-utf8MaxBytes":1048576},"prefersBorder":{"type":["boolean"]}}}',
  IssueSlotParams:
    '{"type":["object"],"additionalProperties":false,"required":["issue","slot"],"properties":{"owner":{"$ref":"WorkOwner"},"issue":{"type":["string"],"minLength":1,"maxLength":36,"pattern":"^(iss_[0-9a-f]{32}|[1-9][0-9]{0,8})$"},"slot":{"$ref":"IssueSlotName"}}}',
  IssueSlotReactionTarget:
    '{"type":["object"],"additionalProperties":false,"required":["kind"],"properties":{"kind":{"type":["string"],"enum":["issue","comment"]},"comment":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512}}}',
  IssueSlotResult:
    '{"type":["object"],"additionalProperties":false,"required":["issueVersion","sourceVersion"],"properties":{"issueVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sourceVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"pageId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"page":{"$ref":"IssueSlotPage"},"transfer":{"$ref":"AppTransfer"}}}',
  IssueSource:
    '{"type":["object"],"additionalProperties":false,"required":["kind"],"properties":{"kind":{"type":["string"],"enum":["nessa","github","provider"]},"providerId":{"type":["string"],"minLength":1,"maxLength":2048},"repository":{"type":["string"],"minLength":3,"maxLength":140,"pattern":"^[A-Za-z0-9][A-Za-z0-9-]{0,38}/[A-Za-z0-9._-]{1,100}$"}}}',
  IssueSourceChanged:
    '{"type":["object"],"additionalProperties":false,"required":["subscriptionId","projectId","source","sync"],"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"source":{"$ref":"IssueSourceView"},"sync":{"$ref":"IssueSyncStatus"}}}',
  IssueSourceResult:
    '{"type":["object"],"additionalProperties":false,"required":["projectId","source","sync"],"properties":{"availableProvider":{"type":["string"],"minLength":1,"maxLength":2048},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"source":{"$ref":"IssueSourceView"},"sync":{"$ref":"IssueSyncStatus"}}}',
  IssueSourceView:
    '{"type":["object"],"additionalProperties":false,"required":["kind","state"],"properties":{"kind":{"type":["string"],"enum":["nessa","github","provider"]},"repository":{"type":["string"],"minLength":3,"maxLength":140,"pattern":"^[A-Za-z0-9][A-Za-z0-9-]{0,38}/[A-Za-z0-9._-]{1,100}$"},"repositoryId":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"state":{"type":["string"],"enum":["pending","armed"]}}}',
  IssueStartLead:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  IssueStatus:
    '{"type":["string"],"enum":["backlog","todo","working","review","done","canceled"]}',
  IssueSubscribeParams:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"owner":{"$ref":"WorkOwner"},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"after":{"$ref":"IssueCursor"}}}',
  IssueSubscribeResult:
    '{"type":["object"],"additionalProperties":false,"required":["subscriptionId","head","resumed"],"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"head":{"$ref":"IssueCursor"},"resumed":{"type":["boolean"]}}}',
  IssueSyncParams:
    '{"type":["object"],"additionalProperties":false,"required":["projectId"],"properties":{"providerSourceVersion":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"owner":{"$ref":"WorkOwner"},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"}}}',
  IssueSyncResult:
    '{"type":["object"],"additionalProperties":false,"required":["status"],"properties":{"status":{"$ref":"IssueSyncStatus"}}}',
  IssueSyncStatus:
    '{"type":["object"],"additionalProperties":false,"required":["state","sourceVersion"],"properties":{"state":{"type":["string"],"enum":["off","idle","syncing"]},"sourceVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastSyncedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastOutcome":{"type":["string"],"enum":["complete","paging","not_connected","unauthorized","not_found","unreachable","rate_limited","too_many_changes"]},"lastAttemptAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueUnsubscribeParams:
    '{"type":["object"],"additionalProperties":false,"required":["subscriptionId"],"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"}}}',
  IssueUpdateParams:
    '{"type":["object"],"additionalProperties":false,"required":["issue","version"],"properties":{"owner":{"$ref":"WorkOwner"},"issue":{"type":["string"],"minLength":1,"maxLength":36,"pattern":"^(iss_[0-9a-f]{32}|[1-9][0-9]{0,8})$"},"version":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"description":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"priority":{"$ref":"IssuePriority"},"labels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"parent":{"type":["string","null"],"minLength":1,"maxLength":36,"pattern":"^(iss_[0-9a-f]{32}|[1-9][0-9]{0,8})$"}}}',
  IssueUpdateResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  IssuedCredentialResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"credential":{"$ref":"ProductCredentialMetadata"},"secret":{"type":["string"],"minLength":1,"maxLength":16384}},"required":["credential","secret"]}',
  LibraryChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]}},"required":["requestId","applied"]}',
  LibraryErrorCode:
    '{"type":["string"],"enum":["not_available_yet","invalid_request","artifact_not_found","folder_not_found","project_not_found","conversation_not_found","stale_change","folder_cycle","different_owner","type_changed","library_limit_reached","artifact_storage_full","links_full","subscription_capacity","subscription_duplicate","unknown_subscription","request_conflict","attachment_cleanup_unavailable","library_storage_unavailable","library_audit_unavailable"]}',
  LinkedFile:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096,"pattern":"^(?:/(?!\\\\.{1,2}(?:/|$))[^/\\\\u0000-\\\\u001f\\\\u007f\\\\u0080-\\\\u009f]+)+$"}},"required":["path"]}',
  ListCursor:
    '{"type":["string"],"minLength":1,"maxLength":512,"pattern":"^[A-Za-z0-9_-]+$"}',
  McpAppReference:
    '{"type":["object"],"additionalProperties":false,"properties":{"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"toolId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"instanceId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["executionId","toolId","instanceId"]}',
  McpAuthorizationPhase:
    '{"type":["string"],"enum":["unauthenticated","consent_needed","pending_consent","ready","scope_required","authorization_incomplete","revoking","revocation_incomplete"]}',
  McpCallToolParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"app":{"$ref":"McpAppReference"},"server":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"tool":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"argumentsJson":{"type":["string"],"maxLength":32768,"x-utf8MaxBytes":32768}},"required":["conversationId","requestId","app","server","tool"]}',
  McpCallToolResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"resultJson":{"type":["string"],"minLength":2,"maxLength":57344,"x-utf8MaxBytes":57344}},"required":["resultJson"]}',
  McpInspectedTool:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"]},"readOnlyHint":{"type":["boolean"]},"destructiveHint":{"type":["boolean"]},"ui":{"$ref":"McpInspectedUi"}},"required":["name"]}',
  McpInspectedUi:
    '{"type":["object"],"additionalProperties":false,"properties":{"uri":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"csp":{"$ref":"McpUiCsp"},"permissions":{"$ref":"McpUiPermissions"}},"required":["uri","csp","permissions"]}',
  McpReadResourceParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"app":{"$ref":"McpAppReference"},"server":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"uri":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048}},"required":["conversationId","requestId","app","server","uri"]}',
  McpReadResourceResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"uri":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"mimeType":{"type":["string"],"const":"text/html;profile=mcp-app"},"size":{"type":["integer"],"minimum":0,"maximum":4194304},"sha256":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64},"ticket":{"type":["string"],"pattern":"^[A-Za-z0-9_-]{43}$","minLength":43,"maxLength":43},"expiresInMs":{"type":["integer"],"const":60000},"csp":{"$ref":"McpUiCsp"},"permissions":{"$ref":"McpUiPermissions"},"domain":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"prefersBorder":{"type":["boolean"]}},"required":["uri","mimeType","size","sha256","ticket","expiresInMs","csp","permissions"]}',
  McpReleaseAppParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"app":{"$ref":"McpAppReference"}},"required":["conversationId","requestId","app"]}',
  McpRemoteErrorDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["integer"],"minimum":-9007199254740991,"maximum":9007199254740991},"message":{"type":["string"],"maxLength":512,"x-utf8MaxBytes":2048}},"required":["code","message"]}',
  McpRemoteObservation:
    '{"type":["string"],"enum":["acknowledged","unsupported","unconfirmed"]}',
  McpSendMessageParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"app":{"$ref":"McpAppReference"},"server":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"text":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192}},"required":["conversationId","requestId","app","server","text"]}',
  McpSendMessageResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["executionId"]}',
  McpServerAuthorization:
    '{"type":["object"],"additionalProperties":false,"properties":{"phase":{"$ref":"McpAuthorizationPhase"},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"tokenExpired":{"type":["boolean"]},"refreshFailing":{"type":["boolean"]},"scopeRequired":{"type":["boolean"]},"remoteObservation":{"$ref":"McpRemoteObservation"},"domainsDigest":{"type":["string"]}},"required":["phase","generation","tokenExpired","refreshFailing","scopeRequired"]}',
  McpServerEnvEntry:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"]},"value":{"type":["string","null"]}},"required":["name","value"]}',
  McpServerInput:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"McpServerKind"},"name":{"type":["string"]},"command":{"type":["string"]},"args":{"type":["array"],"items":{"type":["string"]}},"env":{"type":["array"],"items":{"$ref":"McpServerEnvEntry"}},"enabled":{"type":["boolean"]},"url":{"type":["string"]}},"required":["kind","name","enabled"]}',
  McpServerKind: '{"type":["string"],"enum":["stdio","remote"]}',
  McpServerListEntry:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"McpServerKind"},"name":{"type":["string"]},"command":{"type":["string"]},"args":{"type":["array"],"items":{"type":["string"]}},"envNames":{"type":["array"],"items":{"type":["string"]}},"enabled":{"type":["boolean"]},"managed":{"type":["boolean"]},"id":{"type":["string"]},"url":{"type":["string"]},"authorization":{"$ref":"McpServerAuthorization"}},"required":["kind","name","enabled","managed"]}',
  McpServerProblemCode:
    '{"type":["string"],"enum":["too_many","duplicate_name","name","command","arguments","environment_name","reserved_environment_name","environment_value","environment_value_missing","environment_name_repeated","url","duplicate_server_id"]}',
  McpServersAuditUnavailableDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"applied":{"type":["boolean"]},"code":{"$ref":"McpServersErrorCode"}},"required":["applied"]}',
  McpServersAuthorizationHeldDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"applied":{"type":["boolean"]}},"required":["applied"]}',
  McpServersAuthorizeParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["string"]},"id":{"type":["string"]}},"required":["revision","id"]}',
  McpServersAuthorizeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"status":{"type":["string"],"enum":["not_required","pending_consent","ready"]},"attemptId":{"type":["string"]},"consentUrl":{"type":["string"]},"deadlineMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["status"]}',
  McpServersConfigTooLargeDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["string"]}},"required":["revision"]}',
  McpServersErrorCode:
    '{"type":["string"],"enum":["mcp_servers_not_configured","mcp_servers_invalid","mcp_servers_reserved_name","mcp_servers_not_found","mcp_servers_revision_conflict","mcp_servers_busy","mcp_servers_config_invalid","mcp_servers_config_too_large","mcp_servers_storage_unavailable","audit_unavailable","mcp_servers_stopping","mcp_server_start_failed","mcp_server_timed_out","mcp_server_gone","mcp_server_malformed","mcp_server_remote_error","mcp_server_unreachable","mcp_server_unauthorized","mcp_server_insufficient_scope","mcp_server_session_collision","mcp_servers_authorization_held","mcp_servers_store_unavailable","mcp_servers_registration_unsupported","mcp_servers_discovery_failed","mcp_servers_authorization_incomplete"]}',
  McpServersInspectCut: '{"type":["string"],"enum":["tools","ui","bytes","stopping"]}',
  McpServersInspectParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"]}},"required":["name"]}',
  McpServersInspectResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"complete":{"type":["boolean"]},"cut":{"$ref":"McpServersInspectCut"},"tools":{"type":["array"],"items":{"$ref":"McpInspectedTool"}}},"required":["complete","tools"]}',
  McpServersInvalidDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"problem":{"$ref":"McpServerProblemCode"},"server":{"type":["string"]},"name":{"type":["string"]}},"required":["problem"]}',
  McpServersListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"complete":{"type":["boolean"],"const":true},"revision":{"type":["string"]},"servers":{"type":["array"],"items":{"$ref":"McpServerListEntry"}}},"required":["complete","revision","servers"]}',
  McpServersRemoveParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["string"]},"name":{"type":["string"]}},"required":["revision","name"]}',
  McpServersRevisionConflictDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["string"]}},"required":["revision"]}',
  McpServersRevokeParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["string"]},"id":{"type":["string"]}},"required":["revision","id"]}',
  McpServersRevokeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"settled":{"type":["boolean"]},"localDrained":{"type":["boolean"]},"secretDeleted":{"type":["boolean"]},"remoteObservation":{"$ref":"McpRemoteObservation"},"evidenceAcknowledged":{"type":["boolean"]}},"required":["settled","localDrained","secretDeleted","evidenceAcknowledged"]}',
  McpServersSaveParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["string"]},"previousName":{"type":["string"]},"server":{"$ref":"McpServerInput"}},"required":["revision","server"]}',
  McpServersStorageUnavailableDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"applied":{"type":["boolean"]}},"required":["applied"]}',
  McpServersWriteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["string"]},"live":{"type":["boolean"]}},"required":["revision","live"]}',
  McpUiCsp:
    '{"type":["object"],"additionalProperties":false,"properties":{"connectDomains":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"maxItems":64},"resourceDomains":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"maxItems":64},"frameDomains":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"maxItems":64},"baseUriDomains":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"maxItems":64}},"required":["connectDomains","resourceDomains","frameDomains","baseUriDomains"]}',
  McpUiPermissions:
    '{"type":["object"],"additionalProperties":false,"properties":{"camera":{"type":["boolean"]},"microphone":{"type":["boolean"]},"geolocation":{"type":["boolean"]},"clipboardWrite":{"type":["boolean"]}},"required":["camera","microphone","geolocation","clipboardWrite"]}',
  McpUpdateModelContextParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"app":{"$ref":"McpAppReference"},"server":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"text":{"type":["string"],"maxLength":8192,"x-utf8MaxBytes":8192},"structuredContentJson":{"type":["string"],"maxLength":8192,"x-utf8MaxBytes":8192}},"required":["conversationId","requestId","app","server"]}',
  MembershipRole: '{"type":["string"],"enum":["admin","member"]}',
  MembershipSource: '{"type":["string"],"enum":["feed","listing","roster","token"]}',
  MembershipState: '{"type":["string"],"enum":["active","disabled"]}',
  ModelAccountChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["requestId","applied","revision"]}',
  ModelAccountClearKeyParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"provider":{"$ref":"ModelProviderName"}},"required":["requestId","revision","groupId","provider"]}',
  ModelAccountErrorCode:
    '{"type":["string"],"enum":["invalid_request","revision_conflict","group_not_found","model_key_rejected","model_provider_unanswered","model_account_store_unavailable"]}',
  ModelAccountParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["groupId"]}',
  ModelAccountRevisionConflictDetails:
    '{"type":["object"],"additionalProperties":false,"required":["revision"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  ModelAccountSetKeyParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"provider":{"$ref":"ModelProviderName"},"apiKey":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512}},"required":["requestId","revision","groupId","provider","apiKey"]}',
  ModelAccountView:
    '{"type":["object"],"additionalProperties":false,"properties":{"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"keys":{"type":["array"],"maxItems":2,"uniqueItems":true,"items":{"$ref":"ModelProviderName"}},"fallsBackToOrganization":{"type":["boolean"]}},"required":["groupId","revision","keys","fallsBackToOrganization"]}',
  ModelChange:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"status":{"type":["string"],"enum":["changing","recovery_required"]},"requestedModel":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["requestId","requestedModel","status"]}',
  ModelChangeEffect: '{"type":["string"],"enum":["subsequentResponses","nextTurn"]}',
  ModelProviderName: '{"type":["string"],"enum":["anthropic","openai"]}',
  ModelSwitchReportingSupport:
    '{"type":["string"],"enum":["unsupported_not_implemented","supported_after_validated_switch"]}',
  ModelUsageListParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"sinceMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"cursor":{"type":["string"],"maxLength":512},"limit":{"type":["integer"],"minimum":1,"maximum":500}},"required":[]}',
  ModelUsageListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"rows":{"type":["array"],"maxItems":500,"items":{"$ref":"ModelUsageRow"}},"cursor":{"type":["string"],"maxLength":512}},"required":["rows"]}',
  ModelUsageOutcome:
    '{"type":["string"],"enum":["settled","forfeit","refused_budget","refused_key_removed","provider_refused"]}',
  ModelUsageRow:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":36,"maxLength":36},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"runEpoch":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"storeIncarnation":{"type":["string"],"minLength":36,"maxLength":36},"providerRequestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"owningGroupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"initiatorId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"originKind":{"type":["string"],"enum":["person","grant","agent","resumed","continued","event","autoPick","app","internal"]},"payerKind":{"type":["string"],"enum":["team","organization"]},"payerId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"payerFallback":{"type":["boolean"]},"provider":{"$ref":"ModelProviderName"},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"usage":{"$ref":"ModelUsageTokens"},"costMicros":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"reservedMicros":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"priceVersion":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"outcome":{"$ref":"ModelUsageOutcome"},"admittedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"settledAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["requestId","conversationId","executionId","runEpoch","storeIncarnation","owningGroupId","initiatorId","originKind","payerKind","payerId","payerFallback","provider","costMicros","reservedMicros","priceVersion","outcome","admittedAtMs"]}',
  ModelUsageTokens:
    '{"type":["object"],"additionalProperties":false,"properties":{"uncachedInput":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"output":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"reasoning":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"cacheRead":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"cacheWrite5m":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"cacheWrite30m":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"cacheWrite1h":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"cacheWrite12h":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"unsplitInput":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"unsplitCeiling":{"type":["string"],"enum":["uncached","cacheWrite5m","cacheWrite30m","cacheWrite1h","cacheWrite12h"]},"serverToolUses":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["uncachedInput","output","reasoning","cacheRead","cacheWrite5m","cacheWrite30m","cacheWrite1h","cacheWrite12h","unsplitInput","serverToolUses"]}',
  NativeHookSuppressionSupport:
    '{"type":["string"],"enum":["unknown","unsupported","supported_for_user_configured_hooks"]}',
  NativeHooksAgent: '{"type":["string"],"enum":["claude","codex"]}',
  NativeHooksChoice: '{"type":["string"],"enum":["off","on"]}',
  NessaCloudAccount:
    '{"type":["object"],"additionalProperties":false,"required":["userId","tier","expiresAt"],"properties":{"userId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"username":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"email":{"type":["string"],"minLength":1,"maxLength":320,"x-utf8MaxBytes":320},"tier":{"$ref":"NessaCloudTier"},"expiresAt":{"type":["integer"],"minimum":1,"maximum":9007199254740991}}}',
  NessaCloudDeadLetter:
    '{"type":["object"],"additionalProperties":false,"required":["id","hookId","seq","receivedAt","reason"],"properties":{"id":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"hookId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"hookLabel":{"type":["string"],"minLength":1,"maxLength":80,"x-utf8MaxBytes":80},"provider":{"$ref":"NessaCloudHookProvider"},"seq":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"receivedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"reason":{"$ref":"NessaCloudDeadLetterReason"}}}',
  NessaCloudDeadLetterReason:
    '{"type":["string"],"enum":["unknown_hook","unknown_key","decryption_failed","invalid_envelope","missing_signature","duplicate_signature","invalid_signature","stale_timestamp","budget_exceeded","unauthorized_creator","conversation_unavailable"]}',
  NessaCloudDeadLettersResult:
    '{"type":["object"],"additionalProperties":false,"required":["items"],"properties":{"items":{"type":["array"],"maxItems":64,"items":{"$ref":"NessaCloudDeadLetter"}}}}',
  NessaCloudDirectoryState:
    '{"type":["object"],"additionalProperties":false,"required":["state"],"properties":{"state":{"type":["string"],"enum":["listed","notListed"]},"listedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"reason":{"type":["string"],"enum":["linkingOff","noRelay","failed","pending"]}}}',
  NessaCloudDismissDeadLetterParams:
    '{"type":["object"],"additionalProperties":false,"required":["id"],"properties":{"id":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}}}',
  NessaCloudErrorCode:
    '{"type":["string"],"enum":["vault_locked","nessa_cloud_not_configured","invalid_request","nessa_cloud_storage_unavailable","nessa_cloud_audit_unavailable","nessa_cloud_callback_unavailable"]}',
  NessaCloudHookCreateParams:
    '{"type":["object"],"additionalProperties":false,"required":["label","provider","conversationId"],"properties":{"label":{"type":["string"],"minLength":1,"maxLength":80,"x-utf8MaxBytes":80},"provider":{"$ref":"NessaCloudHookProvider"},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}}}',
  NessaCloudHookCreateResult:
    '{"type":["object"],"additionalProperties":false,"required":["hook","signingSecret","signatureHeader"],"properties":{"hook":{"$ref":"NessaCloudHookSummary"},"signingSecret":{"type":["string"],"minLength":32,"maxLength":128,"x-utf8MaxBytes":128},"signatureHeader":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}}}',
  NessaCloudHookProvider:
    '{"type":["string"],"enum":["github","github_app","linear","stripe","sentry","custom"]}',
  NessaCloudHookRevokeParams:
    '{"type":["object"],"additionalProperties":false,"required":["hookId"],"properties":{"hookId":{"type":["string"],"minLength":5,"maxLength":64,"x-utf8MaxBytes":64}}}',
  NessaCloudHookSummary:
    '{"type":["object"],"additionalProperties":false,"required":["hookId","label","provider","conversationId","url","createdAt","deliveredCount"],"properties":{"hookId":{"type":["string"],"minLength":5,"maxLength":64,"x-utf8MaxBytes":64},"label":{"type":["string"],"minLength":1,"maxLength":80,"x-utf8MaxBytes":80},"provider":{"$ref":"NessaCloudHookProvider"},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"url":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"createdAt":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"lastDeliveredAt":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"deliveredCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  NessaCloudHooksErrorCode:
    '{"type":["string"],"enum":["vault_locked","nessa_cloud_not_configured","nessa_cloud_not_connected","nessa_cloud_token_expired","invalid_request","hook_limit_reached","hook_not_found","dead_letter_not_found","conversation_not_found","conversation_forbidden","nessa_cloud_quota_exceeded","nessa_cloud_upstream_unavailable","nessa_cloud_storage_unavailable","nessa_cloud_audit_unavailable"]}',
  NessaCloudHooksListResult:
    '{"type":["object"],"additionalProperties":false,"required":["state","streamState","hooks"],"properties":{"state":{"type":["string"],"enum":["locked","disconnected","connected"]},"streamState":{"$ref":"NessaCloudHooksStreamState"},"hooks":{"type":["array"],"maxItems":100,"items":{"$ref":"NessaCloudHookSummary"}}}}',
  NessaCloudHooksQuotaResult:
    '{"type":["object"],"additionalProperties":false,"required":["tier","dailyIngestUsed","dailyIngestLimit","dailyEgressUsedBytes","dailyEgressLimitBytes","queuedEvents","queuedEventsLimit","queuedBytes","queuedBytesLimit"],"properties":{"tier":{"$ref":"NessaCloudTier"},"dailyIngestUsed":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"dailyIngestLimit":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"dailyEgressUsedBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"dailyEgressLimitBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"queuedEvents":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"queuedEventsLimit":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"queuedBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"queuedBytesLimit":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  NessaCloudHooksStreamState:
    '{"type":["string"],"enum":["idle","connecting","live","reconnecting"]}',
  NessaCloudProvider: '{"type":["string"],"enum":["google","apple","github","email"]}',
  NessaCloudSignInCause:
    '{"type":["string"],"enum":["denied","expired","rejected","vault_locked","nessa_cloud_storage_unavailable","nessa_cloud_audit_unavailable"]}',
  NessaCloudSignInParams:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"provider":{"$ref":"NessaCloudProvider"}}}',
  NessaCloudSignInState:
    '{"type":["object"],"additionalProperties":false,"required":["state"],"properties":{"state":{"type":["string"],"enum":["waiting","failed"]},"url":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"provider":{"$ref":"NessaCloudProvider"},"cause":{"$ref":"NessaCloudSignInCause"}}}',
  NessaCloudStatus:
    '{"type":["object"],"additionalProperties":false,"required":["state"],"properties":{"state":{"type":["string"],"enum":["locked","disconnected","connected"]},"account":{"$ref":"NessaCloudAccount"},"signIn":{"$ref":"NessaCloudSignInState"},"directory":{"$ref":"NessaCloudDirectoryState"}}}',
  NessaCloudTier: '{"type":["string"],"enum":["free","pro","max","custom"]}',
  OfferSubject:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"type":["string"],"enum":["person","group"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["kind","id"]}',
  OrgAttestGatewayParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"gatewayKey":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64},"proof":{"type":["string"],"pattern":"^[0-9a-f]{128}$","minLength":128,"maxLength":128,"x-utf8MaxBytes":128},"provedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["gatewayKey","proof","provedAtMs"]}',
  OrgAttestSessionParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"gatewayKey":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64},"guestKey":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64}},"required":["gatewayKey","guestKey"]}',
  OrgDirectoryListing: '{"type":["string"],"enum":["listed","hidden"]}',
  OrgErrorCode:
    '{"type":["string"],"enum":["invalid_request","not_a_member","gateway_proof_invalid","no_offer","not_registered","subject_not_found","offer_not_found","offer_capacity","org_unavailable"]}',
  OrgGatewayProofParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"organizationId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"person":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["organizationId","person"]}',
  OrgGatewayProofResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"gatewayKey":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64},"proof":{"type":["string"],"pattern":"^[0-9a-f]{128}$","minLength":128,"maxLength":128,"x-utf8MaxBytes":128},"provedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["gatewayKey","proof","provedAtMs"]}',
  OrgKeysResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"organizationId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"organizationName":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"keys":{"type":["array"],"minItems":1,"maxItems":4,"items":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64}},"relay":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255}},"required":["organizationId","organizationName","keys"]}',
  OrgLinkErrorCode:
    '{"type":["string"],"enum":["invalid_request","org_mismatch","person_mismatch","org_link_unavailable","statement_malformed","statement_bad_signature","statement_wrong_kind","statement_unknown_signer","statement_other_organization","statement_other_gateway","statement_other_key","statement_not_yet_valid","statement_expired","statement_too_long","statement_older","org_link_changed"]}',
  OrgLinkParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"organizationId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"organizationName":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":480},"keys":{"type":["array"],"minItems":1,"maxItems":4,"items":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64}},"registration":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"relay":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"renews":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["organizationId","organizationName","keys","registration"]}',
  OrgLinkStatusResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"link":{"$ref":"OrgLinkView"},"gatewayKey":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64},"sharedWith":{"type":["array"],"maxItems":128,"items":{"$ref":"OfferSubject"}},"sharedWithComplete":{"type":["boolean"]}},"required":[]}',
  OrgLinkView:
    '{"type":["object"],"additionalProperties":false,"properties":{"organizationId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"organizationName":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":480},"keys":{"type":["array"],"minItems":1,"maxItems":4,"items":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64}},"registeredUntilMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"renewFromMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"relay":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512}},"required":["organizationId","organizationName","keys","registeredUntilMs","renewFromMs"]}',
  OrgPolicyErrorCode:
    '{"type":["string"],"enum":["invalid_request","revision_conflict","org_policy_unavailable","org_policy_capacity"]}',
  OrgPolicyGetResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","rule","chosen"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"rule":{"$ref":"OrgRule"},"chosen":{"type":["boolean"]}}}',
  OrgPolicySetParams:
    '{"type":["object"],"additionalProperties":false,"required":["revision","rule"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"rule":{"anyOf":[{"$ref":"OrgRule"},{"type":["null"]}]}}}',
  OrgPolicySetResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  OrgRule:
    '{"type":["object"],"additionalProperties":false,"required":["directory","sharingOut","sharingIn"],"properties":{"directory":{"$ref":"OrgDirectoryListing"},"sharingOut":{"type":["boolean"]},"sharingIn":{"type":["boolean"]}}}',
  OrgStatementResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"statement":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"untilMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["statement","untilMs","serverNowMs"]}',
  OrgUnlinkResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"removedShares":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["removedShares"]}',
  OwnerAsk:
    '{"type":["object"],"additionalProperties":false,"properties":{"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"question":{"type":["string"],"minLength":1,"maxLength":160,"x-utf8MaxBytes":160},"choices":{"type":["array"],"minItems":2,"maxItems":4,"items":{"$ref":"OwnerAskChoice"}},"recommended":{"type":["integer"],"minimum":0,"maximum":3},"reason":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"askedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"shownAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"callPauseEndedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"access":{"$ref":"OwnerAskAccess"},"summary":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"autoPick":{"type":["string"],"enum":["allowed","never"]},"background":{"type":["string"],"minLength":1,"maxLength":3000,"x-utf8MaxBytes":3000},"steps":{"type":["array"],"maxItems":6,"items":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":120}},"assumptions":{"type":["array"],"maxItems":4,"items":{"$ref":"OwnerAskAssumption"}},"askedOf":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"kind":{"type":["string"],"enum":["rule"]},"screeningDeadlineMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"stakes":{"type":["string"],"enum":["low","medium","high"]},"whyYou":{"type":["string"],"minLength":1,"maxLength":160,"x-utf8MaxBytes":160}},"required":["askId","question","choices","recommended","reason","askedAtMs"]}',
  OwnerAskAccess:
    '{"type":["object"],"additionalProperties":false,"properties":{"mode":{"type":["string"],"enum":["auto","full"]},"grants":{"type":["array"],"minItems":3,"maxItems":3,"items":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200}}},"required":["mode","grants"]}',
  OwnerAskAssumption:
    '{"type":["object"],"additionalProperties":false,"properties":{"text":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"basis":{"type":["string"],"enum":["guess","fact","rule"]},"rule":{"$ref":"OwnerAskRuleRef"}},"required":["text","basis"]}',
  OwnerAskChoice:
    '{"type":["object"],"additionalProperties":false,"properties":{"label":{"type":["string"],"minLength":1,"maxLength":40,"x-utf8MaxBytes":40},"consequence":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"undo":{"type":["string"],"enum":["easy","costly","no"]},"effort":{"type":["string"],"enum":["small","medium","large"]},"pros":{"type":["array"],"maxItems":2,"items":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":120}},"cons":{"type":["array"],"maxItems":2,"items":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":120}},"detail":{"type":["string"],"minLength":1,"maxLength":2000,"x-utf8MaxBytes":2000}},"required":["label","consequence"]}',
  OwnerAskRuleRef:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"rev":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["id","rev"]}',
  OwnerChoice:
    '{"type":["object"],"additionalProperties":false,"required":["owner","name","people"],"properties":{"owner":{"$ref":"WorkOwner"},"name":{"type":["string","null"],"minLength":1,"maxLength":80},"people":{"type":["integer"],"minimum":1,"maximum":9007199254740991}}}',
  OwnerChoicesResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","owners"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"owners":{"type":["array"],"minItems":1,"maxItems":65,"items":{"$ref":"OwnerChoice"}}}}',
  OwnerDecision:
    '{"type":["object"],"additionalProperties":false,"properties":{"ask":{"$ref":"OwnerAsk"},"outcome":{"$ref":"OwnerDecisionOutcome"},"autoPickPaused":{"type":["boolean"],"const":true},"autoPickDueAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"canShowAnyway":{"type":["boolean"],"const":true}},"required":["ask"]}',
  OwnerDecisionOutcome:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"OwnerDecisionState"},"text":{"type":["string"],"maxLength":1024,"x-utf8MaxBytes":1024},"reason":{"type":["string"],"maxLength":1024,"x-utf8MaxBytes":1024},"choice":{"type":["integer"],"minimum":0,"maximum":3},"by":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"settledBy":{"type":["string"],"enum":["chat","pill","voice","auto_pick","helper"]},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["state","atMs"]}',
  OwnerDecisionState:
    '{"type":["string"],"enum":["decided","returned","replaced","withdrawn"]}',
  OwnerPeopleParams:
    '{"type":["object"],"additionalProperties":false,"required":["owner"],"properties":{"owner":{"$ref":"WorkOwner"}}}',
  OwnerPeopleResult:
    '{"type":["object"],"additionalProperties":false,"required":["people","complete"],"properties":{"people":{"type":["array"],"maxItems":128,"items":{"$ref":"OwnerPerson"}},"complete":{"type":["boolean"]}}}',
  OwnerPerson:
    '{"type":["object"],"additionalProperties":false,"required":["principalId","you"],"properties":{"principalId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"you":{"type":["boolean"]},"displayName":{"$ref":"PersonName"}}}',
  OwnerTransferParams:
    '{"type":["object"],"additionalProperties":false,"required":["requestId","to"],"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"channelId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"to":{"$ref":"WorkOwner"},"profileId":{"type":["string"],"pattern":"^pf_[a-z2-7]{10}$","minLength":13,"maxLength":13}}}',
  OwnerTransferResult:
    '{"type":["object"],"additionalProperties":false,"required":["from","to","conversations"],"properties":{"from":{"$ref":"WorkOwner"},"to":{"$ref":"WorkOwner"},"conversations":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  Page: '{"type":["object"],"additionalProperties":false,"properties":{"summary":{"$ref":"PageSummary"},"options":{"$ref":"PageOptions"},"live":{"$ref":"PageLive"},"badge":{"type":["boolean"]},"serverUnlock":{"type":["boolean"]},"accessFixed":{"$ref":"PageAccessFixed"},"draft":{"$ref":"PageDraft"}},"required":["summary","options","live","badge"]}',
  PageAccess: '{"type":["string"],"enum":["public","private"]}',
  PageAccessFixed: '{"type":["string"],"enum":["shared_content"]}',
  PageAnyoneRole: '{"type":["string"],"enum":["edit","comment","view"]}',
  PageArtifactResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"release":{"$ref":"CloudReleaseId"}},"required":["requestId","artifactId","version","release"]}',
  PageChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"page":{"$ref":"Page"}},"required":["requestId","page"]}',
  PageChangedDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"seen":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"change":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"release":{"$ref":"CloudReleaseId"},"personId":{"$ref":"PagePersonId"},"by":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"at":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["seen","change"]}',
  PageCheckOutParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"pageId":{"$ref":"CloudPageId"},"over":{"$ref":"ArtifactVersion"}},"required":["requestId","pageId"]}',
  PageCloseDraftParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"pageId":{"$ref":"CloudPageId"},"release":{"$ref":"CloudReleaseId"}},"required":["requestId","pageId","release"]}',
  PageCopyParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"url":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024,"pattern":"^https?://[^\\\\s\\"\\\\\\\\<>\\\\u0000-\\\\u001f\\\\u007f]+$"},"place":{"$ref":"ArtifactPlace"}},"required":["requestId","url","place"]}',
  PageDeleteParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"pageId":{"$ref":"CloudPageId"},"expectedChange":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["requestId","pageId","expectedChange"]}',
  PageDeleteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"pageId":{"$ref":"CloudPageId"}},"required":["requestId","pageId"]}',
  PageDraft:
    '{"type":["object"],"additionalProperties":false,"properties":{"release":{"$ref":"CloudReleaseId"},"url":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024,"pattern":"^https?://[^\\\\s\\"\\\\\\\\<>\\\\u0000-\\\\u001f\\\\u007f]+$"},"artifactId":{"$ref":"ArtifactId"},"artifactVersion":{"$ref":"ArtifactVersion"},"by":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"at":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"hasLive":{"type":["boolean"]}},"required":["release","url","by","at","hasLive"]}',
  PageErrorCode:
    '{"type":["string"],"enum":["not_available_yet","invalid_request","vault_locked","nessa_cloud_not_configured","nessa_cloud_not_connected","nessa_cloud_upstream_unavailable","account_key_missing","username_needed","artifact_not_found","folder_not_found","project_not_found","library_limit_reached","version_cap","unpublished_versions","page_not_found","release_not_found","save_not_found","person_not_found","draft_not_found","stale_change","access_changed","shared_content_stays","address_taken","not_publishable","copies_off","page_too_large","page_limit_reached","publishing_paused","page_stopped","not_live","not_allowed","already_published","already_invited","not_confirmed","publish_unconfirmed","request_conflict","page_storage_unavailable","page_audit_unavailable"]}',
  PageFindParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"}},"required":["artifactId"]}',
  PageFindResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"page":{"$ref":"Page"}},"required":["artifactId"]}',
  PageFirst:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":30,"pattern":"^[a-z0-9]+(-[a-z0-9]+)*$"},"access":{"$ref":"PageAccess"},"options":{"$ref":"PageOptions"},"together":{"type":["boolean"]},"anyone":{"$ref":"PageAnyoneRole"}},"required":["access","options","together"]}',
  PageInviteParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"pageId":{"$ref":"CloudPageId"},"email":{"type":["string"],"minLength":3,"maxLength":320,"x-utf8MaxBytes":320,"pattern":"^[^\\\\s@\\\\u0000-\\\\u001f\\\\u007f]{1,64}@[^\\\\s@\\\\u0000-\\\\u001f\\\\u007f]{1,255}$"},"role":{"$ref":"PageInviteRole"}},"required":["requestId","pageId","email","role"]}',
  PageInviteRole: '{"type":["string"],"enum":["build","edit","comment","view"]}',
  PageKind: '{"type":["string"],"enum":["app","doc"]}',
  PageListParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"cursor":{"$ref":"ListCursor"}},"required":[]}',
  PageListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"pages":{"type":["array"],"maxItems":50,"items":{"$ref":"PageSummary"}},"next":{"$ref":"ListCursor"}},"required":["pages"]}',
  PageLive:
    '{"type":["object"],"additionalProperties":false,"properties":{"together":{"type":["boolean"]},"anyone":{"$ref":"PageAnyoneRole"},"change":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["together","change"]}',
  PageLiveRelease:
    '{"type":["object"],"additionalProperties":false,"properties":{"release":{"$ref":"CloudReleaseId"},"personId":{"$ref":"PagePersonId"},"by":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"at":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["release"]}',
  PageOptions:
    '{"type":["object"],"additionalProperties":false,"properties":{"copies":{"type":["boolean"]},"searchable":{"type":["boolean"]}},"required":["copies","searchable"]}',
  PagePeopleParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"pageId":{"$ref":"CloudPageId"},"cursor":{"$ref":"ListCursor"}},"required":["pageId"]}',
  PagePeopleResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"people":{"type":["array"],"maxItems":50,"items":{"$ref":"PagePerson"}},"next":{"$ref":"ListCursor"}},"required":["people"]}',
  PagePerson:
    '{"type":["object"],"additionalProperties":false,"properties":{"personId":{"$ref":"PagePersonId"},"name":{"type":["string"],"minLength":1,"maxLength":320,"x-utf8MaxBytes":320},"email":{"type":["string"],"minLength":1,"maxLength":320,"x-utf8MaxBytes":320},"role":{"$ref":"PageRole"},"state":{"$ref":"PagePersonState"},"here":{"type":["boolean"]},"checkCode":{"type":["string"],"minLength":4,"maxLength":16,"pattern":"^[0-9 ]+$"},"change":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["personId","name","role","state","here","change"]}',
  PagePersonId:
    '{"type":["string"],"minLength":39,"maxLength":39,"pattern":"^member_[0-9a-f]{32}$"}',
  PagePersonResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"person":{"$ref":"PagePerson"}},"required":["requestId","person"]}',
  PagePersonState: '{"type":["string"],"enum":["joined","invited","waiting_for_key"]}',
  PagePublishDraftParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"pageId":{"$ref":"CloudPageId"},"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"replaces":{"$ref":"CloudReleaseId"}},"required":["requestId","pageId","artifactId","version"]}',
  PagePublishParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"note":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"first":{"$ref":"PageFirst"},"pageId":{"$ref":"CloudPageId"},"expectedChange":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["requestId","artifactId","version"]}',
  PageReadParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"pageId":{"$ref":"CloudPageId"}},"required":["pageId"]}',
  PageRelease:
    '{"type":["object"],"additionalProperties":false,"properties":{"release":{"$ref":"CloudReleaseId"},"artifactVersion":{"$ref":"ArtifactVersion"},"note":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"by":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"at":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastLiveAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"live":{"type":["boolean"]}},"required":["release","by","at","live"]}',
  PageReleasesParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"pageId":{"$ref":"CloudPageId"},"cursor":{"$ref":"ListCursor"}},"required":["pageId"]}',
  PageReleasesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"releases":{"type":["array"],"maxItems":50,"items":{"$ref":"PageRelease"}},"next":{"$ref":"ListCursor"}},"required":["releases"]}',
  PageRemovePersonParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"pageId":{"$ref":"CloudPageId"},"personId":{"$ref":"PagePersonId"},"expectedPersonChange":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["requestId","pageId","personId","expectedPersonChange"]}',
  PageRemovePersonResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"personId":{"$ref":"PagePersonId"}},"required":["requestId","personId"]}',
  PageRestoreParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"pageId":{"$ref":"CloudPageId"},"expectedChange":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"release":{"$ref":"CloudReleaseId"}},"required":["requestId","pageId","expectedChange","release"]}',
  PageRestoreSaveParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"pageId":{"$ref":"CloudPageId"},"saveId":{"$ref":"PageSaveId"},"expectedLiveChange":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["requestId","pageId","saveId","expectedLiveChange"]}',
  PageRestoreSaveResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"replaced":{"$ref":"PageSave"},"page":{"$ref":"Page"}},"required":["requestId","page"]}',
  PageResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"page":{"$ref":"Page"}},"required":["page"]}',
  PageRole: '{"type":["string"],"enum":["owner","build","edit","comment","view"]}',
  PageSave:
    '{"type":["object"],"additionalProperties":false,"properties":{"saveId":{"$ref":"PageSaveId"},"at":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"by":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200}},"required":["saveId","at"]}',
  PageSaveId:
    '{"type":["string"],"minLength":37,"maxLength":37,"pattern":"^save_[0-9a-f]{32}$"}',
  PageSavesParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"pageId":{"$ref":"CloudPageId"},"cursor":{"$ref":"ListCursor"}},"required":["pageId"]}',
  PageSavesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"saves":{"type":["array"],"maxItems":50,"items":{"$ref":"PageSave"}},"next":{"$ref":"ListCursor"}},"required":["saves"]}',
  PageSetAccessParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"pageId":{"$ref":"CloudPageId"},"expectedChange":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"access":{"$ref":"PageAccess"},"name":{"type":["string"],"minLength":1,"maxLength":30,"pattern":"^[a-z0-9]+(-[a-z0-9]+)*$"}},"required":["requestId","pageId","expectedChange","access"]}',
  PageSetLiveParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"pageId":{"$ref":"CloudPageId"},"expectedLiveChange":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"together":{"type":["boolean"]},"anyone":{"$ref":"PageAnyoneRole"}},"required":["requestId","pageId","expectedLiveChange","together"]}',
  PageSetOptionsParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"pageId":{"$ref":"CloudPageId"},"expectedChange":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"options":{"$ref":"PageOptions"}},"required":["requestId","pageId","expectedChange","options"]}',
  PageSetRoleParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"pageId":{"$ref":"CloudPageId"},"personId":{"$ref":"PagePersonId"},"expectedPersonChange":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"role":{"$ref":"PageInviteRole"}},"required":["requestId","pageId","personId","expectedPersonChange","role"]}',
  PageSetServerUnlockParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"pageId":{"$ref":"CloudPageId"},"on":{"type":["boolean"]},"confirmed":{"type":["boolean"]}},"required":["requestId","pageId","on","confirmed"]}',
  PageStandingParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"pageId":{"$ref":"CloudPageId"}},"required":["pageId"]}',
  PageStandingResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"pageId":{"$ref":"CloudPageId"},"seen":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"artifactId":{"$ref":"ArtifactId"},"newest":{"$ref":"ArtifactVersion"},"hasLive":{"type":["boolean"]},"published":{"type":["boolean"]},"merging":{"$ref":"ArtifactVersion"},"live":{"$ref":"PageLiveRelease"},"you":{"$ref":"PagePersonId"}},"required":["pageId","seen","hasLive","published"]}',
  PageState: '{"type":["string"],"enum":["unpublished","live","down","stopped"]}',
  PageSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"pageId":{"$ref":"CloudPageId"},"artifactId":{"$ref":"ArtifactId"},"kind":{"$ref":"PageKind"},"title":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"url":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024,"pattern":"^https?://[^\\\\s\\"\\\\\\\\<>\\\\u0000-\\\\u001f\\\\u007f]+$"},"state":{"$ref":"PageState"},"access":{"$ref":"PageAccess"},"role":{"$ref":"PageRole"},"release":{"$ref":"CloudReleaseId"},"artifactVersion":{"$ref":"ArtifactVersion"},"publishedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"change":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"seen":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["pageId","kind","title","url","state","access","role","change","seen"]}',
  PageTakeDownParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"pageId":{"$ref":"CloudPageId"},"expectedChange":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["requestId","pageId","expectedChange"]}',
  PageVisitDay:
    '{"type":["object"],"additionalProperties":false,"properties":{"day":{"type":["string"],"minLength":10,"maxLength":10,"pattern":"^[0-9]{4}-[0-9]{2}-[0-9]{2}$"},"visits":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["day","visits"]}',
  PageVisitsParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"pageId":{"$ref":"CloudPageId"},"cursor":{"$ref":"ListCursor"}},"required":["pageId"]}',
  PageVisitsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"days":{"type":["array"],"maxItems":50,"items":{"$ref":"PageVisitDay"}},"next":{"$ref":"ListCursor"}},"required":["days"]}',
  PairingActivationStop: '{"type":["string"],"enum":["retryable","permanent"]}',
  PairingApproveParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"invitationId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":16,"minItems":16},"deviceKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32}},"required":["invitationId","deviceKey"]}',
  PairingApproveResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"status":{"$ref":"PairingOwnerStatus"},"activationStopped":{"$ref":"PairingActivationStop"}},"required":["status"]}',
  PairingCreateParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"samePerson":{"type":["boolean"]},"enrollee":{"$ref":"PairingEnrollee"}},"required":[]}',
  PairingCreateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"],"maxLength":9,"minLength":9},"status":{"$ref":"PairingOwnerStatus"}},"required":["code","status"]}',
  PairingEnrollee: '{"type":["string"],"enum":["device","ownerPhone","gateway"]}',
  PairingErrorCode:
    '{"type":["string"],"enum":["pairing_not_configured","pairing_not_found","pairing_slot_occupied","pairing_capacity","pairing_conflict","pairing_ineligible","pairing_busy","pairing_unavailable","pairing_address_in_use","pairing_audit_unavailable","pairing_linking_off","pairing_tunnel_incomplete"]}',
  PairingInitiator:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"PairingInitiatorKind"},"principalId":{"type":["string"],"minLength":1,"maxLength":256},"deviceKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32}},"required":["kind"]}',
  PairingInitiatorKind:
    '{"type":["string"],"enum":["local_operator","principal","device","system"]}',
  PairingIntroduction:
    '{"type":["object"],"additionalProperties":false,"required":["source","deviceName","platform","phoneKey"],"properties":{"source":{"type":["string"],"const":"nessaCloud"},"deviceName":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"platform":{"type":["string"],"enum":["ios"]},"phoneKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":32,"maxItems":32}}}',
  PairingInvitationParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"invitationId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":16,"minItems":16}},"required":["invitationId"]}',
  PairingLinkingApply: '{"type":["string"],"enum":["unchanged","restarting"]}',
  PairingOwnerPhase:
    '{"type":["string"],"enum":["available","claimed","approved","staging","active","terminal"]}',
  PairingOwnerStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"samePerson":{"type":["boolean"]},"invitationId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":16,"minItems":16},"consentId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":16,"minItems":16},"generation":{"type":["integer"],"minimum":1},"class":{"type":["string"],"minLength":1,"maxLength":64},"grant":{"$ref":"ProductGrant"},"createdAtMs":{"type":["integer"],"minimum":0},"expiresAtMs":{"type":["integer"],"minimum":0},"phase":{"$ref":"PairingOwnerPhase"},"claimedDeviceKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"receiver":{"$ref":"PairingReceiver"},"terminal":{"$ref":"PairingTerminal"},"cleanupPending":{"type":["boolean"]},"introduction":{"$ref":"PairingIntroduction"}},"required":["invitationId","consentId","generation","class","grant","createdAtMs","expiresAtMs","phase","cleanupPending"]}',
  PairingPendingResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"complete":{"type":["boolean"],"const":true},"items":{"type":["array"],"items":{"$ref":"PairingOwnerStatus"}}},"required":["complete","items"]}',
  PairingReceiver:
    '{"type":["object"],"additionalProperties":false,"properties":{"receiverId":{"type":["string"],"minLength":1,"maxLength":256},"accessEpoch":{"type":["integer"],"minimum":1}},"required":["receiverId","accessEpoch"]}',
  PairingSetLinkingParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]}},"required":["enabled"]}',
  PairingSetLinkingResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"applies":{"$ref":"PairingLinkingApply"}},"required":["enabled","applies"]}',
  PairingSetTunnelParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"mode":{"$ref":"PairingTunnelMode"},"hostname":{"type":["string"],"minLength":1,"maxLength":270},"token":{"type":["string"],"minLength":1,"maxLength":4096}},"required":["enabled"]}',
  PairingSetTunnelResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"mode":{"$ref":"PairingTunnelMode"},"applies":{"$ref":"PairingLinkingApply"}},"required":["enabled","mode","applies"]}',
  PairingTerminal:
    '{"type":["object"],"additionalProperties":false,"properties":{"cause":{"$ref":"PairingTerminalCause"},"initiator":{"$ref":"PairingInitiator"}},"required":["cause","initiator"]}',
  PairingTerminalCause:
    '{"type":["string"],"enum":["credential_revoked","denied","cancelled","expired","restarted"]}',
  PairingTunnelMode: '{"type":["string"],"enum":["quick","named"]}',
  PairingTunnelResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"mode":{"$ref":"PairingTunnelMode"},"hostname":{"type":["string"],"maxLength":270},"hasToken":{"type":["boolean"]},"ingress":{"type":["string"],"maxLength":64},"status":{"$ref":"PairingTunnelStatus"},"address":{"type":["string"],"maxLength":270},"failure":{"type":["string"],"maxLength":32},"relay":{"type":["string"],"minLength":3,"maxLength":255,"x-utf8MaxBytes":255}},"required":["enabled","mode","hasToken","ingress","status"]}',
  PairingTunnelStatus: '{"type":["string"],"enum":["off","starting","ready","failed"]}',
  PairingWaiting:
    '{"type":["object"],"additionalProperties":false,"required":["items"],"properties":{"items":{"type":["array"],"maxItems":4,"items":{"$ref":"PairingOwnerStatus"}}}}',
  PeerEnrollParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"address":{"type":["string"],"minLength":1,"maxLength":64},"code":{"type":["string"],"maxLength":9,"minLength":9},"relay":{"type":["string"],"minLength":3,"maxLength":255,"x-utf8MaxBytes":255}},"required":["address","code"]}',
  PeerErrorCode:
    '{"type":["string"],"enum":["peer_not_configured","peer_not_found","peer_exists","peer_capacity","peer_busy","peer_unreachable","peer_invitation_refused","peer_wrong_invitation","peer_own_gateway","peer_unavailable","peer_audit_unavailable"]}',
  PeerFollowParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"peerKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32},"conversations":{"type":["array"],"items":{"type":["string"],"minLength":36,"maxLength":36},"minItems":0,"maxItems":256,"uniqueItems":true},"keepBytes":{"type":["integer"],"minimum":1048576,"maximum":268435456}},"required":["peerKey","conversations","keepBytes"]}',
  PeerFollowResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"peerKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32},"conversations":{"type":["array"],"items":{"type":["string"],"minLength":36,"maxLength":36},"minItems":0,"maxItems":256},"keepBytes":{"type":["integer"],"minimum":1048576,"maximum":268435456},"replicaReset":{"type":["boolean"]}},"required":["peerKey","conversations","keepBytes","replicaReset"]}',
  PeerForgetParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"peerKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32}},"required":["peerKey"]}',
  PeerGateway:
    '{"type":["object"],"additionalProperties":false,"properties":{"peerKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32},"phase":{"$ref":"PeerPhase"},"address":{"type":["string"],"minLength":1,"maxLength":64},"relay":{"type":["string"],"minLength":3,"maxLength":255,"x-utf8MaxBytes":255},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"receiverId":{"type":["string"],"minLength":1,"maxLength":256},"sync":{"$ref":"PeerSync"}},"required":["peerKey","phase"]}',
  PeerListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"PeerGateway"},"maxItems":64}},"required":["items"]}',
  PeerPhase: '{"type":["string"],"enum":["pending","active","revoked","unreadable"]}',
  PeerRelayParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"peerKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32},"relay":{"type":["string","null"],"minLength":3,"maxLength":255,"x-utf8MaxBytes":255}},"required":["peerKey","relay"]}',
  PeerSync:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"PeerSyncState"},"lastSyncedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"conversations":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["state"]}',
  PeerSyncState:
    '{"type":["string"],"enum":["waiting","synced","syncing","unreachable","away","failed","quota"]}',
  PermissionDeferralSupport:
    '{"type":["string"],"enum":["unsupported_not_implemented","unsupported","supported_with_nonterminal_outcome"]}',
  PermissionDenialSupport:
    '{"type":["string"],"enum":["unknown","unsupported","supported_for_offered_permission_reviews"]}',
  PermissionReviewNotice:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"permissionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"tool":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["conversationId","executionId","permissionId","tool"]}',
  PermissionReviewWaiting:
    '{"type":["object"],"additionalProperties":false,"properties":{"reviews":{"type":["array"],"maxItems":128,"items":{"$ref":"PermissionReviewNotice"}}},"required":["reviews"]}',
  PermissionRule:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"revision":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"workspace":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"source":{"type":["string"],"enum":["claude","codex"]},"tool":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"site":{"type":["string"],"minLength":1,"maxLength":253,"x-utf8MaxBytes":253},"effect":{"$ref":"PermissionRuleEffect"}},"required":["id","revision","workspace","source","tool","effect"]}',
  PermissionRuleEffect: '{"type":["string"],"enum":["allow","deny"]}',
  PersonChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{},"required":[]}',
  PersonErrorCode:
    '{"type":["string"],"enum":["invalid_request","revision_conflict","person_not_found","person_capacity","person_store_unavailable","membership_managed_by_provider","invite_not_found","person_standing_conflict","person_last_admin"]}',
  PersonInvite:
    '{"type":["object"],"additionalProperties":false,"required":["inviteId","email","role","invitedAt"],"properties":{"inviteId":{"type":["string"],"minLength":5,"maxLength":132,"pattern":"^(inv_[0-9]+|sub_[A-Za-z0-9_.:-]+)$"},"email":{"type":["string"],"minLength":3,"maxLength":254,"x-utf8MaxBytes":254},"role":{"$ref":"MembershipRole"},"displayName":{"$ref":"PersonName"},"invitedBy":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"invitedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"expiresAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  PersonInviteParams:
    '{"type":["object"],"additionalProperties":false,"required":["email","role"],"properties":{"email":{"type":["string"],"minLength":3,"maxLength":254,"x-utf8MaxBytes":254},"role":{"$ref":"MembershipRole"},"displayName":{"$ref":"PersonName"}}}',
  PersonInviteResult:
    '{"type":["object"],"additionalProperties":false,"required":["inviteId"],"properties":{"inviteId":{"type":["string"],"minLength":5,"maxLength":132,"pattern":"^(inv_[0-9]+|sub_[A-Za-z0-9_.:-]+)$"}}}',
  PersonInvitesParams:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"after":{"type":["string"],"minLength":5,"maxLength":132,"pattern":"^(inv_[0-9]+|sub_[A-Za-z0-9_.:-]+)$"}}}',
  PersonInvitesResult:
    '{"type":["object"],"additionalProperties":false,"required":["invites"],"properties":{"invites":{"type":["array"],"maxItems":32,"items":{"$ref":"PersonInvite"}},"next":{"type":["string"],"minLength":5,"maxLength":132,"pattern":"^(inv_[0-9]+|sub_[A-Za-z0-9_.:-]+)$"}}}',
  PersonMembershipResult:
    '{"type":["object"],"additionalProperties":false,"required":["managed"],"properties":{"source":{"$ref":"MembershipSource"},"managed":{"type":["boolean"]}}}',
  PersonName: '{"type":["string"],"minLength":1,"maxLength":64}',
  PersonRemoveParams:
    '{"type":["object"],"additionalProperties":false,"required":["principalId"],"properties":{"principalId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  PersonRenameParams:
    '{"type":["object"],"additionalProperties":false,"required":["revision","principalId","displayName"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"principalId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"displayName":{"$ref":"PersonName"}}}',
  PersonRenameResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  PersonRestoreParams:
    '{"type":["object"],"additionalProperties":false,"required":["principalId","role"],"properties":{"principalId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"role":{"$ref":"MembershipRole"}}}',
  PersonSetRoleParams:
    '{"type":["object"],"additionalProperties":false,"required":["principalId","role"],"properties":{"principalId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"role":{"$ref":"MembershipRole"}}}',
  PersonWithdrawInviteParams:
    '{"type":["object"],"additionalProperties":false,"required":["inviteId"],"properties":{"inviteId":{"type":["string"],"minLength":5,"maxLength":132,"pattern":"^(inv_[0-9]+|sub_[A-Za-z0-9_.:-]+)$"}}}',
  PhoneAuthorizationStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"original":{"$ref":"PhoneOriginal"},"originalDigest":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":32,"maxItems":32},"invitationId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":16,"maxItems":16},"consentId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":16,"maxItems":16},"generation":{"type":["integer"],"minimum":1},"createdAtMs":{"type":["integer"],"minimum":0},"expiresAtMs":{"type":["integer"],"minimum":0},"phase":{"$ref":"PairingOwnerPhase"},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"receiver":{"$ref":"PairingReceiver"},"terminal":{"$ref":"PairingTerminal"},"cleanupPending":{"type":["boolean"]},"activationStopped":{"$ref":"PairingActivationStop"}},"required":["original","originalDigest","invitationId","consentId","generation","createdAtMs","expiresAtMs","phase","cleanupPending"]}',
  PhoneAuthorizeParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"original":{"$ref":"PhoneOriginal"},"signature":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":64,"maxItems":64}},"required":["original","signature"]}',
  PhoneConsent:
    '{"type":["object"],"additionalProperties":false,"properties":{"class":{"type":["string"],"minLength":1,"maxLength":64},"grants":{"type":["array"],"items":{"$ref":"ProductGrant"},"minItems":1,"maxItems":16}},"required":["class","grants"]}',
  PhoneDiscovery:
    '{"type":["object"],"additionalProperties":false,"properties":{"source":{"$ref":"PhoneOwnerSource"},"nativeEndpoint":{"type":["string"],"minLength":1,"maxLength":256},"gatewayKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":44,"maxItems":44},"consent":{"$ref":"PhoneConsent"}},"required":["source","nativeEndpoint","gatewayKey","consent"]}',
  PhoneEndpointParams:
    '{"type":["object"],"additionalProperties":false,"properties":{},"required":[]}',
  PhoneOriginal:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":16,"maxItems":16},"discovery":{"$ref":"PhoneDiscovery"},"deviceKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":32,"maxItems":32}},"required":["requestId","discovery","deviceKey"]}',
  PhoneOwnerSource:
    '{"type":["object"],"additionalProperties":false,"properties":{"ownerId":{"type":["string"],"minLength":1,"maxLength":256},"organizationId":{"type":["string"],"minLength":1,"maxLength":256},"membershipId":{"type":["string"],"minLength":1,"maxLength":256},"audience":{"type":["string"],"minLength":1,"maxLength":256},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"resourceId":{"type":["string"],"minLength":1,"maxLength":256}},"required":["ownerId","organizationId","membershipId","audience","credentialId","resourceId"]}',
  PhoneStatusParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":16,"maxItems":16},"originalDigest":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":32,"maxItems":32}},"required":["requestId","originalDigest"]}',
  PolicyCloseSessionSupport:
    '{"type":["string"],"enum":["unknown","unsupported","supported_for_session"]}',
  PolicyEndTurnSupport:
    '{"type":["string"],"enum":["unknown","unsupported","supported_for_current_invocation"]}',
  PreToolPolicySupport:
    '{"type":["string"],"enum":["unknown","unsupported_not_implemented","supported_at_permission_gate"]}',
  PreviewOpenParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"port":{"type":["integer"],"minimum":1,"maximum":65535}},"required":["conversationId","port"]}',
  PrincipalKind: '{"type":["string"],"enum":["human","integration","agent","gateway"]}',
  ProductClientMetadata:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256}},"required":["id"]}',
  ProductCredentialMetadata:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256},"principalId":{"type":["string"],"minLength":1,"maxLength":256},"organizationId":{"type":["string"],"minLength":1,"maxLength":256},"audienceId":{"type":["string"],"minLength":1,"maxLength":256},"issuedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"expiresAt":{"type":["integer","null"],"minimum":0,"maximum":9007199254740991},"revokedAt":{"type":["integer","null"],"minimum":0},"grants":{"type":["array"],"items":{"$ref":"ProductGrant"}}},"required":["id","principalId","organizationId","audienceId","issuedAt","expiresAt","revokedAt","grants"]}',
  ProductGrant:
    '{"type":["object"],"additionalProperties":false,"properties":{"action":{"type":["string"],"minLength":1,"maxLength":256},"resource":{"$ref":"ProductResource"}},"required":["action","resource"]}',
  ProductMembership:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256},"principalId":{"type":["string"],"minLength":1,"maxLength":256},"organizationId":{"type":["string"],"minLength":1,"maxLength":256},"role":{"$ref":"MembershipRole"},"state":{"$ref":"MembershipState"}},"required":["id","principalId","organizationId","role","state"]}',
  ProductPrincipal:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"kind":{"$ref":"PrincipalKind"},"displayName":{"$ref":"PersonName"}},"required":["id","kind"]}',
  ProductResource:
    '{"type":["object"],"additionalProperties":false,"properties":{"organizationId":{"type":["string"],"minLength":1,"maxLength":256},"id":{"type":["string"],"minLength":1,"maxLength":256}},"required":["organizationId","id"]}',
  ProductSessionReady:
    '{"type":["object"],"additionalProperties":false,"properties":{"version":{"type":["integer"],"const":1},"gatewayId":{"type":["string"],"minLength":1,"maxLength":256},"buildVersion":{"type":["string"],"minLength":1,"maxLength":64},"principalId":{"type":["string"],"minLength":1,"maxLength":256},"organizationId":{"type":["string"],"minLength":1,"maxLength":256},"membershipId":{"type":["string"],"minLength":1,"maxLength":256},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"audienceId":{"type":["string"],"minLength":1,"maxLength":256},"expiresAt":{"type":["integer","null"],"minimum":0,"maximum":9007199254740991},"complete":{"type":["boolean"],"const":true},"grants":{"type":["array"],"items":{"$ref":"ProductGrant"},"maxItems":65536},"methods":{"type":["array"],"items":{"type":["string"]},"maxItems":442}},"required":["version","gatewayId","buildVersion","principalId","organizationId","membershipId","credentialId","audienceId","expiresAt","complete","grants","methods"]}',
  ProductSurface:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ProductSurfaceKind"},"instance":{"type":["string"],"minLength":1,"maxLength":256}},"required":["kind","instance"]}',
  ProductSurfaceKind: '{"type":["string"],"enum":["panel","web","desktop","cli"]}',
  ProfileChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"profileId":{"type":["string"],"pattern":"^pf_[a-z2-7]{10}$","minLength":13,"maxLength":13}},"required":["requestId","applied","revision","profileId"]}',
  ProfileConnectorParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"profileId":{"type":["string"],"pattern":"^pf_[a-z2-7]{10}$","minLength":13,"maxLength":13},"connectorId":{"type":["string"],"pattern":"^cn_[a-z2-7]{10}$","minLength":13,"maxLength":13}},"required":["requestId","revision","profileId","connectorId"]}',
  ProfileErrorCode:
    '{"type":["string"],"enum":["invalid_request","revision_conflict","profile_not_found","profile_owner_not_found","profile_agent_unsupported","profile_model_unknown","connector_not_found","connector_not_attachable","profile_in_use","profile_capacity","profile_store_unavailable","profile_forbidden"]}',
  ProfileListParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"ownerId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"channelId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"}},"required":[]}',
  ProfileListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"profiles":{"type":["array"],"maxItems":256,"items":{"$ref":"AgentProfile"}},"conversationProfileId":{"type":["string"],"pattern":"^pf_[a-z2-7]{10}$","minLength":13,"maxLength":13}},"required":["revision","profiles"]}',
  ProfileRemoveParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"profileId":{"type":["string"],"pattern":"^pf_[a-z2-7]{10}$","minLength":13,"maxLength":13}},"required":["requestId","revision","profileId"]}',
  ProfileRevisionConflictDetails:
    '{"type":["object"],"additionalProperties":false,"required":["revision"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  ProfileSaveParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"profileId":{"type":["string"],"pattern":"^pf_[a-z2-7]{10}$","minLength":13,"maxLength":13},"ownerId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":80},"agent":{"type":["string"],"enum":["claude","codex"]},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"approvalMode":{"$ref":"ApprovalMode"}},"required":["requestId","revision","ownerId","name","agent","model"]}',
  ProjectRuleHistoryEntry:
    '{"type":["object"],"additionalProperties":false,"properties":{"rev":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"action":{"type":["string"],"enum":["confirm","edit","retire","decline"]},"actor":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"text":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240}},"required":["rev","action","actor","atMs","text"]}',
  ProjectRuleProposal:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"projectId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"text":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"proposer":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"source":{"$ref":"ProjectRuleSource"},"ruleId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"baseRev":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"stale":{"type":["boolean"]},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["id","projectId","text","proposer","source","baseRev","stale","createdAtMs"]}',
  ProjectRuleRecord:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"projectId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"text":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"state":{"type":["string"],"enum":["confirmed","retired","declined"]},"rev":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"source":{"$ref":"ProjectRuleSource"},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"history":{"type":["array"],"maxItems":64,"items":{"$ref":"ProjectRuleHistoryEntry"}}},"required":["id","projectId","text","state","rev","source","updatedAtMs"]}',
  ProjectRuleSource:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"type":["string"],"enum":["vision_doc","decision_ask","confirmed_assumption","rule_question","helper_note","manual"]},"label":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"askId":{"type":["string"],"pattern":"^[0-9a-f]{32}$"},"assumption":{"type":["integer"],"minimum":0,"maximum":3},"visionUrl":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"contentHash":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}},"required":["kind","label"]}',
  ProjectRulesParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"projectId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"ruleId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"includeHistory":{"type":["boolean"]},"includeInactive":{"type":["boolean"]}},"required":["projectId"]}',
  ProjectRulesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"projectId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"rules":{"type":["array"],"maxItems":64,"items":{"$ref":"ProjectRuleRecord"}},"proposals":{"type":["array"],"maxItems":64,"items":{"$ref":"ProjectRuleProposal"}},"truncated":{"type":["boolean"]}},"required":["projectId","rules","proposals","truncated"]}',
  ProviderBoard:
    '{"type":["object"],"additionalProperties":false,"required":["sourceVersion","more","issues"],"properties":{"sourceVersion":{"type":["integer"],"minimum":1},"more":{"type":["boolean"]},"issues":{"type":["array"],"items":{"$ref":"ProviderBoardCard"}}}}',
  ProviderBoardCard:
    '{"type":["object"],"additionalProperties":false,"required":["issueId","title","status","native","labels"],"properties":{"closeToken":{"type":["string"]},"reviews":{"type":["array"],"items":{"$ref":"ProviderReviewSummary"}},"discussion":{"$ref":"ProviderIssueDiscussion"},"issueId":{"type":["string"],"minLength":1},"title":{"type":["string"]},"status":{"$ref":"IssueStatus"},"native":{"type":["string"]},"labels":{"type":["array"],"items":{"type":["string"]}}}}',
  ProviderCloseOutcome:
    '{"type":["string"],"enum":["applied","conflict","unknown","unapplied"]}',
  ProviderCloseParams:
    '{"type":["object"],"additionalProperties":false,"required":["projectId","providerSourceVersion","issueId","closeToken"],"properties":{"projectId":{"type":["string"],"minLength":1},"providerSourceVersion":{"type":["integer"],"minimum":1},"issueId":{"type":["string"],"minLength":1},"closeToken":{"type":["string"],"minLength":64,"maxLength":64}}}',
  ProviderCloseResult:
    '{"type":["object"],"additionalProperties":false,"required":["outcome"],"properties":{"outcome":{"$ref":"ProviderCloseOutcome"}}}',
  ProviderIssueComment:
    '{"type":["object"],"additionalProperties":false,"required":["author","body"],"properties":{"author":{"type":["string"]},"body":{"type":["string"]}}}',
  ProviderIssueDiscussion:
    '{"type":["object"],"additionalProperties":false,"required":["body","comments"],"properties":{"body":{"type":["string"]},"comments":{"type":["array"],"items":{"$ref":"ProviderIssueComment"}}}}',
  ProviderProbeParams:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"binding":{"$ref":"ProviderProjectBinding"}}}',
  ProviderProbeResult:
    '{"type":["object"],"additionalProperties":false,"required":["readable"],"properties":{"readable":{"type":["boolean"]}}}',
  ProviderProjectBinding:
    '{"type":["object"],"additionalProperties":false,"required":["projectId","providerId"],"properties":{"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"providerId":{"type":["string"],"minLength":1,"maxLength":2048}}}',
  ProviderReviewDiscussion:
    '{"type":["object"],"additionalProperties":false,"required":["side","line","resolved","comments"],"properties":{"side":{"$ref":"ProviderReviewSide"},"line":{"$ref":"ProviderReviewLine"},"resolved":{"type":["boolean"]},"comments":{"type":["array"],"items":{"type":["string"]}}}}',
  ProviderReviewFile:
    '{"type":["object"],"additionalProperties":false,"required":["path","discussions","originNumber","uploaded"],"properties":{"originNumber":{"type":["integer"],"minimum":1},"uploaded":{"type":["boolean"]},"path":{"type":["string"],"minLength":1},"patch":{"type":["string"]},"discussions":{"type":["array"],"items":{"$ref":"ProviderReviewDiscussion"}}}}',
  ProviderReviewLifecycle:
    '{"type":["string"],"enum":["draft","open","closed","merged","unavailable"]}',
  ProviderReviewLine: '{"type":["integer"],"minimum":1,"maximum":9007199254740991}',
  ProviderReviewRevision:
    '{"type":["object"],"additionalProperties":false,"required":["files"],"properties":{"files":{"type":["array"],"items":{"$ref":"ProviderReviewFile"}}}}',
  ProviderReviewSide: '{"type":["string"],"enum":["before","after"]}',
  ProviderReviewSummary:
    '{"type":["object"],"additionalProperties":false,"required":["title","lifecycle","revisionCount"],"properties":{"title":{"type":["string"]},"lifecycle":{"$ref":"ProviderReviewLifecycle"},"revisionCount":{"type":["integer"],"minimum":0},"snapshotId":{"type":["string"],"minLength":1},"revisions":{"type":["array"],"items":{"$ref":"ProviderReviewRevision"}}}}',
  RecordPageRequest:
    '{"type":["object"],"additionalProperties":false,"properties":{"scope":{"$ref":"RecordScope"},"after":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20},"target":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20},"maxRecords":{"type":["integer"],"minimum":1,"maximum":16},"maxPayloadBytes":{"type":["integer"],"minimum":1,"maximum":65546},"maxRecordBytes":{"type":["integer"],"minimum":1,"maximum":65546}},"required":["scope","after","target","maxRecords","maxPayloadBytes","maxRecordBytes"]}',
  RecordReadErrorCode:
    '{"type":["string"],"enum":["invalid_request","unauthorized","forbidden","wrong_owner","wrong_receiver","stale_epoch","unverifiable","identity_changed","history_pruned","record_too_large","response_too_large","temporarily_unavailable","read_timeout","source_preparing"]}',
  RecordScope:
    '{"type":["object"],"additionalProperties":false,"properties":{"receiver":{"type":["string"],"x-utf8MaxBytes":128},"origin":{"type":["string"],"x-utf8MaxBytes":128},"stream":{"type":["string"],"x-utf8MaxBytes":128},"incarnation":{"type":["string"],"x-utf8MaxBytes":128},"schema":{"type":["string"],"x-utf8MaxBytes":128},"accessEpoch":{"type":["string"],"x-utf8MaxBytes":128}},"required":["receiver","origin","stream","incarnation","schema","accessEpoch"]}',
  RecordWireRecord:
    '{"type":["object"],"additionalProperties":false,"properties":{"position":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20},"id":{"type":["string"],"x-utf8MaxBytes":128},"payload":{"type":["string"],"minLength":4,"maxLength":87396,"pattern":"^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$"}},"required":["position","id","payload"]}',
  ReferenceKind: '{"type":["string"],"enum":["chat"]}',
  ReferenceOpenParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ReferenceKind"},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["kind","conversationId"]}',
  ReferenceOpenResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ReferenceKind"},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["kind","conversationId"]}',
  RemoteAddParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"sshAlias":{"type":["string"],"minLength":1,"maxLength":255,"pattern":"^[A-Za-z0-9._@:][A-Za-z0-9._@:-]*$"},"gatewayId":{"type":["string"],"minLength":1,"maxLength":128,"pattern":"^[A-Za-z0-9._:-]+$"},"buildVersion":{"type":["string"],"minLength":1,"maxLength":128},"credential":{"type":["string"],"minLength":1,"maxLength":16384}},"required":["sshAlias","gatewayId","buildVersion","credential"]}',
  RemoteCredentialResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":64},"credential":{"type":["string"],"minLength":1,"maxLength":16384}},"required":["id","credential"]}',
  RemoteGateway:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":64},"sshAlias":{"type":["string"],"minLength":1,"maxLength":255,"pattern":"^[A-Za-z0-9._@:][A-Za-z0-9._@:-]*$"},"gatewayId":{"type":["string"],"minLength":1,"maxLength":128,"pattern":"^[A-Za-z0-9._:-]+$"},"buildVersion":{"type":["string"],"minLength":1,"maxLength":128},"localPort":{"type":["integer"],"minimum":1,"maximum":65535},"addedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["id","sshAlias","gatewayId","buildVersion","localPort","addedAt"]}',
  RemoteIdParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":64}},"required":["id"]}',
  RemoteListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"RemoteGateway"},"maxItems":64}},"required":["items"]}',
  ReplyStyleChoice:
    '{"type":["object"],"additionalProperties":false,"required":["mode"],"properties":{"mode":{"$ref":"ReplyStyleMode"},"text":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096}}}',
  ReplyStyleEffective:
    '{"type":["object"],"additionalProperties":false,"required":["coordinator","thread"],"properties":{"coordinator":{"$ref":"ReplyStyleChoice"},"thread":{"$ref":"ReplyStyleChoice"}}}',
  ReplyStyleMode: '{"type":["string"],"enum":["plain","off","custom"]}',
  ReplyStyleReadParams:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"channelId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  ReplyStyleRole: '{"type":["string"],"enum":["coordinator","thread"]}',
  ReplyStyleRoles:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"coordinator":{"$ref":"ReplyStyleChoice"},"thread":{"$ref":"ReplyStyleChoice"}}}',
  ReplyStyleSelection: '{"type":["string"],"enum":["default","plain","off","custom"]}',
  ReplyStyleSetParams:
    '{"type":["object"],"additionalProperties":false,"required":["role","mode"],"properties":{"channelId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"role":{"$ref":"ReplyStyleRole"},"mode":{"$ref":"ReplyStyleSelection"},"text":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096}}}',
  ReplyStyles:
    '{"type":["object"],"additionalProperties":false,"required":["nessa","effective"],"properties":{"channelId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"nessa":{"$ref":"ReplyStyleRoles"},"channel":{"$ref":"ReplyStyleRoles"},"effective":{"$ref":"ReplyStyleEffective"}}}',
  RuleChangeAction:
    '{"type":["string"],"enum":["propose","confirm","reject","edit","retire","decline","ask_question"]}',
  RuleChangeParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"projectId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"action":{"$ref":"RuleChangeAction"},"ruleId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"proposalId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"baseRev":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"text":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"source":{"$ref":"ProjectRuleSource"}},"required":["projectId","action"]}',
  RuleChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"projectId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"rule":{"$ref":"ProjectRuleRecord"},"proposal":{"$ref":"ProjectRuleProposal"},"askId":{"type":["string"],"pattern":"^[0-9a-f]{32}$"},"truncated":{"type":["boolean"]}},"required":["projectId","truncated"]}',
  RuleChanged:
    '{"type":["object"],"additionalProperties":false,"properties":{"projectId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"ruleId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"rev":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["projectId","rev"]}',
  Sequence:
    '{"type":["object"],"additionalProperties":false,"properties":{"actors":{"type":["array"],"items":{"$ref":"SequenceActor"},"maxItems":8,"minItems":1},"steps":{"type":["array"],"items":{"$ref":"SequenceStep"},"maxItems":14,"minItems":1}},"required":["actors","steps"]}',
  SequenceActor:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32,"pattern":"^[A-Za-z][A-Za-z0-9_]*$"},"label":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"mark":{"type":["string"],"enum":["new","removed"]}},"required":["id","label"]}',
  SequenceStep:
    '{"type":["object"],"additionalProperties":false,"properties":{"from":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"to":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"label":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":120},"reply":{"type":["boolean"]}},"required":["from","to","label"]}',
  ServerActivityResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"busy":{"type":["boolean"]},"runningConversations":{"type":["integer"],"minimum":0},"backgroundCommands":{"type":["integer"],"minimum":0},"appCalls":{"type":["integer"],"minimum":0},"openTerminals":{"type":["integer"],"minimum":0}},"required":["busy","runningConversations","backgroundCommands","appCalls","openTerminals"]}',
  ServerDrainResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"drained":{"type":["boolean"]},"activity":{"$ref":"ServerActivityResult"}},"required":["drained","activity"]}',
  ServerReachResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"tunnel":{"type":["string","null"],"maxLength":270},"relay":{"type":["string"],"minLength":3,"maxLength":255,"x-utf8MaxBytes":255}},"required":["tunnel"]}',
  SessionAuthenticateParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"minVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"maxVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"nonce":{"type":["string"],"minLength":1,"maxLength":256},"credential":{"type":["string"],"minLength":1,"maxLength":16384},"client":{"$ref":"ProductClientMetadata"},"surface":{"$ref":"ProductSurface"}},"required":["minVersion","maxVersion","nonce","credential","client","surface"]}',
  SessionChallenge:
    '{"type":["object"],"additionalProperties":false,"properties":{"minVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"maxVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"nonce":{"type":["string"],"minLength":1,"maxLength":256},"expiresAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["minVersion","maxVersion","nonce","expiresAt"]}',
  SessionChild:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"title":{"type":["string"],"maxLength":2048},"agent":{"type":["string"],"maxLength":256},"model":{"type":["string"],"maxLength":1024},"open":{"type":["boolean"]}},"required":["conversationId","model","open"]}',
  SessionCloseReason:
    '{"type":["string"],"enum":["authentication_failed","credential_revoked","credential_expired","authorization_lost","protocol_incompatible","handshake_timeout","temporary_unavailable","gateway_restarting","gateway_overloaded","server_shutdown","transport_interrupted","guest_away","guest_retry","guest_ended"]}',
  SessionIdentity:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"title":{"type":["string"],"maxLength":2048},"rootConversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"parentConversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"delegatedBy":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"agent":{"type":["string"],"maxLength":256},"model":{"type":["string"],"maxLength":1024},"approvalMode":{"type":["string"],"maxLength":64},"activeExecutionId":{"type":["string"],"maxLength":1024},"subagents":{"type":["array"],"items":{"$ref":"SessionChild"},"maxItems":50},"truncated":{"type":["boolean"]},"ownershipKnown":{"type":["boolean"]},"guidance":{"type":["string"],"maxLength":2048}},"required":["conversationId","rootConversationId","model","approvalMode","subagents","truncated","ownershipKnown","guidance"]}',
  SessionRefreshParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"identityToken":{"type":["string"],"minLength":1,"maxLength":16384}},"required":["identityToken"]}',
  SessionTermination:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"$ref":"SessionCloseReason"},"retryable":{"type":["boolean"]},"retryAfterMs":{"type":["integer"],"minimum":0,"maximum":60000}},"required":["code","retryable"]}',
  ShareAccessLevel: '{"type":["string"],"enum":["read","comment","use"]}',
  ShareCandidateTeam:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"people":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["id","name","people"]}',
  ShareCandidatesParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"query":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":[]}',
  ShareCandidatesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"people":{"type":["array"],"maxItems":128,"items":{"$ref":"OwnerPerson"}},"teams":{"type":["array"],"maxItems":256,"items":{"$ref":"ShareCandidateTeam"}},"complete":{"type":["boolean"]}},"required":["people","teams","complete"]}',
  ShareChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["requestId","applied"]}',
  ShareChatsParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"channelId":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512}},"required":["channelId"]}',
  ShareChatsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"chats":{"type":["array"],"maxItems":200,"items":{"$ref":"ConversationSummary"}},"complete":{"type":["boolean"]}},"required":["chats","complete"]}',
  ShareErrorCode:
    '{"type":["string"],"enum":["invalid_request","share_not_found","share_subject_not_found","share_changed","share_capacity","share_store_unavailable"]}',
  ShareGrantParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"resource":{"$ref":"SharedResourceRef"},"subject":{"$ref":"ShareSubjectRef"},"access":{"$ref":"ShareAccessLevel"},"endsAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"expectedRevision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["requestId","resource","subject","access"]}',
  ShareListParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"resource":{"$ref":"SharedResourceRef"}},"required":["resource"]}',
  ShareListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"shares":{"type":["array"],"maxItems":64,"items":{"$ref":"ShareView"}},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["shares","serverNowMs"]}',
  ShareOfferParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"gatewayKey":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64},"relay":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"subject":{"$ref":"OfferSubject"},"title":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200}},"required":["requestId","gatewayKey","subject"]}',
  ShareOfferResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"offerId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"required":["offerId"]}',
  ShareOfferRevokeParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"offerId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"required":["offerId"]}',
  ShareOfferView:
    '{"type":["object"],"additionalProperties":false,"properties":{"offerId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"gatewayKey":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64},"relay":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"from":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"subject":{"$ref":"OfferSubject"},"title":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"offeredAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["offerId","gatewayKey","from","subject","offeredAtMs"]}',
  ShareOffersParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"sent":{"type":["boolean"]}},"required":[]}',
  ShareOffersResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"offers":{"type":["array"],"maxItems":1024,"items":{"$ref":"ShareOfferView"}}},"required":["offers"]}',
  ShareReceivedCursor:
    '{"type":["object"],"additionalProperties":false,"properties":{"resource":{"$ref":"SharedResourceRef"},"subject":{"$ref":"ShareSubjectRef"}},"required":["resource","subject"]}',
  ShareReceivedParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"cursor":{"$ref":"ShareReceivedCursor"}},"required":[]}',
  ShareReceivedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"shares":{"type":["array"],"maxItems":32,"items":{"$ref":"ShareView"}},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"next":{"$ref":"ShareReceivedCursor"}},"required":["shares","serverNowMs"]}',
  ShareRevokeParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"resource":{"$ref":"SharedResourceRef"},"subject":{"$ref":"ShareSubjectRef"},"expectedRevision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["requestId","resource","subject"]}',
  ShareSubjectRef:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"type":["string"],"enum":["person","group"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"organizationId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["kind","id"]}',
  ShareView:
    '{"type":["object"],"additionalProperties":false,"properties":{"resource":{"$ref":"SharedResourceRef"},"owner":{"$ref":"WorkOwner"},"title":{"type":["string"],"maxLength":512,"x-utf8MaxBytes":512},"lead":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"subject":{"$ref":"ShareSubjectRef"},"access":{"$ref":"ShareAccessLevel"},"endsAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sharedBy":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"sharedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["resource","subject","access","sharedBy","sharedAtMs","revision"]}',
  SharedResourceRef:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"type":["string"],"enum":["channel","conversation","issue"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["kind","id"]}',
  TabErrorCode:
    '{"type":["string"],"enum":["invalid_request","app_tabs_off","app_tab_not_its_own","forbidden","temporarily_unavailable"]}',
  TabKind: '{"type":["string"],"enum":["page","chat"]}',
  TabOpenParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"TabKind"},"url":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["kind"]}',
  TabOpenResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"opens":{"type":["array"],"minItems":1,"maxItems":2,"items":{"$ref":"TabKind"}}},"required":["opens"]}',
  TeamConnector:
    '{"type":["object"],"additionalProperties":false,"properties":{"connectorId":{"type":["string"],"pattern":"^cn_[a-z2-7]{10}$","minLength":13,"maxLength":13},"ownerId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"kind":{"$ref":"ConnectorKind"},"name":{"type":["string"],"minLength":1,"maxLength":80},"url":{"type":["string"],"maxLength":2048},"installationId":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"status":{"$ref":"ConnectorStatus"},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"attachedTo":{"type":["array"],"maxItems":256,"items":{"type":["string"],"pattern":"^pf_[a-z2-7]{10}$","minLength":13,"maxLength":13}}},"required":["connectorId","ownerId","kind","name","status","attachedTo"]}',
  TerminalCloseParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"}},"required":["terminalId"]}',
  TerminalDetachParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"},"viewId":{"$ref":"TerminalViewId"}},"required":["terminalId","viewId"]}',
  TerminalForgetSavedParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"}},"required":["terminalId"]}',
  TerminalHistoryParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"},"viewId":{"$ref":"TerminalViewId"},"start":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"count":{"type":["integer"],"minimum":1,"maximum":500}},"required":["terminalId","viewId","start","count"]}',
  TerminalId:
    '{"type":["string"],"minLength":34,"maxLength":34,"pattern":"^t_[0-9a-f]{32}$"}',
  TerminalInputParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"},"data":{"type":["string"],"minLength":1,"maxLength":43692,"pattern":"^[A-Za-z0-9+/]*={0,2}$"}},"required":["terminalId","data"]}',
  TerminalListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminals":{"type":["array"],"maxItems":64,"items":{"$ref":"TerminalSummary"}}},"required":["terminals"]}',
  TerminalListed:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminals":{"type":["array"],"maxItems":64,"items":{"$ref":"TerminalSummary"}}},"required":["terminals"]}',
  TerminalOpenParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"channelId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"command":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192},"cols":{"type":["integer"],"minimum":2,"maximum":1000},"rows":{"type":["integer"],"minimum":1,"maximum":1000}},"required":["requestId","cols","rows"]}',
  TerminalOpenResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminal":{"$ref":"TerminalSummary"}},"required":["terminal"]}',
  TerminalOutput:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"},"viewId":{"$ref":"TerminalViewId"},"message":{"type":["string"],"minLength":2,"maxLength":60000,"x-utf8MaxBytes":60000}},"required":["terminalId","viewId","message"]}',
  TerminalProgramStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["idle","working","done","blocked","error"]},"kind":{"type":["string"],"enum":["permission","question","auth"]},"progress":{"type":["integer"],"minimum":0,"maximum":100},"app":{"type":["string"],"minLength":1,"maxLength":32},"title":{"type":["string"],"minLength":1,"maxLength":192,"x-utf8MaxBytes":192},"msg":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["state","updatedAtMs"]}',
  TerminalRenameParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"},"title":{"type":["string"],"minLength":1,"maxLength":80}},"required":["terminalId","title"]}',
  TerminalResumeRule:
    '{"type":["object"],"additionalProperties":false,"properties":{"program":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"folder":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"args":{"type":["array"],"maxItems":16,"items":{"type":["string"],"maxLength":1024,"x-utf8MaxBytes":1024}},"action":{"type":["string"],"enum":["allow","never"]}},"required":["program","action"]}',
  TerminalResumeSettings:
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"rules":{"type":["array"],"maxItems":64,"items":{"$ref":"TerminalResumeRule"}}},"required":["enabled","rules"]}',
  TerminalResumeState:
    '{"type":["object"],"additionalProperties":false,"properties":{"settings":{"$ref":"TerminalResumeSettings"},"saved":{"type":["array"],"maxItems":64,"items":{"$ref":"TerminalSavedProgram"}},"more":{"type":["boolean"]}},"required":["settings","saved","more"]}',
  TerminalSavedProgram:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"command":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"folder":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"savedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"comesBack":{"type":["boolean"]},"open":{"type":["boolean"]}},"required":["terminalId","title","command","savedAtMs","comesBack","open"]}',
  TerminalSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"kind":{"type":["string"],"enum":["shell","run"]},"channelId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"folder":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"shell":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"runsOn":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"startedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"state":{"type":["string"],"enum":["running","exited"]},"exitStatus":{"type":["integer"],"minimum":-2147483648,"maximum":2147483647},"endedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"programStatus":{"$ref":"TerminalProgramStatus"},"resumeCommand":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"resumedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["terminalId","title","kind","requestId","folder","shell","runsOn","startedAtMs","state"]}',
  TerminalViewId:
    '{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"}',
  TerminalViewParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"},"viewId":{"$ref":"TerminalViewId"},"cols":{"type":["integer"],"minimum":2,"maximum":1000},"rows":{"type":["integer"],"minimum":1,"maximum":1000}},"required":["terminalId","viewId","cols","rows"]}',
  TranscriptAttachment:
    '{"type":["object"],"additionalProperties":false,"properties":{"attachmentId":{"type":["string"],"maxLength":71,"minLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mimeType":{"type":["string"],"maxLength":256},"size":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"name":{"type":["string"],"maxLength":1024}},"required":["attachmentId","mimeType","size"]}',
  TranscriptAttachmentRange:
    '{"type":["object"],"additionalProperties":false,"properties":{"attachmentId":{"type":["string"],"maxLength":71,"minLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mimeType":{"type":["string"],"maxLength":256},"size":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"offset":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"data":{"type":["string"],"maxLength":32768},"nextOffset":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["attachmentId","mimeType","size","offset","data"]}',
  TranscriptPage:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"rootConversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"parentConversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"omittedTurns":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"turns":{"type":["array"],"items":{"$ref":"TranscriptTurn"},"maxItems":50},"next":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["conversationId","rootConversationId","omittedTurns","turns"]}',
  TranscriptTool:
    '{"type":["object"],"additionalProperties":false,"properties":{"toolId":{"type":["string"],"maxLength":32768},"title":{"type":["string"],"maxLength":32768},"status":{"type":["string"],"maxLength":32768},"input":{"type":["string"],"maxLength":32768},"details":{"type":["string"],"maxLength":32768}},"required":["toolId","title","status","input","details"]}',
  TranscriptTurn:
    '{"type":["object"],"additionalProperties":false,"properties":{"turn":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"executionId":{"type":["string"],"maxLength":32768},"said":{"type":["string"],"maxLength":32768},"reply":{"type":["string"],"maxLength":32768},"tools":{"type":["array"],"items":{"$ref":"TranscriptTool"},"maxItems":100},"attachments":{"type":["array"],"items":{"$ref":"TranscriptAttachment"},"maxItems":100},"clipped":{"type":["boolean"]}},"required":["turn","said","reply","clipped"]}',
  UploadedFileAttachment:
    '{"type":["object"],"additionalProperties":false,"properties":{"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mimeType":{"type":["string"],"minLength":3,"maxLength":127,"pattern":"^[a-z0-9][a-z0-9!#$&^_.+-]*/[a-z0-9][a-z0-9!#$&^_.+-]*$"},"size":{"type":["integer"],"minimum":1,"maximum":67108864},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^/\\\\\\\\\\\\u0000-\\\\u001f\\\\u007f-\\\\u009f]+$"}},"required":["digest","mimeType","size","name"]}',
  UsageRow:
    '{"type":["object"],"additionalProperties":false,"required":["subject","costMicros","requests","turns","chatsActive","chatsCreated","issuesCreated","issuesClosed"],"properties":{"subject":{"$ref":"BudgetScopeRef"},"costMicros":{"$ref":"CostMicros"},"requests":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"turns":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"chatsActive":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"chatsCreated":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"issuesCreated":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"issuesClosed":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  UsageSummaryParams:
    '{"type":["object"],"additionalProperties":false,"required":["from","to","by"],"properties":{"from":{"type":["string"],"pattern":"^\\\\d{4}-\\\\d{2}-\\\\d{2}$"},"to":{"type":["string"],"pattern":"^\\\\d{4}-\\\\d{2}-\\\\d{2}$"},"by":{"type":["string"],"enum":["organization","team","person"]},"teamId":{"type":["string"],"minLength":1,"maxLength":256},"cursor":{"type":["string"],"minLength":1,"maxLength":512}}}',
  UsageSummaryResult:
    '{"type":["object"],"additionalProperties":false,"required":["from","to","asOfMs","reconciledThrough","rows","total"],"properties":{"from":{"type":["string"]},"to":{"type":["string"]},"asOfMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"reconciledThrough":{"type":["string","null"]},"unattributedMicros":{"$ref":"CostMicros"},"rows":{"type":["array"],"maxItems":1000,"items":{"$ref":"UsageRow"}},"total":{"$ref":"UsageRow"},"next":{"type":["string"],"minLength":1,"maxLength":512}}}',
  VaultErrorCode:
    '{"type":["string"],"enum":["vault_unavailable","vault_forbidden","vault_locked","vault_passphrase_policy","vault_wrong_passphrase","vault_busy","vault_cooldown","vault_session_closed","vault_session_owned","vault_already_configured","vault_capacity","vault_audit_unavailable","vault_migration_unavailable","vault_change_unchanged","vault_change_unchanged_audit_unavailable","vault_change_not_confirmed","vault_change_not_confirmed_audit_unavailable","vault_changed_audit_unavailable","vault_device_key_missing","vault_device_key_unavailable","vault_recovery_code_needed","vault_recovery_code_invalid","vault_wrong_recovery_code","vault_recovery_code_not_confirmed","vault_password_change_needed"]}',
  VaultPassphraseChangeState: '{"type":["string"],"enum":["locked"]}',
  VaultPassphraseChangeStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"VaultPassphraseChangeState"}},"required":["state"]}',
  VaultPassphraseParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"passphrase":{"type":["string"]}},"required":["passphrase"]}',
  VaultRecoveryCode:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"],"minLength":1,"maxLength":256}},"required":["code"]}',
  VaultRecoveryCodeParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"],"minLength":1,"maxLength":256}},"required":["code"]}',
  VaultState: '{"type":["string"],"enum":["unconfigured","locked","unlocked"]}',
  VaultStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"VaultState"},"shortPassword":{"type":["boolean"]},"retryAfterSeconds":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"recoveryCodeSetAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["state","shortPassword","retryAfterSeconds"]}',
  VisitorStatementParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"toward":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"windowKey":{"type":["string"],"pattern":"^[0-9a-f]{64}$"}},"required":["toward","windowKey"]}',
  VisitorStatementResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"statement":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"untilMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"origin":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048}},"required":["statement","untilMs","origin"]}',
  VmLifetimeMode: '{"type":["string"],"enum":["never","after"]}',
  VmLifetimeSeconds: '{"type":["integer"],"minimum":1,"maximum":4294967295}',
  VoiceCall:
    '{"type":["object"],"additionalProperties":false,"properties":{"transport":{"$ref":"VoiceTransport"},"callUrl":{"type":["string"],"minLength":1,"maxLength":2048},"clientSecret":{"type":["string"],"minLength":1,"maxLength":4096},"expiresAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"model":{"type":["string"],"minLength":1,"maxLength":128},"grantId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"leaseExpiresAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["transport","callUrl","clientSecret","expiresAt","model"]}',
  VoiceCallLeaseParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"grantId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["grantId"]}',
  VoiceCallLeaseResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"expiresAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["expiresAt"]}',
  VoiceCallPlace: '{"type":["string"],"enum":["decisions"]}',
  VoiceErrorCode:
    '{"type":["string"],"enum":["voice_not_configured","voice_key_missing","voice_key_rejected","voice_unreachable","voice_storage_unavailable","voice_audit_unavailable","vault_locked","decision_not_waiting","voice_grant_unknown"]}',
  VoiceReadArguments:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"path":{"type":["string"],"maxLength":1024},"offset":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"query":{"type":["string"],"minLength":1,"maxLength":200}}}',
  VoiceReadParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"grantId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"tool":{"$ref":"VoiceReadTool"},"arguments":{"$ref":"VoiceReadArguments"}},"required":["grantId","askId","tool","arguments"]}',
  VoiceReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"text":{"type":["string"],"maxLength":16384,"x-utf8MaxBytes":16384},"next":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["text"]}',
  VoiceReadTool:
    '{"type":["string"],"enum":["read_chat","list_changes","read_change","list_files","read_file","search_files"]}',
  VoiceSaveKeyParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"type":["string"],"minLength":1,"maxLength":256,"pattern":"^[!-~]+$"}},"required":["key"]}',
  VoiceStartCallParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"place":{"$ref":"VoiceCallPlace"}},"required":[]}',
  VoiceStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"keySaved":{"type":["boolean"]},"model":{"type":["string"],"minLength":1,"maxLength":128}},"required":["keySaved","model"]}',
  VoiceToolName:
    '{"type":["string"],"enum":["send_to_agent","stop_agent","read_chat","list_changes","read_change","list_files","read_file","search_files","open_decision","pick_choice","decide","undo","later","rethink"]}',
  VoiceTransport: '{"type":["string"],"enum":["webrtc","scripted"]}',
  WorkOwner:
    '{"type":["object"],"additionalProperties":false,"required":["kind","id"],"properties":{"kind":{"type":["string"],"enum":["person","group"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  WorkspaceAction:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"WorkspaceActionKind"},"open":{"type":["boolean"]},"view":{"$ref":"WorkspaceView"},"widget":{"$ref":"WorkspaceWidget"},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"place":{"$ref":"WorkspaceOpenPlace"}},"required":["kind"]}',
  WorkspaceActionKind:
    '{"type":["string"],"enum":["sidebar","session_list","panel","panel_tab","show","open_conversation","focus_pane","close_pane"]}',
  WorkspaceAnswerOutcome: '{"type":["string"],"enum":["applied","unchanged","refused"]}',
  WorkspaceAnswerParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"windowId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"commandId":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"outcome":{"$ref":"WorkspaceAnswerOutcome"},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"code":{"$ref":"WorkspaceCommandRefusal"}},"required":["windowId","commandId","outcome"]}',
  WorkspaceAnswerResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"settled":{"type":["boolean"]}},"required":["settled"]}',
  WorkspaceAppView:
    '{"type":["object"],"additionalProperties":false,"properties":{"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"view":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32,"pattern":"^[a-z0-9][a-z0-9_-]*$"}},"required":["appId","view"]}',
  WorkspaceArrangeAction:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"WorkspaceArrangeKind"},"open":{"type":["boolean"]},"view":{"$ref":"WorkspaceView"},"widget":{"$ref":"WorkspaceWidget"},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"place":{"$ref":"WorkspaceOpenPlace"}},"required":["kind"]}',
  WorkspaceArrangeKind:
    '{"type":["string"],"enum":["sidebar","session_list","panel","panel_tab","show","open_conversation","focus_pane"]}',
  WorkspaceArrangeParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"windowId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"action":{"$ref":"WorkspaceArrangeAction"}},"required":["action"]}',
  WorkspaceArrangement: '{"type":["string"],"enum":["columns","sidebar"]}',
  WorkspaceClosePaneParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"windowId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["conversationId"]}',
  WorkspaceColumn:
    '{"type":["object"],"additionalProperties":false,"properties":{"widthPercent":{"type":["integer"],"minimum":0,"maximum":100},"panes":{"type":["array"],"minItems":1,"maxItems":8,"items":{"$ref":"WorkspacePane"}}},"required":["widthPercent","panes"]}',
  WorkspaceCommand:
    '{"type":["object"],"additionalProperties":false,"properties":{"windowId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"commandId":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"action":{"$ref":"WorkspaceAction"}},"required":["windowId","commandId","action"]}',
  WorkspaceCommandRefusal:
    '{"type":["string"],"enum":["conversation_not_listed","not_on_screen","tab_not_found","no_session_list","no_chat_focused","no_room","covered"]}',
  WorkspaceControlResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"windowId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"changed":{"type":["boolean"]}},"required":["windowId","revision","changed"]}',
  WorkspaceOpenPlace: '{"type":["string"],"enum":["beside","right","below","here"]}',
  WorkspacePane:
    '{"type":["object"],"additionalProperties":false,"properties":{"heightPercent":{"type":["integer"],"minimum":0,"maximum":100},"focused":{"type":["boolean"]},"item":{"$ref":"WorkspacePaneItem"}},"required":["heightPercent","focused","item"]}',
  WorkspacePaneItem:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"WorkspacePaneKind"},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"widget":{"$ref":"WorkspaceWidget"},"app":{"$ref":"WorkspaceAppView"}},"required":["kind"]}',
  WorkspacePaneKind:
    '{"type":["string"],"enum":["conversation","draft","widget","terminal","app"]}',
  WorkspacePanel:
    '{"type":["object"],"additionalProperties":false,"properties":{"open":{"type":["boolean"]},"tabs":{"type":["array"],"minItems":0,"maxItems":16,"items":{"$ref":"WorkspaceWidget"}},"front":{"$ref":"WorkspaceWidget"}},"required":["open","tabs"]}',
  WorkspacePublishParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"windowId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"window":{"$ref":"WorkspaceWindow"}},"required":["windowId","revision"]}',
  WorkspacePublishResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"applied":{"type":["boolean"]}},"required":["revision","applied"]}',
  WorkspaceShowing: '{"type":["string"],"enum":["panes","agents","widget"]}',
  WorkspaceView: '{"type":["string"],"enum":["panes","agents"]}',
  WorkspaceWidget:
    '{"type":["object"],"additionalProperties":false,"properties":{"plugin":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["plugin","id"]}',
  WorkspaceWindow:
    '{"type":["object"],"additionalProperties":false,"properties":{"arrangement":{"$ref":"WorkspaceArrangement"},"sidebar":{"type":["boolean"]},"sessionList":{"type":["boolean"]},"showing":{"$ref":"WorkspaceShowing"},"widget":{"$ref":"WorkspaceWidget"},"panel":{"$ref":"WorkspacePanel"},"columns":{"type":["array"],"minItems":1,"maxItems":8,"items":{"$ref":"WorkspaceColumn"}}},"required":["arrangement","sidebar","sessionList","showing","panel","columns"]}',
}
/** One schema node of a definition in productShapeSources. */
export type ProductShapeNode = {
  readonly $ref?: string
  readonly type?: readonly (
    "object" | "array" | "string" | "integer" | "boolean" | "null"
  )[]
  readonly const?: unknown
  readonly enum?: readonly unknown[]
  readonly properties?: Readonly<Record<string, ProductShapeNode>>
  readonly required?: readonly string[]
  readonly additionalProperties?: false
  readonly items?: ProductShapeNode
  readonly minItems?: number
  readonly maxItems?: number
  readonly uniqueItems?: boolean
  readonly minLength?: number
  readonly maxLength?: number
  readonly pattern?: string
  readonly "x-utf8MaxBytes"?: number
  readonly minimum?: number
  readonly maximum?: number
  readonly allOf?: readonly ProductShapeNode[]
  readonly anyOf?: readonly ProductShapeNode[]
  readonly oneOf?: readonly ProductShapeNode[]
  readonly not?: ProductShapeNode
  readonly if?: ProductShapeNode
  readonly then?: ProductShapeNode
  readonly else?: ProductShapeNode
}
