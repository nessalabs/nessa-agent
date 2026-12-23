/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
/** The name of a schema definition in productShapeSources. */
export type ProductShapeName =
  | "AccountApproval"
  | "AccountApprovalId"
  | "AccountDevice"
  | "AccountDeviceKind"
  | "AccountKeyApprovalsResult"
  | "AccountKeyChangeResult"
  | "AccountKeyDevicesResult"
  | "AccountKeyRequest"
  | "AccountKeyState"
  | "AccountKeyStatus"
  | "AccountKeyUnlock"
  | "AccountKeyUnlocksResult"
  | "Agent37Status"
  | "AgentAccount"
  | "AgentAccountId"
  | "AgentAccountKind"
  | "AgentAccountListResult"
  | "AgentAccountSignIn"
  | "AgentAccountSignInCommandResult"
  | "AgentAccountState"
  | "AgentAccountVariable"
  | "AgentCatalogStatus"
  | "AgentDescription"
  | "AgentLaunch"
  | "AgentLaunchSource"
  | "AgentLaunchSourceChoice"
  | "AgentModelOption"
  | "AgentOption"
  | "AgentProfile"
  | "AgentRuntimeGeneration"
  | "AgentRuntimeInvalidReason"
  | "AgentRuntimeNote"
  | "AgentRuntimeNoteKind"
  | "AgentRuntimeState"
  | "AgentRuntimeStatus"
  | "AgentStartedSource"
  | "AgentsApplyLaunchSourcesResult"
  | "AgentsDescribeResult"
  | "AgentsListResult"
  | "AgentsNativeHooks"
  | "AgentsRecheckRuntimesResult"
  | "AgentsRuntimeStatusResult"
  | "AgentsSetEnabledResult"
  | "AgentsSetExecutablePathResult"
  | "AgentsSetLaunchSourceResult"
  | "AgentsSetNativeHooksResult"
  | "AppCatalogueEntry"
  | "AppCatalogueTrust"
  | "AppCommand"
  | "AppDesktopRequest"
  | "AppDigest"
  | "AppPackage"
  | "AppPackageAsset"
  | "AppRecord"
  | "AppRecordCursor"
  | "AppRecordDeleteResult"
  | "AppRecordListResult"
  | "AppRecordReadResult"
  | "AppRecordWriteResult"
  | "AppReview"
  | "AppRight"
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
  | "AppsApproveVersionResult"
  | "AppsBlockSourceResult"
  | "AppsCatalogueResult"
  | "AppsInstallResult"
  | "AppsInstalledResult"
  | "AppsIssueCredentialResult"
  | "AppsPackageResult"
  | "AppsPermissionsResult"
  | "AppsRevokeCredentialsResult"
  | "AppsSetMountedResult"
  | "AppsSetPermissionResult"
  | "AppsStopResult"
  | "AppsTransferBeginResult"
  | "AppsTransferReadResult"
  | "AppsTransferWriteResult"
  | "AppsTrustedResult"
  | "AppsUninstallResult"
  | "AppsUntrustResult"
  | "AppsUpdateResult"
  | "ArtifactActor"
  | "ArtifactActorKind"
  | "ArtifactAnchor"
  | "ArtifactChangeKind"
  | "ArtifactChanged"
  | "ArtifactChat"
  | "ArtifactChatsResult"
  | "ArtifactComment"
  | "ArtifactCommentCursor"
  | "ArtifactCommentId"
  | "ArtifactCommentReply"
  | "ArtifactCommentResult"
  | "ArtifactCommentsResult"
  | "ArtifactCopy"
  | "ArtifactCopyState"
  | "ArtifactFolder"
  | "ArtifactFolderId"
  | "ArtifactFollowed"
  | "ArtifactGetResult"
  | "ArtifactId"
  | "ArtifactKind"
  | "ArtifactLibraryCursor"
  | "ArtifactLibraryResult"
  | "ArtifactLibraryRow"
  | "ArtifactOpenedResult"
  | "ArtifactPlace"
  | "ArtifactPlacement"
  | "ArtifactReach"
  | "ArtifactReadResult"
  | "ArtifactRepliesResult"
  | "ArtifactSaveResult"
  | "ArtifactSource"
  | "ArtifactSourceKind"
  | "ArtifactVersion"
  | "ArtifactVersionsResult"
  | "ArtifactWriteResult"
  | "AttachmentBeginResult"
  | "AttachmentWriteResult"
  | "AwsChange"
  | "AwsChangeAction"
  | "AwsProfile"
  | "AwsProfileKind"
  | "AwsProfilesResult"
  | "AwsSetupGatewayResult"
  | "AwsSetupOffer"
  | "AwsSetupReadResult"
  | "AwsSetupResult"
  | "AwsSetupStep"
  | "AwsSetupTrouble"
  | "AwsSetupView"
  | "BoatSignInState"
  | "BoatStatus"
  | "BrowserAgentChanged"
  | "BrowserLoginCodeResult"
  | "BudgetChangeResult"
  | "BudgetLimitView"
  | "BudgetListResult"
  | "BudgetPeriod"
  | "BudgetScopeRef"
  | "CatalogSnapshotId"
  | "CatalogueDescriptor"
  | "CatalogueEntryKey"
  | "CatalogueManifestRequest"
  | "CataloguePass"
  | "ChangeFlow"
  | "ChangeGuide"
  | "ChangeOverview"
  | "ChangeSmaller"
  | "ChangeSmallerGroup"
  | "ChangeSmallerRest"
  | "ChangedFile"
  | "ChangedStatus"
  | "ChangesFileResult"
  | "ChangesGuideReadResult"
  | "ChangesGuideSetResult"
  | "ChangesPath"
  | "ChangesReadResult"
  | "ChangesRepository"
  | "ChangesTotals"
  | "ChangesVersion"
  | "Channel"
  | "ChannelCreateResult"
  | "ChannelFolderPack"
  | "ChannelFolderPackResult"
  | "ChannelFolderReadResult"
  | "ChannelFolderSeedResult"
  | "ChannelIcon"
  | "ChannelIconResult"
  | "ChannelListResult"
  | "ChannelPlace"
  | "ChannelSetCoordinatorResult"
  | "ChannelSetDefaultsResult"
  | "ChannelSetHomeResult"
  | "ChannelTwin"
  | "ChannelTwinOf"
  | "Cloud"
  | "CloudBoxCreateResult"
  | "CloudBoxDeleteResult"
  | "CloudBoxRefusedFor"
  | "CloudBoxRemoveResult"
  | "CloudBoxResult"
  | "CloudBoxState"
  | "CloudBoxSummary"
  | "CloudBoxWakeResult"
  | "CloudBoxesListResult"
  | "CloudChoice"
  | "CloudDeviceId"
  | "CloudLimitDetails"
  | "CloudLimitName"
  | "CloudMachine"
  | "CloudPageId"
  | "CloudReleaseId"
  | "CloudUsage"
  | "CloudUsageAmount"
  | "CompactionReportingSupport"
  | "ComputeAccount"
  | "ComputeAccounts"
  | "ComputeAddress"
  | "ComputeAddresses"
  | "ComputeCloud"
  | "ComputeGroup"
  | "ComputeGroupSummary"
  | "ComputeGroups"
  | "ComputeJobRead"
  | "ComputeJobState"
  | "ComputeMachine"
  | "ComputeMachineState"
  | "ComputeOffer"
  | "ComputeOffers"
  | "ComputePrice"
  | "ComputePrices"
  | "ComputeRunResult"
  | "ComputeStopResult"
  | "ConnectorAuthorizeResult"
  | "ConnectorChangeResult"
  | "ConnectorKind"
  | "ConnectorListResult"
  | "ConnectorStatus"
  | "ConversationAgentExit"
  | "ConversationAgentFeatures"
  | "ConversationAgentPlan"
  | "ConversationAgentSource"
  | "ConversationAnswerOption"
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
  | "ConversationCapabilities"
  | "ConversationCapability"
  | "ConversationCarriedTurn"
  | "ConversationCatalogueHeadParams"
  | "ConversationCatalogueHeadResult"
  | "ConversationCatalogueManifestParams"
  | "ConversationCatalogueManifestResult"
  | "ConversationCatalogueResolveParams"
  | "ConversationCatalogueResolveResult"
  | "ConversationCommandOutcome"
  | "ConversationCommandReceipt"
  | "ConversationCommandStage"
  | "ConversationCreateResult"
  | "ConversationDecisionsResult"
  | "ConversationDisposition"
  | "ConversationEarlier"
  | "ConversationEvent"
  | "ConversationEventCursor"
  | "ConversationEventKind"
  | "ConversationEvents"
  | "ConversationExpectedSelection"
  | "ConversationHandoff"
  | "ConversationHandoffAgent"
  | "ConversationLease"
  | "ConversationLifecycle"
  | "ConversationLifecyclePhase"
  | "ConversationListFollowed"
  | "ConversationListResult"
  | "ConversationLive"
  | "ConversationMcpTool"
  | "ConversationMessage"
  | "ConversationMessageApp"
  | "ConversationMessageDelivery"
  | "ConversationMessageReceipt"
  | "ConversationMessageRetiredReason"
  | "ConversationMessageState"
  | "ConversationMessageStatus"
  | "ConversationMessageStatusResult"
  | "ConversationMutationResult"
  | "ConversationNote"
  | "ConversationNoteAuthor"
  | "ConversationNoteAuthorKind"
  | "ConversationNoticeKind"
  | "ConversationObserveCursor"
  | "ConversationObserveResult"
  | "ConversationPart"
  | "ConversationPartPosition"
  | "ConversationPauseAutoPickResult"
  | "ConversationPeekResult"
  | "ConversationPending"
  | "ConversationPendingMode"
  | "ConversationPermission"
  | "ConversationPermissionAsk"
  | "ConversationPermissionDeadline"
  | "ConversationPermissionOption"
  | "ConversationPermissionOptionEffect"
  | "ConversationPermissionOrigin"
  | "ConversationPermissionOriginKind"
  | "ConversationPermissionReviewResult"
  | "ConversationPermissionRulesResult"
  | "ConversationPlanProgress"
  | "ConversationPlanStep"
  | "ConversationPublishAsk"
  | "ConversationQuestion"
  | "ConversationQuestionEntry"
  | "ConversationQuestionReviewResult"
  | "ConversationReadAttachmentParams"
  | "ConversationReadTranscriptParams"
  | "ConversationReceipt"
  | "ConversationReceiptResult"
  | "ConversationRecordsHeadResult"
  | "ConversationRecordsPageResult"
  | "ConversationReorderOutcome"
  | "ConversationReorderResult"
  | "ConversationResetSandboxResult"
  | "ConversationReviewEntry"
  | "ConversationRevokePermissionRuleResult"
  | "ConversationRow"
  | "ConversationRuntime"
  | "ConversationSandbox"
  | "ConversationSearchTranscriptParams"
  | "ConversationSelectionErrorDetails"
  | "ConversationSelectionOutcome"
  | "ConversationSetApprovalModeResult"
  | "ConversationSetModelResult"
  | "ConversationSetUsageLimitAutoContinueResult"
  | "ConversationSetup"
  | "ConversationSetupStep"
  | "ConversationShare"
  | "ConversationShareResult"
  | "ConversationSharesCursor"
  | "ConversationSharesResult"
  | "ConversationStartupFailure"
  | "ConversationStartupFailureCode"
  | "ConversationSubscribeResult"
  | "ConversationSubscriptionEndReason"
  | "ConversationSubscriptionEnded"
  | "ConversationSubscriptionId"
  | "ConversationSummary"
  | "ConversationSwitchAgentResult"
  | "ConversationTool"
  | "ConversationToolChange"
  | "ConversationToolPolicy"
  | "ConversationToolPreset"
  | "ConversationToolStep"
  | "ConversationTurnFacts"
  | "ConversationUnreadable"
  | "ConversationUsageLimit"
  | "ConversationView"
  | "ConversationViewCursor"
  | "ConversationViewed"
  | "ConversationWebhookCursorResult"
  | "ConversationWebhookResetResult"
  | "ConversationsLive"
  | "ConversationsShared"
  | "CopiesChangeResult"
  | "CopiesComputersResult"
  | "CopiesFindParams"
  | "CopiesFindResult"
  | "CopiesListResult"
  | "CopiesReadResult"
  | "CopiesState"
  | "CopiesStatus"
  | "CopyComputer"
  | "CopyRow"
  | "CostMicros"
  | "CredentialListResult"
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
  | "DirectoryGrant"
  | "DirectoryGrantsResult"
  | "DirectoryOrganization"
  | "DirectoryPerson"
  | "DirectoryRevokeResult"
  | "DirectorySearchResult"
  | "DirectoryShareResult"
  | "DirectoryTeam"
  | "DirectoryTeamsResult"
  | "DocChangeResult"
  | "DocChanged"
  | "DocDoneResult"
  | "DocEndReason"
  | "DocEnded"
  | "DocJoinResult"
  | "DocKeepResult"
  | "DocLiveId"
  | "DocPartResult"
  | "DocPerson"
  | "DocPersonKeyResult"
  | "DocPersonKind"
  | "DocPresence"
  | "ElicitationForwardingSupport"
  | "EmptyResult"
  | "EnterpriseInspectInviteResult"
  | "EnterpriseInviteIssuer"
  | "EnterpriseInviteResult"
  | "EnterpriseInvitesResult"
  | "EnterpriseJoinResult"
  | "EnterpriseLeaveResult"
  | "EnterpriseOpenInvite"
  | "EnterpriseOrganization"
  | "EnterprisePeopleOrg"
  | "EnterprisePeoplePerson"
  | "EnterprisePeopleResult"
  | "EnterprisePrepareAdminResult"
  | "EnterpriseRevisionResult"
  | "EnterpriseRole"
  | "EnterpriseStatusResult"
  | "EnterpriseViewAge"
  | "ExistingCredentialResult"
  | "FileLines"
  | "FileRef"
  | "FolderChangeResult"
  | "FolderListResult"
  | "FolderPlacement"
  | "FollowId"
  | "FollowPlace"
  | "FollowRefusal"
  | "FollowsChanged"
  | "FollowsEnded"
  | "GatewayEpoch"
  | "GatewayRuntimeStatus"
  | "GithubAccount"
  | "GithubAddCommentResult"
  | "GithubAppReadResult"
  | "GithubAppRegisterResult"
  | "GithubCode"
  | "GithubCommentsResult"
  | "GithubConnectEnd"
  | "GithubConnectState"
  | "GithubConnection"
  | "GithubFeedCheckRun"
  | "GithubFeedComment"
  | "GithubFeedIssue"
  | "GithubFeedPull"
  | "GithubFeedResult"
  | "GithubLiveEvents"
  | "GithubReactCommentResult"
  | "GithubRepositoriesResult"
  | "GithubRepository"
  | "GithubUnreactCommentResult"
  | "GrantFollowed"
  | "GrantHeld"
  | "GroupChangeResult"
  | "GroupListResult"
  | "GroupMemberView"
  | "GroupMembersResult"
  | "GroupView"
  | "GuestDialResult"
  | "GuestKeyResult"
  | "GuestRefreshResult"
  | "GuidePart"
  | "ImageAttachment"
  | "IncomingElicitationSupport"
  | "InstalledApp"
  | "Issue"
  | "IssueActor"
  | "IssueAssignment"
  | "IssueCard"
  | "IssueChildrenCursor"
  | "IssueChildrenResult"
  | "IssueCommentResult"
  | "IssueCounts"
  | "IssueCreateResult"
  | "IssueCursor"
  | "IssueDecision"
  | "IssueEntry"
  | "IssueEvent"
  | "IssueExternal"
  | "IssueFollowed"
  | "IssueGithubCheck"
  | "IssueGithubIssue"
  | "IssueGithubMark"
  | "IssueGithubPull"
  | "IssueGithubReads"
  | "IssueHandOffResult"
  | "IssueIntent"
  | "IssueLinkExternalResult"
  | "IssueListResult"
  | "IssueOpenedValues"
  | "IssuePriority"
  | "IssueProjectCount"
  | "IssueReadGithubResult"
  | "IssueReadResult"
  | "IssueReadTextResult"
  | "IssueSetHelperResult"
  | "IssueSetStatusResult"
  | "IssueSlotCallResult"
  | "IssueSlotPage"
  | "IssueSlotResult"
  | "IssueSourceResult"
  | "IssueSourceState"
  | "IssueSourceView"
  | "IssueStatus"
  | "IssueSyncResult"
  | "IssueSyncStatus"
  | "IssueUpdateResult"
  | "IssuedCredentialResult"
  | "LibraryChangeResult"
  | "LinkedFile"
  | "ListCursor"
  | "McpAuthorizationPhase"
  | "McpCallToolResult"
  | "McpInspectedTool"
  | "McpInspectedUi"
  | "McpReadResourceResult"
  | "McpRemoteErrorDetails"
  | "McpRemoteObservation"
  | "McpSendMessageResult"
  | "McpServerAuthorization"
  | "McpServerKind"
  | "McpServerListEntry"
  | "McpServerProblemCode"
  | "McpServersAuditUnavailableDetails"
  | "McpServersAuthorizeResult"
  | "McpServersConfigTooLargeDetails"
  | "McpServersErrorCode"
  | "McpServersInspectCut"
  | "McpServersInspectResult"
  | "McpServersInvalidDetails"
  | "McpServersListResult"
  | "McpServersRevisionConflictDetails"
  | "McpServersRevokeResult"
  | "McpServersStorageUnavailableDetails"
  | "McpServersWriteResult"
  | "McpUiCsp"
  | "McpUiPermissions"
  | "MembershipRole"
  | "MembershipSource"
  | "ModelAccountChangeResult"
  | "ModelAccountView"
  | "ModelChange"
  | "ModelChangeEffect"
  | "ModelProviderName"
  | "ModelSwitchReportingSupport"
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
  | "NessaCloudHookCreateResult"
  | "NessaCloudHookProvider"
  | "NessaCloudHookSummary"
  | "NessaCloudHooksListResult"
  | "NessaCloudHooksStreamState"
  | "NessaCloudSignInCause"
  | "NessaCloudSignInState"
  | "NessaCloudStatus"
  | "NessaCloudTier"
  | "OfferSubject"
  | "OrgDirectoryListing"
  | "OrgGatewayProofResult"
  | "OrgKeysResult"
  | "OrgLinkStatusResult"
  | "OrgLinkView"
  | "OrgPolicyGetResult"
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
  | "OwnerPeopleResult"
  | "OwnerPerson"
  | "OwnerTransferResult"
  | "Page"
  | "PageAccess"
  | "PageAccessFixed"
  | "PageAnyoneRole"
  | "PageArtifactResult"
  | "PageChangeResult"
  | "PageDeleteResult"
  | "PageDraft"
  | "PageFindResult"
  | "PageFirst"
  | "PageKind"
  | "PageListResult"
  | "PageLive"
  | "PageLiveRelease"
  | "PageOptions"
  | "PagePeopleResult"
  | "PagePerson"
  | "PagePersonId"
  | "PagePersonResult"
  | "PagePersonState"
  | "PageRelease"
  | "PageReleasesResult"
  | "PageRemovePersonResult"
  | "PageRestoreSaveResult"
  | "PageResult"
  | "PageRole"
  | "PageSave"
  | "PageSaveId"
  | "PageSavesResult"
  | "PageStandingResult"
  | "PageState"
  | "PageSummary"
  | "PageVisitDay"
  | "PageVisitsResult"
  | "PairingActivationStop"
  | "PairingApproveResult"
  | "PairingCreateResult"
  | "PairingInitiator"
  | "PairingInitiatorKind"
  | "PairingIntroduction"
  | "PairingLinkingApply"
  | "PairingOwnerPhase"
  | "PairingOwnerStatus"
  | "PairingPendingResult"
  | "PairingReceiver"
  | "PairingSetLinkingResult"
  | "PairingSetTunnelResult"
  | "PairingTerminal"
  | "PairingTerminalCause"
  | "PairingTunnelMode"
  | "PairingTunnelResult"
  | "PairingTunnelStatus"
  | "PairingWaiting"
  | "PeerFollowResult"
  | "PeerGateway"
  | "PeerListResult"
  | "PeerPhase"
  | "PeerSync"
  | "PeerSyncState"
  | "PermissionDeferralSupport"
  | "PermissionDenialSupport"
  | "PermissionReviewNotice"
  | "PermissionReviewWaiting"
  | "PermissionRule"
  | "PermissionRuleEffect"
  | "PersonChangeResult"
  | "PersonInvite"
  | "PersonInviteParams"
  | "PersonInviteResult"
  | "PersonInvitesResult"
  | "PersonMembershipResult"
  | "PersonName"
  | "PersonRenameResult"
  | "PhoneAuthorizationStatus"
  | "PhoneConsent"
  | "PhoneDiscovery"
  | "PhoneOriginal"
  | "PhoneOwnerSource"
  | "PolicyCloseSessionSupport"
  | "PolicyEndTurnSupport"
  | "PreToolPolicySupport"
  | "PreviewOpenResult"
  | "ProductCredentialMetadata"
  | "ProductGrant"
  | "ProductResource"
  | "ProductSessionReady"
  | "ProfileChangeResult"
  | "ProfileListResult"
  | "ProjectRuleHistoryEntry"
  | "ProjectRuleProposal"
  | "ProjectRuleRecord"
  | "ProjectRuleSource"
  | "ProjectRulesParams"
  | "ProjectRulesResult"
  | "ProviderBoard"
  | "ProviderBoardCard"
  | "ProviderCloseOutcome"
  | "ProviderCloseResult"
  | "ProviderIssueComment"
  | "ProviderIssueDiscussion"
  | "ProviderProbeResult"
  | "ProviderReviewDiscussion"
  | "ProviderReviewFile"
  | "ProviderReviewLifecycle"
  | "ProviderReviewLine"
  | "ProviderReviewRevision"
  | "ProviderReviewSide"
  | "ProviderReviewSummary"
  | "PublishingPausedDetails"
  | "RecordPageRequest"
  | "RecordScope"
  | "RecordWireRecord"
  | "ReferenceKind"
  | "ReferenceOpenResult"
  | "RemoteCredentialResult"
  | "RemoteGateway"
  | "RemoteListResult"
  | "ReplyStyleChoice"
  | "ReplyStyleEffective"
  | "ReplyStyleMode"
  | "ReplyStyleRoles"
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
  | "ServerHealthResult"
  | "ServerReachResult"
  | "SessionChallenge"
  | "SessionChild"
  | "SessionCloseReason"
  | "SessionIdentity"
  | "SessionTermination"
  | "ShareAccessLevel"
  | "ShareCandidateTeam"
  | "ShareCandidatesResult"
  | "ShareChangeResult"
  | "ShareChatsResult"
  | "ShareListResult"
  | "ShareOfferResult"
  | "ShareOfferView"
  | "ShareOffersResult"
  | "ShareReceivedCursor"
  | "ShareReceivedResult"
  | "ShareSubjectRef"
  | "ShareView"
  | "SharedResourceRef"
  | "TabKind"
  | "TabOpenResult"
  | "TeamConnector"
  | "TerminalId"
  | "TerminalListResult"
  | "TerminalListed"
  | "TerminalOpenResult"
  | "TerminalOutput"
  | "TerminalProgramStatus"
  | "TerminalReadResult"
  | "TerminalResumeRule"
  | "TerminalResumeSettings"
  | "TerminalResumeState"
  | "TerminalSavedProgram"
  | "TerminalSummary"
  | "TerminalViewId"
  | "TranscriptAttachment"
  | "TranscriptAttachmentRange"
  | "TranscriptPage"
  | "TranscriptTool"
  | "TranscriptTurn"
  | "UploadedFileAttachment"
  | "UsageRow"
  | "UsageSummaryResult"
  | "VaultPassphraseChangeState"
  | "VaultPassphraseChangeStatus"
  | "VaultRecoveryCode"
  | "VaultState"
  | "VaultStatus"
  | "VisitorStatementResult"
  | "VoiceCall"
  | "VoiceCallLeaseResult"
  | "VoiceReadResult"
  | "VoiceStatus"
  | "VoiceTransport"
  | "WebhookNativeMutations"
  | "WebhookPendingOutcome"
  | "WebhookRefusal"
  | "WebhookStatus"
  | "WorkOwner"
  | "WorkspaceAction"
  | "WorkspaceActionKind"
  | "WorkspaceAnswerResult"
  | "WorkspaceAppView"
  | "WorkspaceArrangement"
  | "WorkspaceColumn"
  | "WorkspaceCommand"
  | "WorkspaceControlResult"
  | "WorkspaceOpenPlace"
  | "WorkspaceOpenWindow"
  | "WorkspacePane"
  | "WorkspacePaneItem"
  | "WorkspacePaneKind"
  | "WorkspacePanel"
  | "WorkspacePublishResult"
  | "WorkspaceReadResult"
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
/** The schema definitions each product method answers with. */
export const productMethodResults: Readonly<Record<string, readonly string[]>> = {
  "session.authenticate": ["ProductSessionReady"],
  "auth.session": ["ProductSessionReady"],
  "session.refresh": ["ProductSessionReady"],
  "server.health": ["ServerHealthResult"],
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
  "agents.follow": ["EmptyResult"],
  "follows.stop": ["EmptyResult"],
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
  "grants.follow": ["EmptyResult"],
  "conversation.subscribe": ["ConversationSubscribeResult"],
  "conversation.followList": ["EmptyResult"],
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
  "workspace.read": ["WorkspaceReadResult"],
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
  "preview.open": ["PreviewOpenResult"],
  "cloud.aws.profiles": ["AwsProfilesResult"],
  "cloud.aws.begin": ["AwsSetupResult"],
  "cloud.aws.read": ["AwsSetupReadResult"],
  "cloud.aws.plan": ["AwsSetupResult"],
  "cloud.aws.back": ["AwsSetupResult"],
  "cloud.aws.approve": ["AwsSetupResult"],
  "cloud.aws.remove": ["AwsSetupResult"],
  "cloud.aws.again": ["AwsSetupResult"],
  "cloud.aws.close": ["EmptyResult"],
  "cloud.aws.gateway": ["AwsSetupGatewayResult"],
  "cloud.boxes.list": ["CloudBoxesListResult"],
  "cloud.boxes.create": ["CloudBoxCreateResult"],
  "cloud.boxes.ensure": ["CloudBoxCreateResult"],
  "cloud.boxes.wake": ["CloudBoxWakeResult"],
  "cloud.boxes.sleep": ["CloudBoxResult"],
  "cloud.boxes.rename": ["CloudBoxResult"],
  "cloud.boxes.delete": ["CloudBoxDeleteResult"],
  "cloud.boxes.remove": ["CloudBoxRemoveResult"],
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
  "terminal.read": ["TerminalReadResult"],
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
  "issue.follow": ["EmptyResult"],
  "issue.children": ["IssueChildrenResult"],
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
  "nessaCloudHooks.setSigningSecret": ["NessaCloudHooksListResult"],
  "nessaCloudHooks.revoke": ["NessaCloudHooksListResult"],
  "nessaCloudHooks.deadLetters": ["NessaCloudDeadLettersResult"],
  "nessaCloudHooks.dismissDeadLetter": ["NessaCloudDeadLettersResult"],
  "artifact.create": ["ArtifactPlacement"],
  "artifact.rename": ["ArtifactPlacement"],
  "artifact.move": ["ArtifactPlacement"],
  "artifact.delete": ["LibraryChangeResult"],
  "artifact.chats": ["ArtifactChatsResult"],
  "artifact.link": ["LibraryChangeResult"],
  "artifact.unlink": ["LibraryChangeResult"],
  "artifact.follow": ["EmptyResult"],
  "folder.list": ["FolderListResult"],
  "folder.create": ["FolderChangeResult"],
  "folder.rename": ["FolderChangeResult"],
  "folder.move": ["FolderChangeResult"],
  "folder.delete": ["LibraryChangeResult"],
  "doc.join": ["DocJoinResult"],
  "doc.keep": ["DocKeepResult"],
  "doc.personKey": ["DocPersonKeyResult"],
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
  "page.replaceLink": ["PageChangeResult"],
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
  "accountKey.signOutDevice": ["AccountKeyChangeResult"],
  "accountKey.replaceCode": ["AccountKeyChangeResult"],
  "accountKey.acceptReplaced": ["AccountKeyChangeResult"],
  "accountKey.setServerAccess": ["AccountKeyChangeResult"],
  "accountKey.unlocks": ["AccountKeyUnlocksResult"],
  "nessaCloud.usage": ["CloudUsage"],
  "compute.accounts": ["ComputeAccounts"],
  "compute.connect": ["ComputeAccounts"],
  "compute.disconnect": ["ComputeAccounts"],
  "compute.prices": ["ComputePrices"],
  "compute.offers": ["ComputeOffers"],
  "compute.groups": ["ComputeGroups"],
  "compute.group": ["ComputeGroup"],
  "compute.start": ["ComputeGroup"],
  "compute.stop": ["ComputeStopResult"],
  "compute.addresses": ["ComputeAddresses"],
  "compute.run": ["ComputeRunResult"],
  "compute.startJob": ["EmptyResult"],
  "compute.readJob": ["ComputeJobRead"],
  "compute.stopJob": ["EmptyResult"],
}
/** The schema definition of each change a follow tells. */
export const productMethodChanges = {
  "agents.follow": "AgentsListResult",
  "grants.follow": "GrantFollowed",
  "conversation.followList": "ConversationListFollowed",
  "issue.follow": "IssueFollowed",
  "artifact.follow": "ArtifactFollowed",
} as const
/** The schema definition each product event carries. */
export const productEventPayloads: Readonly<Record<string, readonly string[] | null>> = {
  "session.challenge": ["SessionChallenge"],
  "session.terminated": ["SessionTermination"],
  "conversation.view": ["ConversationViewed"],
  "follows.changed": ["FollowsChanged"],
  "follows.ended": ["FollowsEnded"],
  "conversation.subscriptionEnded": ["ConversationSubscriptionEnded"],
  "permission.reviewWaiting": ["PermissionReviewWaiting"],
  "pairing.waiting": ["PairingWaiting"],
  "workspace.command": ["WorkspaceCommand"],
  "conversation.events": ["ConversationEvents"],
  "artifact.changed": ["ArtifactChanged"],
  "terminal.output": ["TerminalOutput"],
  "browser.agent": ["BrowserAgentChanged"],
  "terminal.listed": ["TerminalListed"],
  "rule.changed": ["RuleChanged"],
  "doc.changed": ["DocChanged"],
  "doc.presence": ["DocPresence"],
  "doc.ended": ["DocEnded"],
}
/** The schema definitions an answer or event leads to, and those the client reads by name (namedByClient in scripts/product-protocol/answer-shapes.mjs), as JSON text, annotations left out; references name a definition. Parsed on first use (protocol/product-shape.ts). */
export const productShapeSources: Readonly<Record<ProductShapeName, string>> = {
  AccountApproval:
    '{"type":["object"],"additionalProperties":false,"properties":{"approvalId":{"$ref":"AccountApprovalId"},"deviceName":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"kind":{"$ref":"AccountDeviceKind"},"number":{"type":["string"],"minLength":6,"maxLength":6,"pattern":"^[0-9]{6}$"},"askedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"expiresAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["approvalId","deviceName","kind","number","askedAt","expiresAt"]}',
  AccountApprovalId:
    '{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"}',
  AccountDevice:
    '{"type":["object"],"additionalProperties":false,"properties":{"deviceId":{"$ref":"CloudDeviceId"},"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"kind":{"$ref":"AccountDeviceKind"},"thisDevice":{"type":["boolean"]},"opens":{"type":["boolean"]},"signedIn":{"type":["boolean"]}},"required":["deviceId","name","kind","thisDevice","signedIn"]}',
  AccountDeviceKind: '{"type":["string"],"enum":["computer","phone","browser"]}',
  AccountKeyApprovalsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"approvals":{"type":["array"],"maxItems":50,"items":{"$ref":"AccountApproval"}},"next":{"$ref":"ListCursor"},"numberPending":{"type":["boolean"]}},"required":["approvals"]}',
  AccountKeyChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"status":{"$ref":"AccountKeyStatus"}},"required":["requestId","status"]}',
  AccountKeyDevicesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"devices":{"type":["array"],"maxItems":50,"items":{"$ref":"AccountDevice"}},"next":{"$ref":"ListCursor"}},"required":["devices"]}',
  AccountKeyRequest:
    '{"type":["object"],"additionalProperties":false,"properties":{"approvalId":{"$ref":"AccountApprovalId"},"number":{"type":["string"],"minLength":6,"maxLength":6,"pattern":"^[0-9]{6}$"},"confirmed":{"type":["boolean"]},"expiresAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["approvalId","confirmed","expiresAt"]}',
  AccountKeyState:
    '{"type":["string"],"enum":["none","missing","waiting","ready","changing","replaced"]}',
  AccountKeyStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"AccountKeyState"},"serverAccess":{"type":["boolean"]},"request":{"$ref":"AccountKeyRequest"},"version":{"type":["integer"],"minimum":1,"maximum":4294967295},"newCodeWaiting":{"type":["boolean"]}},"required":["state","serverAccess"]}',
  AccountKeyUnlock:
    '{"type":["object"],"additionalProperties":false,"properties":{"at":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"what":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"task":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"allowed":{"type":["boolean"]}},"required":["at","what","task","allowed"]}',
  AccountKeyUnlocksResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"unlocks":{"type":["array"],"maxItems":50,"items":{"$ref":"AccountKeyUnlock"}},"next":{"$ref":"ListCursor"}},"required":["unlocks"]}',
  Agent37Status:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["locked","disconnected","connected"]},"template":{"type":["string"]}},"required":["state"]}',
  AgentAccount:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"$ref":"AgentAccountId"},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"label":{"type":["string"],"minLength":1,"maxLength":40,"x-utf8MaxBytes":160},"kind":{"$ref":"AgentAccountKind"},"state":{"$ref":"AgentAccountState"},"signIn":{"$ref":"AgentAccountSignIn"},"loginExpiresAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"isDefault":{"type":["boolean"]},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"keySet":{"type":["boolean"]}},"required":["id","agent","label","kind","state","signIn","isDefault","revision","keySet"]}',
  AgentAccountId:
    '{"type":["string"],"pattern":"^(default|acct_[a-z2-7]{10})$","minLength":7,"maxLength":15,"x-utf8MaxBytes":15}',
  AgentAccountKind: '{"type":["string"],"enum":["default","folder","apiKey"]}',
  AgentAccountListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"accounts":{"type":["array"],"items":{"$ref":"AgentAccount"},"maxItems":256}},"required":["accounts"]}',
  AgentAccountSignIn: '{"type":["string"],"enum":["signedIn","signedOut","unknown"]}',
  AgentAccountSignInCommandResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"program":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"args":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"maxItems":16},"environment":{"type":["array"],"items":{"$ref":"AgentAccountVariable"},"maxItems":8}},"required":["program","args","environment"]}',
  AgentAccountState: '{"type":["string"],"enum":["active","removing"]}',
  AgentAccountVariable:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"value":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096}},"required":["name","value"]}',
  AgentCatalogStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"source":{"type":["string"],"enum":["baseline","remote"]},"overrideState":{"type":["string"],"enum":["none","applied","invalid"]},"overrideProblem":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512}},"required":["revision","source","overrideState"]}',
  AgentDescription:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"kind":{"type":["string"],"enum":["compiled","standard-acp"]},"displayName":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"needsSignIn":{"type":["boolean"]},"accountKinds":{"type":["array"],"items":{"$ref":"AgentAccountKind"},"minItems":1,"maxItems":3,"uniqueItems":true},"credential":{"type":["string"],"enum":["native","kept"]},"nativeHooks":{"type":["boolean"]},"hasMock":{"type":["boolean"]},"ownSignIn":{"type":["boolean"]},"terminalSignIn":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"usageLimits":{"type":["boolean"]},"offeredAtSetup":{"type":["boolean"]},"catalogProvider":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"modelMaker":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"runsTeamProfiles":{"type":["boolean"]},"mark":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"figure":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"signInArt":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"keyHint":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"terminalApps":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"maxItems":8,"uniqueItems":true},"bundledEntry":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"bundledModel":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"folderVariable":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"composerDefaultModel":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"enabled":{"type":["boolean"]},"launch":{"$ref":"AgentLaunch"}},"required":["name","kind","enabled","displayName","needsSignIn","accountKinds","credential","nativeHooks","hasMock","ownSignIn","terminalSignIn","usageLimits","offeredAtSetup","catalogProvider","modelMaker","runsTeamProfiles","mark","signInArt","terminalApps"]}',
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
  AgentRuntimeGeneration:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["agent","generation"]}',
  AgentRuntimeInvalidReason:
    '{"type":["string"],"enum":["pinned_missing","not_regular_file","not_executable","unsafe_folder","temporary_folder","unsupported_shim","version_unreadable"]}',
  AgentRuntimeNote:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"AgentRuntimeNoteKind"},"names":{"type":["array"],"minItems":1,"maxItems":8,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}}},"required":["kind","names"]}',
  AgentRuntimeNoteKind:
    '{"type":["string"],"enum":["anthropic_model_in_settings","provider_credentials_in_shell"]}',
  AgentRuntimeState:
    '{"type":["string"],"enum":["resolving","ready","missing","unresolved","outdated","blocked","shadowed","invalid","managed"]}',
  AgentRuntimeStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"state":{"$ref":"AgentRuntimeState"},"provisional":{"type":["boolean"]},"pinned":{"type":["boolean"]},"path":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"version":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"required":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"newerPath":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"invalidReason":{"$ref":"AgentRuntimeInvalidReason"},"installCommand":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"updateCommand":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"notes":{"type":["array"],"maxItems":4,"items":{"$ref":"AgentRuntimeNote"}},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["agent","state","provisional","pinned","generation"]}',
  AgentStartedSource: '{"type":["string"],"enum":["default","mock","mockMissing"]}',
  AgentsApplyLaunchSourcesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"restarting":{"type":["boolean"]}},"required":["restarting"]}',
  AgentsDescribeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"agents":{"type":["array"],"items":{"$ref":"AgentDescription"},"maxItems":64},"snapshotId":{"$ref":"CatalogSnapshotId"},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["agents","snapshotId","gatewayEpoch"]}',
  AgentsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"agents":{"type":["array"],"items":{"$ref":"AgentOption"},"maxItems":64},"defaultAgent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"nativeHooks":{"$ref":"AgentsNativeHooks"},"launchSources":{"type":["array"],"items":{"$ref":"AgentLaunchSourceChoice"},"maxItems":64},"runtimes":{"type":["array"],"items":{"$ref":"AgentRuntimeStatus"},"maxItems":64},"catalog":{"$ref":"AgentCatalogStatus"},"snapshotId":{"$ref":"CatalogSnapshotId"},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["agents","defaultAgent","nativeHooks","launchSources","runtimes","catalog","snapshotId","gatewayEpoch"]}',
  AgentsNativeHooks:
    '{"type":["object"],"additionalProperties":false,"properties":{"claude":{"$ref":"NativeHooksChoice"},"codex":{"$ref":"NativeHooksChoice"}},"required":["claude","codex"]}',
  AgentsRecheckRuntimesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"generations":{"type":["array"],"items":{"$ref":"AgentRuntimeGeneration"},"maxItems":64},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["generations","gatewayEpoch"]}',
  AgentsRuntimeStatusResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"agents":{"type":["array"],"items":{"$ref":"AgentRuntimeStatus"},"maxItems":64},"snapshotId":{"$ref":"CatalogSnapshotId"},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["agents","snapshotId","gatewayEpoch"]}',
  AgentsSetEnabledResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"enabled":{"type":["boolean"]},"snapshotId":{"$ref":"CatalogSnapshotId"},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["agent","enabled","snapshotId","gatewayEpoch"]}',
  AgentsSetExecutablePathResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"status":{"$ref":"AgentRuntimeStatus"},"snapshotId":{"$ref":"CatalogSnapshotId"},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["status","snapshotId","gatewayEpoch"]}',
  AgentsSetLaunchSourceResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"applied":{"type":["boolean"]}},"required":["applied"]}',
  AgentsSetNativeHooksResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"agent":{"$ref":"NativeHooksAgent"},"enabled":{"type":["boolean"]}},"required":["requestId","agent","enabled"]}',
  AppCatalogueEntry:
    '{"type":["object"],"additionalProperties":false,"properties":{"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"packageVersion":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"digest":{"$ref":"AppDigest"},"description":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"trust":{"$ref":"AppCatalogueTrust"},"requestedCapabilities":{"type":["array"],"items":{"$ref":"AppRight"},"maxItems":38,"uniqueItems":true},"desktop":{"type":["array"],"items":{"$ref":"AppDesktopRequest"},"maxItems":3,"uniqueItems":true},"replaces":{"$ref":"AppDigest"}},"required":["appId","name","packageVersion","digest","trust","requestedCapabilities","desktop"]}',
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
  AppRecordCursor:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"deletions":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["revision","deletions"]}',
  AppRecordDeleteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"deleted":{"type":["boolean"]}},"required":["deleted"]}',
  AppRecordListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"records":{"type":["array"],"maxItems":100,"items":{"$ref":"AppRecord"}},"cursor":{"$ref":"AppRecordCursor"},"more":{"type":["boolean"]},"restarted":{"type":["boolean"]}},"required":["records","cursor","more","restarted"]}',
  AppRecordReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"record":{"$ref":"AppRecord"}},"required":[]}',
  AppRecordWriteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["revision"]}',
  AppReview:
    '{"type":["object"],"additionalProperties":false,"properties":{"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"packageVersion":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"entrypoint":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"assetCount":{"type":["integer"],"minimum":1,"maximum":8},"digest":{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"},"requestedCapabilities":{"type":["array"],"items":{"$ref":"AppRight"},"maxItems":38,"uniqueItems":true},"server":{"$ref":"AppServer"},"desktop":{"type":["array"],"items":{"$ref":"AppDesktopRequest"},"maxItems":3,"uniqueItems":true},"trust":{"$ref":"AppTrust"},"source":{"$ref":"AppSource"},"views":{"type":["array"],"items":{"$ref":"AppView"},"maxItems":4}},"required":["appId","packageVersion","entrypoint","assetCount","digest","requestedCapabilities","desktop","views","trust"]}',
  AppRight:
    '{"type":["string"],"enum":["chats.read","chats.change","chats.read.everywhere","chats.change.everywhere","issues.read","issues.change","issues.read.everywhere","issues.change.everywhere","artifacts.read","artifacts.change","artifacts.read.everywhere","artifacts.change.everywhere","records.read","records.change","workspace.change","workspace.read.everywhere","workspace.change.everywhere","devices.read.everywhere","devices.change.everywhere","terminals.read.everywhere","terminals.change.everywhere","sharing.read","sharing.change","sharing.read.everywhere","sharing.change.everywhere","voice.read.everywhere","voice.change.everywhere","usage.read.everywhere","usage.change.everywhere","agents.read","agents.change.everywhere","projects.read","projects.change","projects.read.everywhere","projects.change.everywhere","compute.read.everywhere","compute.change.everywhere","everything"]}',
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
  AppsApproveVersionResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"changed":{"type":["boolean"]}},"required":["requestId","changed"]}',
  AppsBlockSourceResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"ended":{"type":["array"],"maxItems":256,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"}}},"required":["requestId","ended"]}',
  AppsCatalogueResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"entries":{"type":["array"],"maxItems":264,"items":{"$ref":"AppCatalogueEntry"}}},"required":["entries"]}',
  AppsInstallResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"app":{"$ref":"InstalledApp"}},"required":["requestId","app"]}',
  AppsInstalledResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"apps":{"type":["array"],"maxItems":256,"items":{"$ref":"InstalledApp"}}},"required":["apps"]}',
  AppsIssueCredentialResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"credentialId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"credential":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"expiresAt":{"type":["integer"],"minimum":0},"capabilities":{"type":["array"],"items":{"$ref":"AppRight"},"minItems":1,"maxItems":38,"uniqueItems":true}},"required":["requestId","appId","credentialId","credential","expiresAt","capabilities"]}',
  AppsPackageResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"package":{"$ref":"AppPackage"},"transfer":{"$ref":"AppTransfer"},"review":{"$ref":"AppReview"}},"required":["review"]}',
  AppsPermissionsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requested":{"type":["array"],"maxItems":38,"uniqueItems":true,"items":{"$ref":"AppRight"}},"turnedOff":{"type":["array"],"maxItems":38,"uniqueItems":true,"items":{"$ref":"AppRight"}}},"required":["requested","turnedOff"]}',
  AppsRevokeCredentialsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"revoked":{"type":["integer"],"minimum":0}},"required":["requestId","appId","revoked"]}',
  AppsSetMountedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"app":{"$ref":"InstalledApp"}},"required":["requestId","app"]}',
  AppsSetPermissionResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"turnedOff":{"type":["array"],"maxItems":38,"items":{"$ref":"AppRight"}}},"required":["requestId","turnedOff"]}',
  AppsStopResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"stopped":{"type":["integer"],"minimum":0}},"required":["requestId","appId","stopped"]}',
  AppsTransferBeginResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"transferId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["transferId"]}',
  AppsTransferReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0,"maximum":3145728},"data":{"type":["string"],"maxLength":43692,"pattern":"^[A-Za-z0-9+/]*={0,2}$"}},"required":["offset","data"]}',
  AppsTransferWriteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"received":{"type":["integer"],"minimum":0,"maximum":3145728},"complete":{"type":["boolean"]}},"required":["received","complete"]}',
  AppsTrustedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"servers":{"type":["array"],"maxItems":256,"items":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}},"required":["servers"]}',
  AppsUninstallResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"}},"required":["requestId","appId"]}',
  AppsUntrustResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]}},"required":["requestId","applied"]}',
  AppsUpdateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"review":{"$ref":"AppReview"},"app":{"$ref":"InstalledApp"},"turnedOff":{"type":["array"],"maxItems":38,"uniqueItems":true,"items":{"$ref":"AppRight"}},"added":{"type":["array"],"maxItems":38,"uniqueItems":true,"items":{"$ref":"AppRight"}}},"required":["requestId","review"]}',
  ArtifactActor:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ArtifactActorKind"},"person":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"surface":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"personName":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":256},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"app":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"required":["kind","person","surface"]}',
  ArtifactActorKind: '{"type":["string"],"enum":["person","agent"]}',
  ArtifactAnchor:
    '{"type":["object"],"additionalProperties":false,"properties":{"quote":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048,"pattern":"^[^\\\\u0000]+$"},"prefix":{"type":["string"],"maxLength":32,"pattern":"^[^\\\\u0000]*$"},"suffix":{"type":["string"],"maxLength":32,"pattern":"^[^\\\\u0000]*$"}},"required":["quote","prefix","suffix"]}',
  ArtifactChangeKind:
    '{"type":["string"],"enum":["version","comments","renamed","moved","unpublished"]}',
  ArtifactChanged:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"artifactId":{"$ref":"ArtifactId"},"kind":{"$ref":"ArtifactChangeKind"},"version":{"$ref":"ArtifactVersion"},"change":{"type":["integer"],"minimum":1}},"required":["conversationId","artifactId","kind","change"]}',
  ArtifactChat:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"made":{"type":["boolean"]},"linkedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["conversationId","made","linkedAt"]}',
  ArtifactChatsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"chats":{"type":["array"],"maxItems":50,"items":{"$ref":"ArtifactChat"}},"next":{"$ref":"ListCursor"}},"required":["artifactId","chats"]}',
  ArtifactComment:
    '{"type":["object"],"additionalProperties":false,"properties":{"commentId":{"$ref":"ArtifactCommentId"},"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"anchor":{"$ref":"ArtifactAnchor"},"outdated":{"type":["boolean"]},"author":{"$ref":"ArtifactActor"},"text":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096,"pattern":"^[^\\\\u0000]*[^\\\\s\\\\u0000][^\\\\u0000]*$"},"createdAt":{"type":["integer"],"minimum":0},"replies":{"type":["array"],"maxItems":50,"items":{"$ref":"ArtifactCommentReply"}},"replyCount":{"type":["integer"],"minimum":0,"maximum":50},"earlier":{"$ref":"ArtifactCommentCursor"},"resolved":{"type":["boolean"]}},"required":["commentId","artifactId","version","outdated","author","text","createdAt","replies","replyCount","resolved"]}',
  ArtifactCommentCursor:
    '{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^[0-9]{1,20}$"}',
  ArtifactCommentId:
    '{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"}',
  ArtifactCommentReply:
    '{"type":["object"],"additionalProperties":false,"properties":{"replyId":{"$ref":"ArtifactCommentId"},"author":{"$ref":"ArtifactActor"},"text":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096,"pattern":"^[^\\\\u0000]*[^\\\\s\\\\u0000][^\\\\u0000]*$"},"createdAt":{"type":["integer"],"minimum":0}},"required":["replyId","author","text","createdAt"]}',
  ArtifactCommentResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"comment":{"$ref":"ArtifactComment"},"change":{"type":["integer"],"minimum":1}},"required":["requestId","comment","change"]}',
  ArtifactCommentsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"comments":{"type":["array"],"maxItems":32,"items":{"$ref":"ArtifactComment"}},"next":{"$ref":"ArtifactCommentCursor"},"change":{"type":["integer"],"minimum":1}},"required":["artifactId","comments","change"]}',
  ArtifactCopy:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"state":{"$ref":"ArtifactCopyState"}},"required":["artifactId","state"]}',
  ArtifactCopyState:
    '{"type":["string"],"enum":["off","only_here","waiting","copied","failed","not_copyable"]}',
  ArtifactFolder:
    '{"type":["object"],"additionalProperties":false,"properties":{"folderId":{"$ref":"ArtifactFolderId"},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f/]+$"},"place":{"$ref":"ArtifactPlace"},"channelId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"reach":{"$ref":"ArtifactReach"},"change":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["folderId","name","place","reach","change"]}',
  ArtifactFolderId:
    '{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"}',
  ArtifactFollowed:
    '{"type":["object"],"additionalProperties":false,"properties":{"version":{"$ref":"ArtifactVersion"},"change":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["version","change"]}',
  ArtifactGetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifact":{"$ref":"ConversationArtifact"},"change":{"type":["integer"],"minimum":1}},"required":["artifact","change"]}',
  ArtifactId:
    '{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"}',
  ArtifactKind:
    '{"type":["string"],"enum":["document","page","dashboard","text","word","spreadsheet","slides","pdf","image","video","audio","code","data","archive","other"]}',
  ArtifactLibraryCursor:
    '{"type":["object"],"additionalProperties":false,"properties":{"incarnation":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"seq":{"type":["integer"],"minimum":1},"at":{"type":["integer"],"minimum":0}},"required":["incarnation","seq"]}',
  ArtifactLibraryResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"rows":{"type":["array"],"maxItems":200,"items":{"$ref":"ArtifactLibraryRow"}},"next":{"$ref":"ArtifactLibraryCursor"},"whole":{"type":["boolean"]},"kinds":{"type":["array"],"maxItems":15,"uniqueItems":true,"items":{"$ref":"ArtifactKind"}},"apps":{"type":["array"],"maxItems":64,"uniqueItems":true,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"}}},"required":["rows","whole"]}',
  ArtifactLibraryRow:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"artifactId":{"$ref":"ArtifactId"},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"title":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"mimeType":{"type":["string"],"minLength":3,"maxLength":127,"x-utf8MaxBytes":127},"kind":{"$ref":"ArtifactKind"},"size":{"type":["integer"],"minimum":1,"maximum":67108864},"version":{"$ref":"ArtifactVersion"},"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"recordedAt":{"type":["integer"],"minimum":0},"publisher":{"$ref":"ArtifactActorKind"},"app":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"reach":{"$ref":"ArtifactReach"},"channelId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"place":{"$ref":"ArtifactPlace"},"change":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"chatTitle":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"openedAt":{"type":["integer"],"minimum":0},"recentAt":{"type":["integer"],"minimum":0}},"required":["artifactId","name","mimeType","kind","size","version","digest","recordedAt","publisher","reach","change"]}',
  ArtifactOpenedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"marked":{"type":["boolean"]}},"required":["marked"]}',
  ArtifactPlace:
    '{"type":["object"],"additionalProperties":false,"properties":{"folderId":{"$ref":"ArtifactFolderId"},"channelId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"}},"required":[]}',
  ArtifactPlacement:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"artifactId":{"$ref":"ArtifactId"},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f/]+$"},"place":{"$ref":"ArtifactPlace"},"change":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["requestId","artifactId","name","place","change"]}',
  ArtifactReach: '{"type":["string"],"enum":["own","group","share"]}',
  ArtifactReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0},"data":{"type":["string"],"maxLength":43692}},"required":["offset","data"]}',
  ArtifactRepliesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"commentId":{"$ref":"ArtifactCommentId"},"replies":{"type":["array"],"maxItems":50,"items":{"$ref":"ArtifactCommentReply"}},"earlier":{"$ref":"ArtifactCommentCursor"},"change":{"type":["integer"],"minimum":1}},"required":["artifactId","commentId","replies","change"]}',
  ArtifactSaveResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"}},"required":["requestId","conversationId","artifactId","version"]}',
  ArtifactSource:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ArtifactSourceKind"},"lease":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"app":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"required":["kind"]}',
  ArtifactSourceKind: '{"type":["string"],"enum":["lease","person","app"]}',
  ArtifactVersion: '{"type":["integer"],"minimum":1,"maximum":200}',
  ArtifactVersionsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"versions":{"type":["array"],"maxItems":200,"items":{"$ref":"ConversationArtifact"}},"more":{"type":["boolean"]},"change":{"type":["integer"],"minimum":1}},"required":["artifactId","versions","more","change"]}',
  ArtifactWriteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"change":{"type":["integer"],"minimum":1}},"required":["requestId","artifactId","version","change"]}',
  AttachmentBeginResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"state":{"type":["string"],"enum":["stored","upload_required"]},"ticket":{"type":["string","null"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"},"expiresAtMs":{"type":["integer","null"],"minimum":0},"digest":{"type":["string","null"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mimeType":{"type":["string","null"],"minLength":3,"maxLength":127},"size":{"type":["integer","null"],"minimum":1}},"required":["requestId","state","ticket","expiresAtMs","digest","mimeType","size"]}',
  AttachmentWriteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"received":{"type":["integer"],"minimum":0},"digest":{"type":["string","null"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mimeType":{"type":["string","null"],"minLength":3,"maxLength":127},"size":{"type":["integer","null"],"minimum":1}},"required":["received","digest","mimeType","size"]}',
  AwsChange:
    '{"type":["object"],"additionalProperties":false,"properties":{"action":{"$ref":"AwsChangeAction"},"logicalId":{"type":["string"]},"kind":{"type":["string"]},"replaces":{"type":["boolean"]}},"required":["action","logicalId","kind","replaces"]}',
  AwsChangeAction: '{"type":["string"],"enum":["add","modify","remove"]}',
  AwsProfile:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":128},"region":{"type":["string"],"minLength":5,"maxLength":32},"kind":{"$ref":"AwsProfileKind"}},"required":["name","kind"]}',
  AwsProfileKind:
    '{"type":["string"],"enum":["keys","singleSignOn","assumedRole","process","other"]}',
  AwsProfilesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"profiles":{"type":["array"],"items":{"$ref":"AwsProfile"},"maxItems":64},"truncated":{"type":["boolean"]}},"required":["profiles","truncated"]}',
  AwsSetupGatewayResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"origin":{"type":["string"],"minLength":1,"maxLength":512},"pointAt":{"type":["string"],"minLength":7,"maxLength":15},"recorded":{"type":["boolean"]}},"required":["recorded"]}',
  AwsSetupOffer: '{"type":["string"],"enum":["create","update"]}',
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
  BoatSignInState:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["waiting","failed"]},"url":{"type":["string"],"maxLength":4096},"cause":{"type":["string"],"maxLength":64}},"required":["state"]}',
  BoatStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["locked","disconnected","connected"]},"environment":{"type":["string"]},"image":{"type":["string"]},"via":{"type":["string"],"enum":["signIn","token"]},"login":{"type":["string"],"maxLength":256},"signInAvailable":{"type":["boolean"]},"signIn":{"$ref":"BoatSignInState"}},"required":["state"]}',
  BrowserAgentChanged:
    '{"type":["object"],"additionalProperties":false,"properties":{"tab":{"type":["string"],"maxLength":24},"active":{"type":["boolean"]},"reset":{"type":["boolean"]},"tabs":{"type":["array"],"items":{"type":["string"],"maxLength":24}}},"required":["tab","active","reset","tabs"]}',
  BrowserLoginCodeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"],"pattern":"^[0-9a-f]{64}$"},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"expiresAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["code","credentialId","expiresAt"]}',
  BudgetChangeResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  BudgetLimitView:
    '{"type":["object"],"additionalProperties":false,"required":["scope","period","limitMicros","spentMicros","reservedMicros","periodEndMs","revision"],"properties":{"scope":{"$ref":"BudgetScopeRef"},"period":{"$ref":"BudgetPeriod"},"limitMicros":{"$ref":"CostMicros"},"spentMicros":{"$ref":"CostMicros"},"reservedMicros":{"$ref":"CostMicros"},"periodEndMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"setBy":{"type":["string"]},"setAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  BudgetListResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","limits"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"limits":{"type":["array"],"maxItems":1024,"items":{"$ref":"BudgetLimitView"}}}}',
  BudgetPeriod: '{"type":["string"],"enum":["day","month"]}',
  BudgetScopeRef:
    '{"type":["object"],"additionalProperties":false,"required":["kind"],"properties":{"kind":{"type":["string"],"enum":["organization","team","person"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  CatalogSnapshotId: '{"type":["integer"],"minimum":1,"maximum":9007199254740991}',
  CatalogueDescriptor:
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"$ref":"CatalogueEntryKey"},"revision":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"deleted":{"type":["boolean"]}},"required":["key","revision","deleted"]}',
  CatalogueEntryKey:
    '{"type":["object"],"additionalProperties":false,"properties":{"creation":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"id":{"type":["string"],"minLength":1,"x-utf8MaxBytes":128}},"required":["creation","id"]}',
  CatalogueManifestRequest:
    '{"type":["object"],"additionalProperties":false,"properties":{"pass":{"$ref":"CataloguePass"},"maxEntries":{"type":["integer"],"minimum":1,"maximum":256}},"required":["pass","maxEntries"]}',
  CataloguePass:
    '{"type":["object"],"additionalProperties":false,"properties":{"scope":{"$ref":"RecordScope"},"completed":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"boundary":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"cursor":{"$ref":"CatalogueEntryKey"},"generation":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"}},"required":["scope","completed","boundary","generation"]}',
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
  ChangesFileResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["ready","binary","tooLarge","changed","missing","moved"]},"size":{"type":["integer"],"minimum":0,"maximum":524288},"offset":{"type":["integer"],"minimum":0,"maximum":524287},"data":{"type":["string"],"maxLength":43692},"limit":{"type":["integer"],"const":524288}},"required":["state"],"allOf":[{"if":{"properties":{"state":{"const":"ready"}},"required":["state"]},"then":{"required":["size","offset","data"]},"else":{"not":{"anyOf":[{"required":["size"]},{"required":["offset"]},{"required":["data"]}]}}},{"if":{"properties":{"state":{"const":"tooLarge"}},"required":["state"]},"then":{"required":["limit"]},"else":{"not":{"anyOf":[{"required":["limit"]}]}}}]}',
  ChangesGuideReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"root":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"guide":{"$ref":"ChangeGuide"},"version":{"$ref":"ChangesVersion"}},"required":[],"allOf":[{"oneOf":[{"required":["root","guide","version"]},{"not":{"anyOf":[{"required":["guide"]},{"required":["version"]}]}}]}]}',
  ChangesGuideSetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"root":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"version":{"$ref":"ChangesVersion"}},"required":["root","version"]}',
  ChangesPath:
    '{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024,"pattern":"^(?!\\\\.{1,2}(?:/|$))[^/\\\\u0000]+(?:/(?!\\\\.{1,2}(?:/|$))[^/\\\\u0000]+)*$"}',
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
  ChannelCreateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"channel":{"$ref":"Channel"},"issues":{"$ref":"IssueSourceView"}},"required":["channel"]}',
  ChannelFolderPack:
    '{"type":["object"],"additionalProperties":false,"properties":{"size":{"type":["integer"],"minimum":1,"maximum":67108864},"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"history":{"type":["boolean"]}},"required":["size","digest","history"]}',
  ChannelFolderPackResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"pack":{"$ref":"ChannelFolderPack"}},"required":["pack"]}',
  ChannelFolderReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"data":{"type":["string"],"maxLength":43692}},"required":["data"]}',
  ChannelFolderSeedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"received":{"type":["integer"],"minimum":0,"maximum":67108864},"seeded":{"type":["boolean"]}},"required":["received","seeded"]}',
  ChannelIcon:
    '{"type":["object"],"additionalProperties":false,"properties":{"mediaType":{"type":["string"],"enum":["image/png","image/jpeg","image/svg+xml"]},"data":{"type":["string"],"maxLength":87384}},"required":["mediaType","data"]}',
  ChannelIconResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"icon":{"anyOf":[{"$ref":"ChannelIcon"},{"type":["null"]}]}},"required":["icon"]}',
  ChannelListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"channels":{"type":["array"],"minItems":0,"maxItems":1001,"items":{"$ref":"Channel"}},"complete":{"type":["boolean"]},"cursor":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"}},"required":["channels","complete"]}',
  ChannelPlace:
    '{"type":["object"],"additionalProperties":false,"properties":{"version":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"homeBox":{"type":["string","null"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"twins":{"type":["array"],"minItems":0,"maxItems":32,"items":{"$ref":"ChannelTwin"}}},"required":["version","homeBox","twins"]}',
  ChannelSetCoordinatorResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"channel":{"$ref":"Channel"}},"required":["channel"]}',
  ChannelSetDefaultsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"channel":{"$ref":"Channel"}},"required":["channel"]}',
  ChannelSetHomeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"channel":{"$ref":"Channel"}},"required":["channel"]}',
  ChannelTwin:
    '{"type":["object"],"additionalProperties":false,"properties":{"box":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"channel":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"}},"required":["box","channel"]}',
  ChannelTwinOf:
    '{"type":["object"],"additionalProperties":false,"properties":{"gateway":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"channel":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"coordinator":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["gateway","channel"]}',
  Cloud: '{"type":["string"],"enum":["boat","agent37"]}',
  CloudBoxCreateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"cloudBox":{"$ref":"CloudBoxSummary"},"credential":{"type":["string"]}},"required":["cloudBox","credential"]}',
  CloudBoxDeleteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"boxId":{"type":["string"]},"deleted":{"type":["boolean"]}},"required":["boxId","deleted"]}',
  CloudBoxRefusedFor:
    '{"type":["string"],"enum":["gone","another_machine","not_as_agreed","lost_its_label"]}',
  CloudBoxRemoveResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"boxId":{"type":["string"]}},"required":["requestId","boxId"]}',
  CloudBoxResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"cloudBox":{"$ref":"CloudBoxSummary"}},"required":["cloudBox"]}',
  CloudBoxState:
    '{"type":["string"],"enum":["asking","setting_up","running","stopping","sleeping","refused","removing","failed"]}',
  CloudBoxSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"boxId":{"type":["string"]},"name":{"type":["string"]},"cloud":{"$ref":"Cloud"},"machine":{"type":["string"],"minLength":1},"url":{"type":["string"],"minLength":1},"state":{"$ref":"CloudBoxState"},"mayRun":{"type":["boolean"]},"refusedFor":{"$ref":"CloudBoxRefusedFor"},"extraMachines":{"type":["array"],"items":{"type":["string"],"minLength":1}},"lostItsLabel":{"type":["boolean"]},"onAnotherAccount":{"type":["boolean"]},"createdAtMs":{"type":["integer"],"minimum":0},"updatedAtMs":{"type":["integer"],"minimum":0}},"required":["boxId","name","cloud","state","mayRun","extraMachines","lostItsLabel","onAnotherAccount","createdAtMs","updatedAtMs"]}',
  CloudBoxWakeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"boxId":{"type":["string"]},"url":{"type":["string"]}},"required":["boxId","url"]}',
  CloudBoxesListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"complete":{"type":["boolean"],"const":true},"boxes":{"type":["array"],"items":{"$ref":"CloudBoxSummary"}},"otherMachines":{"type":["array"],"items":{"$ref":"CloudMachine"}},"unread":{"type":["array"],"items":{"$ref":"Cloud"}}},"required":["complete","boxes","otherMachines","unread"]}',
  CloudChoice:
    '{"type":["object"],"additionalProperties":false,"properties":{"cloud":{"$ref":"Cloud"}},"required":["cloud"]}',
  CloudDeviceId:
    '{"type":["string"],"minLength":39,"maxLength":39,"pattern":"^device_[0-9a-f]{32}$"}',
  CloudLimitDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"limit":{"$ref":"CloudLimitName"},"allowed":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"used":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"tierHelps":{"type":["boolean"]},"whileNew":{"type":["boolean"]},"resetsAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["limit","allowed","used","tierHelps","whileNew"]}',
  CloudLimitName:
    '{"type":["string"],"enum":["stored_bytes","pages","live_bytes","people_at_once","publishes_per_day","page_opens_per_day","live_seconds_per_month","devices","webhook_addresses"]}',
  CloudMachine:
    '{"type":["object"],"additionalProperties":false,"properties":{"cloud":{"$ref":"Cloud"},"id":{"type":["string"],"minLength":1}},"required":["cloud","id"]}',
  CloudPageId:
    '{"type":["string"],"minLength":37,"maxLength":37,"pattern":"^page_[0-9a-f]{32}$"}',
  CloudReleaseId:
    '{"type":["string"],"minLength":40,"maxLength":40,"pattern":"^release_[0-9a-f]{32}$"}',
  CloudUsage:
    '{"type":["object"],"additionalProperties":false,"properties":{"account":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"username":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"needsUsername":{"type":["boolean"]},"tier":{"$ref":"NessaCloudTier"},"publishing":{"type":["string"],"enum":["allowed","paused"]},"pages":{"$ref":"CloudUsageAmount"},"liveSeconds":{"$ref":"CloudUsageAmount"},"storedBytes":{"$ref":"CloudUsageAmount"},"publishesToday":{"$ref":"CloudUsageAmount"},"liveBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"pageBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"readAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["account","needsUsername","tier","publishing","pages","liveSeconds","storedBytes","publishesToday","liveBytes","pageBytes","readAt"]}',
  CloudUsageAmount:
    '{"type":["object"],"additionalProperties":false,"properties":{"used":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"limit":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["used"]}',
  CompactionReportingSupport:
    '{"type":["string"],"enum":["unsupported_not_implemented","supported_with_invocation_correlation"]}',
  ComputeAccount:
    '{"type":["object"],"additionalProperties":false,"properties":{"cloud":{"$ref":"ComputeCloud"},"connected":{"type":["boolean"]},"sweepProblem":{"type":["string"],"maxLength":600},"endsMachinesItself":{"type":["boolean"]}},"required":["cloud","connected","endsMachinesItself"]}',
  ComputeAccounts:
    '{"type":["object"],"additionalProperties":false,"properties":{"accounts":{"type":["array"],"items":{"$ref":"ComputeAccount"},"maxItems":8},"complete":{"type":["boolean"],"const":true}},"required":["accounts","complete"]}',
  ComputeAddress:
    '{"type":["object"],"additionalProperties":false,"properties":{"machine":{"type":["integer"],"minimum":0,"maximum":63},"address":{"type":["string"]}},"required":["machine"]}',
  ComputeAddresses:
    '{"type":["object"],"additionalProperties":false,"properties":{"addresses":{"type":["array"],"items":{"$ref":"ComputeAddress"},"maxItems":64},"complete":{"type":["boolean"]}},"required":["addresses","complete"]}',
  ComputeCloud: '{"type":["string"],"enum":["boat","modal","lambda"]}',
  ComputeGroup:
    '{"type":["object"],"additionalProperties":false,"properties":{"group":{"type":["string"]},"ready":{"type":["boolean"]},"machines":{"type":["array"],"items":{"$ref":"ComputeMachine"}},"complete":{"type":["boolean"]}},"required":["group","ready","machines","complete"]}',
  ComputeGroupSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"group":{"type":["string"]},"machines":{"type":["integer"],"minimum":1},"ready":{"type":["boolean"]},"endsAt":{"type":["integer"],"minimum":0}},"required":["group","machines","ready","endsAt"]}',
  ComputeGroups:
    '{"type":["object"],"additionalProperties":false,"properties":{"groups":{"type":["array"],"items":{"$ref":"ComputeGroupSummary"}},"complete":{"type":["boolean"]}},"required":["groups","complete"]}',
  ComputeJobRead:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"ComputeJobState"},"code":{"type":["integer"],"minimum":-2147483648,"maximum":2147483647},"output":{"type":["string"],"maxLength":32768},"outputBytes":{"type":["integer"],"minimum":0}},"required":["state","output","outputBytes"]}',
  ComputeJobState: '{"type":["string"],"enum":["running","ended","stopped","lost"]}',
  ComputeMachine:
    '{"type":["object"],"additionalProperties":false,"properties":{"machine":{"type":["integer"],"minimum":0,"maximum":65535},"id":{"type":["string"]},"shape":{"type":["string"]},"region":{"type":["string"]},"state":{"$ref":"ComputeMachineState"},"endsAt":{"type":["integer"],"minimum":0}},"required":["machine","id","shape","state","endsAt"]}',
  ComputeMachineState:
    '{"type":["string"],"enum":["starting","ready","stopping","broken"]}',
  ComputeOffer:
    '{"type":["object"],"additionalProperties":false,"properties":{"shape":{"type":["string"],"minLength":1},"gpu":{"type":["string"]},"gpus":{"type":["integer"],"minimum":0},"centsPerHour":{"type":["integer"],"minimum":0},"regions":{"type":["array"],"items":{"type":["string"]}}},"required":["shape","gpus"]}',
  ComputeOffers:
    '{"type":["object"],"additionalProperties":false,"properties":{"offers":{"type":["array"],"items":{"$ref":"ComputeOffer"}},"complete":{"type":["boolean"]}},"required":["offers","complete"]}',
  ComputePrice:
    '{"type":["object"],"additionalProperties":false,"properties":{"cloud":{"$ref":"ComputeCloud"},"shape":{"type":["string"],"minLength":1},"gpu":{"type":["string"]},"gpus":{"type":["integer"],"minimum":0},"cpus":{"type":["integer"],"minimum":1},"memoryGib":{"type":["integer"],"minimum":1},"microsPerHour":{"type":["integer"],"minimum":1}},"required":["cloud","shape","gpus","microsPerHour"]}',
  ComputePrices:
    '{"type":["object"],"additionalProperties":false,"properties":{"checkedOn":{"type":["string"]},"prices":{"type":["array"],"items":{"$ref":"ComputePrice"}},"complete":{"type":["boolean"]}},"required":["prices","complete"]}',
  ComputeRunResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["integer"],"minimum":-2147483648,"maximum":2147483647},"stdout":{"type":["string"],"maxLength":32768},"stderr":{"type":["string"],"maxLength":16384},"cut":{"type":["boolean"]}},"required":["code","stdout","stderr","cut"]}',
  ComputeStopResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"stopped":{"type":["integer"],"minimum":0}},"required":["stopped"]}',
  ConnectorAuthorizeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"status":{"type":["string"],"enum":["not_required","pending_consent","ready"]},"attemptId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"consentUrl":{"type":["string"],"maxLength":4096},"deadlineMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["status"]}',
  ConnectorChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"connectorId":{"type":["string"],"pattern":"^cn_[a-z2-7]{10}$","minLength":13,"maxLength":13}},"required":["requestId","applied","revision","connectorId"]}',
  ConnectorKind: '{"type":["string"],"enum":["remote_mcp","github_app"]}',
  ConnectorListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"connectors":{"type":["array"],"maxItems":256,"items":{"$ref":"TeamConnector"}}},"required":["revision","connectors"]}',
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
  ConversationArtifact:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"source":{"$ref":"ArtifactSource"},"actor":{"$ref":"ArtifactActor"},"recordedAt":{"type":["integer"],"minimum":0},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"title":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mimeType":{"type":["string"],"minLength":3,"maxLength":127,"x-utf8MaxBytes":127},"size":{"type":["integer"],"minimum":1,"maximum":67108864},"commentId":{"$ref":"ArtifactCommentId"}},"required":["artifactId","version","source","actor","recordedAt","name","digest","mimeType","size"]}',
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
  ConversationCommandOutcome:
    '{"type":["string"],"enum":["dispatched","withdrawn","cancelled","already_final","no_effect","refused_after_save","unavailable_after_save"]}',
  ConversationCommandReceipt:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"stage":{"$ref":"ConversationCommandStage"},"outcome":{"$ref":"ConversationCommandOutcome"}},"required":["requestId","stage"]}',
  ConversationCommandStage:
    '{"type":["string"],"enum":["accepted","attempted","ready","settled"]}',
  ConversationCreateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["conversationId"]}',
  ConversationDecisionsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"decisions":{"type":["array"],"maxItems":100,"items":{"$ref":"OwnerDecision"}},"complete":{"type":["boolean"]}},"required":["decisions","complete"]}',
  ConversationDisposition: '{"type":["string"],"enum":["queued","injected","settled"]}',
  ConversationEarlier:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"messages":{"type":["array"],"items":{"$ref":"ConversationMessage"},"maxItems":128},"tools":{"type":["array"],"items":{"$ref":"ConversationTool"},"maxItems":128},"handoffs":{"type":["array"],"items":{"$ref":"ConversationHandoff"},"maxItems":256},"more":{"type":["boolean"]},"truncated":{"type":["boolean"]}},"required":["conversationId","messages","tools","handoffs","more","truncated"]}',
  ConversationEvent:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"$ref":"ConversationEventCursor"},"cursor":{"$ref":"ConversationEventCursor"},"kind":{"$ref":"ConversationEventKind"},"executionId":{"type":["string"],"minLength":1,"maxLength":256},"toolId":{"type":["string"],"minLength":1,"maxLength":256},"name":{"type":["string"],"minLength":1,"maxLength":1024},"status":{"type":["string"],"minLength":1,"maxLength":256},"outcome":{"type":["string"],"minLength":1,"maxLength":256,"enum":["completed","output_limit","request_limit","refused","cancelled","failed"]}},"required":["id","cursor","kind"],"allOf":[{"if":{"properties":{"kind":{"const":"turn.accepted"}}},"then":{"required":["executionId","status"],"properties":{"status":{"const":"accepted"}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]},{"required":["outcome"]}]}}},{"if":{"properties":{"kind":{"const":"turn.started"}}},"then":{"required":["executionId","status"],"properties":{"status":{"const":"running"}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]},{"required":["outcome"]}]}}},{"if":{"properties":{"kind":{"const":"turn.ended"}}},"then":{"required":["executionId","status","outcome"],"properties":{"status":{"const":"settled"}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]}]}}},{"if":{"properties":{"kind":{"const":"tool.updated"}}},"then":{"required":["executionId","toolId"],"properties":{"status":{"enum":["pending","running","completed","failed"]}},"not":{"anyOf":[{"required":["outcome"]}]}}},{"if":{"properties":{"kind":{"const":"state.changed"}}},"then":{"oneOf":[{"required":["status"],"properties":{"status":{"const":"opened"}},"not":{"anyOf":[{"required":["executionId"]},{"required":["toolId"]},{"required":["name"]},{"required":["outcome"]}]}},{"required":["executionId","status","outcome"],"properties":{"status":{"const":"settlement_updated"}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]}]}},{"required":["executionId","status"],"properties":{"status":{"enum":["queued","injected","settled","cancelled","not_resumed","waiting_permission","permission_cancelled","permission_declined","permission_deadline_answered","waiting_question","question_closed","stop_requested"]}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]},{"required":["outcome"]}]}}]}}]}',
  ConversationEventCursor: '{"type":["string"],"minLength":1,"maxLength":4096}',
  ConversationEventKind:
    '{"type":["string"],"enum":["turn.accepted","turn.started","turn.ended","tool.updated","state.changed"]}',
  ConversationEvents:
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"cursor":{"$ref":"ConversationEventCursor"},"events":{"type":["array"],"items":{"$ref":"ConversationEvent"},"maxItems":64}},"required":["subscriptionId","cursor","events"]}',
  ConversationExpectedSelection:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["agent","model"]}',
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
  ConversationListFollowed:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"rows":{"type":["array"],"items":{"$ref":"ConversationRow"},"maxItems":500},"removed":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"live":{"$ref":"ConversationsLive"},"shared":{"$ref":"ConversationsShared"}}}',
  ConversationListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversations":{"type":["array"],"items":{"$ref":"ConversationSummary"},"maxItems":500},"complete":{"type":["boolean"]},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sharedConversationIds":{"type":["array"],"items":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"maxItems":256,"uniqueItems":true}},"required":["conversations","complete","serverNowMs"]}',
  ConversationLive:
    '{"type":["object"],"additionalProperties":false,"required":["conversationId","running"],"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"running":{"type":["boolean"]},"runningSinceMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"plan":{"$ref":"ConversationPlanProgress"},"questions":{"type":["array"],"maxItems":16,"items":{"$ref":"ConversationQuestionEntry"}}}}',
  ConversationMcpTool:
    '{"type":["object"],"additionalProperties":false,"properties":{"server":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"tool":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"resourceUri":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"argumentsJson":{"type":["string"],"maxLength":32768,"x-utf8MaxBytes":32768}},"required":["server","tool"]}',
  ConversationMessage:
    '{"type":["object"],"additionalProperties":false,"properties":{"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"turn":{"type":["integer"],"minimum":0,"maximum":4294967295},"userText":{"type":["string"],"minLength":0,"maxLength":65536,"x-utf8MaxBytes":65536},"retried":{"type":["boolean"]},"resumedFrom":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"resumeAttempt":{"type":["integer"],"minimum":1,"maximum":255},"retryOwed":{"type":["boolean"]},"notSent":{"type":["boolean"]},"retryAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"attachments":{"type":["array"],"maxItems":10,"items":{"$ref":"ImageAttachment"}},"uploads":{"type":["array"],"maxItems":10,"items":{"$ref":"UploadedFileAttachment"}},"files":{"type":["array"],"maxItems":10,"items":{"$ref":"LinkedFile"}},"artifact":{"$ref":"ConversationArtifactReference"},"app":{"$ref":"ConversationMessageApp"},"agent":{"$ref":"ConversationAgentSource"},"plugin":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"status":{"$ref":"ConversationMessageStatus"},"error":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"authenticationRequired":{"type":["boolean"]},"requiredWorkFailed":{"type":["boolean"]},"usageLimit":{"$ref":"ConversationUsageLimit"},"budgetExhausted":{"$ref":"ConversationBudgetExhausted"},"turnFacts":{"$ref":"ConversationTurnFacts"},"steeringTarget":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"parts":{"type":["array"],"maxItems":4096,"items":{"$ref":"ConversationPart"}},"steeringOffset":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"startsAt":{"$ref":"ConversationPartPosition"},"plan":{"$ref":"ConversationAgentPlan"}},"required":["executionId","turn","userText","attachments","files","status","parts"]}',
  ConversationMessageApp:
    '{"type":["object"],"additionalProperties":false,"properties":{"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"toolId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"server":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"tool":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}},"required":["executionId","toolId","server","tool"]}',
  ConversationMessageDelivery: '{"type":["string"],"enum":["record_only","next_turn"]}',
  ConversationMessageReceipt:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"messageId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"acceptedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"deliveryState":{"$ref":"ConversationMessageState"},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"retiredReason":{"$ref":"ConversationMessageRetiredReason"}},"required":["requestId","messageId","acceptedAtMs","deliveryState"]}',
  ConversationMessageRetiredReason:
    '{"type":["string"],"enum":["expired","permission_lost","withdrawn"]}',
  ConversationMessageState:
    '{"type":["string"],"enum":["recorded","pending","assigned","retired"]}',
  ConversationMessageStatus:
    '{"type":["string"],"enum":["queued","running","completed","cancelled","failed","injected","unresolved"]}',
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
  ConversationObserveResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversations":{"type":["array"],"items":{"$ref":"ConversationSummary"},"maxItems":256},"complete":{"type":["boolean"]},"cursor":{"$ref":"ConversationObserveCursor"}},"required":["conversations","complete"]}',
  ConversationPart:
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"kind":{"type":["string"],"enum":["text","thought","tool","local_notice"]},"text":{"type":["string"],"maxLength":65536,"x-utf8MaxBytes":65536},"toolId":{"type":["string"],"maxLength":256,"x-utf8MaxBytes":256},"noticeId":{"type":["string"],"maxLength":20,"x-utf8MaxBytes":20,"pattern":"^[1-9][0-9]{0,19}$|^$"},"noticeKind":{"$ref":"ConversationNoticeKind"},"messageId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["offset","kind","text","toolId","noticeId"]}',
  ConversationPartPosition:
    '{"type":["object"],"additionalProperties":false,"properties":{"part":{"type":["integer"],"minimum":0,"maximum":4294967295},"byte":{"type":["integer"],"minimum":0,"maximum":4294967295}},"required":["part","byte"]}',
  ConversationPauseAutoPickResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"applied":{"type":["boolean"]}},"required":["applied"]}',
  ConversationPeekResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"executionId":{"type":["string","null"],"minLength":1,"maxLength":256}},"required":["conversationId","executionId"]}',
  ConversationPending:
    '{"type":["object"],"additionalProperties":false,"properties":{"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"text":{"type":["string"],"minLength":0,"maxLength":8192,"x-utf8MaxBytes":8192},"attachments":{"type":["array"],"maxItems":10,"items":{"$ref":"ImageAttachment"}},"uploads":{"type":["array"],"maxItems":10,"items":{"$ref":"UploadedFileAttachment"}},"files":{"type":["array"],"maxItems":10,"items":{"$ref":"LinkedFile"}},"app":{"$ref":"ConversationMessageApp"},"agent":{"$ref":"ConversationAgentSource"},"plugin":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"mode":{"$ref":"ConversationPendingMode"}},"required":["executionId","text","attachments","files","mode"]}',
  ConversationPendingMode: '{"type":["string"],"enum":["queued","steering"]}',
  ConversationPermission:
    '{"type":["object"],"additionalProperties":false,"properties":{"review":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"permissionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"toolId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"minLength":0,"maxLength":2048,"x-utf8MaxBytes":2048},"options":{"type":["array"],"items":{"$ref":"ConversationPermissionOption"},"maxItems":64,"minItems":1},"toolName":{"type":["string"],"maxLength":256,"x-utf8MaxBytes":256},"origin":{"$ref":"ConversationPermissionOrigin"},"ask":{"$ref":"ConversationPermissionAsk"},"argumentsJson":{"type":["string"],"maxLength":33554432,"x-utf8MaxBytes":33554432},"deadline":{"$ref":"ConversationPermissionDeadline"},"browser":{"$ref":"ConversationBrowserAsk"},"publish":{"$ref":"ConversationPublishAsk"}},"required":["review","executionId","permissionId","toolId","title","options","toolName","argumentsJson","origin","ask"]}',
  ConversationPermissionAsk: '{"type":["string"],"enum":["tool","message"]}',
  ConversationPermissionDeadline:
    '{"type":["object"],"additionalProperties":false,"properties":{"waitMs":{"type":["integer"],"minimum":1,"maximum":86400000},"dueAtMs":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"effect":{"$ref":"ConversationPermissionOptionEffect"},"reason":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f-\\\\u009f]*[^\\\\s\\\\u0000-\\\\u001f\\\\u007f-\\\\u009f][^\\\\u0000-\\\\u001f\\\\u007f-\\\\u009f]*$"},"stopsTurn":{"type":["boolean"]}},"required":["waitMs","dueAtMs","effect","reason","stopsTurn"],"allOf":[{"if":{"properties":{"effect":{"const":"allow"}},"required":["effect"]},"then":{"properties":{"stopsTurn":{"const":false}}}}]}',
  ConversationPermissionOption:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"label":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"effect":{"$ref":"ConversationPermissionOptionEffect"},"remembers":{"type":["boolean"]}},"required":["id","label","effect","remembers"]}',
  ConversationPermissionOptionEffect: '{"type":["string"],"enum":["allow","deny"]}',
  ConversationPermissionOrigin:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ConversationPermissionOriginKind"},"server":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"tool":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}},"required":["kind"]}',
  ConversationPermissionOriginKind: '{"type":["string"],"enum":["harness","app"]}',
  ConversationPermissionReviewResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0},"totalBytes":{"type":["integer"],"minimum":0,"maximum":268435456},"data":{"type":["string"],"maxLength":43692}},"required":["offset","totalBytes","data"]}',
  ConversationPermissionRulesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"rules":{"type":["array"],"maxItems":256,"items":{"$ref":"PermissionRule"}}},"required":["requestId","rules"]}',
  ConversationPlanProgress:
    '{"type":["object"],"additionalProperties":false,"properties":{"completed":{"type":["integer"],"minimum":0,"maximum":256},"inProgress":{"type":["integer"],"minimum":0,"maximum":256},"total":{"type":["integer"],"minimum":1,"maximum":256}},"required":["completed","inProgress","total"]}',
  ConversationPlanStep:
    '{"type":["object"],"additionalProperties":false,"properties":{"text":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":800},"status":{"type":["string"],"enum":["pending","in_progress","done","failed","skipped"]},"note":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":800}},"required":["text","status"]}',
  ConversationPublishAsk:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"title":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"kind":{"$ref":"PageKind"},"access":{"$ref":"PageAccess"},"name":{"type":["string"],"minLength":1,"maxLength":30,"pattern":"^[a-z0-9]+(-[a-z0-9]+)*$"},"together":{"type":["boolean"]},"pageId":{"$ref":"CloudPageId"},"url":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024,"pattern":"^https?://[^\\\\s\\"\\\\\\\\<>\\\\u0000-\\\\u001f\\\\u007f]+$"},"takenDown":{"type":["boolean"]},"note":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["artifactId","version","title","kind","access","together","takenDown"]}',
  ConversationQuestion:
    '{"type":["object"],"additionalProperties":false,"properties":{"question":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"questionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"message":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"questions":{"type":["array"],"maxItems":16,"items":{"$ref":"ConversationAsked"}}},"required":["question","executionId","questionId","message","questions"]}',
  ConversationQuestionEntry:
    '{"type":["object"],"additionalProperties":false,"properties":{"question":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"message":{"type":["string"],"minLength":1,"maxLength":48,"x-utf8MaxBytes":48}},"required":["question","message"]}',
  ConversationQuestionReviewResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0},"totalBytes":{"type":["integer"],"minimum":0,"maximum":268435456},"data":{"type":["string"],"maxLength":43692}},"required":["offset","totalBytes","data"]}',
  ConversationReadAttachmentParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"attachmentId":{"type":["string"],"maxLength":71,"minLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"offset":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["conversationId","attachmentId"]}',
  ConversationReadTranscriptParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"before":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"limit":{"type":["integer"],"minimum":1,"maximum":50},"includeTools":{"type":["boolean"]}},"required":["conversationId"]}',
  ConversationReceipt:
    '{"type":["object"],"additionalProperties":false,"properties":{"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"disposition":{"$ref":"ConversationDisposition"}},"required":["executionId","disposition"]}',
  ConversationReceiptResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"found":{"type":["boolean"]},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"stage":{"$ref":"ConversationCommandStage"},"outcome":{"$ref":"ConversationCommandOutcome"}},"required":["found","requestId"]}',
  ConversationRecordsHeadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"scope":{"$ref":"RecordScope"},"head":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20}},"required":["scope","head"]}',
  ConversationRecordsPageResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"request":{"$ref":"RecordPageRequest"},"records":{"type":["array"],"minItems":1,"maxItems":16,"items":{"$ref":"RecordWireRecord"}}},"required":["request","records"]}',
  ConversationReorderOutcome:
    '{"type":["string"],"enum":["applied","unchanged","queue_changed","priority_conflict"]}',
  ConversationReorderResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"outcome":{"$ref":"ConversationReorderOutcome"}},"required":["requestId","outcome"]}',
  ConversationResetSandboxResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"sandbox":{"$ref":"ConversationSandbox"}},"required":["requestId","sandbox"]}',
  ConversationReviewEntry:
    '{"type":["object"],"additionalProperties":false,"properties":{"review":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"origin":{"type":["string"],"enum":["harness","app"]},"toolName":{"type":["string"],"maxLength":64,"x-utf8MaxBytes":64}},"required":["review","origin","toolName"]}',
  ConversationRevokePermissionRuleResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]}},"required":["requestId","applied"]}',
  ConversationRow:
    '{"type":["object"],"additionalProperties":false,"required":["conversationId","title","preview","createdAtMs","updatedAtMs","archived"],"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"title":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"preview":{"type":["string","null"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"archived":{"type":["boolean"]},"channelId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"ask":{"$ref":"OwnerAsk"}}}',
  ConversationRuntime:
    '{"type":["object"],"additionalProperties":false,"properties":{"model":{"type":["string"],"maxLength":4096,"x-utf8MaxBytes":4096},"provider":{"type":["string"],"maxLength":4096,"x-utf8MaxBytes":4096},"workspace":{"type":["string"],"maxLength":4096,"x-utf8MaxBytes":4096},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"modelName":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"contextWindowTokens":{"type":["integer"],"minimum":1,"maximum":4294967295},"reasoning":{"type":["boolean"]}},"required":["model","provider","workspace","agent","modelName","contextWindowTokens","reasoning"]}',
  ConversationSandbox:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["asleep","waking","awake","sleeping","unavailable"]},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sinceMs":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"wakeBudgetMs":{"type":["integer"],"minimum":1,"maximum":600000}},"required":["state","generation","sinceMs"]}',
  ConversationSearchTranscriptParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"before":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"limit":{"type":["integer"],"minimum":1,"maximum":50},"query":{"type":["string"],"maxLength":512,"minLength":1}},"required":["conversationId","query"]}',
  ConversationSelectionErrorDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"selectionOutcome":{"$ref":"ConversationSelectionOutcome"}},"required":["selectionOutcome"]}',
  ConversationSelectionOutcome: '{"type":["string"],"enum":["notApplied"]}',
  ConversationSetApprovalModeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"mode":{"$ref":"ApprovalMode"}},"required":["requestId","mode"]}',
  ConversationSetModelResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"approvalMode":{"$ref":"ApprovalMode"},"effect":{"$ref":"ModelChangeEffect"}},"required":["requestId","model","approvalMode","effect"]}',
  ConversationSetUsageLimitAutoContinueResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"enabled":{"type":["boolean"]}},"required":["requestId","enabled"]}',
  ConversationSetup:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["running","ready","failed"]},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"steps":{"type":["array"],"minItems":1,"maxItems":8,"items":{"$ref":"ConversationSetupStep"}}},"required":["state","steps"]}',
  ConversationSetupStep:
    '{"type":["object"],"additionalProperties":false,"properties":{"step":{"type":["string"],"enum":["creating","waking","installing","connecting","starting"]},"startedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"endedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["step","startedAtMs"]}',
  ConversationShare:
    '{"type":["object"],"additionalProperties":false,"properties":{"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"capabilities":{"type":["array"],"minItems":1,"maxItems":3,"uniqueItems":true,"items":{"$ref":"ConversationCapability"}},"policy":{"$ref":"ConversationToolPolicy"},"policyRevision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"grantedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["credentialId","capabilities","policyRevision","grantedAtMs"]}',
  ConversationShareResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]},"policyRevision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["requestId","applied","policyRevision"]}',
  ConversationSharesCursor:
    '{"type":["object"],"additionalProperties":false,"properties":{"grantedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"credentialId":{"type":["string"],"minLength":1,"maxLength":256}},"required":["grantedAtMs","credentialId"]}',
  ConversationSharesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"ConversationShare"},"maxItems":8},"changeRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"cursor":{"$ref":"ConversationSharesCursor"}},"required":["items","changeRevision"]}',
  ConversationStartupFailure:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"$ref":"ConversationStartupFailureCode"},"message":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"exit":{"$ref":"ConversationAgentExit"}},"required":["code","message"]}',
  ConversationStartupFailureCode:
    '{"type":["string"],"enum":["audit","provider","storage","cleanup","agent_unavailable","context_not_restored","agent_exited"]}',
  ConversationSubscribeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"}},"required":["subscriptionId"]}',
  ConversationSubscriptionEndReason:
    '{"type":["string"],"enum":["lagging","refused","source_closed","too_large"]}',
  ConversationSubscriptionEnded:
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"reason":{"$ref":"ConversationSubscriptionEndReason"},"code":{"type":["string"],"minLength":1,"maxLength":64},"lastEventCursor":{"$ref":"ConversationEventCursor"},"lastDelivered":{"$ref":"ConversationViewCursor"}},"required":["subscriptionId","reason"]}',
  ConversationSubscriptionId:
    '{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^[1-9][0-9]{0,19}$"}',
  ConversationSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"title":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"preview":{"type":["string","null"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"running":{"type":["boolean"]},"runningSinceMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"plan":{"$ref":"ConversationPlanProgress"},"archived":{"type":["boolean"]},"channelId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"ask":{"$ref":"OwnerAsk"},"questions":{"type":["array"],"maxItems":16,"items":{"$ref":"ConversationQuestionEntry"}}},"required":["conversationId","title","preview","createdAtMs","updatedAtMs","running","archived"]}',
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
  ConversationUsageLimit:
    '{"type":["object"],"additionalProperties":false,"properties":{"provider":{"type":["string"],"enum":["claude","codex","antigravity"]},"recovery":{"type":["string"],"enum":["timed_reset","user_action","unknown"]},"resetsAtMs":{"type":["integer"],"minimum":1704067200000,"maximum":4102444800000},"autoResuming":{"type":["boolean"]},"planName":{"type":["string"],"minLength":1,"maxLength":80},"upgradeUrl":{"type":["string"],"maxLength":512,"x-utf8MaxBytes":512,"pattern":"^https://[A-Za-z0-9.-]+(?::[0-9]{1,5})?(?:[/?#][!-~]*)?$"}},"required":["provider","recovery"]}',
  ConversationView:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"revision":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"serverNowMs":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"messages":{"type":["array"],"items":{"$ref":"ConversationMessage"},"maxItems":128},"pending":{"type":["array"],"items":{"$ref":"ConversationPending"},"maxItems":128},"permissions":{"type":["array"],"items":{"$ref":"ConversationReviewEntry"},"maxItems":144},"tools":{"type":["array"],"items":{"$ref":"ConversationTool"},"maxItems":128},"plan":{"$ref":"ConversationAgentPlan"},"capabilities":{"$ref":"ConversationCapabilities"},"lifecycle":{"$ref":"ConversationLifecycle"},"truncated":{"type":["boolean"]},"earlier":{"type":["boolean"]},"interactionViewError":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"queueComplete":{"type":["boolean"]},"transcriptState":{"type":["string"],"enum":["not_loaded","partial","complete_empty","complete","stale","unknown"]},"runtime":{"$ref":"ConversationRuntime"},"setup":{"type":["array"],"maxItems":2,"items":{"$ref":"ConversationSetup"}},"lease":{"$ref":"ConversationLease"},"artifacts":{"type":["array"],"items":{"$ref":"ConversationArtifact"},"maxItems":64},"artifactsTotal":{"type":["integer"],"minimum":0,"maximum":4294967295},"artifactsUnread":{"type":["boolean"]},"notes":{"type":["array"],"items":{"$ref":"ConversationNote"},"maxItems":64},"handoffs":{"type":["array"],"items":{"$ref":"ConversationHandoff"},"maxItems":256},"unreadable":{"type":["array"],"items":{"$ref":"ConversationUnreadable"},"maxItems":32},"unreadableTruncated":{"type":["boolean"]},"title":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"questions":{"type":["array"],"maxItems":8,"items":{"$ref":"ConversationQuestionEntry"}},"approvalMode":{"$ref":"ApprovalMode"},"approvalModes":{"type":["array"],"items":{"$ref":"ApprovalModeChoice"},"maxItems":3},"approvalModeChange":{"$ref":"ApprovalModeChange"},"modelChange":{"$ref":"ModelChange"},"usageLimitAutoContinue":{"type":["boolean"]},"modelChangeEffect":{"$ref":"ModelChangeEffect"},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"sideOf":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"sandbox":{"$ref":"ConversationSandbox"}},"required":["conversationId","revision","serverNowMs","messages","pending","permissions","tools","capabilities","lifecycle","truncated","earlier","queueComplete","transcriptState","title","questions","artifacts","artifactsTotal","notes","handoffs","unreadable","unreadableTruncated","approvalMode","approvalModes","model"]}',
  ConversationViewCursor:
    '{"type":["object"],"additionalProperties":false,"properties":{"incarnation":{"type":["string"],"minLength":1,"maxLength":128},"position":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20}},"required":["incarnation","position"]}',
  ConversationViewed:
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"cursor":{"$ref":"ConversationViewCursor"},"view":{"$ref":"ConversationView"}},"required":["subscriptionId","cursor","view"]}',
  ConversationWebhookCursorResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"scope":{"$ref":"RecordScope"},"position":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20},"resetRequired":{"type":["boolean"]},"requestId":{"type":["string","null"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"observedSourceHead":{"$ref":"ConversationRecordsHeadResult"}},"required":["scope","position","resetRequired","requestId"]}',
  ConversationWebhookResetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"receiptId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"scope":{"$ref":"RecordScope"},"position":{"type":["string"],"const":"0"},"appliedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["requestId","receiptId","scope","position","appliedAtMs"]}',
  ConversationsLive:
    '{"type":["object"],"additionalProperties":false,"required":["part","of","serverNowMs","conversations"],"properties":{"part":{"type":["integer"],"minimum":0,"maximum":4095},"of":{"type":["integer"],"minimum":1,"maximum":4096},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"conversations":{"type":["array"],"items":{"$ref":"ConversationLive"},"maxItems":500}}}',
  ConversationsShared:
    '{"type":["object"],"additionalProperties":false,"required":["part","of","complete","conversations"],"properties":{"part":{"type":["integer"],"minimum":0,"maximum":4095},"of":{"type":["integer"],"minimum":1,"maximum":4096},"complete":{"type":["boolean"]},"conversations":{"type":["array"],"items":{"$ref":"ConversationSummary"},"maxItems":500}}}',
  CopiesChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"status":{"$ref":"CopiesStatus"}},"required":["requestId","status"]}',
  CopiesComputersResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"computers":{"type":["array"],"maxItems":50,"items":{"$ref":"CopyComputer"}},"next":{"$ref":"ListCursor"}},"required":["computers"]}',
  CopiesFindParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactIds":{"type":["array"],"minItems":1,"maxItems":100,"uniqueItems":true,"items":{"$ref":"ArtifactId"}}},"required":["artifactIds"]}',
  CopiesFindResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"copies":{"type":["array"],"maxItems":100,"items":{"$ref":"ArtifactCopy"}}},"required":["copies"]}',
  CopiesListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"copies":{"type":["array"],"maxItems":50,"items":{"$ref":"CopyRow"}},"unreadable":{"type":["integer"],"minimum":0,"maximum":50},"next":{"$ref":"ListCursor"}},"required":["copies","unreadable"]}',
  CopiesReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"data":{"type":["string"],"minLength":0,"maxLength":43692}},"required":["data"]}',
  CopiesState:
    '{"type":["string"],"enum":["off","starting","copying","up_to_date","waiting","full","stopping"]}',
  CopiesStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"CopiesState"},"waiting":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"copied":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"onlyHere":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"failed":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastCopiedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["state","waiting","copied","onlyHere","failed"]}',
  CopyComputer:
    '{"type":["object"],"additionalProperties":false,"properties":{"computerId":{"$ref":"CloudDeviceId"},"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"copies":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastCopiedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["computerId","name","copies"]}',
  CopyRow:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f/]+$"},"mimeType":{"type":["string"],"minLength":3,"maxLength":127,"x-utf8MaxBytes":127},"kind":{"$ref":"ArtifactKind"},"size":{"type":["integer"],"minimum":0,"maximum":67108864},"version":{"$ref":"ArtifactVersion"},"recordedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"copiedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["artifactId","name","mimeType","kind","size","version","recordedAt","copiedAt"]}',
  CostMicros: '{"type":["integer"],"minimum":0,"maximum":9007199254740991}',
  CredentialListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"credentials":{"type":["array"],"items":{"$ref":"ProductCredentialMetadata"},"maxItems":1000},"outdated":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":256},"maxItems":1000},"next":{"type":["string"],"minLength":1,"maxLength":256}},"required":["credentials"]}',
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
  DirectoryGrant:
    '{"type":["object"],"additionalProperties":false,"properties":{"receiverId":{"type":["string"],"minLength":1,"maxLength":256},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"path":{"type":["string"],"minLength":1,"maxLength":4096},"capabilities":{"type":["array"],"maxItems":2,"items":{"$ref":"DirectoryCapability"}}},"required":["receiverId","revision","capabilities"]}',
  DirectoryGrantsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"grants":{"type":["array"],"maxItems":1000,"items":{"$ref":"DirectoryGrant"}},"next":{"type":["string"],"minLength":1,"maxLength":258}},"required":["grants"]}',
  DirectoryOrganization:
    '{"type":["object"],"additionalProperties":false,"required":["organization","name"],"properties":{"organization":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":64}}}',
  DirectoryPerson:
    '{"type":["object"],"additionalProperties":false,"required":["person","name","email","standing","organizations"],"properties":{"person":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"name":{"type":["string"],"minLength":1,"maxLength":64},"email":{"type":["string","null"],"minLength":1,"maxLength":254},"standing":{"type":["string"],"enum":["active","suspended"]},"organizations":{"type":["array"],"maxItems":32,"items":{"$ref":"DirectoryOrganization"}}}}',
  DirectoryRevokeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":[]}',
  DirectorySearchResult:
    '{"type":["object"],"additionalProperties":false,"required":["people","after"],"properties":{"people":{"type":["array"],"maxItems":32,"items":{"$ref":"DirectoryPerson"}},"after":{"type":["string","null"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024}}}',
  DirectoryShareResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["revision"]}',
  DirectoryTeam:
    '{"type":["object"],"additionalProperties":false,"required":["group","name","members"],"properties":{"group":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":80},"members":{"type":["array","null"],"items":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}}}}',
  DirectoryTeamsResult:
    '{"type":["object"],"additionalProperties":false,"required":["teams","complete"],"properties":{"teams":{"type":["array"],"maxItems":1000,"items":{"$ref":"DirectoryTeam"}},"complete":{"type":["boolean"]}}}',
  DocChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"seq":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":[]}',
  DocChanged:
    '{"type":["object"],"additionalProperties":false,"properties":{"liveId":{"$ref":"DocLiveId"},"seq":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"data":{"type":["string"],"minLength":0,"maxLength":43692},"more":{"type":["boolean"]},"by":{"$ref":"DocPerson"}},"required":["liveId","seq","data","by"]}',
  DocDoneResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"version":{"$ref":"ArtifactVersion"}},"required":["version"]}',
  DocEndReason: '{"type":["string"],"enum":["access_ended","removed","behind","reload"]}',
  DocEnded:
    '{"type":["object"],"additionalProperties":false,"properties":{"liveId":{"$ref":"DocLiveId"},"reason":{"$ref":"DocEndReason"}},"required":["liveId","reason"]}',
  DocJoinResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"liveId":{"$ref":"DocLiveId"},"writerId":{"type":["integer"],"minimum":0,"maximum":4294967295},"canWrite":{"type":["boolean"]},"head":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"parts":{"type":["integer"],"minimum":0,"maximum":512}},"required":["liveId","writerId","canWrite","head","parts"]}',
  DocKeepResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"canWrite":{"type":["boolean"]},"writers":{"type":["array"],"maxItems":8,"items":{"type":["integer"],"minimum":0,"maximum":4294967295}}},"required":["canWrite","writers"]}',
  DocLiveId:
    '{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"}',
  DocPartResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"data":{"type":["string"],"minLength":0,"maxLength":43692}},"required":["data"]}',
  DocPerson:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"DocPersonKind"},"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":256},"person":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["kind","name"]}',
  DocPersonKeyResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"type":["string"],"minLength":44,"maxLength":44}},"required":["key"]}',
  DocPersonKind: '{"type":["string"],"enum":["person","agent","invited","guest"]}',
  DocPresence:
    '{"type":["object"],"additionalProperties":false,"properties":{"liveId":{"$ref":"DocLiveId"},"writerId":{"type":["integer"],"minimum":0,"maximum":4294967295},"by":{"$ref":"DocPerson"},"here":{"type":["boolean"]},"data":{"type":["string"],"minLength":0,"maxLength":1368}},"required":["liveId","writerId","by","here"]}',
  ElicitationForwardingSupport:
    '{"type":["string"],"enum":["unknown","unsupported","supported_with_correlated_round_trip"]}',
  EmptyResult:
    '{"type":["object"],"additionalProperties":false,"properties":{},"required":[]}',
  EnterpriseInspectInviteResult:
    '{"type":["object"],"additionalProperties":false,"required":["enterprise","enterpriseName","organizationName","expiresAtMs","authorityOrigin","fingerprint"],"properties":{"enterprise":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"enterpriseName":{"type":["string"],"minLength":1,"maxLength":64},"organizationName":{"type":["string"],"minLength":1,"maxLength":64},"expiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"authorityOrigin":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"fingerprint":{"type":["string"],"minLength":19,"maxLength":19}}}',
  EnterpriseInviteIssuer:
    '{"type":["object"],"additionalProperties":false,"required":["person","name"],"properties":{"person":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"name":{"type":["string"],"minLength":1,"maxLength":128}}}',
  EnterpriseInviteResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","invite","token","fingerprint","expiresAtMs"],"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"invite":{"type":["string"],"minLength":26,"maxLength":26},"token":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"fingerprint":{"type":["string"],"minLength":19,"maxLength":19},"expiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  EnterpriseInvitesResult:
    '{"type":["object"],"additionalProperties":false,"required":["invites","complete"],"properties":{"invites":{"type":["array"],"maxItems":256,"items":{"$ref":"EnterpriseOpenInvite"}},"complete":{"type":["boolean"]}}}',
  EnterpriseJoinResult:
    '{"type":["object"],"additionalProperties":false,"required":["state","enterprise","revision"],"properties":{"state":{"type":["string"],"enum":["joined"]},"enterprise":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}}}',
  EnterpriseLeaveResult:
    '{"type":["object"],"additionalProperties":false,"required":["state"],"properties":{"state":{"type":["string"],"enum":["leaving"]}}}',
  EnterpriseOpenInvite:
    '{"type":["object"],"additionalProperties":false,"required":["invite","organizationName","issuedBy","expiresAtMs"],"properties":{"invite":{"type":["string"],"minLength":26,"maxLength":26},"organizationName":{"type":["string"],"minLength":1,"maxLength":64},"issuedBy":{"anyOf":[{"$ref":"EnterpriseInviteIssuer"},{"type":["null"]}]},"expiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  EnterpriseOrganization:
    '{"type":["object"],"additionalProperties":false,"required":["organizationId","name","state","yours"],"properties":{"organizationId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":64},"state":{"type":["string"],"enum":["joined","leaving","left"]},"yours":{"type":["boolean"]}}}',
  EnterprisePeopleOrg:
    '{"type":["object"],"additionalProperties":false,"required":["organization","name"],"properties":{"organization":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":64}}}',
  EnterprisePeoplePerson:
    '{"type":["object"],"additionalProperties":false,"required":["person","name","email","standing","organizations"],"properties":{"person":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"name":{"type":["string"],"minLength":1,"maxLength":64},"email":{"type":["string","null"],"minLength":1,"maxLength":254,"x-utf8MaxBytes":254},"standing":{"type":["string"],"enum":["active","suspended","removed"]},"organizations":{"type":["array"],"items":{"$ref":"EnterprisePeopleOrg"}}}}',
  EnterprisePeopleResult:
    '{"type":["object"],"additionalProperties":false,"required":["people","after"],"properties":{"people":{"type":["array"],"maxItems":32,"items":{"$ref":"EnterprisePeoplePerson"}},"after":{"type":["string","null"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}}}',
  EnterprisePrepareAdminResult:
    '{"type":["object"],"additionalProperties":false,"required":["expectedRevision","nonce","issuer","clientId"],"properties":{"expectedRevision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"nonce":{"type":["string","null"],"minLength":43,"maxLength":43},"issuer":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"clientId":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255}}}',
  EnterpriseRevisionResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision"],"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}}}',
  EnterpriseRole: '{"type":["string"],"enum":["admin","member"]}',
  EnterpriseStatusResult:
    '{"type":["object"],"additionalProperties":false,"required":["enterpriseId","name","ofOne","role","organizations","complete","view"],"properties":{"enterpriseId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"name":{"type":["string"],"minLength":1,"maxLength":64},"ofOne":{"type":["boolean"]},"role":{"anyOf":[{"$ref":"EnterpriseRole"},{"type":["null"]}]},"organizations":{"type":["array"],"maxItems":1000,"items":{"$ref":"EnterpriseOrganization"}},"complete":{"type":["boolean"]},"view":{"$ref":"EnterpriseViewAge"}}}',
  EnterpriseViewAge:
    '{"type":["object"],"additionalProperties":false,"required":["revision","issuedAtMs","ageMs","maxAgeMs","fresh"],"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"issuedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"ageMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"maxAgeMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"fresh":{"type":["boolean"]}}}',
  ExistingCredentialResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"credential":{"$ref":"ProductCredentialMetadata"},"secretUnavailable":{"type":["boolean"],"const":true}},"required":["credential","secretUnavailable"]}',
  FileLines:
    '{"type":["object"],"additionalProperties":false,"properties":{"start":{"type":["integer"],"minimum":1},"end":{"type":["integer"],"minimum":1}},"required":["start","end"]}',
  FileRef:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"$ref":"ChangesPath"},"lines":{"$ref":"FileLines"}},"required":["path"]}',
  FolderChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"folder":{"$ref":"FolderPlacement"}},"required":["requestId","folder"]}',
  FolderListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"folders":{"type":["array"],"maxItems":50,"items":{"$ref":"ArtifactFolder"}},"next":{"$ref":"ListCursor"}},"required":["folders"]}',
  FolderPlacement:
    '{"type":["object"],"additionalProperties":false,"properties":{"folderId":{"$ref":"ArtifactFolderId"},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f/]+$"},"place":{"$ref":"ArtifactPlace"},"change":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["folderId","name","place","change"]}',
  FollowId: '{"type":["string"],"minLength":1,"maxLength":64}',
  FollowPlace: '{"type":["string"],"maxLength":1024}',
  FollowRefusal:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"],"minLength":1,"maxLength":64},"details":{}},"required":["code"]}',
  FollowsChanged:
    '{"type":["object"],"additionalProperties":false,"properties":{"followId":{"$ref":"FollowId"},"place":{"$ref":"FollowPlace"},"whole":{"type":["boolean"],"const":true},"more":{"type":["boolean"],"const":true},"change":{}},"required":["followId"]}',
  FollowsEnded:
    '{"type":["object"],"additionalProperties":false,"properties":{"followId":{"$ref":"FollowId"},"again":{"type":["boolean"]},"refusal":{"$ref":"FollowRefusal"}},"required":["followId","again"]}',
  GatewayEpoch:
    '{"type":["string"],"pattern":"^[0-9a-f]{32}$","minLength":32,"maxLength":32,"x-utf8MaxBytes":32}',
  GatewayRuntimeStatus:
    '{"type":["string"],"enum":["ready","starting","unavailable","error"]}',
  GithubAccount:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["integer"],"minimum":0},"login":{"type":["string"],"minLength":1,"maxLength":256}},"required":["id","login"]}',
  GithubAddCommentResult:
    '{"type":["object"],"additionalProperties":false,"required":["comment"],"properties":{"comment":{"$ref":"GithubFeedComment"}}}',
  GithubAppReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"registered":{"type":["boolean"]},"appId":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"slug":{"type":["string"],"minLength":1,"maxLength":100},"owner":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"installUrl":{"type":["string"],"maxLength":4096}},"required":["registered"]}',
  GithubAppRegisterResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"status":{"type":["string"],"enum":["pending","registered"]},"startUrl":{"type":["string"],"maxLength":4096},"deadlineMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["status"]}',
  GithubCode:
    '{"type":["object"],"additionalProperties":false,"properties":{"userCode":{"type":["string"],"minLength":1,"maxLength":64},"verificationUri":{"type":["string"],"minLength":1,"maxLength":2048},"expiresInSeconds":{"type":["integer"],"minimum":0}},"required":["userCode","verificationUri","expiresInSeconds"]}',
  GithubCommentsResult:
    '{"type":["object"],"additionalProperties":false,"required":["comments","truncated"],"properties":{"comments":{"type":["array"],"maxItems":100,"items":{"$ref":"GithubFeedComment"}},"truncated":{"type":["boolean"]}}}',
  GithubConnectEnd:
    '{"type":["string"],"enum":["expired","denied","cancelled","rejected","unreachable","store_unavailable","audit_unavailable"]}',
  GithubConnectState:
    '{"type":["string"],"enum":["signed_out","connecting","connected"]}',
  GithubConnection:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"GithubConnectState"},"liveEvents":{"$ref":"GithubLiveEvents"},"account":{"$ref":"GithubAccount"},"code":{"$ref":"GithubCode"},"last":{"$ref":"GithubConnectEnd"},"unrecorded":{"type":["boolean"],"const":true},"installUrl":{"type":["string"],"minLength":1,"maxLength":2048}},"required":["state","installUrl"]}',
  GithubFeedCheckRun:
    '{"type":["object"],"additionalProperties":false,"required":["name","status","detail"],"properties":{"name":{"type":["string"],"minLength":1,"maxLength":256},"status":{"type":["string"],"enum":["pass","fail","pending"]},"detail":{"type":["string"],"maxLength":512},"durationSeconds":{"type":["integer"],"minimum":0,"maximum":864000},"url":{"type":["string"],"minLength":1,"maxLength":2048}}}',
  GithubFeedComment:
    '{"type":["object"],"additionalProperties":false,"required":["id","author","body","createdAtMs","updatedAtMs","url"],"properties":{"id":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"author":{"type":["string"],"minLength":1,"maxLength":256},"authorAvatarUrl":{"type":["string"],"minLength":1,"maxLength":2048},"body":{"type":["string"],"maxLength":8192},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"url":{"type":["string"],"minLength":1,"maxLength":2048},"likesCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  GithubFeedIssue:
    '{"type":["object"],"additionalProperties":false,"required":["number","repository","title","body","state","labels","author","comments","createdAtMs","updatedAtMs","url"],"properties":{"number":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"repository":{"type":["string"],"minLength":3,"maxLength":140},"title":{"type":["string"],"minLength":1,"maxLength":512},"body":{"type":["string"],"maxLength":4096},"state":{"type":["string"],"enum":["open","closed"]},"labels":{"type":["array"],"maxItems":32,"items":{"type":["string"],"minLength":1,"maxLength":100}},"assignee":{"type":["string"],"minLength":1,"maxLength":256},"author":{"type":["string"],"minLength":1,"maxLength":256},"comments":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"linkedPr":{"type":["string"],"minLength":5,"maxLength":160},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"url":{"type":["string"],"minLength":1,"maxLength":2048}}}',
  GithubFeedPull:
    '{"type":["object"],"additionalProperties":false,"required":["number","repository","title","body","state","review","reviewers","checks","checkRuns","author","branch","base","additions","deletions","hasConflicts","comments","labels","createdAtMs","updatedAtMs","url"],"properties":{"number":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"repository":{"type":["string"],"minLength":3,"maxLength":140},"title":{"type":["string"],"minLength":1,"maxLength":512},"body":{"type":["string"],"maxLength":4096},"state":{"type":["string"],"enum":["open","draft","merged","closed"]},"review":{"type":["string"],"enum":["required","changes","approved"]},"reviewers":{"type":["array"],"maxItems":32,"items":{"type":["string"],"minLength":1,"maxLength":256}},"checks":{"type":["string"],"enum":["pass","fail","pending"]},"checkRuns":{"type":["array"],"maxItems":64,"items":{"$ref":"GithubFeedCheckRun"}},"author":{"type":["string"],"minLength":1,"maxLength":256},"branch":{"type":["string"],"minLength":1,"maxLength":256},"base":{"type":["string"],"minLength":1,"maxLength":256},"additions":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"deletions":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"linkedIssue":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"hasConflicts":{"type":["boolean"]},"comments":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"labels":{"type":["array"],"maxItems":32,"items":{"type":["string"],"minLength":1,"maxLength":100}},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"url":{"type":["string"],"minLength":1,"maxLength":2048}}}',
  GithubFeedResult:
    '{"type":["object"],"additionalProperties":false,"required":["viewerLogin","repositories","issues","pullRequests","truncated","fetchedAtMs"],"properties":{"viewerLogin":{"type":["string"],"minLength":1,"maxLength":256},"repositories":{"type":["array"],"maxItems":64,"items":{"type":["string"],"minLength":3,"maxLength":140}},"issues":{"type":["array"],"maxItems":300,"items":{"$ref":"GithubFeedIssue"}},"pullRequests":{"type":["array"],"maxItems":300,"items":{"$ref":"GithubFeedPull"}},"truncated":{"type":["boolean"]},"fetchedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  GithubLiveEvents:
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"repositories":{"type":["integer"],"minimum":0,"maximum":16},"gaps":{"type":["integer"],"minimum":0,"maximum":16}},"required":["enabled","repositories","gaps"]}',
  GithubReactCommentResult:
    '{"type":["object"],"additionalProperties":false,"required":["id","content","created"],"properties":{"id":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"content":{"type":["string"],"minLength":1,"maxLength":32},"created":{"type":["boolean"]}}}',
  GithubRepositoriesResult:
    '{"type":["object"],"additionalProperties":false,"required":["repositories","complete","installUrl"],"properties":{"repositories":{"type":["array"],"maxItems":1000,"items":{"$ref":"GithubRepository"}},"complete":{"type":["boolean"]},"installUrl":{"type":["string"],"minLength":1,"maxLength":2048}}}',
  GithubRepository:
    '{"type":["object"],"additionalProperties":false,"required":["id","fullName","private","archived"],"properties":{"id":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"fullName":{"type":["string"],"minLength":3,"maxLength":140,"pattern":"^[A-Za-z0-9][A-Za-z0-9-]{0,38}/[A-Za-z0-9._-]{1,100}$"},"private":{"type":["boolean"]},"archived":{"type":["boolean"]}}}',
  GithubUnreactCommentResult:
    '{"type":["object"],"additionalProperties":false,"required":["removed"],"properties":{"removed":{"type":["boolean"]}}}',
  GrantFollowed:
    '{"type":["object"],"additionalProperties":false,"required":["conversationId"],"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"grant":{"$ref":"GrantHeld"}}}',
  GrantHeld:
    '{"type":["object"],"additionalProperties":false,"required":["capabilities","policyRevision"],"properties":{"capabilities":{"type":["string"],"enum":["read","read+comment","read+comment+drive"]},"policyRevision":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20}}}',
  GroupChangeResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","groupId"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  GroupListResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","groups"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"groups":{"type":["array"],"maxItems":64,"items":{"$ref":"GroupView"}}}}',
  GroupMemberView:
    '{"type":["object"],"additionalProperties":false,"required":["membershipId","principalId"],"properties":{"membershipId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"principalId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"displayName":{"$ref":"PersonName"}}}',
  GroupMembersResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","groupId","members"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"members":{"type":["array"],"maxItems":32,"items":{"$ref":"GroupMemberView"}}}}',
  GroupView:
    '{"type":["object"],"additionalProperties":false,"required":["id","parentId","name","memberCount"],"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"parentId":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":80},"memberCount":{"type":["integer"],"minimum":0,"maximum":32}}}',
  GuestDialResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"type":["string"],"pattern":"^/guest/[0-9a-f]{64}/session$"}},"required":["path"]}',
  GuestKeyResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"guestKey":{"type":["string"],"pattern":"^[0-9a-f]{64}$"}},"required":["guestKey"]}',
  GuestRefreshResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"untilMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["untilMs"]}',
  GuidePart:
    '{"type":["object"],"additionalProperties":false,"properties":{"title":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":480},"body":{"type":["string"],"minLength":1,"maxLength":4000,"x-utf8MaxBytes":16000},"files":{"type":["array"],"items":{"$ref":"FileRef"},"maxItems":2000,"minItems":1}},"required":["title","body","files"]}',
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
  IssueChildrenCursor:
    '{"type":["object"],"additionalProperties":false,"required":["number"],"properties":{"number":{"type":["integer"],"minimum":1,"maximum":4294967295}}}',
  IssueChildrenResult:
    '{"type":["object"],"additionalProperties":false,"required":["issues","complete"],"properties":{"issues":{"type":["array"],"maxItems":256,"items":{"$ref":"IssueCard"}},"complete":{"type":["boolean"]},"cursor":{"$ref":"IssueChildrenCursor"}}}',
  IssueCommentResult:
    '{"type":["object"],"additionalProperties":false,"required":["entryId","issueId","at"],"properties":{"entryId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^ent_[0-9a-f]{32}$"},"issueId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"at":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueCounts:
    '{"type":["object"],"additionalProperties":false,"required":["projects"],"properties":{"projects":{"type":["array"],"maxItems":1024,"items":{"$ref":"IssueProjectCount"}}}}',
  IssueCreateResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  IssueCursor:
    '{"type":["object"],"additionalProperties":false,"required":["incarnation","changeSeq"],"properties":{"incarnation":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]{1,64}$"},"changeSeq":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueDecision:
    '{"type":["object"],"additionalProperties":false,"required":["threadId","decisionId"],"properties":{"threadId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"decisionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  IssueEntry:
    '{"type":["object"],"additionalProperties":false,"required":["entryId","at","author","kind"],"properties":{"entryId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^ent_[0-9a-f]{32}$"},"at":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"author":{"$ref":"IssueActor"},"kind":{"type":["string"],"enum":["comment","event"]},"body":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"bodyBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"bodyCut":{"type":["boolean"],"enum":[true]},"intent":{"$ref":"IssueIntent"},"decision":{"$ref":"IssueDecision"},"event":{"$ref":"IssueEvent"}}}',
  IssueEvent:
    '{"type":["object"],"additionalProperties":false,"required":["change"],"properties":{"change":{"type":["string"],"enum":["opened","statusChanged","priorityChanged","titleChanged","descriptionChanged","labelsChanged","parentChanged","handedTo","leadRemoved","helperAdded","helperRemoved","linked","unlinked","subIssueOpened"]},"from":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"to":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"fromBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"toBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"fromCut":{"type":["boolean"],"enum":[true]},"toCut":{"type":["boolean"],"enum":[true]},"fromLabels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"toLabels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"threadId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"source":{"type":["string"],"enum":["github","provider"]},"reference":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"childId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"childNumber":{"type":["integer"],"minimum":1,"maximum":4294967295},"opened":{"$ref":"IssueOpenedValues"}}}',
  IssueExternal:
    '{"type":["object"],"additionalProperties":false,"required":["source","reference"],"properties":{"source":{"type":["string"],"enum":["github","provider"]},"reference":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  IssueFollowed:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"issue":{"$ref":"IssueCard"},"source":{"$ref":"IssueSourceState"},"sourceUnreadable":{"type":["boolean"],"const":true},"counts":{"$ref":"IssueCounts"},"github":{"$ref":"IssueGithubReads"}}}',
  IssueGithubCheck:
    '{"type":["object"],"additionalProperties":false,"required":["name","state"],"properties":{"name":{"type":["string"],"maxLength":256,"x-utf8MaxBytes":256,"minLength":1},"state":{"type":["string"],"enum":["passed","failed","running","queued","skipped"]},"seconds":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueGithubIssue:
    '{"type":["object"],"additionalProperties":false,"required":["reference","title","closed"],"properties":{"reference":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"maxLength":1024,"x-utf8MaxBytes":1024},"closed":{"type":["boolean"]}}}',
  IssueGithubMark:
    '{"type":["object"],"additionalProperties":false,"required":["issueId","mark"],"properties":{"issueId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"mark":{"type":["integer"],"minimum":1,"maximum":9007199254740991}}}',
  IssueGithubPull:
    '{"type":["object"],"additionalProperties":false,"required":["reference","title","state","roll","commits","base","reviewers","review","checks","checksTruncated","checking"],"properties":{"reference":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"maxLength":1024,"x-utf8MaxBytes":1024},"state":{"type":["string"],"enum":["open","draft","merged","closed"]},"roll":{"type":["string"],"enum":["merged","failed","passed","running","noChecks"]},"commits":{"type":["integer"],"minimum":0,"maximum":1000000},"base":{"type":["string"],"maxLength":256,"x-utf8MaxBytes":256},"mergedBy":{"type":["string"],"minLength":1,"maxLength":39,"x-utf8MaxBytes":39},"conflicts":{"type":["boolean"]},"reviewers":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":39,"x-utf8MaxBytes":39}},"review":{"type":["string"],"enum":["none","commented","approved","changesRequested","unknown"]},"checks":{"type":["array"],"maxItems":50,"items":{"$ref":"IssueGithubCheck"}},"checksTruncated":{"type":["boolean"]},"checking":{"type":["boolean"]}}}',
  IssueGithubReads:
    '{"type":["object"],"additionalProperties":false,"required":["reads"],"properties":{"reads":{"type":["array"],"maxItems":256,"items":{"$ref":"IssueGithubMark"}}}}',
  IssueHandOffResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  IssueIntent:
    '{"type":["string"],"enum":["note","plan","update","question","review","done"]}',
  IssueLinkExternalResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  IssueListResult:
    '{"type":["object"],"additionalProperties":false,"required":["issues","head","more"],"properties":{"providerBoard":{"$ref":"ProviderBoard"},"issues":{"type":["array"],"maxItems":256,"items":{"$ref":"IssueCard"}},"before":{"$ref":"IssueCursor"},"head":{"$ref":"IssueCursor"},"more":{"type":["boolean"]},"restarted":{"type":["boolean"],"enum":[true]}}}',
  IssueOpenedValues:
    '{"type":["object"],"additionalProperties":false,"required":["title","description","descriptionBytes","status","priority","labels","external"],"properties":{"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"description":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"descriptionBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"descriptionCut":{"type":["boolean"],"enum":[true]},"status":{"$ref":"IssueStatus"},"priority":{"$ref":"IssuePriority"},"labels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"parentId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"external":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueExternal"}},"leadThreadId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  IssuePriority: '{"type":["string"],"enum":["none","urgent","high","medium","low"]}',
  IssueProjectCount:
    '{"type":["object"],"additionalProperties":false,"required":["projectId","open"],"properties":{"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"open":{"type":["integer"],"minimum":0,"maximum":4294967295}}}',
  IssueReadGithubResult:
    '{"type":["object"],"additionalProperties":false,"required":["issueId","readAt","fresh","pullRequests","issues","truncated"],"properties":{"issueId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"readAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"fresh":{"type":["boolean"]},"retryAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"pullRequests":{"type":["array"],"maxItems":10,"items":{"$ref":"IssueGithubPull"}},"issues":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueGithubIssue"}},"truncated":{"type":["boolean"]}}}',
  IssueReadResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue","entries","moreEntries"],"properties":{"issue":{"$ref":"Issue"},"entries":{"type":["array"],"maxItems":100,"items":{"$ref":"IssueEntry"}},"moreEntries":{"type":["boolean"]}}}',
  IssueReadTextResult:
    '{"type":["object"],"additionalProperties":false,"required":["text","bytes"],"properties":{"text":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"bytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueSetHelperResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  IssueSetStatusResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  IssueSlotCallResult:
    '{"type":["object"],"additionalProperties":false,"required":["outcome"],"properties":{"outcome":{"type":["string"],"enum":["applied","pending","unknown"]},"comment":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512}}}',
  IssueSlotPage:
    '{"type":["object"],"additionalProperties":false,"required":["uri","html","inputJson"],"properties":{"uri":{"type":["string"],"minLength":7,"maxLength":2048,"x-utf8MaxBytes":2048,"pattern":"^ui://[^\\\\s]+$"},"html":{"type":["string"],"minLength":1,"maxLength":1048576,"x-utf8MaxBytes":1048576},"inputJson":{"type":["string"],"minLength":2,"maxLength":1048576,"x-utf8MaxBytes":1048576},"prefersBorder":{"type":["boolean"]}}}',
  IssueSlotResult:
    '{"type":["object"],"additionalProperties":false,"required":["issueVersion","sourceVersion"],"properties":{"issueVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sourceVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"pageId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"page":{"$ref":"IssueSlotPage"},"transfer":{"$ref":"AppTransfer"}}}',
  IssueSourceResult:
    '{"type":["object"],"additionalProperties":false,"required":["projectId","source","sync"],"properties":{"availableProvider":{"type":["string"],"minLength":1,"maxLength":2048},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"source":{"$ref":"IssueSourceView"},"sync":{"$ref":"IssueSyncStatus"}}}',
  IssueSourceState:
    '{"type":["object"],"additionalProperties":false,"required":["projectId","source","sync"],"properties":{"availableProvider":{"type":["string"],"minLength":1,"maxLength":2048},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"source":{"$ref":"IssueSourceView"},"sync":{"$ref":"IssueSyncStatus"},"boardRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueSourceView:
    '{"type":["object"],"additionalProperties":false,"required":["kind","state"],"properties":{"kind":{"type":["string"],"enum":["nessa","github","provider"]},"repository":{"type":["string"],"minLength":3,"maxLength":140,"pattern":"^[A-Za-z0-9][A-Za-z0-9-]{0,38}/[A-Za-z0-9._-]{1,100}$"},"repositoryId":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"state":{"type":["string"],"enum":["pending","armed"]}}}',
  IssueStatus:
    '{"type":["string"],"enum":["backlog","todo","working","review","done","canceled"]}',
  IssueSyncResult:
    '{"type":["object"],"additionalProperties":false,"required":["status"],"properties":{"status":{"$ref":"IssueSyncStatus"}}}',
  IssueSyncStatus:
    '{"type":["object"],"additionalProperties":false,"required":["state","sourceVersion"],"properties":{"state":{"type":["string"],"enum":["off","idle","syncing"]},"sourceVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastSyncedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastOutcome":{"type":["string"],"enum":["complete","paging","not_connected","unauthorized","not_found","unreachable","rate_limited","too_many_changes"]},"lastAttemptAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueUpdateResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  IssuedCredentialResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"credential":{"$ref":"ProductCredentialMetadata"},"secret":{"type":["string"],"minLength":1,"maxLength":16384}},"required":["credential","secret"]}',
  LibraryChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]}},"required":["requestId","applied"]}',
  LinkedFile:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096,"pattern":"^(?:/(?!\\\\.{1,2}(?:/|$))[^/\\\\u0000-\\\\u001f\\\\u007f\\\\u0080-\\\\u009f]+)+$"}},"required":["path"]}',
  ListCursor:
    '{"type":["string"],"minLength":1,"maxLength":512,"pattern":"^[A-Za-z0-9_-]+$"}',
  McpAuthorizationPhase:
    '{"type":["string"],"enum":["unauthenticated","consent_needed","pending_consent","ready","scope_required","authorization_incomplete","revoking","revocation_incomplete"]}',
  McpCallToolResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"resultJson":{"type":["string"],"minLength":2,"maxLength":57344,"x-utf8MaxBytes":57344}},"required":["resultJson"]}',
  McpInspectedTool:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"]},"readOnlyHint":{"type":["boolean"]},"destructiveHint":{"type":["boolean"]},"ui":{"$ref":"McpInspectedUi"}},"required":["name"]}',
  McpInspectedUi:
    '{"type":["object"],"additionalProperties":false,"properties":{"uri":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"csp":{"$ref":"McpUiCsp"},"permissions":{"$ref":"McpUiPermissions"}},"required":["uri","csp","permissions"]}',
  McpReadResourceResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"uri":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"mimeType":{"type":["string"],"const":"text/html;profile=mcp-app"},"size":{"type":["integer"],"minimum":0,"maximum":4194304},"sha256":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64},"ticket":{"type":["string"],"pattern":"^[A-Za-z0-9_-]{43}$","minLength":43,"maxLength":43},"expiresInMs":{"type":["integer"],"const":60000},"csp":{"$ref":"McpUiCsp"},"permissions":{"$ref":"McpUiPermissions"},"domain":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"prefersBorder":{"type":["boolean"]}},"required":["uri","mimeType","size","sha256","ticket","expiresInMs","csp","permissions"]}',
  McpRemoteErrorDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["integer"],"minimum":-9007199254740991,"maximum":9007199254740991},"message":{"type":["string"],"maxLength":512,"x-utf8MaxBytes":2048}},"required":["code","message"]}',
  McpRemoteObservation:
    '{"type":["string"],"enum":["acknowledged","unsupported","unconfirmed"]}',
  McpSendMessageResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["executionId"]}',
  McpServerAuthorization:
    '{"type":["object"],"additionalProperties":false,"properties":{"phase":{"$ref":"McpAuthorizationPhase"},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"tokenExpired":{"type":["boolean"]},"refreshFailing":{"type":["boolean"]},"scopeRequired":{"type":["boolean"]},"remoteObservation":{"$ref":"McpRemoteObservation"},"domainsDigest":{"type":["string"]}},"required":["phase","generation","tokenExpired","refreshFailing","scopeRequired"]}',
  McpServerKind: '{"type":["string"],"enum":["stdio","remote"]}',
  McpServerListEntry:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"McpServerKind"},"name":{"type":["string"]},"command":{"type":["string"]},"args":{"type":["array"],"items":{"type":["string"]}},"envNames":{"type":["array"],"items":{"type":["string"]}},"enabled":{"type":["boolean"]},"managed":{"type":["boolean"]},"id":{"type":["string"]},"url":{"type":["string"]},"authorization":{"$ref":"McpServerAuthorization"}},"required":["kind","name","enabled","managed"]}',
  McpServerProblemCode:
    '{"type":["string"],"enum":["too_many","duplicate_name","name","command","arguments","environment_name","reserved_environment_name","environment_value","environment_value_missing","environment_name_repeated","url","duplicate_server_id"]}',
  McpServersAuditUnavailableDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"applied":{"type":["boolean"]},"code":{"$ref":"McpServersErrorCode"}},"required":["applied"]}',
  McpServersAuthorizeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"status":{"type":["string"],"enum":["not_required","pending_consent","ready"]},"attemptId":{"type":["string"]},"consentUrl":{"type":["string"]},"deadlineMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["status"]}',
  McpServersConfigTooLargeDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["string"]}},"required":["revision"]}',
  McpServersErrorCode:
    '{"type":["string"],"enum":["mcp_servers_not_configured","mcp_servers_invalid","mcp_servers_reserved_name","mcp_servers_not_found","mcp_servers_revision_conflict","mcp_servers_busy","mcp_servers_config_invalid","mcp_servers_config_too_large","mcp_servers_storage_unavailable","audit_unavailable","mcp_servers_stopping","mcp_server_start_failed","mcp_server_timed_out","mcp_server_gone","mcp_server_malformed","mcp_server_remote_error","mcp_server_unreachable","mcp_server_unauthorized","mcp_server_insufficient_scope","mcp_server_session_collision","mcp_servers_authorization_held","mcp_servers_store_unavailable","mcp_servers_registration_unsupported","mcp_servers_discovery_failed","mcp_servers_authorization_incomplete"]}',
  McpServersInspectCut: '{"type":["string"],"enum":["tools","ui","bytes","stopping"]}',
  McpServersInspectResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"complete":{"type":["boolean"]},"cut":{"$ref":"McpServersInspectCut"},"tools":{"type":["array"],"items":{"$ref":"McpInspectedTool"}}},"required":["complete","tools"]}',
  McpServersInvalidDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"problem":{"$ref":"McpServerProblemCode"},"server":{"type":["string"]},"name":{"type":["string"]}},"required":["problem"]}',
  McpServersListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"complete":{"type":["boolean"],"const":true},"revision":{"type":["string"]},"servers":{"type":["array"],"items":{"$ref":"McpServerListEntry"}}},"required":["complete","revision","servers"]}',
  McpServersRevisionConflictDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["string"]}},"required":["revision"]}',
  McpServersRevokeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"settled":{"type":["boolean"]},"localDrained":{"type":["boolean"]},"secretDeleted":{"type":["boolean"]},"remoteObservation":{"$ref":"McpRemoteObservation"},"evidenceAcknowledged":{"type":["boolean"]}},"required":["settled","localDrained","secretDeleted","evidenceAcknowledged"]}',
  McpServersStorageUnavailableDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"applied":{"type":["boolean"]}},"required":["applied"]}',
  McpServersWriteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["string"]},"live":{"type":["boolean"]}},"required":["revision","live"]}',
  McpUiCsp:
    '{"type":["object"],"additionalProperties":false,"properties":{"connectDomains":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"maxItems":64},"resourceDomains":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"maxItems":64},"frameDomains":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"maxItems":64},"baseUriDomains":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"maxItems":64}},"required":["connectDomains","resourceDomains","frameDomains","baseUriDomains"]}',
  McpUiPermissions:
    '{"type":["object"],"additionalProperties":false,"properties":{"camera":{"type":["boolean"]},"microphone":{"type":["boolean"]},"geolocation":{"type":["boolean"]},"clipboardWrite":{"type":["boolean"]}},"required":["camera","microphone","geolocation","clipboardWrite"]}',
  MembershipRole: '{"type":["string"],"enum":["admin","member"]}',
  MembershipSource: '{"type":["string"],"enum":["feed","listing","roster","token"]}',
  ModelAccountChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["requestId","applied","revision"]}',
  ModelAccountView:
    '{"type":["object"],"additionalProperties":false,"properties":{"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"keys":{"type":["array"],"maxItems":2,"uniqueItems":true,"items":{"$ref":"ModelProviderName"}},"fallsBackToOrganization":{"type":["boolean"]}},"required":["groupId","revision","keys","fallsBackToOrganization"]}',
  ModelChange:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"status":{"type":["string"],"enum":["changing","recovery_required"]},"requestedModel":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["requestId","requestedModel","status"]}',
  ModelChangeEffect: '{"type":["string"],"enum":["subsequentResponses","nextTurn"]}',
  ModelProviderName: '{"type":["string"],"enum":["anthropic","openai"]}',
  ModelSwitchReportingSupport:
    '{"type":["string"],"enum":["unsupported_not_implemented","supported_after_validated_switch"]}',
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
    '{"type":["object"],"additionalProperties":false,"required":["account"],"properties":{"account":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"name":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"email":{"type":["string"],"minLength":1,"maxLength":320,"x-utf8MaxBytes":320}}}',
  NessaCloudDeadLetter:
    '{"type":["object"],"additionalProperties":false,"required":["id","count","at","reason"],"properties":{"id":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"hookId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"hookLabel":{"type":["string"],"minLength":1,"maxLength":80,"x-utf8MaxBytes":80},"provider":{"$ref":"NessaCloudHookProvider"},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"count":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"at":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"reason":{"$ref":"NessaCloudDeadLetterReason"}}}',
  NessaCloudDeadLetterReason:
    '{"type":["string"],"enum":["given_up","unknown_hook","cannot_be_opened","unreadable","no_signing_secret","missing_signature","duplicate_signature","invalid_signature","stale_timestamp","budget_exceeded","unauthorized_creator","conversation_unavailable","turn_refused","turn_unconfirmed","event_id_reused"]}',
  NessaCloudDeadLettersResult:
    '{"type":["object"],"additionalProperties":false,"required":["items"],"properties":{"items":{"type":["array"],"maxItems":64,"items":{"$ref":"NessaCloudDeadLetter"}}}}',
  NessaCloudDirectoryState:
    '{"type":["object"],"additionalProperties":false,"required":["state"],"properties":{"state":{"type":["string"],"enum":["listed","notListed"]},"listedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"reason":{"type":["string"],"enum":["linkingOff","noRelay","failed","pending"]}}}',
  NessaCloudHookCreateResult:
    '{"type":["object"],"additionalProperties":false,"required":["hook","signatureHeader"],"properties":{"hook":{"$ref":"NessaCloudHookSummary"},"signingSecret":{"type":["string"],"minLength":64,"maxLength":64,"x-utf8MaxBytes":64},"signatureHeader":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}}}',
  NessaCloudHookProvider:
    '{"type":["string"],"enum":["github","github_app","linear","stripe","sentry","custom"]}',
  NessaCloudHookSummary:
    '{"type":["object"],"additionalProperties":false,"required":["hookId","label","provider","conversationId","url","createdAt","deliveredCount","needsSigningSecret"],"properties":{"hookId":{"type":["string"],"minLength":5,"maxLength":64,"x-utf8MaxBytes":64},"label":{"type":["string"],"minLength":1,"maxLength":80,"x-utf8MaxBytes":80},"provider":{"$ref":"NessaCloudHookProvider"},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"url":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"createdAt":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"lastDeliveredAt":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"deliveredCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"needsSigningSecret":{"type":["boolean"]}}}',
  NessaCloudHooksListResult:
    '{"type":["object"],"additionalProperties":false,"required":["state","streamState","hooks"],"properties":{"state":{"type":["string"],"enum":["locked","disconnected","connected"]},"streamState":{"$ref":"NessaCloudHooksStreamState"},"hooks":{"type":["array"],"maxItems":20,"items":{"$ref":"NessaCloudHookSummary"}}}}',
  NessaCloudHooksStreamState:
    '{"type":["string"],"enum":["idle","connecting","live","reconnecting"]}',
  NessaCloudSignInCause:
    '{"type":["string"],"enum":["denied","expired","rejected","vault_locked","nessa_cloud_unreachable","signed_out_by_nessa_cloud","nessa_cloud_storage_unavailable","nessa_cloud_audit_unavailable"]}',
  NessaCloudSignInState:
    '{"type":["object"],"additionalProperties":false,"required":["state"],"properties":{"state":{"type":["string"],"enum":["waiting","failed"]},"url":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"cause":{"$ref":"NessaCloudSignInCause"},"runId":{"type":["string"],"pattern":"^[0-9A-HJKMNP-TV-Z]{12}$"}}}',
  NessaCloudStatus:
    '{"type":["object"],"additionalProperties":false,"required":["state"],"properties":{"state":{"type":["string"],"enum":["locked","disconnected","connected"]},"account":{"$ref":"NessaCloudAccount"},"signIn":{"$ref":"NessaCloudSignInState"},"directory":{"$ref":"NessaCloudDirectoryState"}}}',
  NessaCloudTier: '{"type":["string"],"enum":["free","pro","max","custom"]}',
  OfferSubject:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"type":["string"],"enum":["person","group"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["kind","id"]}',
  OrgDirectoryListing: '{"type":["string"],"enum":["listed","hidden"]}',
  OrgGatewayProofResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"gatewayKey":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64},"proof":{"type":["string"],"pattern":"^[0-9a-f]{128}$","minLength":128,"maxLength":128,"x-utf8MaxBytes":128},"provedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["gatewayKey","proof","provedAtMs"]}',
  OrgKeysResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"organizationId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"organizationName":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"keys":{"type":["array"],"minItems":1,"maxItems":4,"items":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64}},"relay":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255}},"required":["organizationId","organizationName","keys"]}',
  OrgLinkStatusResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"link":{"$ref":"OrgLinkView"},"gatewayKey":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64},"sharedWith":{"type":["array"],"maxItems":128,"items":{"$ref":"OfferSubject"}},"sharedWithComplete":{"type":["boolean"]}},"required":[]}',
  OrgLinkView:
    '{"type":["object"],"additionalProperties":false,"properties":{"organizationId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"organizationName":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":480},"keys":{"type":["array"],"minItems":1,"maxItems":4,"items":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64}},"registeredUntilMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"renewFromMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"relay":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512}},"required":["organizationId","organizationName","keys","registeredUntilMs","renewFromMs"]}',
  OrgPolicyGetResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","rule","chosen"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"rule":{"$ref":"OrgRule"},"chosen":{"type":["boolean"]}}}',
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
  OwnerPeopleResult:
    '{"type":["object"],"additionalProperties":false,"required":["people","complete"],"properties":{"people":{"type":["array"],"maxItems":128,"items":{"$ref":"OwnerPerson"}},"complete":{"type":["boolean"]}}}',
  OwnerPerson:
    '{"type":["object"],"additionalProperties":false,"required":["principalId","you"],"properties":{"principalId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"you":{"type":["boolean"]},"displayName":{"$ref":"PersonName"}}}',
  OwnerTransferResult:
    '{"type":["object"],"additionalProperties":false,"required":["from","to","conversations"],"properties":{"from":{"$ref":"WorkOwner"},"to":{"$ref":"WorkOwner"},"conversations":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  Page: '{"type":["object"],"additionalProperties":false,"properties":{"summary":{"$ref":"PageSummary"},"options":{"$ref":"PageOptions"},"live":{"$ref":"PageLive"},"badge":{"type":["boolean"]},"serverUnlock":{"type":["boolean"]},"accessFixed":{"$ref":"PageAccessFixed"},"draft":{"$ref":"PageDraft"}},"required":["summary","options","live","badge"]}',
  PageAccess: '{"type":["string"],"enum":["public","link","private"]}',
  PageAccessFixed: '{"type":["string"],"enum":["shared_content"]}',
  PageAnyoneRole: '{"type":["string"],"enum":["edit","comment","view"]}',
  PageArtifactResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"release":{"$ref":"CloudReleaseId"}},"required":["requestId","artifactId","version","release"]}',
  PageChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"page":{"$ref":"Page"}},"required":["requestId","page"]}',
  PageDeleteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"pageId":{"$ref":"CloudPageId"}},"required":["requestId","pageId"]}',
  PageDraft:
    '{"type":["object"],"additionalProperties":false,"properties":{"release":{"$ref":"CloudReleaseId"},"url":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024,"pattern":"^https?://[^\\\\s\\"\\\\\\\\<>\\\\u0000-\\\\u001f\\\\u007f]+$"},"artifactId":{"$ref":"ArtifactId"},"artifactVersion":{"$ref":"ArtifactVersion"},"by":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"at":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"hasLive":{"type":["boolean"]}},"required":["release","url","at","hasLive"]}',
  PageFindResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"page":{"$ref":"Page"}},"required":["artifactId"]}',
  PageFirst:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":30,"pattern":"^[a-z0-9]+(-[a-z0-9]+)*$"},"access":{"$ref":"PageAccess"},"options":{"$ref":"PageOptions"},"together":{"type":["boolean"]},"anyone":{"$ref":"PageAnyoneRole"}},"required":["access","options","together"]}',
  PageKind: '{"type":["string"],"enum":["app","doc"]}',
  PageListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"pages":{"type":["array"],"maxItems":50,"items":{"$ref":"PageSummary"}},"next":{"$ref":"ListCursor"}},"required":["pages"]}',
  PageLive:
    '{"type":["object"],"additionalProperties":false,"properties":{"together":{"type":["boolean"]},"anyone":{"$ref":"PageAnyoneRole"},"change":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["together","change"]}',
  PageLiveRelease:
    '{"type":["object"],"additionalProperties":false,"properties":{"release":{"$ref":"CloudReleaseId"},"personId":{"$ref":"PagePersonId"},"by":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"at":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["release"]}',
  PageOptions:
    '{"type":["object"],"additionalProperties":false,"properties":{"copies":{"type":["boolean"]},"searchable":{"type":["boolean"]}},"required":["copies","searchable"]}',
  PagePeopleResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"people":{"type":["array"],"maxItems":50,"items":{"$ref":"PagePerson"}},"next":{"$ref":"ListCursor"}},"required":["people"]}',
  PagePerson:
    '{"type":["object"],"additionalProperties":false,"properties":{"personId":{"$ref":"PagePersonId"},"name":{"type":["string"],"minLength":1,"maxLength":320,"x-utf8MaxBytes":320},"email":{"type":["string"],"minLength":1,"maxLength":320,"x-utf8MaxBytes":320},"role":{"$ref":"PageRole"},"state":{"$ref":"PagePersonState"},"here":{"type":["boolean"]},"checkCode":{"type":["string"],"minLength":4,"maxLength":16,"pattern":"^[0-9 ]+$"},"change":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["personId","name","role","state","here","change"]}',
  PagePersonId:
    '{"type":["string"],"minLength":39,"maxLength":39,"pattern":"^member_[0-9a-f]{32}$"}',
  PagePersonResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"person":{"$ref":"PagePerson"}},"required":["requestId","person"]}',
  PagePersonState: '{"type":["string"],"enum":["joined","invited","waiting_for_key"]}',
  PageRelease:
    '{"type":["object"],"additionalProperties":false,"properties":{"release":{"$ref":"CloudReleaseId"},"artifactVersion":{"$ref":"ArtifactVersion"},"note":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"by":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"at":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastLiveAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"live":{"type":["boolean"]}},"required":["release","at","live"]}',
  PageReleasesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"releases":{"type":["array"],"maxItems":50,"items":{"$ref":"PageRelease"}},"next":{"$ref":"ListCursor"}},"required":["releases"]}',
  PageRemovePersonResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"personId":{"$ref":"PagePersonId"}},"required":["requestId","personId"]}',
  PageRestoreSaveResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"replaced":{"$ref":"PageSave"},"page":{"$ref":"Page"}},"required":["requestId","page"]}',
  PageResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"page":{"$ref":"Page"}},"required":["page"]}',
  PageRole: '{"type":["string"],"enum":["owner","build","edit","comment","view"]}',
  PageSave:
    '{"type":["object"],"additionalProperties":false,"properties":{"saveId":{"$ref":"PageSaveId"},"at":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"by":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200}},"required":["saveId","at"]}',
  PageSaveId:
    '{"type":["string"],"minLength":37,"maxLength":37,"pattern":"^save_[0-9a-f]{32}$"}',
  PageSavesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"saves":{"type":["array"],"maxItems":50,"items":{"$ref":"PageSave"}},"next":{"$ref":"ListCursor"}},"required":["saves"]}',
  PageStandingResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"pageId":{"$ref":"CloudPageId"},"seen":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"artifactId":{"$ref":"ArtifactId"},"newest":{"$ref":"ArtifactVersion"},"hasLive":{"type":["boolean"]},"published":{"type":["boolean"]},"merging":{"$ref":"ArtifactVersion"},"live":{"$ref":"PageLiveRelease"},"you":{"$ref":"PagePersonId"}},"required":["pageId","seen","hasLive","published"]}',
  PageState: '{"type":["string"],"enum":["unpublished","live","down","stopped"]}',
  PageSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"pageId":{"$ref":"CloudPageId"},"artifactId":{"$ref":"ArtifactId"},"kind":{"$ref":"PageKind"},"title":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"url":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024,"pattern":"^https?://[^\\\\s\\"\\\\\\\\<>\\\\u0000-\\\\u001f\\\\u007f]+$"},"link":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024,"pattern":"^https?://[^\\\\s\\"\\\\\\\\<>\\\\u0000-\\\\u001f\\\\u007f]+$"},"state":{"$ref":"PageState"},"access":{"$ref":"PageAccess"},"role":{"$ref":"PageRole"},"release":{"$ref":"CloudReleaseId"},"artifactVersion":{"$ref":"ArtifactVersion"},"publishedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"change":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"seen":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["pageId","kind","title","url","state","access","role","change","seen"]}',
  PageVisitDay:
    '{"type":["object"],"additionalProperties":false,"properties":{"day":{"type":["string"],"minLength":10,"maxLength":10,"pattern":"^[0-9]{4}-[0-9]{2}-[0-9]{2}$"},"visits":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["day","visits"]}',
  PageVisitsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"days":{"type":["array"],"maxItems":50,"items":{"$ref":"PageVisitDay"}},"next":{"$ref":"ListCursor"}},"required":["days"]}',
  PairingActivationStop: '{"type":["string"],"enum":["retryable","permanent"]}',
  PairingApproveResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"status":{"$ref":"PairingOwnerStatus"},"activationStopped":{"$ref":"PairingActivationStop"}},"required":["status"]}',
  PairingCreateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"],"maxLength":9,"minLength":9},"status":{"$ref":"PairingOwnerStatus"}},"required":["code","status"]}',
  PairingInitiator:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"PairingInitiatorKind"},"principalId":{"type":["string"],"minLength":1,"maxLength":256},"deviceKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32}},"required":["kind"]}',
  PairingInitiatorKind:
    '{"type":["string"],"enum":["local_operator","principal","device","system"]}',
  PairingIntroduction:
    '{"type":["object"],"additionalProperties":false,"required":["source","deviceName","platform","phoneKey"],"properties":{"source":{"type":["string"],"const":"nessaCloud"},"deviceName":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"platform":{"type":["string"],"enum":["ios"]},"phoneKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":32,"maxItems":32}}}',
  PairingLinkingApply: '{"type":["string"],"enum":["unchanged","restarting"]}',
  PairingOwnerPhase:
    '{"type":["string"],"enum":["available","claimed","approved","staging","active","terminal"]}',
  PairingOwnerStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"samePerson":{"type":["boolean"]},"invitationId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":16,"minItems":16},"consentId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":16,"minItems":16},"generation":{"type":["integer"],"minimum":1},"class":{"type":["string"],"minLength":1,"maxLength":64},"grant":{"$ref":"ProductGrant"},"createdAtMs":{"type":["integer"],"minimum":0},"expiresAtMs":{"type":["integer"],"minimum":0},"phase":{"$ref":"PairingOwnerPhase"},"claimedDeviceKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"receiver":{"$ref":"PairingReceiver"},"terminal":{"$ref":"PairingTerminal"},"cleanupPending":{"type":["boolean"]},"introduction":{"$ref":"PairingIntroduction"}},"required":["invitationId","consentId","generation","class","grant","createdAtMs","expiresAtMs","phase","cleanupPending"]}',
  PairingPendingResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"complete":{"type":["boolean"],"const":true},"items":{"type":["array"],"items":{"$ref":"PairingOwnerStatus"}}},"required":["complete","items"]}',
  PairingReceiver:
    '{"type":["object"],"additionalProperties":false,"properties":{"receiverId":{"type":["string"],"minLength":1,"maxLength":256},"accessEpoch":{"type":["integer"],"minimum":1}},"required":["receiverId","accessEpoch"]}',
  PairingSetLinkingResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"applies":{"$ref":"PairingLinkingApply"}},"required":["enabled","applies"]}',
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
  PeerFollowResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"peerKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32},"conversations":{"type":["array"],"items":{"type":["string"],"minLength":36,"maxLength":36},"minItems":0,"maxItems":256},"keepBytes":{"type":["integer"],"minimum":1048576,"maximum":268435456},"replicaReset":{"type":["boolean"]}},"required":["peerKey","conversations","keepBytes","replicaReset"]}',
  PeerGateway:
    '{"type":["object"],"additionalProperties":false,"properties":{"peerKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32},"phase":{"$ref":"PeerPhase"},"address":{"type":["string"],"minLength":1,"maxLength":64},"relay":{"type":["string"],"minLength":3,"maxLength":255,"x-utf8MaxBytes":255},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"receiverId":{"type":["string"],"minLength":1,"maxLength":256},"sync":{"$ref":"PeerSync"}},"required":["peerKey","phase"]}',
  PeerListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"PeerGateway"},"maxItems":64}},"required":["items"]}',
  PeerPhase: '{"type":["string"],"enum":["pending","active","revoked","unreadable"]}',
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
  PersonInvite:
    '{"type":["object"],"additionalProperties":false,"required":["inviteId","email","role","invitedAt"],"properties":{"inviteId":{"type":["string"],"minLength":5,"maxLength":132,"pattern":"^(inv_[0-9]+|sub_[A-Za-z0-9_.:-]+)$"},"email":{"type":["string"],"minLength":3,"maxLength":254,"x-utf8MaxBytes":254},"role":{"$ref":"MembershipRole"},"displayName":{"$ref":"PersonName"},"invitedBy":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"invitedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"expiresAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  PersonInviteParams:
    '{"type":["object"],"additionalProperties":false,"required":["email","role"],"properties":{"email":{"type":["string"],"minLength":3,"maxLength":254,"x-utf8MaxBytes":254},"role":{"$ref":"MembershipRole"},"displayName":{"$ref":"PersonName"}}}',
  PersonInviteResult:
    '{"type":["object"],"additionalProperties":false,"required":["inviteId"],"properties":{"inviteId":{"type":["string"],"minLength":5,"maxLength":132,"pattern":"^(inv_[0-9]+|sub_[A-Za-z0-9_.:-]+)$"}}}',
  PersonInvitesResult:
    '{"type":["object"],"additionalProperties":false,"required":["invites"],"properties":{"invites":{"type":["array"],"maxItems":32,"items":{"$ref":"PersonInvite"}},"next":{"type":["string"],"minLength":5,"maxLength":132,"pattern":"^(inv_[0-9]+|sub_[A-Za-z0-9_.:-]+)$"}}}',
  PersonMembershipResult:
    '{"type":["object"],"additionalProperties":false,"required":["managed"],"properties":{"source":{"$ref":"MembershipSource"},"managed":{"type":["boolean"]}}}',
  PersonName: '{"type":["string"],"minLength":1,"maxLength":64}',
  PersonRenameResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  PhoneAuthorizationStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"original":{"$ref":"PhoneOriginal"},"originalDigest":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":32,"maxItems":32},"invitationId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":16,"maxItems":16},"consentId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":16,"maxItems":16},"generation":{"type":["integer"],"minimum":1},"createdAtMs":{"type":["integer"],"minimum":0},"expiresAtMs":{"type":["integer"],"minimum":0},"phase":{"$ref":"PairingOwnerPhase"},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"receiver":{"$ref":"PairingReceiver"},"terminal":{"$ref":"PairingTerminal"},"cleanupPending":{"type":["boolean"]},"activationStopped":{"$ref":"PairingActivationStop"}},"required":["original","originalDigest","invitationId","consentId","generation","createdAtMs","expiresAtMs","phase","cleanupPending"]}',
  PhoneConsent:
    '{"type":["object"],"additionalProperties":false,"properties":{"class":{"type":["string"],"minLength":1,"maxLength":64},"grants":{"type":["array"],"items":{"$ref":"ProductGrant"},"minItems":1,"maxItems":64}},"required":["class","grants"]}',
  PhoneDiscovery:
    '{"type":["object"],"additionalProperties":false,"properties":{"source":{"$ref":"PhoneOwnerSource"},"nativeEndpoint":{"type":["string"],"minLength":1,"maxLength":256},"gatewayKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":44,"maxItems":44},"consent":{"$ref":"PhoneConsent"}},"required":["source","nativeEndpoint","gatewayKey","consent"]}',
  PhoneOriginal:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":16,"maxItems":16},"discovery":{"$ref":"PhoneDiscovery"},"deviceKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":32,"maxItems":32}},"required":["requestId","discovery","deviceKey"]}',
  PhoneOwnerSource:
    '{"type":["object"],"additionalProperties":false,"properties":{"ownerId":{"type":["string"],"minLength":1,"maxLength":256},"organizationId":{"type":["string"],"minLength":1,"maxLength":256},"membershipId":{"type":["string"],"minLength":1,"maxLength":256},"audience":{"type":["string"],"minLength":1,"maxLength":256},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"resourceId":{"type":["string"],"minLength":1,"maxLength":256}},"required":["ownerId","organizationId","membershipId","audience","credentialId","resourceId"]}',
  PolicyCloseSessionSupport:
    '{"type":["string"],"enum":["unknown","unsupported","supported_for_session"]}',
  PolicyEndTurnSupport:
    '{"type":["string"],"enum":["unknown","unsupported","supported_for_current_invocation"]}',
  PreToolPolicySupport:
    '{"type":["string"],"enum":["unknown","unsupported_not_implemented","supported_at_permission_gate"]}',
  PreviewOpenResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"ticket":{"type":["string"],"minLength":1,"maxLength":64}},"required":["ticket"]}',
  ProductCredentialMetadata:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256},"principalId":{"type":["string"],"minLength":1,"maxLength":256},"organizationId":{"type":["string"],"minLength":1,"maxLength":256},"audienceId":{"type":["string"],"minLength":1,"maxLength":256},"issuedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"expiresAt":{"type":["integer","null"],"minimum":0,"maximum":9007199254740991},"revokedAt":{"type":["integer","null"],"minimum":0},"grants":{"type":["array"],"items":{"$ref":"ProductGrant"}}},"required":["id","principalId","organizationId","audienceId","issuedAt","expiresAt","revokedAt","grants"]}',
  ProductGrant:
    '{"type":["object"],"additionalProperties":false,"properties":{"action":{"type":["string"],"minLength":1,"maxLength":256},"resource":{"$ref":"ProductResource"}},"required":["action","resource"]}',
  ProductResource:
    '{"type":["object"],"additionalProperties":false,"properties":{"organizationId":{"type":["string"],"minLength":1,"maxLength":256},"id":{"type":["string"],"minLength":1,"maxLength":256}},"required":["organizationId","id"]}',
  ProductSessionReady:
    '{"type":["object"],"additionalProperties":false,"properties":{"version":{"type":["integer"],"const":1},"gatewayId":{"type":["string"],"minLength":1,"maxLength":256},"buildVersion":{"type":["string"],"minLength":1,"maxLength":64},"principalId":{"type":["string"],"minLength":1,"maxLength":256},"organizationId":{"type":["string"],"minLength":1,"maxLength":256},"membershipId":{"type":["string"],"minLength":1,"maxLength":256},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"audienceId":{"type":["string"],"minLength":1,"maxLength":256},"expiresAt":{"type":["integer","null"],"minimum":0,"maximum":9007199254740991},"complete":{"type":["boolean"],"const":true},"grants":{"type":["array"],"items":{"$ref":"ProductGrant"},"maxItems":65536},"methods":{"type":["array"],"items":{"type":["string"]},"maxItems":1024}},"required":["version","gatewayId","buildVersion","principalId","organizationId","membershipId","credentialId","audienceId","expiresAt","complete","grants","methods"]}',
  ProfileChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"profileId":{"type":["string"],"pattern":"^pf_[a-z2-7]{10}$","minLength":13,"maxLength":13}},"required":["requestId","applied","revision","profileId"]}',
  ProfileListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"profiles":{"type":["array"],"maxItems":256,"items":{"$ref":"AgentProfile"}},"conversationProfileId":{"type":["string"],"pattern":"^pf_[a-z2-7]{10}$","minLength":13,"maxLength":13}},"required":["revision","profiles"]}',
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
  ProviderCloseResult:
    '{"type":["object"],"additionalProperties":false,"required":["outcome"],"properties":{"outcome":{"$ref":"ProviderCloseOutcome"}}}',
  ProviderIssueComment:
    '{"type":["object"],"additionalProperties":false,"required":["author","body"],"properties":{"author":{"type":["string"]},"body":{"type":["string"]}}}',
  ProviderIssueDiscussion:
    '{"type":["object"],"additionalProperties":false,"required":["body","comments"],"properties":{"body":{"type":["string"]},"comments":{"type":["array"],"items":{"$ref":"ProviderIssueComment"}}}}',
  ProviderProbeResult:
    '{"type":["object"],"additionalProperties":false,"required":["readable"],"properties":{"readable":{"type":["boolean"]}}}',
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
  PublishingPausedDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"forEveryone":{"type":["boolean"]}},"required":["forEveryone"]}',
  RecordPageRequest:
    '{"type":["object"],"additionalProperties":false,"properties":{"scope":{"$ref":"RecordScope"},"after":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20},"target":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20},"maxRecords":{"type":["integer"],"minimum":1,"maximum":16},"maxPayloadBytes":{"type":["integer"],"minimum":1,"maximum":65546},"maxRecordBytes":{"type":["integer"],"minimum":1,"maximum":65546}},"required":["scope","after","target","maxRecords","maxPayloadBytes","maxRecordBytes"]}',
  RecordScope:
    '{"type":["object"],"additionalProperties":false,"properties":{"receiver":{"type":["string"],"x-utf8MaxBytes":128},"origin":{"type":["string"],"x-utf8MaxBytes":128},"stream":{"type":["string"],"x-utf8MaxBytes":128},"incarnation":{"type":["string"],"x-utf8MaxBytes":128},"schema":{"type":["string"],"x-utf8MaxBytes":128},"accessEpoch":{"type":["string"],"x-utf8MaxBytes":128}},"required":["receiver","origin","stream","incarnation","schema","accessEpoch"]}',
  RecordWireRecord:
    '{"type":["object"],"additionalProperties":false,"properties":{"position":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20},"id":{"type":["string"],"x-utf8MaxBytes":128},"payload":{"type":["string"],"minLength":4,"maxLength":87396,"pattern":"^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$"}},"required":["position","id","payload"]}',
  ReferenceKind: '{"type":["string"],"enum":["chat"]}',
  ReferenceOpenResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ReferenceKind"},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["kind","conversationId"]}',
  RemoteCredentialResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":64},"credential":{"type":["string"],"minLength":1,"maxLength":16384}},"required":["id","credential"]}',
  RemoteGateway:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":64},"sshAlias":{"type":["string"],"minLength":1,"maxLength":255,"pattern":"^[A-Za-z0-9._@:][A-Za-z0-9._@:-]*$"},"gatewayId":{"type":["string"],"minLength":1,"maxLength":128,"pattern":"^[A-Za-z0-9._:-]+$"},"buildVersion":{"type":["string"],"minLength":1,"maxLength":128},"localPort":{"type":["integer"],"minimum":1,"maximum":65535},"addedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["id","sshAlias","gatewayId","buildVersion","localPort","addedAt"]}',
  RemoteListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"RemoteGateway"},"maxItems":64}},"required":["items"]}',
  ReplyStyleChoice:
    '{"type":["object"],"additionalProperties":false,"required":["mode"],"properties":{"mode":{"$ref":"ReplyStyleMode"},"text":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096}}}',
  ReplyStyleEffective:
    '{"type":["object"],"additionalProperties":false,"required":["coordinator","thread"],"properties":{"coordinator":{"$ref":"ReplyStyleChoice"},"thread":{"$ref":"ReplyStyleChoice"}}}',
  ReplyStyleMode: '{"type":["string"],"enum":["plain","off","custom"]}',
  ReplyStyleRoles:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"coordinator":{"$ref":"ReplyStyleChoice"},"thread":{"$ref":"ReplyStyleChoice"}}}',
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
  ServerHealthResult:
    '{"type":["object"],"additionalProperties":false,"required":["ok","runtimeStatus","uptimeMs"],"properties":{"ok":{"type":["boolean"]},"runtimeStatus":{"$ref":"GatewayRuntimeStatus"},"uptimeMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"webhook":{"$ref":"WebhookStatus"}}}',
  ServerReachResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"tunnel":{"type":["string","null"],"maxLength":270},"relay":{"type":["string"],"minLength":3,"maxLength":255,"x-utf8MaxBytes":255}},"required":["tunnel"]}',
  SessionChallenge:
    '{"type":["object"],"additionalProperties":false,"properties":{"minVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"maxVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"nonce":{"type":["string"],"minLength":1,"maxLength":256},"expiresAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["minVersion","maxVersion","nonce","expiresAt"]}',
  SessionChild:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"title":{"type":["string"],"maxLength":2048},"agent":{"type":["string"],"maxLength":256},"model":{"type":["string"],"maxLength":1024},"open":{"type":["boolean"]}},"required":["conversationId","model","open"]}',
  SessionCloseReason:
    '{"type":["string"],"enum":["authentication_failed","credential_revoked","credential_expired","authorization_lost","protocol_incompatible","handshake_timeout","temporary_unavailable","gateway_restarting","gateway_overloaded","server_shutdown","transport_interrupted","guest_away","guest_retry","guest_ended"]}',
  SessionIdentity:
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"title":{"type":["string"],"maxLength":2048},"rootConversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"parentConversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"delegatedBy":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"agent":{"type":["string"],"maxLength":256},"model":{"type":["string"],"maxLength":1024},"approvalMode":{"type":["string"],"maxLength":64},"activeExecutionId":{"type":["string"],"maxLength":1024},"subagents":{"type":["array"],"items":{"$ref":"SessionChild"},"maxItems":50},"truncated":{"type":["boolean"]},"ownershipKnown":{"type":["boolean"]},"guidance":{"type":["string"],"maxLength":2048}},"required":["conversationId","rootConversationId","model","approvalMode","subagents","truncated","ownershipKnown","guidance"]}',
  SessionTermination:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"$ref":"SessionCloseReason"},"retryable":{"type":["boolean"]},"retryAfterMs":{"type":["integer"],"minimum":0,"maximum":60000}},"required":["code","retryable"]}',
  ShareAccessLevel: '{"type":["string"],"enum":["read","comment","use"]}',
  ShareCandidateTeam:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"people":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["id","name","people"]}',
  ShareCandidatesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"people":{"type":["array"],"maxItems":128,"items":{"$ref":"OwnerPerson"}},"teams":{"type":["array"],"maxItems":256,"items":{"$ref":"ShareCandidateTeam"}},"complete":{"type":["boolean"]}},"required":["people","teams","complete"]}',
  ShareChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["requestId","applied"]}',
  ShareChatsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"chats":{"type":["array"],"maxItems":200,"items":{"$ref":"ConversationSummary"}},"complete":{"type":["boolean"]}},"required":["chats","complete"]}',
  ShareListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"shares":{"type":["array"],"maxItems":64,"items":{"$ref":"ShareView"}},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["shares","serverNowMs"]}',
  ShareOfferResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"offerId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"required":["offerId"]}',
  ShareOfferView:
    '{"type":["object"],"additionalProperties":false,"properties":{"offerId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"gatewayKey":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64},"relay":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"from":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"subject":{"$ref":"OfferSubject"},"title":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"offeredAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["offerId","gatewayKey","from","subject","offeredAtMs"]}',
  ShareOffersResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"offers":{"type":["array"],"maxItems":1024,"items":{"$ref":"ShareOfferView"}}},"required":["offers"]}',
  ShareReceivedCursor:
    '{"type":["object"],"additionalProperties":false,"properties":{"resource":{"$ref":"SharedResourceRef"},"subject":{"$ref":"ShareSubjectRef"}},"required":["resource","subject"]}',
  ShareReceivedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"shares":{"type":["array"],"maxItems":32,"items":{"$ref":"ShareView"}},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"next":{"$ref":"ShareReceivedCursor"}},"required":["shares","serverNowMs"]}',
  ShareSubjectRef:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"type":["string"],"enum":["person","group"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"organizationId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["kind","id"]}',
  ShareView:
    '{"type":["object"],"additionalProperties":false,"properties":{"resource":{"$ref":"SharedResourceRef"},"owner":{"$ref":"WorkOwner"},"title":{"type":["string"],"maxLength":512,"x-utf8MaxBytes":512},"lead":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"subject":{"$ref":"ShareSubjectRef"},"access":{"$ref":"ShareAccessLevel"},"endsAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sharedBy":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"sharedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["resource","subject","access","sharedBy","sharedAtMs","revision"]}',
  SharedResourceRef:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"type":["string"],"enum":["channel","conversation","issue"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["kind","id"]}',
  TabKind: '{"type":["string"],"enum":["page","chat"]}',
  TabOpenResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"opens":{"type":["array"],"minItems":1,"maxItems":2,"items":{"$ref":"TabKind"}}},"required":["opens"]}',
  TeamConnector:
    '{"type":["object"],"additionalProperties":false,"properties":{"connectorId":{"type":["string"],"pattern":"^cn_[a-z2-7]{10}$","minLength":13,"maxLength":13},"ownerId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"kind":{"$ref":"ConnectorKind"},"name":{"type":["string"],"minLength":1,"maxLength":80},"url":{"type":["string"],"maxLength":2048},"installationId":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"status":{"$ref":"ConnectorStatus"},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"attachedTo":{"type":["array"],"maxItems":256,"items":{"type":["string"],"pattern":"^pf_[a-z2-7]{10}$","minLength":13,"maxLength":13}}},"required":["connectorId","ownerId","kind","name","status","attachedTo"]}',
  TerminalId:
    '{"type":["string"],"minLength":34,"maxLength":34,"pattern":"^t_[0-9a-f]{32}$"}',
  TerminalListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminals":{"type":["array"],"maxItems":64,"items":{"$ref":"TerminalSummary"}}},"required":["terminals"]}',
  TerminalListed:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminals":{"type":["array"],"maxItems":64,"items":{"$ref":"TerminalSummary"}}},"required":["terminals"]}',
  TerminalOpenResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminal":{"$ref":"TerminalSummary"}},"required":["terminal"]}',
  TerminalOutput:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"},"viewId":{"$ref":"TerminalViewId"},"message":{"type":["string"],"minLength":2,"maxLength":60000,"x-utf8MaxBytes":60000}},"required":["terminalId","viewId","message"]}',
  TerminalProgramStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["idle","working","done","blocked","error"]},"kind":{"type":["string"],"enum":["permission","question","auth"]},"progress":{"type":["integer"],"minimum":0,"maximum":100},"app":{"type":["string"],"minLength":1,"maxLength":32},"title":{"type":["string"],"minLength":1,"maxLength":192,"x-utf8MaxBytes":192},"msg":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["state","updatedAtMs"]}',
  TerminalReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"start":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lines":{"type":["array"],"maxItems":500,"items":{"type":["string"]}},"total":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["start","lines","total"]}',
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
  UsageSummaryResult:
    '{"type":["object"],"additionalProperties":false,"required":["from","to","asOfMs","reconciledThrough","rows","total"],"properties":{"from":{"type":["string"]},"to":{"type":["string"]},"asOfMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"reconciledThrough":{"type":["string","null"]},"unattributedMicros":{"$ref":"CostMicros"},"rows":{"type":["array"],"maxItems":1000,"items":{"$ref":"UsageRow"}},"total":{"$ref":"UsageRow"},"next":{"type":["string"],"minLength":1,"maxLength":512}}}',
  VaultPassphraseChangeState: '{"type":["string"],"enum":["locked"]}',
  VaultPassphraseChangeStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"VaultPassphraseChangeState"}},"required":["state"]}',
  VaultRecoveryCode:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"],"minLength":1,"maxLength":256}},"required":["code"]}',
  VaultState: '{"type":["string"],"enum":["unconfigured","locked","unlocked"]}',
  VaultStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"VaultState"},"shortPassword":{"type":["boolean"]},"retryAfterSeconds":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"recoveryCodeSetAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["state","shortPassword","retryAfterSeconds"]}',
  VisitorStatementResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"statement":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"untilMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"origin":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048}},"required":["statement","untilMs","origin"]}',
  VoiceCall:
    '{"type":["object"],"additionalProperties":false,"properties":{"transport":{"$ref":"VoiceTransport"},"callUrl":{"type":["string"],"minLength":1,"maxLength":2048},"clientSecret":{"type":["string"],"minLength":1,"maxLength":4096},"expiresAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"model":{"type":["string"],"minLength":1,"maxLength":128},"grantId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"leaseExpiresAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["transport","callUrl","clientSecret","expiresAt","model"]}',
  VoiceCallLeaseResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"expiresAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["expiresAt"]}',
  VoiceReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"text":{"type":["string"],"maxLength":16384,"x-utf8MaxBytes":16384},"next":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["text"]}',
  VoiceStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"keySaved":{"type":["boolean"]},"model":{"type":["string"],"minLength":1,"maxLength":128}},"required":["keySaved","model"]}',
  VoiceTransport: '{"type":["string"],"enum":["webrtc","scripted"]}',
  WebhookNativeMutations:
    '{"type":["string"],"enum":["available","temporarily-unavailable","stopped"]}',
  WebhookPendingOutcome: '{"type":["string"],"enum":["none","unposted","response"]}',
  WebhookRefusal:
    '{"type":["string"],"enum":["preparation-busy","preparation-unavailable","preparation-timed-out","destination-refused","admission-unavailable","source-unavailable"]}',
  WebhookStatus:
    '{"type":["object"],"additionalProperties":false,"required":["pendingOutcome","nativeMutations"],"properties":{"pendingOutcome":{"$ref":"WebhookPendingOutcome"},"nativeMutations":{"$ref":"WebhookNativeMutations"},"lastRefusal":{"$ref":"WebhookRefusal"}}}',
  WorkOwner:
    '{"type":["object"],"additionalProperties":false,"required":["kind","id"],"properties":{"kind":{"type":["string"],"enum":["person","group"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  WorkspaceAction:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"WorkspaceActionKind"},"open":{"type":["boolean"]},"view":{"$ref":"WorkspaceView"},"widget":{"$ref":"WorkspaceWidget"},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"place":{"$ref":"WorkspaceOpenPlace"}},"required":["kind"]}',
  WorkspaceActionKind:
    '{"type":["string"],"enum":["sidebar","session_list","panel","panel_tab","show","open_conversation","focus_pane","close_pane"]}',
  WorkspaceAnswerResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"settled":{"type":["boolean"]}},"required":["settled"]}',
  WorkspaceAppView:
    '{"type":["object"],"additionalProperties":false,"properties":{"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"view":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32,"pattern":"^[a-z0-9][a-z0-9_-]*$"}},"required":["appId","view"]}',
  WorkspaceArrangement: '{"type":["string"],"enum":["columns","sidebar"]}',
  WorkspaceColumn:
    '{"type":["object"],"additionalProperties":false,"properties":{"widthPercent":{"type":["integer"],"minimum":0,"maximum":100},"panes":{"type":["array"],"minItems":1,"maxItems":8,"items":{"$ref":"WorkspacePane"}}},"required":["widthPercent","panes"]}',
  WorkspaceCommand:
    '{"type":["object"],"additionalProperties":false,"properties":{"windowId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"commandId":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"action":{"$ref":"WorkspaceAction"}},"required":["windowId","commandId","action"]}',
  WorkspaceControlResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"windowId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"changed":{"type":["boolean"]}},"required":["windowId","revision","changed"]}',
  WorkspaceOpenPlace: '{"type":["string"],"enum":["beside","right","below","here"]}',
  WorkspaceOpenWindow:
    '{"type":["object"],"additionalProperties":false,"properties":{"windowId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"window":{"$ref":"WorkspaceWindow"}},"required":["windowId","revision","window"]}',
  WorkspacePane:
    '{"type":["object"],"additionalProperties":false,"properties":{"heightPercent":{"type":["integer"],"minimum":0,"maximum":100},"focused":{"type":["boolean"]},"item":{"$ref":"WorkspacePaneItem"}},"required":["heightPercent","focused","item"]}',
  WorkspacePaneItem:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"WorkspacePaneKind"},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"widget":{"$ref":"WorkspaceWidget"},"app":{"$ref":"WorkspaceAppView"}},"required":["kind"]}',
  WorkspacePaneKind:
    '{"type":["string"],"enum":["conversation","draft","widget","terminal","app"]}',
  WorkspacePanel:
    '{"type":["object"],"additionalProperties":false,"properties":{"open":{"type":["boolean"]},"tabs":{"type":["array"],"minItems":0,"maxItems":16,"items":{"$ref":"WorkspaceWidget"}},"front":{"$ref":"WorkspaceWidget"}},"required":["open","tabs"]}',
  WorkspacePublishResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"applied":{"type":["boolean"]}},"required":["revision","applied"]}',
  WorkspaceReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"windows":{"type":["array"],"items":{"$ref":"WorkspaceOpenWindow"}},"complete":{"type":["boolean"]}},"required":["windows","complete"]}',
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
