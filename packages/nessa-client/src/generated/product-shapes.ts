/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
/** The name of a schema definition in productShapeSources. */
export type ProductShapeName =
  | "AccountApproval"
  | "AccountApprovalId"
  | "AccountDevice"
  | "AccountDeviceKind"
  | "AccountKeyChangeResult"
  | "AccountKeyListApprovalsResult"
  | "AccountKeyListDevicesResult"
  | "AccountKeyListUnlocksResult"
  | "AccountKeyRequest"
  | "AccountKeyState"
  | "AccountKeyStatus"
  | "AccountKeyUnlock"
  | "Agent37Status"
  | "AgentAccount"
  | "AgentAccountId"
  | "AgentAccountKind"
  | "AgentAccountSignIn"
  | "AgentAccountState"
  | "AgentAccountVariable"
  | "AgentAccountsGetSignInCommandResult"
  | "AgentAccountsListResult"
  | "AgentCatalogStatus"
  | "AgentDescription"
  | "AgentLaunch"
  | "AgentLaunchSource"
  | "AgentLaunchSourceChoice"
  | "AgentModelOption"
  | "AgentOption"
  | "AgentProfile"
  | "AgentProfilesListResult"
  | "AgentRuntimeGeneration"
  | "AgentRuntimeInvalidReason"
  | "AgentRuntimeNote"
  | "AgentRuntimeNoteKind"
  | "AgentRuntimeState"
  | "AgentRuntimeStatus"
  | "AgentStartedSource"
  | "AgentsApplyLaunchSourcesResult"
  | "AgentsCheckRuntimesResult"
  | "AgentsListDetailsResult"
  | "AgentsListResult"
  | "AgentsListRuntimesResult"
  | "AgentsNativeHooks"
  | "AgentsSetEnabledResult"
  | "AgentsSetExecutablePathResult"
  | "AgentsSetLaunchSourceResult"
  | "AgentsSetNativeHooksResult"
  | "ApprovalMode"
  | "ApprovalModeChange"
  | "ApprovalModeChoice"
  | "ArtifactActor"
  | "ArtifactActorKind"
  | "ArtifactAnchor"
  | "ArtifactComment"
  | "ArtifactCommentCursor"
  | "ArtifactCommentId"
  | "ArtifactCommentReply"
  | "ArtifactCommentResult"
  | "ArtifactCopy"
  | "ArtifactCopyState"
  | "ArtifactFolder"
  | "ArtifactFolderId"
  | "ArtifactId"
  | "ArtifactKind"
  | "ArtifactLibraryCursor"
  | "ArtifactLibraryRow"
  | "ArtifactPlace"
  | "ArtifactPlacement"
  | "ArtifactReach"
  | "ArtifactSession"
  | "ArtifactSource"
  | "ArtifactSourceKind"
  | "ArtifactVersion"
  | "ArtifactsAddVersionResult"
  | "ArtifactsCreateResult"
  | "ArtifactsFollowed"
  | "ArtifactsGetResult"
  | "ArtifactsListCommentsResult"
  | "ArtifactsListRepliesResult"
  | "ArtifactsListResult"
  | "ArtifactsListSessionsResult"
  | "ArtifactsListVersionsResult"
  | "ArtifactsMarkOpenedResult"
  | "ArtifactsReadResult"
  | "AttachmentsBeginUploadResult"
  | "AttachmentsWriteUploadResult"
  | "AwayKey"
  | "AwayKeys"
  | "AwsChange"
  | "AwsChangeAction"
  | "AwsDatabaseSize"
  | "AwsGatewaySize"
  | "AwsMade"
  | "AwsMadeState"
  | "AwsProfile"
  | "AwsProfileKind"
  | "AwsRegion"
  | "AwsSetupForm"
  | "AwsSetupGetGatewayResult"
  | "AwsSetupGetResult"
  | "AwsSetupGetTemplateResult"
  | "AwsSetupListProfilesResult"
  | "AwsSetupOffer"
  | "AwsSetupResult"
  | "AwsSetupSizes"
  | "AwsSetupStep"
  | "AwsSetupTrouble"
  | "AwsSetupView"
  | "AwsSignInAccount"
  | "AwsSignInCause"
  | "AwsSignInGetResult"
  | "AwsSignInResult"
  | "AwsSignInStep"
  | "AwsSignInView"
  | "BoatSignInState"
  | "BoatStatus"
  | "BoxesDeleteResult"
  | "BoxesListResult"
  | "BoxesRemoveResult"
  | "BoxesWakeResult"
  | "BrowserAgentChanged"
  | "BudgetChangeResult"
  | "BudgetLimitView"
  | "BudgetPeriod"
  | "BudgetScopeRef"
  | "BudgetsListResult"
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
  | "ChangesGetGuideResult"
  | "ChangesListResult"
  | "ChangesPath"
  | "ChangesReadFileResult"
  | "ChangesRepository"
  | "ChangesSetGuideResult"
  | "ChangesTotals"
  | "ChangesVersion"
  | "Cloud"
  | "CloudBoxCreateResult"
  | "CloudBoxRefusedFor"
  | "CloudBoxResult"
  | "CloudBoxState"
  | "CloudBoxSummary"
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
  | "CompanionLends"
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
  | "ConnectionChallenge"
  | "ConnectionCloseReason"
  | "ConnectionEnded"
  | "ConnectionReady"
  | "ConnectorChangeResult"
  | "ConnectorKind"
  | "ConnectorStatus"
  | "ConnectorsAuthorizeResult"
  | "ConnectorsListResult"
  | "CopiesChangeResult"
  | "CopiesFindParams"
  | "CopiesFindResult"
  | "CopiesListComputersResult"
  | "CopiesListResult"
  | "CopiesReadResult"
  | "CopiesState"
  | "CopiesStatus"
  | "CopyComputer"
  | "CopyRow"
  | "CostMicros"
  | "CredentialsCreateLoginCodeResult"
  | "CredentialsIssueResult"
  | "CredentialsListResult"
  | "CredentialsRevokeResult"
  | "DecisionAgentGuess"
  | "DecisionChangeNote"
  | "DecisionDayBucket"
  | "DecisionHelperAnswered"
  | "DecisionHelperFlags"
  | "DecisionHelperNote"
  | "DecisionHelperReturn"
  | "DecisionHelperSettingsState"
  | "DecisionLogRow"
  | "DecisionOverviewTotals"
  | "DecisionProjectSummary"
  | "DecisionRecentActor"
  | "DecisionRecentRow"
  | "DecisionRuleQuestion"
  | "DecisionsDeleteHelperNoteResult"
  | "DecisionsExplainResult"
  | "DecisionsGetHelperQueueResult"
  | "DecisionsGetOverviewResult"
  | "DecisionsListSettledResult"
  | "DecisionsSetAutoPickResult"
  | "DecisionsSetHelperResult"
  | "DecisionsShowAnywayResult"
  | "DeviceDisk"
  | "DeviceMachine"
  | "DirectoryCapability"
  | "DirectoryGrant"
  | "DirectoryOrganization"
  | "DirectoryPerson"
  | "DirectoryTeam"
  | "DocChanged"
  | "DocEndReason"
  | "DocEnded"
  | "DocLiveId"
  | "DocPerson"
  | "DocPersonKind"
  | "DocPresence"
  | "DocsChangeResult"
  | "DocsGetPartResult"
  | "DocsGetPersonKeyResult"
  | "DocsJoinResult"
  | "DocsKeepResult"
  | "DocsSaveVersionResult"
  | "ElicitationForwardingSupport"
  | "EmptyResult"
  | "EnterpriseAdminRow"
  | "EnterpriseCreateInviteResult"
  | "EnterpriseGetInviteResult"
  | "EnterpriseGetResult"
  | "EnterpriseInviteIssuer"
  | "EnterpriseJoinResult"
  | "EnterpriseLeaveResult"
  | "EnterpriseListAdminsResult"
  | "EnterpriseListInvitesResult"
  | "EnterpriseListPeopleResult"
  | "EnterpriseListTeamsResult"
  | "EnterpriseOpenInvite"
  | "EnterpriseOrganization"
  | "EnterprisePeopleOrg"
  | "EnterprisePeoplePerson"
  | "EnterprisePrepareChangeResult"
  | "EnterpriseRevisionResult"
  | "EnterpriseRole"
  | "EnterpriseSearchPeopleResult"
  | "EnterpriseViewAge"
  | "FileLines"
  | "FileRef"
  | "FolderCall"
  | "FolderCallAction"
  | "FolderCallsTakeResult"
  | "FolderChangeResult"
  | "FolderGrantsListResult"
  | "FolderGrantsRevokeResult"
  | "FolderGrantsSetResult"
  | "FolderPlacement"
  | "FoldersListResult"
  | "FollowId"
  | "FollowPlace"
  | "FollowRefusal"
  | "FollowsChanged"
  | "FollowsEnded"
  | "GatewayDrainResult"
  | "GatewayEpoch"
  | "GatewayGetActivityResult"
  | "GatewayGetReachResult"
  | "GatewayRuntimeStatus"
  | "GatewaySetAutoContinueResult"
  | "GithubAccount"
  | "GithubAddCommentResult"
  | "GithubAddReactionResult"
  | "GithubAppGetResult"
  | "GithubAppRegisterResult"
  | "GithubCode"
  | "GithubConnectEnd"
  | "GithubConnectState"
  | "GithubConnection"
  | "GithubFeedCheckRun"
  | "GithubFeedComment"
  | "GithubFeedIssue"
  | "GithubFeedPull"
  | "GithubGetDescriptionResult"
  | "GithubGetFeedResult"
  | "GithubListCommentsResult"
  | "GithubListIssuesResult"
  | "GithubListRepositoriesResult"
  | "GithubLiveEvents"
  | "GithubRemoveReactionResult"
  | "GithubRepository"
  | "GrantFollowed"
  | "GrantHeld"
  | "GrantsListResult"
  | "GrantsSetResult"
  | "GroupChangeResult"
  | "GroupMemberView"
  | "GroupView"
  | "GroupsListMembersResult"
  | "GroupsListResult"
  | "GuestsDialResult"
  | "GuestsGetKeyResult"
  | "GuestsRefreshResult"
  | "GuidePart"
  | "Handover"
  | "HandoverAsk"
  | "HandoverAskList"
  | "HandoverList"
  | "HandoverResult"
  | "HandoverSide"
  | "HandoverStage"
  | "ImageAttachment"
  | "IncomingElicitationSupport"
  | "InstalledPlugin"
  | "InvitesCreateParams"
  | "InvitesCreateResult"
  | "InvitesListResult"
  | "Issue"
  | "IssueActor"
  | "IssueAssignment"
  | "IssueCard"
  | "IssueChildrenCursor"
  | "IssueCounts"
  | "IssueCursor"
  | "IssueDecision"
  | "IssueEntry"
  | "IssueEvent"
  | "IssueExternal"
  | "IssueGithubCheck"
  | "IssueGithubIssue"
  | "IssueGithubMark"
  | "IssueGithubPull"
  | "IssueGithubReads"
  | "IssueIntent"
  | "IssueOpenedValues"
  | "IssuePriority"
  | "IssueProjectCount"
  | "IssueProvidersCheckResult"
  | "IssueProvidersCloseIssueResult"
  | "IssueSlotPage"
  | "IssueSourceResult"
  | "IssueSourceState"
  | "IssueSourceView"
  | "IssueStatus"
  | "IssueSyncStatus"
  | "IssuedCredentialResult"
  | "IssuesAddCommentResult"
  | "IssuesCallSlotResult"
  | "IssuesCreateResult"
  | "IssuesFollowed"
  | "IssuesGetGithubResult"
  | "IssuesGetResult"
  | "IssuesGetTextResult"
  | "IssuesListChildrenResult"
  | "IssuesListResult"
  | "IssuesOpenSlotResult"
  | "IssuesSetExternalLinkResult"
  | "IssuesSetHelperResult"
  | "IssuesSetLeadResult"
  | "IssuesSetStatusResult"
  | "IssuesSyncSourceResult"
  | "IssuesUpdateResult"
  | "LibraryChangeResult"
  | "LinkedFile"
  | "LinkedFolder"
  | "LinkedFolderList"
  | "ListCursor"
  | "LiveFeed"
  | "MachineEntry"
  | "MachineEntryKind"
  | "MachineFoldersListPlacesResult"
  | "MachineFoldersListResult"
  | "MachineFoldersSearchResult"
  | "MachinePlace"
  | "MachinePlaceKind"
  | "MachinesGetOverviewResult"
  | "McpAppsCallToolResult"
  | "McpAppsGetResourceResult"
  | "McpAppsSendMessageResult"
  | "McpAuthorizationPhase"
  | "McpInspectedTool"
  | "McpInspectedUi"
  | "McpRemoteErrorDetails"
  | "McpRemoteObservation"
  | "McpServerAuthorization"
  | "McpServerKind"
  | "McpServerListEntry"
  | "McpServerProblemCode"
  | "McpServersAuditUnavailableDetails"
  | "McpServersAuthorizeResult"
  | "McpServersCheckResult"
  | "McpServersConfigTooLargeDetails"
  | "McpServersErrorCode"
  | "McpServersInspectCut"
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
  | "NessaCloudHookProvider"
  | "NessaCloudHookSummary"
  | "NessaCloudHooksListResult"
  | "NessaCloudHooksStreamState"
  | "NessaCloudSignInCause"
  | "NessaCloudSignInState"
  | "NessaCloudStatus"
  | "NessaCloudTier"
  | "NotAllowedDetails"
  | "OfferSubject"
  | "OrganizationDirectoryListing"
  | "OrganizationGetMembershipSourceResult"
  | "OrganizationGetPolicyResult"
  | "OrganizationLinkStatusResult"
  | "OrganizationLinkView"
  | "OrganizationListKeysResult"
  | "OrganizationProveGatewayResult"
  | "OrganizationRule"
  | "OrganizationSetPolicyResult"
  | "OrganizationStatementResult"
  | "OrganizationUnlinkResult"
  | "OwnerAsk"
  | "OwnerAskAccess"
  | "OwnerAskAssumption"
  | "OwnerAskChoice"
  | "OwnerAskRuleRef"
  | "OwnerChoice"
  | "OwnerDecision"
  | "OwnerDecisionOutcome"
  | "OwnerDecisionState"
  | "OwnerPerson"
  | "OwnersListPeopleResult"
  | "OwnersListResult"
  | "OwnersSetResult"
  | "Page"
  | "PageAccess"
  | "PageAccessFixed"
  | "PageAnyoneRole"
  | "PageArtifactResult"
  | "PageChangeResult"
  | "PageDraft"
  | "PageFirst"
  | "PageKind"
  | "PageLive"
  | "PageLiveRelease"
  | "PageOptions"
  | "PagePerson"
  | "PagePersonId"
  | "PagePersonResult"
  | "PagePersonState"
  | "PageRelease"
  | "PageRole"
  | "PageSave"
  | "PageSaveId"
  | "PageState"
  | "PageSummary"
  | "PageVisitDay"
  | "PagesDeleteResult"
  | "PagesFindByArtifactResult"
  | "PagesGetResult"
  | "PagesGetStandingResult"
  | "PagesListPeopleResult"
  | "PagesListReleasesResult"
  | "PagesListResult"
  | "PagesListSavesResult"
  | "PagesListVisitsResult"
  | "PagesRemovePersonResult"
  | "PagesRestoreSaveResult"
  | "PairingActivationStop"
  | "PairingInitiator"
  | "PairingInitiatorKind"
  | "PairingIntroduction"
  | "PairingLinkingApply"
  | "PairingOwnerPhase"
  | "PairingOwnerStatus"
  | "PairingReceiver"
  | "PairingTerminal"
  | "PairingTerminalCause"
  | "PairingTunnelMode"
  | "PairingTunnelStatus"
  | "PairingWaiting"
  | "PairingsApproveResult"
  | "PairingsCreateResult"
  | "PairingsGetTunnelResult"
  | "PairingsListResult"
  | "PairingsSetLinkingResult"
  | "PairingsSetTunnelResult"
  | "PeerGateway"
  | "PeerGatewaysListResult"
  | "PeerGatewaysSetCopiedResult"
  | "PeerPhase"
  | "PeerSync"
  | "PeerSyncState"
  | "PeopleRenameResult"
  | "PermissionDeferralSupport"
  | "PermissionDenialSupport"
  | "PermissionReviewNotice"
  | "PermissionReviewWaiting"
  | "PermissionRule"
  | "PermissionRuleEffect"
  | "PermissionRulesListResult"
  | "PermissionRulesRevokeResult"
  | "PersonChangeResult"
  | "PersonInvite"
  | "PersonName"
  | "PhoneAuthorizationStatus"
  | "PhoneConsent"
  | "PhoneDiscovery"
  | "PhoneOriginal"
  | "PhoneOwnerSource"
  | "PluginCatalogueEntry"
  | "PluginCatalogueTrust"
  | "PluginCommand"
  | "PluginDesktopRequest"
  | "PluginDigest"
  | "PluginPackage"
  | "PluginPackageAsset"
  | "PluginPackageResult"
  | "PluginRecord"
  | "PluginRecordCursor"
  | "PluginReview"
  | "PluginRight"
  | "PluginServer"
  | "PluginServerRuntime"
  | "PluginSetupView"
  | "PluginSource"
  | "PluginTool"
  | "PluginTransfer"
  | "PluginTrust"
  | "PluginView"
  | "PluginViewOpens"
  | "PluginViewPlace"
  | "PluginsBeginTransferResult"
  | "PluginsGetPermissionsResult"
  | "PluginsInstallResult"
  | "PluginsIssueCredentialResult"
  | "PluginsListCatalogResult"
  | "PluginsListResult"
  | "PluginsListTrustedResult"
  | "PluginsReadTransferResult"
  | "PluginsRevokeCredentialsResult"
  | "PluginsRevokeTrustResult"
  | "PluginsSetPermissionResult"
  | "PluginsSetPinnedResult"
  | "PluginsSetSourceBlockedResult"
  | "PluginsSetVersionApprovedResult"
  | "PluginsStopSessionsResult"
  | "PluginsUninstallResult"
  | "PluginsUpdateResult"
  | "PluginsWriteTransferResult"
  | "PolicyCloseAgentSessionSupport"
  | "PolicyEndTurnSupport"
  | "PreToolPolicySupport"
  | "PreviewOpenResult"
  | "ProductCredentialMetadata"
  | "ProductGrant"
  | "ProductResource"
  | "ProfileChangeResult"
  | "Project"
  | "ProjectFolderPack"
  | "ProjectIcon"
  | "ProjectPlace"
  | "ProjectRuleHistoryEntry"
  | "ProjectRuleProposal"
  | "ProjectRuleRecord"
  | "ProjectRuleSource"
  | "ProjectTwin"
  | "ProjectTwinOf"
  | "ProjectsChangeRuleResult"
  | "ProjectsCreateResult"
  | "ProjectsGetIconResult"
  | "ProjectsListResult"
  | "ProjectsListRulesResult"
  | "ProjectsPackFolderResult"
  | "ProjectsReadFolderPackResult"
  | "ProjectsSetCoordinatorResult"
  | "ProjectsSetDefaultsResult"
  | "ProjectsSetHomeResult"
  | "ProjectsWriteFolderPackResult"
  | "ProviderBoard"
  | "ProviderBoardCard"
  | "ProviderCloseOutcome"
  | "ProviderIssueComment"
  | "ProviderIssueDiscussion"
  | "ProviderReviewDiscussion"
  | "ProviderReviewFile"
  | "ProviderReviewLifecycle"
  | "ProviderReviewLine"
  | "ProviderReviewRevision"
  | "ProviderReviewSide"
  | "ProviderReviewSummary"
  | "PublishingPausedDetails"
  | "QuestionsReadResult"
  | "RecordPageRequest"
  | "RecordScope"
  | "RecordWireRecord"
  | "RecordsDeleteResult"
  | "RecordsGetResult"
  | "RecordsListResult"
  | "RecordsSetResult"
  | "ReferenceKind"
  | "RemoteGateway"
  | "RemoteGatewaysGetCredentialResult"
  | "RemoteGatewaysListResult"
  | "ReplyStyleChoice"
  | "ReplyStyleEffective"
  | "ReplyStyleMode"
  | "ReplyStyleRoles"
  | "ReplyStyles"
  | "ReviewsReadResult"
  | "RuleChanged"
  | "Secret"
  | "Secrets"
  | "Sequence"
  | "SequenceActor"
  | "SequenceStep"
  | "ServerHealthResult"
  | "SessionAgentExit"
  | "SessionAgentFeatures"
  | "SessionAgentPlan"
  | "SessionAgentSource"
  | "SessionAnswerOption"
  | "SessionArtifact"
  | "SessionArtifactReference"
  | "SessionAsked"
  | "SessionAttachmentEvidenceFailure"
  | "SessionBrowserAsk"
  | "SessionBrowserStep"
  | "SessionBrowserStepKind"
  | "SessionBrowserTab"
  | "SessionBrowserTool"
  | "SessionBudgetExhausted"
  | "SessionCapabilities"
  | "SessionCapability"
  | "SessionCard"
  | "SessionCarriedTurn"
  | "SessionChild"
  | "SessionCommandOutcome"
  | "SessionCommandReceipt"
  | "SessionCommandStage"
  | "SessionCompanion"
  | "SessionCompanionUse"
  | "SessionCompanionUseNumber"
  | "SessionCopiesPackResult"
  | "SessionCopy"
  | "SessionCopyStands"
  | "SessionCreateResult"
  | "SessionDisposition"
  | "SessionEarlier"
  | "SessionEvent"
  | "SessionEventKind"
  | "SessionExpectedSelection"
  | "SessionFolderAsk"
  | "SessionHandoff"
  | "SessionHandoffAgent"
  | "SessionIdentity"
  | "SessionLease"
  | "SessionLifecycle"
  | "SessionLifecyclePhase"
  | "SessionLive"
  | "SessionMcpTool"
  | "SessionMessage"
  | "SessionMessageDelivery"
  | "SessionMessageMcpApp"
  | "SessionMessageReceipt"
  | "SessionMessageRetiredReason"
  | "SessionMessageState"
  | "SessionMessageStatus"
  | "SessionMutationResult"
  | "SessionNote"
  | "SessionNoteAuthor"
  | "SessionNoteAuthorKind"
  | "SessionNoticeKind"
  | "SessionObserveCursor"
  | "SessionPart"
  | "SessionPartPosition"
  | "SessionPending"
  | "SessionPendingMode"
  | "SessionPermission"
  | "SessionPermissionAsk"
  | "SessionPermissionDeadline"
  | "SessionPermissionOption"
  | "SessionPermissionOptionEffect"
  | "SessionPermissionOrigin"
  | "SessionPermissionOriginKind"
  | "SessionPersonWords"
  | "SessionPlace"
  | "SessionPlaceList"
  | "SessionPlacesMoveResult"
  | "SessionPlanProgress"
  | "SessionPlanStep"
  | "SessionPublishAsk"
  | "SessionQuestion"
  | "SessionQuestionEntry"
  | "SessionReceipt"
  | "SessionReorderOutcome"
  | "SessionReviewEntry"
  | "SessionRow"
  | "SessionRuntime"
  | "SessionSandbox"
  | "SessionSelectionErrorDetails"
  | "SessionSelectionOutcome"
  | "SessionSetup"
  | "SessionSetupStep"
  | "SessionShare"
  | "SessionSharesCursor"
  | "SessionStartupFailure"
  | "SessionStartupFailureCode"
  | "SessionSummary"
  | "SessionTool"
  | "SessionToolChange"
  | "SessionToolPolicy"
  | "SessionToolPreset"
  | "SessionToolStep"
  | "SessionTurnFacts"
  | "SessionUnreadable"
  | "SessionUsageLimit"
  | "SessionView"
  | "SessionViewCursor"
  | "SessionViewFollowed"
  | "SessionWork"
  | "SessionsGetActiveTurnResult"
  | "SessionsGetCatalogEntryResult"
  | "SessionsGetCatalogHeadResult"
  | "SessionsGetNoteResult"
  | "SessionsGetReceiptResult"
  | "SessionsGetRecordsHeadResult"
  | "SessionsGetWebhookCursorResult"
  | "SessionsListAllResult"
  | "SessionsListCatalogResult"
  | "SessionsListDecisionsResult"
  | "SessionsListFollowed"
  | "SessionsListRecordsResult"
  | "SessionsListResult"
  | "SessionsLive"
  | "SessionsReorderTurnsResult"
  | "SessionsResetSandboxResult"
  | "SessionsResetWebhookCursorResult"
  | "SessionsSetAgentResult"
  | "SessionsSetApprovalModeResult"
  | "SessionsSetModelResult"
  | "SessionsShared"
  | "ShareAccessLevel"
  | "ShareCandidateOrganization"
  | "ShareCandidateOutsideTeam"
  | "ShareCandidatePerson"
  | "ShareCandidateTeam"
  | "ShareChangeResult"
  | "ShareOfferView"
  | "ShareOffersCreateResult"
  | "ShareOffersListResult"
  | "ShareReceivedCursor"
  | "ShareSubjectRef"
  | "ShareView"
  | "SharedResourceRef"
  | "SharesGetCandidatesResult"
  | "SharesListReceivedResult"
  | "SharesListResult"
  | "SharesListSessionsResult"
  | "Simulator"
  | "SimulatorElement"
  | "SimulatorPicture"
  | "SimulatorPower"
  | "SimulatorScreen"
  | "Simulators"
  | "SimulatorsInstall"
  | "SimulatorsMissing"
  | "SimulatorsPart"
  | "StepAgent"
  | "StepAgents"
  | "StepPick"
  | "TabKind"
  | "TeamConnector"
  | "TeamProfileModel"
  | "TerminalId"
  | "TerminalListed"
  | "TerminalOutput"
  | "TerminalProgramStatus"
  | "TerminalResumeRule"
  | "TerminalResumeState"
  | "TerminalSavedProgram"
  | "TerminalSummary"
  | "TerminalViewId"
  | "TerminalsGetTextResult"
  | "TerminalsListResult"
  | "TerminalsOpenResult"
  | "TerminalsSetResumeSettingsParams"
  | "TranscriptAttachment"
  | "TranscriptAttachmentRange"
  | "TranscriptPage"
  | "TranscriptTool"
  | "TranscriptTurn"
  | "TurnFollowed"
  | "TurnOutcome"
  | "TurnState"
  | "UploadedFileAttachment"
  | "UsageGetSummaryResult"
  | "UsageListModelRequestsResult"
  | "UsageRow"
  | "VaultPassphraseChangeState"
  | "VaultPassphraseChangeStatus"
  | "VaultRecoveryCode"
  | "VaultState"
  | "VaultStatus"
  | "VisitorOffer"
  | "VisitorsAttestResult"
  | "VisitorsListOffersResult"
  | "VoiceCall"
  | "VoiceCallToolResult"
  | "VoiceRenewCallResult"
  | "VoiceStatus"
  | "VoiceTransport"
  | "WebhookNativeMutations"
  | "WebhookPendingOutcome"
  | "WebhookRefusal"
  | "WebhookStatus"
  | "WebhooksCreateResult"
  | "WindowAnswerResult"
  | "WindowAsk"
  | "WindowOpenTabResult"
  | "WindowPublishResult"
  | "WindowShowResult"
  | "WorkOwner"
  | "WorkStep"
  | "WorkflowForm"
  | "WorkflowGap"
  | "WorkflowLink"
  | "WorkflowMissing"
  | "WorkflowPlace"
  | "WorkflowRun"
  | "WorkflowRunStanding"
  | "WorkflowRunStep"
  | "WorkflowRunSummary"
  | "WorkflowRunsGetStepResult"
  | "WorkflowRunsListResult"
  | "WorkflowScheduleOff"
  | "WorkflowStarts"
  | "WorkflowStep"
  | "WorkflowStepFailure"
  | "WorkflowStepKind"
  | "WorkflowStepStanding"
  | "WorkflowSummary"
  | "WorkflowWay"
  | "WorkflowsGetResult"
  | "WorkflowsListResult"
  | "WorkflowsRunScriptResult"
  | "WorkflowsSaveResult"
  | "WorkspaceAction"
  | "WorkspaceActionKind"
  | "WorkspaceArrangement"
  | "WorkspaceColumn"
  | "WorkspaceControlResult"
  | "WorkspaceOpenPlace"
  | "WorkspaceOpenWindow"
  | "WorkspacePane"
  | "WorkspacePaneItem"
  | "WorkspacePaneKind"
  | "WorkspacePanel"
  | "WorkspacePluginView"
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
  "connection.authenticate": ["ConnectionReady"],
  "connection.get": ["ConnectionReady"],
  "connection.refresh": ["ConnectionReady"],
  "gateway.getHealth": ["ServerHealthResult"],
  "gateway.getReach": ["GatewayGetReachResult"],
  "issueProviders.closeIssue": ["IssueProvidersCloseIssueResult"],
  "issueProviders.check": ["IssueProvidersCheckResult"],
  "gateway.getActivity": ["GatewayGetActivityResult"],
  "gateway.drain": ["GatewayDrainResult"],
  "gateway.reopen": ["EmptyResult"],
  "credentials.issue": ["IssuedCredentialResult", "CredentialsIssueResult"],
  "credentials.issueForWindow": ["IssuedCredentialResult"],
  "credentials.list": ["CredentialsListResult"],
  "credentials.revoke": ["CredentialsRevokeResult"],
  "groups.list": ["GroupsListResult"],
  "groups.listMembers": ["GroupsListMembersResult"],
  "groups.create": ["GroupChangeResult"],
  "people.rename": ["PeopleRenameResult"],
  "organization.getMembershipSource": ["OrganizationGetMembershipSourceResult"],
  "invites.create": ["InvitesCreateResult"],
  "invites.list": ["InvitesListResult"],
  "invites.revoke": ["PersonChangeResult"],
  "people.remove": ["PersonChangeResult"],
  "people.restore": ["PersonChangeResult"],
  "people.setRole": ["PersonChangeResult"],
  "groups.rename": ["GroupChangeResult"],
  "groups.move": ["GroupChangeResult"],
  "groups.delete": ["GroupChangeResult"],
  "groups.addMember": ["GroupChangeResult"],
  "groups.removeMember": ["GroupChangeResult"],
  "credentials.createLoginCode": ["CredentialsCreateLoginCodeResult"],
  "sessions.create": ["SessionCreateResult"],
  "sessions.get": ["SessionView"],
  "sessions.getRecordsHead": ["SessionsGetRecordsHeadResult"],
  "sessions.listRecords": ["SessionsListRecordsResult"],
  "sessions.list": ["SessionsListResult"],
  "sessions.listAll": ["SessionsListAllResult"],
  "sessions.send": ["SessionReceipt"],
  "sessions.steer": ["SessionReceipt"],
  "turns.remove": ["SessionMutationResult"],
  "turns.stop": ["SessionCommandReceipt"],
  "sessions.getReceipt": ["SessionsGetReceiptResult"],
  "sessions.addNote": ["SessionMessageReceipt"],
  "sessions.getNote": ["SessionsGetNoteResult"],
  "reviews.answer": ["SessionMutationResult"],
  "reviews.read": ["ReviewsReadResult"],
  "questions.read": ["QuestionsReadResult"],
  "questions.answer": ["SessionMutationResult"],
  "reviews.cancel": ["SessionMutationResult"],
  "sessions.close": ["SessionMutationResult"],
  "sessions.archive": ["SessionMutationResult"],
  "sessions.unarchive": ["SessionMutationResult"],
  "sessions.setCompanion": ["SessionMutationResult"],
  "sessions.removeCompanion": ["SessionMutationResult"],
  "sessions.rename": ["SessionMutationResult"],
  "sessions.listDecisions": ["SessionsListDecisionsResult"],
  "decisions.setAutoPick": ["DecisionsSetAutoPickResult"],
  "decisions.explain": ["DecisionsExplainResult"],
  "decisions.listSettled": ["DecisionsListSettledResult"],
  "decisions.getOverview": ["DecisionsGetOverviewResult"],
  "decisions.getHelper": ["DecisionHelperSettingsState"],
  "decisions.setHelper": ["DecisionsSetHelperResult"],
  "decisions.getHelperQueue": ["DecisionsGetHelperQueueResult"],
  "decisions.showAnyway": ["DecisionsShowAnywayResult"],
  "decisions.deleteHelperNote": ["DecisionsDeleteHelperNoteResult"],
  "projects.listRules": ["ProjectsListRulesResult"],
  "projects.changeRule": ["ProjectsChangeRuleResult"],
  "sessions.delete": ["SessionMutationResult"],
  "sessions.reorderTurns": ["SessionsReorderTurnsResult"],
  "artifacts.read": ["ArtifactsReadResult"],
  "artifacts.get": ["ArtifactsGetResult"],
  "artifacts.listVersions": ["ArtifactsListVersionsResult"],
  "artifacts.list": ["ArtifactsListResult"],
  "artifacts.markOpened": ["ArtifactsMarkOpenedResult"],
  "artifacts.addVersion": ["ArtifactsAddVersionResult"],
  "artifacts.create": ["ArtifactsCreateResult"],
  "window.openTab": ["WindowOpenTabResult"],
  "records.list": ["RecordsListResult"],
  "records.follow": ["EmptyResult"],
  "records.get": ["RecordsGetResult"],
  "records.set": ["RecordsSetResult"],
  "records.delete": ["RecordsDeleteResult"],
  "window.show": ["WindowShowResult"],
  "artifacts.listComments": ["ArtifactsListCommentsResult"],
  "artifacts.listReplies": ["ArtifactsListRepliesResult"],
  "artifacts.addComment": ["ArtifactCommentResult"],
  "artifacts.addReply": ["ArtifactCommentResult"],
  "artifacts.resolveComment": ["ArtifactCommentResult"],
  "attachments.beginUpload": ["AttachmentsBeginUploadResult"],
  "attachments.writeUpload": ["AttachmentsWriteUploadResult"],
  "agentAccounts.list": ["AgentAccountsListResult"],
  "agentAccounts.add": ["AgentAccount"],
  "agentAccounts.rename": ["AgentAccount"],
  "agentAccounts.setDefault": ["EmptyResult"],
  "agentAccounts.setKey": ["AgentAccount"],
  "agentAccounts.delete": ["AgentAccount"],
  "agentAccounts.getSignInCommand": ["AgentAccountsGetSignInCommandResult"],
  "awayKeys.list": ["AwayKeys"],
  "awayKeys.set": ["AwayKeys"],
  "awayKeys.delete": ["AwayKeys"],
  "awayKeys.lend": ["EmptyResult"],
  "sessionCopies.get": ["SessionCopy"],
  "sessionCopies.add": ["EmptyResult"],
  "sessionCopies.open": ["EmptyResult"],
  "sessionCopies.close": ["EmptyResult"],
  "sessionCopies.pack": ["SessionCopiesPackResult"],
  "sessionCopies.delete": ["EmptyResult"],
  "folderCalls.take": ["FolderCallsTakeResult"],
  "folderCalls.answer": ["EmptyResult"],
  "sessionPlaces.list": ["SessionPlaceList"],
  "sessionPlaces.move": ["SessionPlacesMoveResult"],
  "handovers.list": ["HandoverList"],
  "handovers.listAsks": ["HandoverAskList"],
  "handovers.start": ["HandoverResult"],
  "handovers.accept": ["HandoverResult"],
  "handovers.decline": ["HandoverResult"],
  "handovers.end": ["HandoverResult"],
  "agents.list": ["AgentsListResult"],
  "agents.listDetails": ["AgentsListDetailsResult"],
  "agents.applyLaunchSources": ["AgentsApplyLaunchSourcesResult"],
  "agents.setLaunchSource": ["AgentsSetLaunchSourceResult"],
  "agents.setNativeHooks": ["AgentsSetNativeHooksResult"],
  "agents.follow": ["EmptyResult"],
  "follows.stop": ["EmptyResult"],
  "agents.listRuntimes": ["AgentsListRuntimesResult"],
  "agents.checkRuntimes": ["AgentsCheckRuntimesResult"],
  "agents.setExecutablePath": ["AgentsSetExecutablePathResult"],
  "agents.setEnabled": ["AgentsSetEnabledResult"],
  "sessions.setApprovalMode": ["SessionsSetApprovalModeResult"],
  "gateway.setAutoContinue": ["GatewaySetAutoContinueResult"],
  "sessions.getCatalogHead": ["SessionsGetCatalogHeadResult"],
  "sessions.listCatalog": ["SessionsListCatalogResult"],
  "sessions.getCatalogEntry": ["SessionsGetCatalogEntryResult"],
  "mcpApps.callTool": ["McpAppsCallToolResult"],
  "mcpApps.getResource": ["McpAppsGetResourceResult"],
  "mcpApps.release": ["SessionMutationResult"],
  "mcpApps.sendMessage": ["McpAppsSendMessageResult"],
  "mcpApps.setModelContext": ["SessionMutationResult"],
  "mcpServers.list": ["McpServersListResult"],
  "mcpServers.save": ["McpServersWriteResult"],
  "mcpServers.delete": ["McpServersWriteResult"],
  "mcpServers.check": ["McpServersCheckResult"],
  "mcpServers.authorize": ["McpServersAuthorizeResult"],
  "mcpServers.revoke": ["McpServersRevokeResult"],
  "plugins.listTrusted": ["PluginsListTrustedResult"],
  "plugins.revokeTrust": ["PluginsRevokeTrustResult"],
  "plugins.createStarter": ["PluginPackageResult"],
  "plugins.review": ["PluginReview"],
  "plugins.install": ["PluginsInstallResult"],
  "plugins.update": ["PluginsUpdateResult"],
  "plugins.list": ["PluginsListResult"],
  "plugins.getPackage": ["PluginPackageResult"],
  "plugins.listCatalog": ["PluginsListCatalogResult"],
  "plugins.getCatalogPackage": ["PluginPackageResult"],
  "plugins.uninstall": ["PluginsUninstallResult"],
  "plugins.setVersionApproved": ["PluginsSetVersionApprovedResult"],
  "plugins.setSourceBlocked": ["PluginsSetSourceBlockedResult"],
  "plugins.setPinned": ["PluginsSetPinnedResult"],
  "plugins.getPermissions": ["PluginsGetPermissionsResult"],
  "plugins.setPermission": ["PluginsSetPermissionResult"],
  "plugins.issueCredential": ["PluginsIssueCredentialResult"],
  "plugins.revokeCredentials": ["PluginsRevokeCredentialsResult"],
  "plugins.stopSessions": ["PluginsStopSessionsResult"],
  "plugins.beginTransfer": ["PluginsBeginTransferResult"],
  "plugins.writeTransfer": ["PluginsWriteTransferResult"],
  "plugins.readTransfer": ["PluginsReadTransferResult"],
  "phones.getEndpoint": ["PhoneDiscovery"],
  "phones.authorize": ["PhoneAuthorizationStatus"],
  "phones.getAuthorization": ["PhoneAuthorizationStatus"],
  "pairings.create": ["PairingsCreateResult"],
  "pairings.list": ["PairingsListResult"],
  "pairings.get": ["PairingOwnerStatus"],
  "pairings.approve": ["PairingsApproveResult"],
  "pairings.deny": ["PairingOwnerStatus"],
  "pairings.cancel": ["PairingOwnerStatus"],
  "pairings.setLinking": ["PairingsSetLinkingResult"],
  "pairings.setTunnel": ["PairingsSetTunnelResult"],
  "pairings.getTunnel": ["PairingsGetTunnelResult"],
  "github.setLiveEvents": ["GithubConnection"],
  "github.getStatus": ["GithubConnection"],
  "github.connect": ["GithubConnection"],
  "machines.getOverview": ["MachinesGetOverviewResult"],
  "github.cancelConnect": ["GithubConnection"],
  "github.disconnect": ["GithubConnection"],
  "github.listRepositories": ["GithubListRepositoriesResult"],
  "github.getFeed": ["GithubGetFeedResult"],
  "github.listIssues": ["GithubListIssuesResult"],
  "github.getDescription": ["GithubGetDescriptionResult"],
  "github.listComments": ["GithubListCommentsResult"],
  "github.addComment": ["GithubAddCommentResult"],
  "github.addReaction": ["GithubAddReactionResult"],
  "github.removeReaction": ["GithubRemoveReactionResult"],
  "peerGateways.add": ["PeerGateway"],
  "peerGateways.list": ["PeerGatewaysListResult"],
  "peerGateways.remove": ["PeerGateway"],
  "peerGateways.setRelay": ["PeerGateway"],
  "peerGateways.setCopied": ["PeerGatewaysSetCopiedResult"],
  "remoteGateways.list": ["RemoteGatewaysListResult"],
  "remoteGateways.add": ["RemoteGateway"],
  "remoteGateways.remove": ["RemoteGateway"],
  "remoteGateways.getCredential": ["RemoteGatewaysGetCredentialResult"],
  "grants.follow": ["EmptyResult"],
  "sessions.followView": ["EmptyResult"],
  "turns.followView": ["EmptyResult"],
  "sessions.followList": ["EmptyResult"],
  "grants.set": ["GrantsSetResult"],
  "grants.revoke": ["SessionMutationResult"],
  "grants.list": ["GrantsListResult"],
  "linkedFolders.add": ["LinkedFolder"],
  "linkedFolders.remove": ["EmptyResult"],
  "linkedFolders.list": ["LinkedFolderList"],
  "folderAsks.answer": ["EmptyResult"],
  "folderGrants.set": ["FolderGrantsSetResult"],
  "folderGrants.revoke": ["FolderGrantsRevokeResult"],
  "folderGrants.list": ["FolderGrantsListResult"],
  "permissionRules.list": ["PermissionRulesListResult"],
  "permissionRules.revoke": ["PermissionRulesRevokeResult"],
  "window.publish": ["WindowPublishResult"],
  "window.answer": ["WindowAnswerResult"],
  "window.get": ["WorkspaceReadResult"],
  "window.arrange": ["WorkspaceControlResult"],
  "window.closePane": ["WorkspaceControlResult"],
  "projects.create": ["ProjectsCreateResult"],
  "owners.set": ["OwnersSetResult"],
  "owners.list": ["OwnersListResult"],
  "owners.listPeople": ["OwnersListPeopleResult"],
  "projects.list": ["ProjectsListResult"],
  "projects.setCoordinator": ["ProjectsSetCoordinatorResult"],
  "projects.setDefaults": ["ProjectsSetDefaultsResult"],
  "projects.setHome": ["ProjectsSetHomeResult"],
  "projects.packFolder": ["ProjectsPackFolderResult"],
  "projects.readFolderPack": ["ProjectsReadFolderPackResult"],
  "projects.getIcon": ["ProjectsGetIconResult"],
  "projects.writeFolderPack": ["ProjectsWriteFolderPackResult"],
  "replyStyles.get": ["ReplyStyles"],
  "replyStyles.set": ["ReplyStyles"],
  "stepAgents.get": ["StepAgents"],
  "stepAgents.set": ["StepAgents"],
  "sessions.follow": ["EmptyResult"],
  "sessions.getEarlier": ["SessionEarlier"],
  "sessions.getIdentity": ["SessionIdentity"],
  "sessions.getTranscript": ["TranscriptPage"],
  "sessions.searchTranscript": ["TranscriptPage"],
  "attachments.read": ["TranscriptAttachmentRange"],
  "sessions.getActiveTurn": ["SessionsGetActiveTurnResult"],
  "sessions.setModel": ["SessionsSetModelResult"],
  "sessions.setAgent": ["SessionsSetAgentResult"],
  "sessions.startFresh": ["SessionMutationResult"],
  "sessions.fork": ["SessionCreateResult"],
  "secrets.list": ["Secrets"],
  "secrets.set": ["Secrets"],
  "secrets.lend": ["Secrets"],
  "secrets.delete": ["Secrets"],
  "vault.getStatus": ["VaultStatus"],
  "vault.create": ["VaultStatus"],
  "vault.unlock": ["VaultStatus"],
  "vault.setPassphrase": ["VaultPassphraseChangeStatus"],
  "vault.createRecoveryCode": ["VaultRecoveryCode"],
  "vault.confirmRecoveryCode": ["VaultStatus"],
  "vault.unlockWithRecoveryCode": ["VaultStatus"],
  "vault.lock": ["VaultStatus"],
  "boat.getStatus": ["BoatStatus"],
  "boat.connect": ["BoatStatus"],
  "boat.signIn": ["BoatStatus"],
  "boat.cancelSignIn": ["BoatStatus"],
  "boat.disconnect": ["BoatStatus"],
  "agent37.getStatus": ["Agent37Status"],
  "agent37.connect": ["Agent37Status"],
  "agent37.disconnect": ["Agent37Status"],
  "boxes.getProvider": ["CloudChoice"],
  "boxes.setProvider": ["CloudChoice"],
  "previews.open": ["PreviewOpenResult"],
  "machineFolders.listPlaces": ["MachineFoldersListPlacesResult"],
  "machineFolders.list": ["MachineFoldersListResult"],
  "machineFolders.search": ["MachineFoldersSearchResult"],
  "machineFolders.create": ["MachineEntry"],
  "awsSetup.listProfiles": ["AwsSetupListProfilesResult"],
  "awsSetup.begin": ["AwsSetupResult"],
  "awsSetup.get": ["AwsSetupGetResult"],
  "awsSetup.plan": ["AwsSetupResult"],
  "awsSetup.goBack": ["AwsSetupResult"],
  "awsSetup.approve": ["AwsSetupResult"],
  "awsSetup.delete": ["AwsSetupResult"],
  "awsSetup.retry": ["AwsSetupResult"],
  "awsSetup.close": ["EmptyResult"],
  "awsSetup.getGateway": ["AwsSetupGetGatewayResult"],
  "awsSetup.getTemplate": ["AwsSetupGetTemplateResult"],
  "awsSignIn.begin": ["AwsSignInResult"],
  "awsSignIn.renew": ["AwsSignInResult"],
  "awsSignIn.get": ["AwsSignInGetResult"],
  "awsSignIn.answer": ["AwsSignInResult"],
  "awsSignIn.cancel": ["AwsSignInResult"],
  "boxes.list": ["BoxesListResult"],
  "boxes.create": ["CloudBoxCreateResult"],
  "boxes.ensure": ["CloudBoxCreateResult"],
  "boxes.wake": ["BoxesWakeResult"],
  "boxes.sleep": ["CloudBoxResult"],
  "boxes.rename": ["CloudBoxResult"],
  "boxes.delete": ["BoxesDeleteResult"],
  "boxes.remove": ["BoxesRemoveResult"],
  "sessions.getWebhookCursor": ["SessionsGetWebhookCursorResult"],
  "sessions.resetWebhookCursor": ["SessionsResetWebhookCursorResult"],
  "sessions.resetSandbox": ["SessionsResetSandboxResult"],
  "voice.getStatus": ["VoiceStatus"],
  "voice.setKey": ["VoiceStatus"],
  "voice.deleteKey": ["VoiceStatus"],
  "voice.startCall": ["VoiceCall"],
  "voice.callTool": ["VoiceCallToolResult"],
  "voice.renewCall": ["VoiceRenewCallResult"],
  "voice.endCall": ["EmptyResult"],
  "terminals.open": ["TerminalsOpenResult"],
  "terminals.list": ["TerminalsListResult"],
  "terminals.attach": ["EmptyResult"],
  "terminals.focus": ["EmptyResult"],
  "terminals.fit": ["EmptyResult"],
  "terminals.detach": ["EmptyResult"],
  "terminals.write": ["EmptyResult"],
  "terminals.getHistory": ["EmptyResult"],
  "terminals.getText": ["TerminalsGetTextResult"],
  "terminals.close": ["EmptyResult"],
  "terminals.rename": ["EmptyResult"],
  "terminals.getResumeSettings": ["TerminalResumeState"],
  "terminals.setResumeSettings": ["TerminalResumeState"],
  "terminals.deleteSaved": ["TerminalResumeState"],
  "issues.create": ["IssuesCreateResult"],
  "issues.list": ["IssuesListResult"],
  "issues.get": ["IssuesGetResult"],
  "issues.openSlot": ["IssuesOpenSlotResult"],
  "issues.callSlot": ["IssuesCallSlotResult"],
  "issues.closeSlot": ["EmptyResult"],
  "issues.getText": ["IssuesGetTextResult"],
  "issues.update": ["IssuesUpdateResult"],
  "issues.setStatus": ["IssuesSetStatusResult"],
  "issues.setLead": ["IssuesSetLeadResult"],
  "issues.setHelper": ["IssuesSetHelperResult"],
  "issues.addComment": ["IssuesAddCommentResult"],
  "issues.setExternalLink": ["IssuesSetExternalLinkResult"],
  "changes.list": ["ChangesListResult"],
  "changes.readFile": ["ChangesReadFileResult"],
  "changes.getGuide": ["ChangesGetGuideResult"],
  "changes.setGuide": ["ChangesSetGuideResult"],
  "issues.getSource": ["IssueSourceResult"],
  "issues.setSource": ["IssueSourceResult"],
  "issues.syncSource": ["IssuesSyncSourceResult"],
  "issues.getGithub": ["IssuesGetGithubResult"],
  "issues.follow": ["EmptyResult"],
  "issues.listChildren": ["IssuesListChildrenResult"],
  "shares.set": ["ShareChangeResult"],
  "shares.revoke": ["ShareChangeResult"],
  "shares.list": ["SharesListResult"],
  "shares.listReceived": ["SharesListReceivedResult"],
  "shares.listSessions": ["SharesListSessionsResult"],
  "shares.getCandidates": ["SharesGetCandidatesResult"],
  "organization.listKeys": ["OrganizationListKeysResult"],
  "organization.attestGateway": ["OrganizationStatementResult"],
  "organization.attestGuest": ["OrganizationStatementResult"],
  "shareOffers.create": ["ShareOffersCreateResult"],
  "shareOffers.revoke": ["EmptyResult"],
  "shareOffers.list": ["ShareOffersListResult"],
  "organization.link": ["OrganizationLinkStatusResult"],
  "organization.proveGateway": ["OrganizationProveGatewayResult"],
  "organization.unlink": ["OrganizationUnlinkResult"],
  "enterprise.get": ["EnterpriseGetResult"],
  "enterprise.leave": ["EnterpriseLeaveResult"],
  "enterprise.getInvite": ["EnterpriseGetInviteResult"],
  "enterprise.join": ["EnterpriseJoinResult"],
  "enterprise.renewLink": ["EnterpriseRevisionResult"],
  "enterprise.listInvites": ["EnterpriseListInvitesResult"],
  "enterprise.listAdmins": ["EnterpriseListAdminsResult"],
  "enterprise.prepareChange": ["EnterprisePrepareChangeResult"],
  "enterprise.createInvite": ["EnterpriseCreateInviteResult"],
  "enterprise.revokeInvite": ["EnterpriseRevisionResult"],
  "enterprise.removeOrganization": ["EnterpriseRevisionResult"],
  "enterprise.setPolicy": ["EnterpriseRevisionResult"],
  "enterprise.setIdentity": ["EnterpriseRevisionResult"],
  "enterprise.setAdmins": ["EnterpriseRevisionResult"],
  "enterprise.renamePerson": ["EnterpriseRevisionResult"],
  "enterprise.suspendPerson": ["EnterpriseRevisionResult"],
  "enterprise.removePerson": ["EnterpriseRevisionResult"],
  "enterprise.restorePerson": ["EnterpriseRevisionResult"],
  "enterprise.listPeople": ["EnterpriseListPeopleResult"],
  "organization.getPolicy": ["OrganizationGetPolicyResult"],
  "organization.setPolicy": ["OrganizationSetPolicyResult"],
  "enterprise.searchPeople": ["EnterpriseSearchPeopleResult"],
  "enterprise.listTeams": ["EnterpriseListTeamsResult"],
  "organization.getLink": ["OrganizationLinkStatusResult"],
  "guests.refresh": ["GuestsRefreshResult"],
  "guests.getKey": ["GuestsGetKeyResult"],
  "guests.dial": ["GuestsDialResult"],
  "guests.hangUp": ["EmptyResult"],
  "visitors.attest": ["VisitorsAttestResult"],
  "visitors.listOffers": ["VisitorsListOffersResult"],
  "budgets.list": ["BudgetsListResult"],
  "budgets.set": ["BudgetChangeResult"],
  "budgets.delete": ["BudgetChangeResult"],
  "usage.listModelRequests": ["UsageListModelRequestsResult"],
  "usage.getSummary": ["UsageGetSummaryResult"],
  "modelKeys.list": ["ModelAccountView"],
  "modelKeys.set": ["ModelAccountChangeResult"],
  "modelKeys.delete": ["ModelAccountChangeResult"],
  "agentProfiles.list": ["AgentProfilesListResult"],
  "agentProfiles.save": ["ProfileChangeResult"],
  "agentProfiles.delete": ["ProfileChangeResult"],
  "agentProfiles.addConnector": ["ProfileChangeResult"],
  "agentProfiles.removeConnector": ["ProfileChangeResult"],
  "connectors.list": ["ConnectorsListResult"],
  "connectors.create": ["ConnectorChangeResult"],
  "connectors.delete": ["ConnectorChangeResult"],
  "sessions.setProfile": ["SessionMutationResult"],
  "connectors.authorize": ["ConnectorsAuthorizeResult"],
  "connectors.revoke": ["ConnectorChangeResult"],
  "githubApp.get": ["GithubAppGetResult"],
  "githubApp.register": ["GithubAppRegisterResult"],
  "cloud.getStatus": ["NessaCloudStatus"],
  "cloud.signIn": ["NessaCloudStatus"],
  "cloud.cancelSignIn": ["NessaCloudStatus"],
  "cloud.disconnect": ["NessaCloudStatus"],
  "webhooks.list": ["NessaCloudHooksListResult"],
  "webhooks.create": ["WebhooksCreateResult"],
  "webhooks.setSigningSecret": ["NessaCloudHooksListResult"],
  "webhooks.revoke": ["NessaCloudHooksListResult"],
  "webhooks.listDeadLetters": ["NessaCloudDeadLettersResult"],
  "webhooks.removeDeadLetter": ["NessaCloudDeadLettersResult"],
  "artifacts.createBlank": ["ArtifactPlacement"],
  "artifacts.rename": ["ArtifactPlacement"],
  "artifacts.move": ["ArtifactPlacement"],
  "artifacts.delete": ["LibraryChangeResult"],
  "artifacts.listSessions": ["ArtifactsListSessionsResult"],
  "artifacts.linkSession": ["LibraryChangeResult"],
  "artifacts.unlinkSession": ["LibraryChangeResult"],
  "artifacts.follow": ["EmptyResult"],
  "folders.list": ["FoldersListResult"],
  "folders.create": ["FolderChangeResult"],
  "folders.rename": ["FolderChangeResult"],
  "folders.move": ["FolderChangeResult"],
  "folders.delete": ["LibraryChangeResult"],
  "docs.join": ["DocsJoinResult"],
  "docs.keep": ["DocsKeepResult"],
  "docs.getPersonKey": ["DocsGetPersonKeyResult"],
  "docs.getPart": ["DocsGetPartResult"],
  "docs.change": ["DocsChangeResult"],
  "docs.setPresence": ["EmptyResult"],
  "docs.saveVersion": ["DocsSaveVersionResult"],
  "docs.leave": ["EmptyResult"],
  "pages.list": ["PagesListResult"],
  "pages.findByArtifact": ["PagesFindByArtifactResult"],
  "pages.get": ["PagesGetResult"],
  "pages.listReleases": ["PagesListReleasesResult"],
  "pages.listSaves": ["PagesListSavesResult"],
  "pages.listVisits": ["PagesListVisitsResult"],
  "pages.publish": ["PageChangeResult"],
  "pages.restoreRelease": ["PageChangeResult"],
  "pages.restoreSave": ["PagesRestoreSaveResult"],
  "pages.setAccess": ["PageChangeResult"],
  "pages.replaceLink": ["PageChangeResult"],
  "pages.setOptions": ["PageChangeResult"],
  "pages.setLive": ["PageChangeResult"],
  "pages.setServerUnlock": ["PageChangeResult"],
  "pages.unpublish": ["PageChangeResult"],
  "pages.delete": ["PagesDeleteResult"],
  "pages.invite": ["PagePersonResult"],
  "pages.setRole": ["PagePersonResult"],
  "pages.removePerson": ["PagesRemovePersonResult"],
  "pages.publishDraft": ["PageChangeResult"],
  "pages.closeDraft": ["PageChangeResult"],
  "pages.listPeople": ["PagesListPeopleResult"],
  "pages.copy": ["PageArtifactResult"],
  "pages.createArtifact": ["PageArtifactResult"],
  "pages.getStanding": ["PagesGetStandingResult"],
  "copies.getStatus": ["CopiesStatus"],
  "copies.set": ["CopiesChangeResult"],
  "copies.setArtifact": ["CopiesChangeResult"],
  "copies.listComputers": ["CopiesListComputersResult"],
  "copies.list": ["CopiesListResult"],
  "copies.find": ["CopiesFindResult"],
  "copies.read": ["CopiesReadResult"],
  "accountKey.getStatus": ["AccountKeyStatus"],
  "accountKey.create": ["AccountKeyChangeResult"],
  "accountKey.requestApproval": ["AccountKeyChangeResult"],
  "accountKey.confirmRequest": ["AccountKeyChangeResult"],
  "accountKey.cancelRequest": ["AccountKeyChangeResult"],
  "accountKey.listApprovals": ["AccountKeyListApprovalsResult"],
  "accountKey.approve": ["AccountKeyChangeResult"],
  "accountKey.deny": ["AccountKeyChangeResult"],
  "accountKey.recover": ["AccountKeyChangeResult"],
  "accountKey.listDevices": ["AccountKeyListDevicesResult"],
  "accountKey.removeDevice": ["AccountKeyChangeResult"],
  "accountKey.signOutDevice": ["AccountKeyChangeResult"],
  "accountKey.replaceCode": ["AccountKeyChangeResult"],
  "accountKey.acceptReplaced": ["AccountKeyChangeResult"],
  "accountKey.setServerAccess": ["AccountKeyChangeResult"],
  "accountKey.listUnlocks": ["AccountKeyListUnlocksResult"],
  "cloud.getUsage": ["CloudUsage"],
  "computeAccounts.list": ["ComputeAccounts"],
  "computeAccounts.connect": ["ComputeAccounts"],
  "computeAccounts.disconnect": ["ComputeAccounts"],
  "computePrices.list": ["ComputePrices"],
  "computeOffers.list": ["ComputeOffers"],
  "computeGroups.list": ["ComputeGroups"],
  "computeGroups.get": ["ComputeGroup"],
  "computeGroups.start": ["ComputeGroup"],
  "computeGroups.stop": ["ComputeStopResult"],
  "computeGroups.listAddresses": ["ComputeAddresses"],
  "computeGroups.runScript": ["ComputeRunResult"],
  "computeJobs.start": ["EmptyResult"],
  "computeJobs.get": ["ComputeJobRead"],
  "computeJobs.stop": ["EmptyResult"],
  "simulators.list": ["Simulators"],
  "simulators.getScreen": ["SimulatorScreen"],
  "simulators.getPicture": ["SimulatorPicture"],
  "simulators.watch": ["LiveFeed"],
  "simulators.start": ["EmptyResult"],
  "simulators.stop": ["EmptyResult"],
  "simulators.tap": ["EmptyResult"],
  "simulators.drag": ["EmptyResult"],
  "simulators.type": ["EmptyResult"],
  "simulators.press": ["EmptyResult"],
  "simulators.install": ["EmptyResult"],
  "simulators.cancelInstall": ["EmptyResult"],
  "workflows.list": ["WorkflowsListResult"],
  "workflows.followList": ["EmptyResult"],
  "workflows.get": ["WorkflowsGetResult"],
  "workflows.save": ["WorkflowsSaveResult"],
  "workflows.delete": ["EmptyResult"],
  "workflows.runScript": ["WorkflowsRunScriptResult"],
  "workflowRuns.list": ["WorkflowRunsListResult"],
  "workflowRuns.followList": ["EmptyResult"],
  "workflowRuns.get": ["WorkflowRun"],
  "workflowRuns.followView": ["EmptyResult"],
  "workflowRuns.getStep": ["WorkflowRunsGetStepResult"],
  "workflowRuns.start": ["WorkflowRunSummary"],
  "workflowRuns.answer": ["EmptyResult"],
  "workflowRuns.stop": ["EmptyResult"],
  "workflowRuns.retry": ["EmptyResult"],
}
/** The schema definition of each change a follow tells. */
export const productMethodChanges = {
  "records.follow": "PluginRecord",
  "agents.follow": "AgentsListResult",
  "grants.follow": "GrantFollowed",
  "sessions.followView": "SessionViewFollowed",
  "turns.followView": "TurnFollowed",
  "sessions.followList": "SessionsListFollowed",
  "sessions.follow": "SessionEvent",
  "issues.follow": "IssuesFollowed",
  "artifacts.follow": "ArtifactsFollowed",
  "workflows.followList": "WorkflowsListResult",
  "workflowRuns.followList": "WorkflowRunsListResult",
  "workflowRuns.followView": "WorkflowRun",
} as const
/** The schema definition each product event carries. */
export const productEventPayloads: Readonly<Record<string, readonly string[] | null>> = {
  "connection.challenged": ["ConnectionChallenge"],
  "connection.ended": ["ConnectionEnded"],
  "follows.changed": ["FollowsChanged"],
  "follows.ended": ["FollowsEnded"],
  "reviews.waitingChanged": ["PermissionReviewWaiting"],
  "pairings.waitingChanged": ["PairingWaiting"],
  "window.asked": ["WindowAsk"],
  "terminals.outputAdded": ["TerminalOutput"],
  "window.agentTabsChanged": ["BrowserAgentChanged"],
  "terminals.listChanged": ["TerminalListed"],
  "projects.ruleChanged": ["RuleChanged"],
  "docs.changed": ["DocChanged"],
  "docs.presenceChanged": ["DocPresence"],
  "docs.followEnded": ["DocEnded"],
}
/** The schema definitions an answer or event leads to, and those the client reads by name (namedByClient in scripts/product-protocol/answer-shapes.mjs), as JSON text, annotations left out; references name a definition. Parsed on first use (protocol/product-shape.ts). */
export const productShapeSources: Readonly<Record<ProductShapeName, string>> = {
  AccountApproval:
    '{"type":["object"],"additionalProperties":false,"properties":{"approvalId":{"$ref":"AccountApprovalId"},"deviceName":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"kind":{"$ref":"AccountDeviceKind"},"number":{"type":["string"],"minLength":6,"maxLength":6,"pattern":"^[0-9]{6}$"},"askedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"expiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["approvalId","deviceName","kind","number","askedAtMs","expiresAtMs"]}',
  AccountApprovalId:
    '{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"}',
  AccountDevice:
    '{"type":["object"],"additionalProperties":false,"properties":{"deviceId":{"$ref":"CloudDeviceId"},"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"kind":{"$ref":"AccountDeviceKind"},"thisDevice":{"type":["boolean"]},"opens":{"type":["boolean"]},"signedIn":{"type":["boolean"]}},"required":["deviceId","name","kind","thisDevice","signedIn"]}',
  AccountDeviceKind: '{"type":["string"],"enum":["computer","phone","browser"]}',
  AccountKeyChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"status":{"$ref":"AccountKeyStatus"}},"required":["requestId","status"]}',
  AccountKeyListApprovalsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"AccountApproval"}},"next":{"$ref":"ListCursor"},"numberPending":{"type":["boolean"]}},"required":["items"]}',
  AccountKeyListDevicesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"AccountDevice"}},"next":{"$ref":"ListCursor"}},"required":["items"]}',
  AccountKeyListUnlocksResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"AccountKeyUnlock"}},"next":{"$ref":"ListCursor"}},"required":["items"]}',
  AccountKeyRequest:
    '{"type":["object"],"additionalProperties":false,"properties":{"approvalId":{"$ref":"AccountApprovalId"},"number":{"type":["string"],"minLength":6,"maxLength":6,"pattern":"^[0-9]{6}$"},"confirmed":{"type":["boolean"]},"expiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["approvalId","confirmed","expiresAtMs"]}',
  AccountKeyState:
    '{"type":["string"],"enum":["none","missing","waiting","ready","changing","replaced"]}',
  AccountKeyStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"AccountKeyState"},"serverAccess":{"type":["boolean"]},"request":{"$ref":"AccountKeyRequest"},"version":{"type":["integer"],"minimum":1,"maximum":4294967295},"newCodeWaiting":{"type":["boolean"]}},"required":["state","serverAccess"]}',
  AccountKeyUnlock:
    '{"type":["object"],"additionalProperties":false,"properties":{"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"what":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"task":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"allowed":{"type":["boolean"]}},"required":["atMs","what","task","allowed"]}',
  Agent37Status:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["locked","disconnected","connected"]},"template":{"type":["string"]}},"required":["state"]}',
  AgentAccount:
    '{"type":["object"],"additionalProperties":false,"properties":{"accountId":{"$ref":"AgentAccountId"},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"label":{"type":["string"],"minLength":1,"maxLength":40,"x-utf8MaxBytes":160},"kind":{"$ref":"AgentAccountKind"},"state":{"$ref":"AgentAccountState"},"signIn":{"$ref":"AgentAccountSignIn"},"loginExpiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"isDefault":{"type":["boolean"]},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"keySet":{"type":["boolean"]}},"required":["accountId","agent","label","kind","state","signIn","isDefault","revision","keySet"]}',
  AgentAccountId:
    '{"type":["string"],"pattern":"^(default|acct_[a-z2-7]{10})$","minLength":7,"maxLength":15,"x-utf8MaxBytes":15}',
  AgentAccountKind: '{"type":["string"],"enum":["default","folder","apiKey"]}',
  AgentAccountSignIn: '{"type":["string"],"enum":["signedIn","signedOut","unknown"]}',
  AgentAccountState: '{"type":["string"],"enum":["active","removing"]}',
  AgentAccountVariable:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"value":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096}},"required":["name","value"]}',
  AgentAccountsGetSignInCommandResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"program":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"args":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"maxItems":16},"environment":{"type":["array"],"items":{"$ref":"AgentAccountVariable"},"maxItems":8}},"required":["program","args","environment"]}',
  AgentAccountsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"AgentAccount"},"maxItems":256}},"required":["items"]}',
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
    '{"type":["object"],"additionalProperties":false,"properties":{"modelId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"displayName":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"maxContextWindowTokens":{"type":["integer"],"minimum":1,"maximum":4294967295},"reasoning":{"type":["boolean"]},"imageInput":{"type":["boolean"]},"approvalModes":{"type":["array"],"items":{"$ref":"ApprovalModeChoice"},"maxItems":3},"effortLevels":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"maxItems":16},"startLevels":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"maxItems":16},"fastMode":{"type":["boolean"]}},"required":["modelId","displayName","maxContextWindowTokens","reasoning","imageInput","approvalModes","effortLevels","startLevels","fastMode"]}',
  AgentOption:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"defaultModel":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"models":{"type":["array"],"items":{"$ref":"AgentModelOption"},"maxItems":256},"launchSource":{"$ref":"AgentStartedSource"}},"required":["agent","defaultModel","models","launchSource"]}',
  AgentProfile:
    '{"type":["object"],"additionalProperties":false,"properties":{"profileId":{"type":["string"],"pattern":"^pf_[a-z2-7]{10}$","minLength":13,"maxLength":13},"ownerId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":80},"agent":{"type":["string"],"enum":["claude","codex"]},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"approvalMode":{"$ref":"ApprovalMode"},"connectorIds":{"type":["array"],"maxItems":32,"uniqueItems":true,"items":{"type":["string"],"pattern":"^cn_[a-z2-7]{10}$","minLength":13,"maxLength":13}},"boundSessions":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["profileId","ownerId","name","agent","model","approvalMode","connectorIds","boundSessions"]}',
  AgentProfilesListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"items":{"type":["array"],"maxItems":256,"items":{"$ref":"AgentProfile"}},"sessionProfileId":{"type":["string"],"pattern":"^pf_[a-z2-7]{10}$","minLength":13,"maxLength":13},"models":{"type":["array"],"maxItems":512,"items":{"$ref":"TeamProfileModel"}}},"required":["revision","items"]}',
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
  AgentsCheckRuntimesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"generations":{"type":["array"],"items":{"$ref":"AgentRuntimeGeneration"},"maxItems":64},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["generations","gatewayEpoch"]}',
  AgentsListDetailsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"AgentDescription"},"maxItems":64},"snapshotId":{"$ref":"CatalogSnapshotId"},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["items","snapshotId","gatewayEpoch"]}',
  AgentsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"AgentOption"},"maxItems":64},"defaultAgent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"nativeHooks":{"$ref":"AgentsNativeHooks"},"launchSources":{"type":["array"],"items":{"$ref":"AgentLaunchSourceChoice"},"maxItems":64},"runtimes":{"type":["array"],"items":{"$ref":"AgentRuntimeStatus"},"maxItems":64},"catalog":{"$ref":"AgentCatalogStatus"},"snapshotId":{"$ref":"CatalogSnapshotId"},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["items","defaultAgent","nativeHooks","launchSources","runtimes","catalog","snapshotId","gatewayEpoch"]}',
  AgentsListRuntimesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"AgentRuntimeStatus"},"maxItems":64},"snapshotId":{"$ref":"CatalogSnapshotId"},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["items","snapshotId","gatewayEpoch"]}',
  AgentsNativeHooks:
    '{"type":["object"],"additionalProperties":false,"properties":{"claude":{"$ref":"NativeHooksChoice"},"codex":{"$ref":"NativeHooksChoice"}},"required":["claude","codex"]}',
  AgentsSetEnabledResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"enabled":{"type":["boolean"]},"snapshotId":{"$ref":"CatalogSnapshotId"},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["agent","enabled","snapshotId","gatewayEpoch"]}',
  AgentsSetExecutablePathResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"status":{"$ref":"AgentRuntimeStatus"},"snapshotId":{"$ref":"CatalogSnapshotId"},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["status","snapshotId","gatewayEpoch"]}',
  AgentsSetLaunchSourceResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"applied":{"type":["boolean"]}},"required":["applied"]}',
  AgentsSetNativeHooksResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"agent":{"$ref":"NativeHooksAgent"},"enabled":{"type":["boolean"]}},"required":["requestId","agent","enabled"]}',
  ApprovalMode: '{"type":["string"],"enum":["ask","auto","full"]}',
  ApprovalModeChange:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"requestedMode":{"$ref":"ApprovalMode"},"status":{"type":["string"],"enum":["changing","recovery_required"]}},"required":["requestId","requestedMode","status"]}',
  ApprovalModeChoice:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"$ref":"ApprovalMode"},"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"description":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512}},"required":["id","name","description"]}',
  ArtifactActor:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ArtifactActorKind"},"person":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"surface":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"personName":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":256},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"plugin":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"required":["kind","person","surface"]}',
  ArtifactActorKind: '{"type":["string"],"enum":["person","agent"]}',
  ArtifactAnchor:
    '{"type":["object"],"additionalProperties":false,"properties":{"quote":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048,"pattern":"^[^\\\\u0000]+$"},"prefix":{"type":["string"],"maxLength":32,"pattern":"^[^\\\\u0000]*$"},"suffix":{"type":["string"],"maxLength":32,"pattern":"^[^\\\\u0000]*$"}},"required":["quote","prefix","suffix"]}',
  ArtifactComment:
    '{"type":["object"],"additionalProperties":false,"properties":{"commentId":{"$ref":"ArtifactCommentId"},"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"anchor":{"$ref":"ArtifactAnchor"},"outdated":{"type":["boolean"]},"author":{"$ref":"ArtifactActor"},"text":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096,"pattern":"^[^\\\\u0000]*[^\\\\s\\\\u0000][^\\\\u0000]*$"},"createdAtMs":{"type":["integer"],"minimum":0},"replies":{"type":["array"],"maxItems":50,"items":{"$ref":"ArtifactCommentReply"}},"replyCount":{"type":["integer"],"minimum":0,"maximum":50},"earlier":{"$ref":"ArtifactCommentCursor"},"resolved":{"type":["boolean"]}},"required":["commentId","artifactId","version","outdated","author","text","createdAtMs","replies","replyCount","resolved"]}',
  ArtifactCommentCursor:
    '{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^[0-9]{1,20}$"}',
  ArtifactCommentId:
    '{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"}',
  ArtifactCommentReply:
    '{"type":["object"],"additionalProperties":false,"properties":{"replyId":{"$ref":"ArtifactCommentId"},"author":{"$ref":"ArtifactActor"},"text":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096,"pattern":"^[^\\\\u0000]*[^\\\\s\\\\u0000][^\\\\u0000]*$"},"createdAtMs":{"type":["integer"],"minimum":0}},"required":["replyId","author","text","createdAtMs"]}',
  ArtifactCommentResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"comment":{"$ref":"ArtifactComment"},"revision":{"type":["integer"],"minimum":1}},"required":["requestId","comment","revision"]}',
  ArtifactCopy:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"state":{"$ref":"ArtifactCopyState"}},"required":["artifactId","state"]}',
  ArtifactCopyState:
    '{"type":["string"],"enum":["off","only_here","waiting","copied","failed","not_copyable"]}',
  ArtifactFolder:
    '{"type":["object"],"additionalProperties":false,"properties":{"folderId":{"$ref":"ArtifactFolderId"},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f/]+$"},"place":{"$ref":"ArtifactPlace"},"projectId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"reach":{"$ref":"ArtifactReach"},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["folderId","name","place","reach","revision"]}',
  ArtifactFolderId:
    '{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"}',
  ArtifactId:
    '{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"}',
  ArtifactKind:
    '{"type":["string"],"enum":["document","page","dashboard","text","word","spreadsheet","slides","pdf","image","video","audio","code","data","archive","other"]}',
  ArtifactLibraryCursor:
    '{"type":["object"],"additionalProperties":false,"properties":{"incarnation":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"seq":{"type":["integer"],"minimum":1},"atMs":{"type":["integer"],"minimum":0}},"required":["incarnation","seq"]}',
  ArtifactLibraryRow:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"artifactId":{"$ref":"ArtifactId"},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"title":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"mediaType":{"type":["string"],"minLength":3,"maxLength":127,"x-utf8MaxBytes":127},"kind":{"$ref":"ArtifactKind"},"size":{"type":["integer"],"minimum":1,"maximum":67108864},"version":{"$ref":"ArtifactVersion"},"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"recordedAtMs":{"type":["integer"],"minimum":0},"publisher":{"$ref":"ArtifactActorKind"},"plugin":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"reach":{"$ref":"ArtifactReach"},"projectId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"place":{"$ref":"ArtifactPlace"},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"sessionTitle":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"openedAtMs":{"type":["integer"],"minimum":0},"recentAtMs":{"type":["integer"],"minimum":0}},"required":["artifactId","name","mediaType","kind","size","version","digest","recordedAtMs","publisher","reach","revision"]}',
  ArtifactPlace:
    '{"type":["object"],"additionalProperties":false,"properties":{"folderId":{"$ref":"ArtifactFolderId"},"projectId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"}},"required":[]}',
  ArtifactPlacement:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"artifactId":{"$ref":"ArtifactId"},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f/]+$"},"place":{"$ref":"ArtifactPlace"},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["requestId","artifactId","name","place","revision"]}',
  ArtifactReach: '{"type":["string"],"enum":["own","group","share"]}',
  ArtifactSession:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"made":{"type":["boolean"]},"linkedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["sessionId","made","linkedAtMs"]}',
  ArtifactSource:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ArtifactSourceKind"},"lease":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"plugin":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"required":["kind"]}',
  ArtifactSourceKind: '{"type":["string"],"enum":["lease","person","plugin"]}',
  ArtifactVersion: '{"type":["integer"],"minimum":1,"maximum":200}',
  ArtifactsAddVersionResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"revision":{"type":["integer"],"minimum":1}},"required":["requestId","artifactId","version","revision"]}',
  ArtifactsCreateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"}},"required":["requestId","sessionId","artifactId","version"]}',
  ArtifactsFollowed:
    '{"type":["object"],"additionalProperties":false,"properties":{"version":{"$ref":"ArtifactVersion"},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["version","revision"]}',
  ArtifactsGetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifact":{"$ref":"SessionArtifact"},"revision":{"type":["integer"],"minimum":1}},"required":["artifact","revision"]}',
  ArtifactsListCommentsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"items":{"type":["array"],"maxItems":32,"items":{"$ref":"ArtifactComment"}},"next":{"$ref":"ArtifactCommentCursor"},"revision":{"type":["integer"],"minimum":1}},"required":["artifactId","items","revision"]}',
  ArtifactsListRepliesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"commentId":{"$ref":"ArtifactCommentId"},"items":{"type":["array"],"maxItems":50,"items":{"$ref":"ArtifactCommentReply"}},"next":{"$ref":"ArtifactCommentCursor"},"revision":{"type":["integer"],"minimum":1}},"required":["artifactId","commentId","items","revision"]}',
  ArtifactsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":200,"items":{"$ref":"ArtifactLibraryRow"}},"next":{"$ref":"ArtifactLibraryCursor"},"whole":{"type":["boolean"]},"kinds":{"type":["array"],"maxItems":15,"uniqueItems":true,"items":{"$ref":"ArtifactKind"}},"plugins":{"type":["array"],"maxItems":64,"uniqueItems":true,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"}}},"required":["items","whole"]}',
  ArtifactsListSessionsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"items":{"type":["array"],"maxItems":50,"items":{"$ref":"ArtifactSession"}},"next":{"$ref":"ListCursor"}},"required":["artifactId","items"]}',
  ArtifactsListVersionsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"items":{"type":["array"],"maxItems":200,"items":{"$ref":"SessionArtifact"}},"more":{"type":["boolean"]},"revision":{"type":["integer"],"minimum":1}},"required":["artifactId","items","more","revision"]}',
  ArtifactsMarkOpenedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"marked":{"type":["boolean"]}},"required":["marked"]}',
  ArtifactsReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0},"data":{"type":["string"],"maxLength":43692}},"required":["offset","data"]}',
  AttachmentsBeginUploadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"state":{"type":["string"],"enum":["stored","upload_required"]},"ticket":{"type":["string","null"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"},"expiresAtMs":{"type":["integer","null"],"minimum":0},"digest":{"type":["string","null"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mediaType":{"type":["string","null"],"minLength":3,"maxLength":127},"size":{"type":["integer","null"],"minimum":1}},"required":["requestId","state","ticket","expiresAtMs","digest","mediaType","size"]}',
  AttachmentsWriteUploadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"received":{"type":["integer"],"minimum":0},"digest":{"type":["string","null"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mediaType":{"type":["string","null"],"minLength":3,"maxLength":127},"size":{"type":["integer","null"],"minimum":1}},"required":["received","digest","mediaType","size"]}',
  AwayKey:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"saved":{"type":["boolean"]}},"required":["agent","saved"]}',
  AwayKeys:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"AwayKey"},"maxItems":16},"complete":{"type":["boolean"],"const":true}},"required":["items","complete"]}',
  AwsChange:
    '{"type":["object"],"additionalProperties":false,"properties":{"action":{"$ref":"AwsChangeAction"},"logicalId":{"type":["string"]},"kind":{"type":["string"]},"replaces":{"type":["boolean"]}},"required":["action","logicalId","kind","replaces"]}',
  AwsChangeAction: '{"type":["string"],"enum":["add","modify","remove"]}',
  AwsDatabaseSize:
    '{"type":["string"],"enum":["db.t4g.micro","db.t4g.small","db.t4g.medium","db.t4g.large"]}',
  AwsGatewaySize:
    '{"type":["string"],"enum":["t3.micro","t3.small","t3.medium","t3.large"]}',
  AwsMade:
    '{"type":["object"],"additionalProperties":false,"properties":{"logicalId":{"type":["string"]},"kind":{"type":["string"]},"state":{"$ref":"AwsMadeState"},"failure":{"type":["string"]},"beganAtMs":{"type":["integer"],"minimum":0},"endedAtMs":{"type":["integer"],"minimum":0},"reason":{"type":["string"]}},"required":["logicalId","kind","state","beganAtMs"]}',
  AwsMadeState:
    '{"type":["string"],"enum":["working","done","failed","stopped","undoing","undone","kept","notRemoved"]}',
  AwsProfile:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":128},"region":{"type":["string"],"minLength":5,"maxLength":32},"kind":{"$ref":"AwsProfileKind"},"account":{"type":["string"],"minLength":12,"maxLength":12},"identity":{"type":["string"],"minLength":1,"maxLength":512}},"required":["name","kind"]}',
  AwsProfileKind:
    '{"type":["string"],"enum":["console","keys","singleSignOn","assumedRole","process","other"]}',
  AwsRegion:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":5,"maxLength":32},"name":{"type":["string"],"minLength":1,"maxLength":64}},"required":["id","name"]}',
  AwsSetupForm:
    '{"type":["object"],"additionalProperties":false,"properties":{"gatewayAddress":{"type":["string"],"minLength":1,"maxLength":253},"adminEmail":{"type":["string"],"minLength":3,"maxLength":254},"sizes":{"$ref":"AwsSetupSizes"}},"required":["gatewayAddress","adminEmail","sizes"]}',
  AwsSetupGetGatewayResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"origin":{"type":["string"],"minLength":1,"maxLength":512},"pointAt":{"type":["string"],"minLength":7,"maxLength":15},"recorded":{"type":["boolean"]}},"required":["recorded"]}',
  AwsSetupGetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"setup":{"$ref":"AwsSetupView"}},"required":[]}',
  AwsSetupGetTemplateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"template":{"type":["string"],"maxLength":51200}},"required":["template"]}',
  AwsSetupListProfilesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"AwsProfile"},"maxItems":64},"truncated":{"type":["boolean"]},"regions":{"type":["array"],"items":{"$ref":"AwsRegion"},"maxItems":64}},"required":["items","truncated","regions"]}',
  AwsSetupOffer: '{"type":["string"],"enum":["create","update"]}',
  AwsSetupResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"setup":{"$ref":"AwsSetupView"}},"required":["setup"]}',
  AwsSetupSizes:
    '{"type":["object"],"additionalProperties":false,"properties":{"gateway":{"$ref":"AwsGatewaySize"},"database":{"$ref":"AwsDatabaseSize"},"twoZones":{"type":["boolean"]}},"required":["gateway","database","twoZones"]}',
  AwsSetupStep:
    '{"type":["string"],"enum":["looking","foreign","offering","planning","shown","executing","following","protecting","verifying","removable","removing","ready","undone","notServing"]}',
  AwsSetupTrouble:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"]},"message":{"type":["string"]}},"required":["code","message"]}',
  AwsSetupView:
    '{"type":["object"],"additionalProperties":false,"properties":{"setup":{"type":["integer"],"minimum":0},"run":{"type":["integer"],"minimum":0},"profile":{"type":["string"]},"region":{"type":["string"]},"release":{"type":["string"]},"step":{"$ref":"AwsSetupStep"},"offer":{"$ref":"AwsSetupOffer"},"form":{"$ref":"AwsSetupForm"},"changes":{"type":["array"],"items":{"$ref":"AwsChange"},"maxItems":256},"made":{"type":["array"],"items":{"$ref":"AwsMade"},"maxItems":256},"undoing":{"type":["boolean"]},"truncated":{"type":["boolean"]},"trouble":{"$ref":"AwsSetupTrouble"}},"required":["setup","run","profile","region","release","step","changes","made","undoing","truncated"]}',
  AwsSignInAccount:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":12,"maxLength":12},"name":{"type":["string"],"minLength":1,"maxLength":128}},"required":["id","name"]}',
  AwsSignInCause:
    '{"type":["string"],"enum":["cancelled","expired","notAllowed","refused","unreachable","unknownAddress","noAccess","notSaved","notRecorded"]}',
  AwsSignInGetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"signIn":{"$ref":"AwsSignInView"}},"required":[]}',
  AwsSignInResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"signIn":{"$ref":"AwsSignInView"}},"required":["signIn"]}',
  AwsSignInStep:
    '{"type":["string"],"enum":["opening","waiting","finishing","account","role","done","failed"]}',
  AwsSignInView:
    '{"type":["object"],"additionalProperties":false,"properties":{"attempt":{"type":["integer"],"minimum":0},"step":{"$ref":"AwsSignInStep"},"url":{"type":["string"],"minLength":1,"maxLength":4096},"accounts":{"type":["array"],"items":{"$ref":"AwsSignInAccount"},"maxItems":256},"truncated":{"type":["boolean"]},"account":{"$ref":"AwsSignInAccount"},"roles":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":64},"maxItems":256},"profile":{"type":["string"],"minLength":1,"maxLength":128},"cause":{"$ref":"AwsSignInCause"}},"required":["attempt","step"]}',
  BoatSignInState:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["waiting","failed"]},"url":{"type":["string"],"maxLength":4096},"cause":{"type":["string"],"maxLength":64}},"required":["state"]}',
  BoatStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["locked","disconnected","connected"]},"environment":{"type":["string"]},"image":{"type":["string"]},"via":{"type":["string"],"enum":["signIn","token"]},"login":{"type":["string"],"maxLength":256},"signInAvailable":{"type":["boolean"]},"signIn":{"$ref":"BoatSignInState"}},"required":["state"]}',
  BoxesDeleteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"boxId":{"type":["string"]},"deleted":{"type":["boolean"]}},"required":["boxId","deleted"]}',
  BoxesListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"complete":{"type":["boolean"],"const":true},"items":{"type":["array"],"items":{"$ref":"CloudBoxSummary"}},"otherMachines":{"type":["array"],"items":{"$ref":"CloudMachine"}},"unread":{"type":["array"],"items":{"$ref":"Cloud"}}},"required":["complete","items","otherMachines","unread"]}',
  BoxesRemoveResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"boxId":{"type":["string"]}},"required":["requestId","boxId"]}',
  BoxesWakeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"boxId":{"type":["string"]},"url":{"type":["string"]}},"required":["boxId","url"]}',
  BrowserAgentChanged:
    '{"type":["object"],"additionalProperties":false,"properties":{"tab":{"type":["string"],"maxLength":24},"active":{"type":["boolean"]},"reset":{"type":["boolean"]},"tabs":{"type":["array"],"items":{"type":["string"],"maxLength":24}}},"required":["tab","active","reset","tabs"]}',
  BudgetChangeResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  BudgetLimitView:
    '{"type":["object"],"additionalProperties":false,"required":["scope","period","limitMicros","spentMicros","reservedMicros","periodEndMs","revision"],"properties":{"scope":{"$ref":"BudgetScopeRef"},"period":{"$ref":"BudgetPeriod"},"limitMicros":{"$ref":"CostMicros"},"spentMicros":{"$ref":"CostMicros"},"reservedMicros":{"$ref":"CostMicros"},"periodEndMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"setBy":{"type":["string"]},"setAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  BudgetPeriod: '{"type":["string"],"enum":["day","month"]}',
  BudgetScopeRef:
    '{"type":["object"],"additionalProperties":false,"required":["kind"],"properties":{"kind":{"type":["string"],"enum":["organization","team","person"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  BudgetsListResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","items"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"items":{"type":["array"],"maxItems":1024,"items":{"$ref":"BudgetLimitView"}}}}',
  CatalogSnapshotId: '{"type":["integer"],"minimum":1,"maximum":9007199254740991}',
  CatalogueDescriptor:
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"$ref":"CatalogueEntryKey"},"revision":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"deleted":{"type":["boolean"]}},"required":["key","revision","deleted"]}',
  CatalogueEntryKey:
    '{"type":["object"],"additionalProperties":false,"properties":{"creation":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"id":{"type":["string"],"minLength":1,"x-utf8MaxBytes":128}},"required":["creation","id"]}',
  CatalogueManifestRequest:
    '{"type":["object"],"additionalProperties":false,"properties":{"pass":{"$ref":"CataloguePass"},"maxEntries":{"type":["integer"],"minimum":1,"maximum":256}},"required":["pass","maxEntries"]}',
  CataloguePass:
    '{"type":["object"],"additionalProperties":false,"properties":{"scope":{"$ref":"RecordScope"},"completed":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"boundary":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"after":{"$ref":"CatalogueEntryKey"},"generation":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"}},"required":["scope","completed","boundary","generation"]}',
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
  ChangesGetGuideResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"root":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"guide":{"$ref":"ChangeGuide"},"version":{"$ref":"ChangesVersion"}},"required":[],"allOf":[{"oneOf":[{"required":["root","guide","version"]},{"not":{"anyOf":[{"required":["guide"]},{"required":["version"]}]}}]}]}',
  ChangesListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["ready","moved","notRepository","elsewhere","folderMissing"]},"version":{"$ref":"ChangesVersion"},"root":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"repository":{"$ref":"ChangesRepository"},"items":{"type":["array"],"items":{"$ref":"ChangedFile"},"maxItems":256},"offset":{"type":["integer"],"minimum":0,"maximum":1999},"next":{"type":["integer"],"minimum":1,"maximum":1999},"totals":{"$ref":"ChangesTotals"},"truncated":{"type":["boolean"]}},"required":["state"],"allOf":[{"if":{"properties":{"state":{"const":"ready"}},"required":["state"]},"then":{"required":["version","root","repository","items","offset","totals","truncated"]},"else":{"not":{"anyOf":[{"required":["version"]},{"required":["root"]},{"required":["repository"]},{"required":["items"]},{"required":["offset"]},{"required":["next"]},{"required":["totals"]},{"required":["truncated"]}]}}}]}',
  ChangesPath:
    '{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024,"pattern":"^(?!\\\\.{1,2}(?:/|$))[^/\\\\u0000]+(?:/(?!\\\\.{1,2}(?:/|$))[^/\\\\u0000]+)*$"}',
  ChangesReadFileResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["ready","binary","tooLarge","changed","missing","moved"]},"size":{"type":["integer"],"minimum":0,"maximum":524288},"offset":{"type":["integer"],"minimum":0,"maximum":524287},"data":{"type":["string"],"maxLength":43692},"limit":{"type":["integer"],"const":524288}},"required":["state"],"allOf":[{"if":{"properties":{"state":{"const":"ready"}},"required":["state"]},"then":{"required":["size","offset","data"]},"else":{"not":{"anyOf":[{"required":["size"]},{"required":["offset"]},{"required":["data"]}]}}},{"if":{"properties":{"state":{"const":"tooLarge"}},"required":["state"]},"then":{"required":["limit"]},"else":{"not":{"anyOf":[{"required":["limit"]}]}}}]}',
  ChangesRepository:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"branch":{"type":["string","null"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"baseRef":{"type":["string","null"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"baseCommit":{"type":["string","null"],"minLength":40,"maxLength":64,"pattern":"^([0-9a-f]{40}|[0-9a-f]{64})$"}},"required":["name","branch","baseRef","baseCommit"]}',
  ChangesSetGuideResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"root":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"version":{"$ref":"ChangesVersion"}},"required":["root","version"]}',
  ChangesTotals:
    '{"type":["object"],"additionalProperties":false,"properties":{"files":{"type":["integer"],"minimum":0},"additions":{"type":["integer"],"minimum":0},"deletions":{"type":["integer"],"minimum":0}},"required":["files","additions","deletions"]}',
  ChangesVersion:
    '{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"}',
  Cloud: '{"type":["string"],"enum":["boat","agent37"]}',
  CloudBoxCreateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"cloudBox":{"$ref":"CloudBoxSummary"},"credential":{"type":["string"]}},"required":["cloudBox","credential"]}',
  CloudBoxRefusedFor:
    '{"type":["string"],"enum":["gone","another_machine","not_as_agreed","lost_its_label"]}',
  CloudBoxResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"cloudBox":{"$ref":"CloudBoxSummary"}},"required":["cloudBox"]}',
  CloudBoxState:
    '{"type":["string"],"enum":["asking","setting_up","running","stopping","sleeping","refused","removing","failed"]}',
  CloudBoxSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"boxId":{"type":["string"]},"name":{"type":["string"]},"cloud":{"$ref":"Cloud"},"machine":{"type":["string"],"minLength":1},"url":{"type":["string"],"minLength":1},"state":{"$ref":"CloudBoxState"},"mayRun":{"type":["boolean"]},"refusedFor":{"$ref":"CloudBoxRefusedFor"},"extraMachines":{"type":["array"],"items":{"type":["string"],"minLength":1}},"lostItsLabel":{"type":["boolean"]},"onAnotherAccount":{"type":["boolean"]},"createdAtMs":{"type":["integer"],"minimum":0},"updatedAtMs":{"type":["integer"],"minimum":0}},"required":["boxId","name","cloud","state","mayRun","extraMachines","lostItsLabel","onAnotherAccount","createdAtMs","updatedAtMs"]}',
  CloudChoice:
    '{"type":["object"],"additionalProperties":false,"properties":{"cloud":{"$ref":"Cloud"}},"required":["cloud"]}',
  CloudDeviceId:
    '{"type":["string"],"minLength":39,"maxLength":39,"pattern":"^device_[0-9a-f]{32}$"}',
  CloudLimitDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"limit":{"$ref":"CloudLimitName"},"allowed":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"used":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"tierHelps":{"type":["boolean"]},"whileNew":{"type":["boolean"]},"resetsAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["limit","allowed","used","tierHelps","whileNew"]}',
  CloudLimitName:
    '{"type":["string"],"enum":["stored_bytes","pages","live_bytes","people_at_once","publishes_per_day","page_opens_per_day","live_seconds_per_month","devices","webhook_addresses"]}',
  CloudMachine:
    '{"type":["object"],"additionalProperties":false,"properties":{"cloud":{"$ref":"Cloud"},"id":{"type":["string"],"minLength":1}},"required":["cloud","id"]}',
  CloudPageId:
    '{"type":["string"],"minLength":37,"maxLength":37,"pattern":"^page_[0-9a-f]{32}$"}',
  CloudReleaseId:
    '{"type":["string"],"minLength":40,"maxLength":40,"pattern":"^release_[0-9a-f]{32}$"}',
  CloudUsage:
    '{"type":["object"],"additionalProperties":false,"properties":{"account":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"username":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"needsUsername":{"type":["boolean"]},"tier":{"$ref":"NessaCloudTier"},"publishing":{"type":["string"],"enum":["allowed","paused"]},"pages":{"$ref":"CloudUsageAmount"},"liveSeconds":{"$ref":"CloudUsageAmount"},"storedBytes":{"$ref":"CloudUsageAmount"},"publishesToday":{"$ref":"CloudUsageAmount"},"liveBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"pageBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"readAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["account","needsUsername","tier","publishing","pages","liveSeconds","storedBytes","publishesToday","liveBytes","pageBytes","readAtMs"]}',
  CloudUsageAmount:
    '{"type":["object"],"additionalProperties":false,"properties":{"used":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"limit":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["used"]}',
  CompactionReportingSupport:
    '{"type":["string"],"enum":["unsupported_not_implemented","supported_with_invocation_correlation"]}',
  CompanionLends: '{"type":["string"],"enum":["everything","reading","nothing"]}',
  ComputeAccount:
    '{"type":["object"],"additionalProperties":false,"properties":{"cloud":{"$ref":"ComputeCloud"},"connected":{"type":["boolean"]},"sweepProblem":{"type":["string"],"maxLength":600},"endsMachinesItself":{"type":["boolean"]}},"required":["cloud","connected","endsMachinesItself"]}',
  ComputeAccounts:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"ComputeAccount"},"maxItems":8},"complete":{"type":["boolean"],"const":true}},"required":["items","complete"]}',
  ComputeAddress:
    '{"type":["object"],"additionalProperties":false,"properties":{"machine":{"type":["integer"],"minimum":0,"maximum":63},"address":{"type":["string"]}},"required":["machine"]}',
  ComputeAddresses:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"ComputeAddress"},"maxItems":64},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  ComputeCloud: '{"type":["string"],"enum":["boat","modal","lambda"]}',
  ComputeGroup:
    '{"type":["object"],"additionalProperties":false,"properties":{"group":{"type":["string"]},"ready":{"type":["boolean"]},"machines":{"type":["array"],"items":{"$ref":"ComputeMachine"}},"complete":{"type":["boolean"]}},"required":["group","ready","machines","complete"]}',
  ComputeGroupSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"group":{"type":["string"]},"machines":{"type":["integer"],"minimum":1},"ready":{"type":["boolean"]},"endsAtSeconds":{"type":["integer"],"minimum":0}},"required":["group","machines","ready","endsAtSeconds"]}',
  ComputeGroups:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"ComputeGroupSummary"}},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  ComputeJobRead:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"ComputeJobState"},"code":{"type":["integer"],"minimum":-2147483648,"maximum":2147483647},"output":{"type":["string"],"maxLength":32768},"outputBytes":{"type":["integer"],"minimum":0}},"required":["state","output","outputBytes"]}',
  ComputeJobState: '{"type":["string"],"enum":["running","ended","stopped","lost"]}',
  ComputeMachine:
    '{"type":["object"],"additionalProperties":false,"properties":{"machine":{"type":["integer"],"minimum":0,"maximum":65535},"id":{"type":["string"]},"shape":{"type":["string"]},"region":{"type":["string"]},"state":{"$ref":"ComputeMachineState"},"endsAtSeconds":{"type":["integer"],"minimum":0}},"required":["machine","id","shape","state","endsAtSeconds"]}',
  ComputeMachineState:
    '{"type":["string"],"enum":["starting","ready","stopping","broken"]}',
  ComputeOffer:
    '{"type":["object"],"additionalProperties":false,"properties":{"shape":{"type":["string"],"minLength":1},"gpu":{"type":["string"]},"gpus":{"type":["integer"],"minimum":0},"centsPerHour":{"type":["integer"],"minimum":0},"regions":{"type":["array"],"items":{"type":["string"]}}},"required":["shape","gpus"]}',
  ComputeOffers:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"ComputeOffer"}},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  ComputePrice:
    '{"type":["object"],"additionalProperties":false,"properties":{"cloud":{"$ref":"ComputeCloud"},"shape":{"type":["string"],"minLength":1},"gpu":{"type":["string"]},"gpus":{"type":["integer"],"minimum":0},"cpus":{"type":["integer"],"minimum":1},"memoryGib":{"type":["integer"],"minimum":1},"microsPerHour":{"type":["integer"],"minimum":1}},"required":["cloud","shape","gpus","microsPerHour"]}',
  ComputePrices:
    '{"type":["object"],"additionalProperties":false,"properties":{"checkedOn":{"type":["string"]},"items":{"type":["array"],"items":{"$ref":"ComputePrice"}},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  ComputeRunResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["integer"],"minimum":-2147483648,"maximum":2147483647},"stdout":{"type":["string"],"maxLength":32768},"stderr":{"type":["string"],"maxLength":16384},"cut":{"type":["boolean"]}},"required":["code","stdout","stderr","cut"]}',
  ComputeStopResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"stopped":{"type":["integer"],"minimum":0}},"required":["stopped"]}',
  ConnectionChallenge:
    '{"type":["object"],"additionalProperties":false,"properties":{"minVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"maxVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"nonce":{"type":["string"],"minLength":1,"maxLength":256},"expiresAtSeconds":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["minVersion","maxVersion","nonce","expiresAtSeconds"]}',
  ConnectionCloseReason:
    '{"type":["string"],"enum":["authentication_failed","credential_revoked","credential_expired","authorization_lost","protocol_incompatible","handshake_timeout","temporary_unavailable","gateway_restarting","gateway_overloaded","server_shutdown","transport_interrupted","guest_away","guest_retry","guest_ended"]}',
  ConnectionEnded:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"$ref":"ConnectionCloseReason"},"retryable":{"type":["boolean"]},"retryAfterMs":{"type":["integer"],"minimum":0,"maximum":60000}},"required":["code","retryable"]}',
  ConnectionReady:
    '{"type":["object"],"additionalProperties":false,"properties":{"version":{"type":["integer"],"const":1},"gatewayId":{"type":["string"],"minLength":1,"maxLength":256},"buildVersion":{"type":["string"],"minLength":1,"maxLength":64},"principalId":{"type":["string"],"minLength":1,"maxLength":256},"organizationId":{"type":["string"],"minLength":1,"maxLength":256},"membershipId":{"type":["string"],"minLength":1,"maxLength":256},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"audienceId":{"type":["string"],"minLength":1,"maxLength":256},"expiresAtSeconds":{"type":["integer","null"],"minimum":0,"maximum":9007199254740991},"complete":{"type":["boolean"],"const":true},"grants":{"type":["array"],"items":{"$ref":"ProductGrant"},"maxItems":65536},"methods":{"type":["array"],"items":{"type":["string"]},"maxItems":1024}},"required":["version","gatewayId","buildVersion","principalId","organizationId","membershipId","credentialId","audienceId","expiresAtSeconds","complete","grants","methods"]}',
  ConnectorChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"connectorId":{"type":["string"],"pattern":"^cn_[a-z2-7]{10}$","minLength":13,"maxLength":13}},"required":["requestId","applied","revision","connectorId"]}',
  ConnectorKind: '{"type":["string"],"enum":["remote_mcp","github_app"]}',
  ConnectorStatus:
    '{"type":["string"],"enum":["ready","needs_consent","consent_pending","not_required","unavailable"]}',
  ConnectorsAuthorizeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"status":{"type":["string"],"enum":["not_required","pending_consent","ready"]},"attemptId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"consentUrl":{"type":["string"],"maxLength":4096},"deadlineMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["status"]}',
  ConnectorsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"items":{"type":["array"],"maxItems":256,"items":{"$ref":"TeamConnector"}}},"required":["revision","items"]}',
  CopiesChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"status":{"$ref":"CopiesStatus"}},"required":["requestId","status"]}',
  CopiesFindParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactIds":{"type":["array"],"minItems":1,"maxItems":100,"uniqueItems":true,"items":{"$ref":"ArtifactId"}}},"required":["artifactIds"]}',
  CopiesFindResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"copies":{"type":["array"],"maxItems":100,"items":{"$ref":"ArtifactCopy"}}},"required":["copies"]}',
  CopiesListComputersResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"CopyComputer"}},"next":{"$ref":"ListCursor"}},"required":["items"]}',
  CopiesListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"CopyRow"}},"unreadable":{"type":["integer"],"minimum":0,"maximum":50},"next":{"$ref":"ListCursor"}},"required":["items","unreadable"]}',
  CopiesReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"data":{"type":["string"],"minLength":0,"maxLength":43692}},"required":["data"]}',
  CopiesState:
    '{"type":["string"],"enum":["off","starting","copying","up_to_date","waiting","full","stopping"]}',
  CopiesStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"CopiesState"},"waiting":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"copied":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"onlyHere":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"failed":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastCopiedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["state","waiting","copied","onlyHere","failed"]}',
  CopyComputer:
    '{"type":["object"],"additionalProperties":false,"properties":{"computerId":{"$ref":"CloudDeviceId"},"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"copies":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastCopiedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["computerId","name","copies"]}',
  CopyRow:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f/]+$"},"mediaType":{"type":["string"],"minLength":3,"maxLength":127,"x-utf8MaxBytes":127},"kind":{"$ref":"ArtifactKind"},"size":{"type":["integer"],"minimum":0,"maximum":67108864},"version":{"$ref":"ArtifactVersion"},"recordedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"copiedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["artifactId","name","mediaType","kind","size","version","recordedAtMs","copiedAtMs"]}',
  CostMicros: '{"type":["integer"],"minimum":0,"maximum":9007199254740991}',
  CredentialsCreateLoginCodeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"],"pattern":"^[0-9a-f]{64}$"},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"expiresAtSeconds":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["code","credentialId","expiresAtSeconds"]}',
  CredentialsIssueResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"credential":{"$ref":"ProductCredentialMetadata"},"secretUnavailable":{"type":["boolean"],"const":true}},"required":["credential","secretUnavailable"]}',
  CredentialsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"ProductCredentialMetadata"},"maxItems":1000},"outdated":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":256},"maxItems":1000},"next":{"type":["string"],"minLength":1,"maxLength":256}},"required":["items"]}',
  CredentialsRevokeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["credentialId","revision"]}',
  DecisionAgentGuess:
    '{"type":["object"],"additionalProperties":false,"properties":{"text":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"count":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["text","count"]}',
  DecisionChangeNote:
    '{"type":["object"],"additionalProperties":false,"properties":{"text":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["text","atMs"]}',
  DecisionDayBucket:
    '{"type":["object"],"additionalProperties":false,"properties":{"dayMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"byYou":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"byHelper":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["dayMs","byYou","byHelper"]}',
  DecisionHelperAnswered:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"question":{"type":["string"],"minLength":1,"maxLength":160,"x-utf8MaxBytes":160},"choice":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"reason":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["sessionId","askId","question","choice","reason","atMs"]}',
  DecisionHelperFlags:
    '{"type":["object"],"additionalProperties":false,"properties":{"screen":{"type":["boolean"]},"sendBack":{"type":["boolean"]},"easyChoices":{"type":["string"],"enum":["you","wait","helper"]},"easyAfterSeconds":{"type":["integer"],"minimum":60,"maximum":86400},"askWhy":{"type":["boolean"]},"ruleQuestions":{"type":["boolean"]},"agent":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"model":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}},"required":["screen","sendBack","easyChoices","easyAfterSeconds","askWhy","ruleQuestions"]}',
  DecisionHelperNote:
    '{"type":["object"],"additionalProperties":false,"properties":{"noteId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"text":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"source":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"projectId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"ruleId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"ruleRev":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["noteId","text","source"]}',
  DecisionHelperReturn:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"question":{"type":["string"],"minLength":1,"maxLength":160,"x-utf8MaxBytes":160},"why":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["sessionId","askId","question","why","atMs"]}',
  DecisionHelperSettingsState:
    '{"type":["object"],"additionalProperties":false,"properties":{"defaults":{"$ref":"DecisionHelperFlags"},"own":{"$ref":"DecisionHelperFlags"},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["defaults","revision"]}',
  DecisionLogRow:
    '{"type":["object"],"additionalProperties":false,"properties":{"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"projectId":{"type":["string"],"minLength":1,"maxLength":128},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"ask":{"$ref":"OwnerAsk"},"outcome":{"$ref":"OwnerDecisionOutcome"},"againstRecommendation":{"type":["boolean"]},"reason":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"explainedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"helperReason":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"changes":{"type":["array"],"maxItems":16,"items":{"$ref":"DecisionChangeNote"}},"askedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"shownAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"decidedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["askId","projectId","ask","againstRecommendation","changes","askedAtMs"]}',
  DecisionOverviewTotals:
    '{"type":["object"],"additionalProperties":false,"properties":{"decided":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"byYou":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"byHelper":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"against":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sentBack":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"guessed":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"predicted":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"rules":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["decided","byYou","byHelper","against","sentBack","guessed","predicted","rules"]}',
  DecisionProjectSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"projectId":{"type":["string"],"minLength":1,"maxLength":128},"name":{"type":["string"],"minLength":1,"maxLength":128},"totals":{"$ref":"DecisionOverviewTotals"},"vision":{"type":["boolean"]}},"required":["projectId","name","totals","vision"]}',
  DecisionRecentActor: '{"type":["string"],"enum":["you","helper","sent-back"]}',
  DecisionRecentRow:
    '{"type":["object"],"additionalProperties":false,"properties":{"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"question":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"answer":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"by":{"$ref":"DecisionRecentActor"},"against":{"type":["boolean"]},"taught":{"type":["string"],"minLength":1,"maxLength":1088,"x-utf8MaxBytes":1088},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"canShowAnyway":{"type":["boolean"]}},"required":["askId","question","answer","by","against","canShowAnyway"]}',
  DecisionRuleQuestion:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"askId":{"type":["string"],"pattern":"^[0-9a-f]{32}$"},"question":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240}},"required":["sessionId","askId","question"]}',
  DecisionsDeleteHelperNoteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"deleted":{"type":["boolean"]}},"required":["deleted"]}',
  DecisionsExplainResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"reason":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"explainedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["askId","reason","explainedAtMs"]}',
  DecisionsGetHelperQueueResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"screening":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"returned":{"type":["array"],"maxItems":64,"items":{"$ref":"DecisionHelperReturn"}},"answered":{"type":["array"],"maxItems":64,"items":{"$ref":"DecisionHelperAnswered"}},"truncated":{"type":["boolean"]}},"required":["screening","returned","answered","truncated"]}',
  DecisionsGetOverviewResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"projectId":{"type":["string"],"minLength":1,"maxLength":128},"days":{"type":["array"],"maxItems":14,"items":{"$ref":"DecisionDayBucket"}},"totals":{"$ref":"DecisionOverviewTotals"},"projects":{"type":["array"],"maxItems":256,"items":{"$ref":"DecisionProjectSummary"}},"recent":{"type":["array"],"maxItems":20,"items":{"$ref":"DecisionRecentRow"}},"proposals":{"type":["array"],"maxItems":64,"items":{"$ref":"ProjectRuleProposal"}},"guesses":{"type":["array"],"maxItems":20,"items":{"$ref":"DecisionAgentGuess"}},"nextQuestion":{"$ref":"DecisionRuleQuestion"},"helper":{"$ref":"DecisionHelperSettingsState"},"notes":{"type":["array"],"maxItems":64,"items":{"$ref":"DecisionHelperNote"}},"truncated":{"type":["boolean"]},"notesTruncated":{"type":["boolean"]}},"required":["days","totals","projects","recent","proposals","guesses","helper","notes","truncated","notesTruncated"]}',
  DecisionsListSettledResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":100,"items":{"$ref":"DecisionLogRow"}},"next":{"type":["string"],"minLength":1,"maxLength":128}},"required":["items"]}',
  DecisionsSetAutoPickResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"applied":{"type":["boolean"]}},"required":["applied"]}',
  DecisionsSetHelperResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"helper":{"$ref":"DecisionHelperSettingsState"}},"required":["helper"]}',
  DecisionsShowAnywayResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"ask":{"$ref":"OwnerAsk"}},"required":["ask"]}',
  DeviceDisk:
    '{"type":["object"],"additionalProperties":false,"required":["mount","totalBytes","usedBytes"],"properties":{"mount":{"type":["string"],"maxLength":128},"totalBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"usedBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  DeviceMachine:
    '{"type":["object"],"additionalProperties":false,"required":["hostname","os","osVersion","arch","cpus","cpuPermille","memoryTotalBytes","memoryUsedBytes","diskTotalBytes","diskUsedBytes"],"properties":{"hostname":{"type":["string"],"maxLength":128},"os":{"type":["string"],"maxLength":128},"osVersion":{"type":["string"],"maxLength":128},"arch":{"type":["string"],"maxLength":128},"cpus":{"type":["integer"],"minimum":0,"maximum":4294967295},"cpuPermille":{"type":["integer"],"minimum":0,"maximum":1000},"memoryTotalBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"memoryUsedBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"diskTotalBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"diskUsedBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"disks":{"type":["array"],"items":{"$ref":"DeviceDisk"},"maxItems":16}}}',
  DirectoryCapability: '{"type":["string"],"enum":["read","write"]}',
  DirectoryGrant:
    '{"type":["object"],"additionalProperties":false,"properties":{"receiverId":{"type":["string"],"minLength":1,"maxLength":256},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"path":{"type":["string"],"minLength":1,"maxLength":4096},"capabilities":{"type":["array"],"maxItems":2,"items":{"$ref":"DirectoryCapability"}}},"required":["receiverId","revision","capabilities"]}',
  DirectoryOrganization:
    '{"type":["object"],"additionalProperties":false,"required":["organization","name"],"properties":{"organization":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":64}}}',
  DirectoryPerson:
    '{"type":["object"],"additionalProperties":false,"required":["person","name","email","standing","organizations"],"properties":{"person":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"name":{"type":["string"],"minLength":1,"maxLength":64},"email":{"type":["string","null"],"minLength":1,"maxLength":254},"standing":{"type":["string"],"enum":["active","suspended"]},"organizations":{"type":["array"],"maxItems":32,"items":{"$ref":"DirectoryOrganization"}}}}',
  DirectoryTeam:
    '{"type":["object"],"additionalProperties":false,"required":["group","name","members"],"properties":{"group":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":80},"members":{"type":["array","null"],"items":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}}}}',
  DocChanged:
    '{"type":["object"],"additionalProperties":false,"properties":{"liveId":{"$ref":"DocLiveId"},"seq":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"data":{"type":["string"],"minLength":0,"maxLength":43692},"more":{"type":["boolean"]},"by":{"$ref":"DocPerson"}},"required":["liveId","seq","data","by"]}',
  DocEndReason: '{"type":["string"],"enum":["access_ended","removed","behind","reload"]}',
  DocEnded:
    '{"type":["object"],"additionalProperties":false,"properties":{"liveId":{"$ref":"DocLiveId"},"reason":{"$ref":"DocEndReason"}},"required":["liveId","reason"]}',
  DocLiveId:
    '{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"}',
  DocPerson:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"DocPersonKind"},"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":256},"person":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["kind","name"]}',
  DocPersonKind: '{"type":["string"],"enum":["person","agent","invited","guest"]}',
  DocPresence:
    '{"type":["object"],"additionalProperties":false,"properties":{"liveId":{"$ref":"DocLiveId"},"writerId":{"type":["integer"],"minimum":0,"maximum":4294967295},"by":{"$ref":"DocPerson"},"here":{"type":["boolean"]},"data":{"type":["string"],"minLength":0,"maxLength":1368}},"required":["liveId","writerId","by","here"]}',
  DocsChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"seq":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":[]}',
  DocsGetPartResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"data":{"type":["string"],"minLength":0,"maxLength":43692}},"required":["data"]}',
  DocsGetPersonKeyResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"type":["string"],"minLength":44,"maxLength":44}},"required":["key"]}',
  DocsJoinResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"liveId":{"$ref":"DocLiveId"},"writerId":{"type":["integer"],"minimum":0,"maximum":4294967295},"canWrite":{"type":["boolean"]},"head":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"parts":{"type":["integer"],"minimum":0,"maximum":512}},"required":["liveId","writerId","canWrite","head","parts"]}',
  DocsKeepResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"canWrite":{"type":["boolean"]},"writers":{"type":["array"],"maxItems":8,"items":{"type":["integer"],"minimum":0,"maximum":4294967295}}},"required":["canWrite","writers"]}',
  DocsSaveVersionResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"version":{"$ref":"ArtifactVersion"}},"required":["version"]}',
  ElicitationForwardingSupport:
    '{"type":["string"],"enum":["unknown","unsupported","supported_with_correlated_round_trip"]}',
  EmptyResult:
    '{"type":["object"],"additionalProperties":false,"properties":{},"required":[]}',
  EnterpriseAdminRow:
    '{"type":["object"],"additionalProperties":false,"required":["person","name","organization"],"properties":{"person":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"name":{"type":["string","null"],"minLength":1,"maxLength":64},"organization":{"anyOf":[{"$ref":"DirectoryOrganization"},{"type":["null"]}]}}}',
  EnterpriseCreateInviteResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","invite","token","fingerprint","expiresAtMs"],"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"invite":{"type":["string"],"minLength":26,"maxLength":26},"token":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"fingerprint":{"type":["string"],"minLength":19,"maxLength":19},"expiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  EnterpriseGetInviteResult:
    '{"type":["object"],"additionalProperties":false,"required":["enterprise","enterpriseName","organizationName","expiresAtMs","authorityOrigin","fingerprint"],"properties":{"enterprise":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"enterpriseName":{"type":["string"],"minLength":1,"maxLength":64},"organizationName":{"type":["string"],"minLength":1,"maxLength":64},"expiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"authorityOrigin":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"fingerprint":{"type":["string"],"minLength":19,"maxLength":19}}}',
  EnterpriseGetResult:
    '{"type":["object"],"additionalProperties":false,"required":["enterpriseId","name","ofOne","role","organizations","complete","view"],"properties":{"enterpriseId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"name":{"type":["string"],"minLength":1,"maxLength":64},"ofOne":{"type":["boolean"]},"role":{"anyOf":[{"$ref":"EnterpriseRole"},{"type":["null"]}]},"organizations":{"type":["array"],"maxItems":1000,"items":{"$ref":"EnterpriseOrganization"}},"complete":{"type":["boolean"]},"view":{"$ref":"EnterpriseViewAge"}}}',
  EnterpriseInviteIssuer:
    '{"type":["object"],"additionalProperties":false,"required":["person","name"],"properties":{"person":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"name":{"type":["string"],"minLength":1,"maxLength":128}}}',
  EnterpriseJoinResult:
    '{"type":["object"],"additionalProperties":false,"required":["state","enterprise","revision"],"properties":{"state":{"type":["string"],"enum":["joined"]},"enterprise":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}}}',
  EnterpriseLeaveResult:
    '{"type":["object"],"additionalProperties":false,"required":["state"],"properties":{"state":{"type":["string"],"enum":["leaving"]}}}',
  EnterpriseListAdminsResult:
    '{"type":["object"],"additionalProperties":false,"required":["items","complete"],"properties":{"items":{"type":["array"],"maxItems":64,"items":{"$ref":"EnterpriseAdminRow"}},"complete":{"type":["boolean"]}}}',
  EnterpriseListInvitesResult:
    '{"type":["object"],"additionalProperties":false,"required":["items","complete"],"properties":{"items":{"type":["array"],"maxItems":256,"items":{"$ref":"EnterpriseOpenInvite"}},"complete":{"type":["boolean"]}}}',
  EnterpriseListPeopleResult:
    '{"type":["object"],"additionalProperties":false,"required":["items","next"],"properties":{"items":{"type":["array"],"maxItems":32,"items":{"$ref":"EnterprisePeoplePerson"}},"next":{"type":["string","null"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}}}',
  EnterpriseListTeamsResult:
    '{"type":["object"],"additionalProperties":false,"required":["items","complete"],"properties":{"items":{"type":["array"],"maxItems":1000,"items":{"$ref":"DirectoryTeam"}},"complete":{"type":["boolean"]}}}',
  EnterpriseOpenInvite:
    '{"type":["object"],"additionalProperties":false,"required":["invite","organizationName","issuedBy","expiresAtMs"],"properties":{"invite":{"type":["string"],"minLength":26,"maxLength":26},"organizationName":{"type":["string"],"minLength":1,"maxLength":64},"issuedBy":{"anyOf":[{"$ref":"EnterpriseInviteIssuer"},{"type":["null"]}]},"expiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  EnterpriseOrganization:
    '{"type":["object"],"additionalProperties":false,"required":["organizationId","name","state","yours"],"properties":{"organizationId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":64},"state":{"type":["string"],"enum":["joined","leaving","left"]},"yours":{"type":["boolean"]}}}',
  EnterprisePeopleOrg:
    '{"type":["object"],"additionalProperties":false,"required":["organization","name"],"properties":{"organization":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":64}}}',
  EnterprisePeoplePerson:
    '{"type":["object"],"additionalProperties":false,"required":["person","name","email","standing","organizations"],"properties":{"person":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"name":{"type":["string"],"minLength":1,"maxLength":64},"email":{"type":["string","null"],"minLength":1,"maxLength":254,"x-utf8MaxBytes":254},"standing":{"type":["string"],"enum":["active","suspended","removed"]},"organizations":{"type":["array"],"items":{"$ref":"EnterprisePeopleOrg"}}}}',
  EnterprisePrepareChangeResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","nonce","issuer","clientId"],"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"nonce":{"type":["string","null"],"minLength":43,"maxLength":43},"issuer":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"clientId":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255}}}',
  EnterpriseRevisionResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision"],"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}}}',
  EnterpriseRole: '{"type":["string"],"enum":["admin","member"]}',
  EnterpriseSearchPeopleResult:
    '{"type":["object"],"additionalProperties":false,"required":["items","next"],"properties":{"items":{"type":["array"],"maxItems":32,"items":{"$ref":"DirectoryPerson"}},"next":{"type":["string","null"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024}}}',
  EnterpriseViewAge:
    '{"type":["object"],"additionalProperties":false,"required":["revision","issuedAtMs","ageMs","maxAgeMs","fresh"],"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"issuedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"ageMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"maxAgeMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"fresh":{"type":["boolean"]}}}',
  FileLines:
    '{"type":["object"],"additionalProperties":false,"properties":{"start":{"type":["integer"],"minimum":1},"end":{"type":["integer"],"minimum":1}},"required":["start","end"]}',
  FileRef:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"$ref":"ChangesPath"},"lines":{"$ref":"FileLines"}},"required":["path"]}',
  FolderCall:
    '{"type":["object"],"additionalProperties":false,"properties":{"callId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"action":{"$ref":"FolderCallAction"},"path":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"why":{"type":["string"],"minLength":1,"maxLength":500,"x-utf8MaxBytes":2000},"after":{"type":["string"],"maxLength":4096,"x-utf8MaxBytes":4096},"offset":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"version":{"type":["string"],"maxLength":256,"x-utf8MaxBytes":256},"content":{"type":["string"],"maxLength":49152,"x-utf8MaxBytes":49152},"oldText":{"type":["string"],"maxLength":49152,"x-utf8MaxBytes":49152},"newText":{"type":["string"],"maxLength":49152,"x-utf8MaxBytes":49152}},"required":["callId","sessionId","action","path"]}',
  FolderCallAction: '{"type":["string"],"enum":["ask","list","read","write","edit"]}',
  FolderCallsTakeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"call":{"anyOf":[{"$ref":"FolderCall"},{"type":["null"]}]},"endedCallIds":{"type":["array"],"maxItems":500,"items":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"atWork":{"type":["boolean"]}},"required":["call","endedCallIds","atWork"]}',
  FolderChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"folder":{"$ref":"FolderPlacement"}},"required":["requestId","folder"]}',
  FolderGrantsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":1000,"items":{"$ref":"DirectoryGrant"}},"next":{"type":["string"],"minLength":1,"maxLength":258}},"required":["items"]}',
  FolderGrantsRevokeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":[]}',
  FolderGrantsSetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["revision"]}',
  FolderPlacement:
    '{"type":["object"],"additionalProperties":false,"properties":{"folderId":{"$ref":"ArtifactFolderId"},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f/]+$"},"place":{"$ref":"ArtifactPlace"},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["folderId","name","place","revision"]}',
  FoldersListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"ArtifactFolder"}},"next":{"$ref":"ListCursor"}},"required":["items"]}',
  FollowId: '{"type":["string"],"minLength":1,"maxLength":64}',
  FollowPlace: '{"type":["string"],"maxLength":1024}',
  FollowRefusal:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"],"minLength":1,"maxLength":64},"details":{}},"required":["code"]}',
  FollowsChanged:
    '{"type":["object"],"additionalProperties":false,"properties":{"followId":{"$ref":"FollowId"},"place":{"$ref":"FollowPlace"},"whole":{"type":["boolean"],"const":true},"more":{"type":["boolean"],"const":true},"change":{}},"required":["followId"]}',
  FollowsEnded:
    '{"type":["object"],"additionalProperties":false,"properties":{"followId":{"$ref":"FollowId"},"again":{"type":["boolean"]},"refusal":{"$ref":"FollowRefusal"}},"required":["followId","again"]}',
  GatewayDrainResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"drained":{"type":["boolean"]},"activity":{"$ref":"GatewayGetActivityResult"}},"required":["drained","activity"]}',
  GatewayEpoch:
    '{"type":["string"],"pattern":"^[0-9a-f]{32}$","minLength":32,"maxLength":32,"x-utf8MaxBytes":32}',
  GatewayGetActivityResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"busy":{"type":["boolean"]},"runningSessions":{"type":["integer"],"minimum":0},"backgroundCommands":{"type":["integer"],"minimum":0},"appCalls":{"type":["integer"],"minimum":0},"openTerminals":{"type":["integer"],"minimum":0}},"required":["busy","runningSessions","backgroundCommands","appCalls","openTerminals"]}',
  GatewayGetReachResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"tunnel":{"type":["string","null"],"maxLength":270},"relay":{"type":["string"],"minLength":3,"maxLength":255,"x-utf8MaxBytes":255}},"required":["tunnel"]}',
  GatewayRuntimeStatus:
    '{"type":["string"],"enum":["ready","starting","unavailable","error"]}',
  GatewaySetAutoContinueResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"enabled":{"type":["boolean"]}},"required":["requestId","enabled"]}',
  GithubAccount:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["integer"],"minimum":0},"login":{"type":["string"],"minLength":1,"maxLength":256}},"required":["id","login"]}',
  GithubAddCommentResult:
    '{"type":["object"],"additionalProperties":false,"required":["comment"],"properties":{"comment":{"$ref":"GithubFeedComment"}}}',
  GithubAddReactionResult:
    '{"type":["object"],"additionalProperties":false,"required":["id","content","created"],"properties":{"id":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"content":{"type":["string"],"minLength":1,"maxLength":32},"created":{"type":["boolean"]}}}',
  GithubAppGetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"registered":{"type":["boolean"]},"githubAppId":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"slug":{"type":["string"],"minLength":1,"maxLength":100},"owner":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"installUrl":{"type":["string"],"maxLength":4096}},"required":["registered"]}',
  GithubAppRegisterResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"status":{"type":["string"],"enum":["pending","registered"]},"startUrl":{"type":["string"],"maxLength":4096},"deadlineMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["status"]}',
  GithubCode:
    '{"type":["object"],"additionalProperties":false,"properties":{"userCode":{"type":["string"],"minLength":1,"maxLength":64},"verificationUri":{"type":["string"],"minLength":1,"maxLength":2048},"expiresInSeconds":{"type":["integer"],"minimum":0}},"required":["userCode","verificationUri","expiresInSeconds"]}',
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
    '{"type":["object"],"additionalProperties":false,"required":["number","repository","title","state","labels","author","comments","createdAtMs","updatedAtMs","url"],"properties":{"number":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"repository":{"type":["string"],"minLength":3,"maxLength":140},"title":{"type":["string"],"minLength":1,"maxLength":512},"state":{"type":["string"],"enum":["open","closed"]},"labels":{"type":["array"],"maxItems":32,"items":{"type":["string"],"minLength":1,"maxLength":100}},"assignee":{"type":["string"],"minLength":1,"maxLength":256},"author":{"type":["string"],"minLength":1,"maxLength":256},"comments":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"linkedPr":{"type":["string"],"minLength":5,"maxLength":160},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"url":{"type":["string"],"minLength":1,"maxLength":2048}}}',
  GithubFeedPull:
    '{"type":["object"],"additionalProperties":false,"required":["number","repository","title","state","review","reviewers","checks","checkRuns","author","branch","base","additions","deletions","hasConflicts","comments","labels","createdAtMs","updatedAtMs","url"],"properties":{"number":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"repository":{"type":["string"],"minLength":3,"maxLength":140},"title":{"type":["string"],"minLength":1,"maxLength":512},"state":{"type":["string"],"enum":["open","draft","merged","closed"]},"review":{"type":["string"],"enum":["required","changes","approved"]},"reviewers":{"type":["array"],"maxItems":32,"items":{"type":["string"],"minLength":1,"maxLength":256}},"checks":{"type":["string"],"enum":["pass","fail","pending"]},"checkRuns":{"type":["array"],"maxItems":64,"items":{"$ref":"GithubFeedCheckRun"}},"author":{"type":["string"],"minLength":1,"maxLength":256},"branch":{"type":["string"],"minLength":1,"maxLength":256},"base":{"type":["string"],"minLength":1,"maxLength":256},"additions":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"deletions":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"linkedIssue":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"hasConflicts":{"type":["boolean"]},"comments":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"labels":{"type":["array"],"maxItems":32,"items":{"type":["string"],"minLength":1,"maxLength":100}},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"url":{"type":["string"],"minLength":1,"maxLength":2048}}}',
  GithubGetDescriptionResult:
    '{"type":["object"],"additionalProperties":false,"required":["body","truncated"],"properties":{"body":{"type":["string"],"maxLength":65536},"truncated":{"type":["boolean"]}}}',
  GithubGetFeedResult:
    '{"type":["object"],"additionalProperties":false,"required":["viewerLogin","repositories","issues","pullRequests","moreIssuesIn","morePullRequestsIn","truncated","fetchedAtMs"],"properties":{"viewerLogin":{"type":["string"],"minLength":1,"maxLength":256},"repositories":{"type":["array"],"maxItems":64,"items":{"type":["string"],"minLength":3,"maxLength":140}},"issues":{"type":["array"],"maxItems":300,"items":{"$ref":"GithubFeedIssue"}},"pullRequests":{"type":["array"],"maxItems":300,"items":{"$ref":"GithubFeedPull"}},"moreIssuesIn":{"type":["array"],"maxItems":64,"items":{"type":["string"],"minLength":3,"maxLength":140}},"morePullRequestsIn":{"type":["array"],"maxItems":64,"items":{"type":["string"],"minLength":3,"maxLength":140}},"truncated":{"type":["boolean"]},"fetchedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  GithubListCommentsResult:
    '{"type":["object"],"additionalProperties":false,"required":["items","truncated"],"properties":{"items":{"type":["array"],"maxItems":100,"items":{"$ref":"GithubFeedComment"}},"truncated":{"type":["boolean"]}}}',
  GithubListIssuesResult:
    '{"type":["object"],"additionalProperties":false,"required":["items"],"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"GithubFeedIssue"}},"next":{"type":["integer"],"minimum":1,"maximum":100000}}}',
  GithubListRepositoriesResult:
    '{"type":["object"],"additionalProperties":false,"required":["items","complete","installUrl"],"properties":{"items":{"type":["array"],"maxItems":1000,"items":{"$ref":"GithubRepository"}},"complete":{"type":["boolean"]},"installUrl":{"type":["string"],"minLength":1,"maxLength":2048}}}',
  GithubLiveEvents:
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"repositories":{"type":["integer"],"minimum":0,"maximum":16},"gaps":{"type":["integer"],"minimum":0,"maximum":16}},"required":["enabled","repositories","gaps"]}',
  GithubRemoveReactionResult:
    '{"type":["object"],"additionalProperties":false,"required":["removed"],"properties":{"removed":{"type":["boolean"]}}}',
  GithubRepository:
    '{"type":["object"],"additionalProperties":false,"required":["id","fullName","private","archived"],"properties":{"id":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"fullName":{"type":["string"],"minLength":3,"maxLength":140,"pattern":"^[A-Za-z0-9][A-Za-z0-9-]{0,38}/[A-Za-z0-9._-]{1,100}$"},"private":{"type":["boolean"]},"archived":{"type":["boolean"]}}}',
  GrantFollowed:
    '{"type":["object"],"additionalProperties":false,"required":["sessionId"],"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"grant":{"$ref":"GrantHeld"}}}',
  GrantHeld:
    '{"type":["object"],"additionalProperties":false,"required":["capabilities","revision"],"properties":{"capabilities":{"type":["string"],"enum":["read","read+comment","read+comment+drive"]},"revision":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20}}}',
  GrantsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"SessionShare"},"maxItems":8},"changeRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"next":{"$ref":"SessionSharesCursor"}},"required":["items","changeRevision"]}',
  GrantsSetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["requestId","applied","revision"]}',
  GroupChangeResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","groupId"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  GroupMemberView:
    '{"type":["object"],"additionalProperties":false,"required":["membershipId","principalId","role"],"properties":{"membershipId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"principalId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"role":{"$ref":"MembershipRole"},"displayName":{"$ref":"PersonName"}}}',
  GroupView:
    '{"type":["object"],"additionalProperties":false,"required":["groupId","parentId","name","memberCount"],"properties":{"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"parentId":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":80},"memberCount":{"type":["integer"],"minimum":0,"maximum":32}}}',
  GroupsListMembersResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","groupId","items"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"items":{"type":["array"],"maxItems":32,"items":{"$ref":"GroupMemberView"}}}}',
  GroupsListResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","items"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"items":{"type":["array"],"maxItems":64,"items":{"$ref":"GroupView"}}}}',
  GuestsDialResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"type":["string"],"pattern":"^/guest/[0-9a-f]{64}/connection$"}},"required":["path"]}',
  GuestsGetKeyResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"guestKey":{"type":["string"],"pattern":"^[0-9a-f]{64}$"}},"required":["guestKey"]}',
  GuestsRefreshResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"untilMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["untilMs"]}',
  GuidePart:
    '{"type":["object"],"additionalProperties":false,"properties":{"title":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":480},"body":{"type":["string"],"minLength":1,"maxLength":4000,"x-utf8MaxBytes":16000},"files":{"type":["array"],"items":{"$ref":"FileRef"},"maxItems":2000,"minItems":1}},"required":["title","body","files"]}',
  Handover:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"side":{"$ref":"HandoverSide"},"stage":{"$ref":"HandoverStage"},"username":{"type":["string"],"minLength":1,"maxLength":64},"trouble":{"type":["string","null"],"minLength":1,"maxLength":2000},"told":{"type":["string","null"],"minLength":1,"maxLength":2000}},"required":["sessionId","side","stage","username","trouble","told"]}',
  HandoverAsk:
    '{"type":["object"],"additionalProperties":false,"properties":{"invitationId":{"type":["string"],"minLength":43,"maxLength":43,"pattern":"^invitation_[0-9a-f]{32}$"},"username":{"type":["string"],"minLength":1,"maxLength":64},"title":{"type":["string","null"],"minLength":1,"maxLength":512},"bytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"askedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["invitationId","username","title","bytes","askedAtMs"]}',
  HandoverAskList:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"HandoverAsk"},"maxItems":100},"complete":{"type":["boolean"]},"trouble":{"type":["string","null"],"minLength":1,"maxLength":2000}},"required":["items","complete","trouble"]}',
  HandoverList:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"Handover"},"maxItems":500},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  HandoverResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"handover":{"anyOf":[{"$ref":"Handover"},{"type":["null"]}]},"stays":{"type":["string","null"],"minLength":1,"maxLength":2000}},"required":["handover","stays"]}',
  HandoverSide: '{"type":["string"],"enum":["given","received"]}',
  HandoverStage:
    '{"type":["string"],"enum":["asked","theirs","returning","arriving","here","over"]}',
  ImageAttachment:
    '{"type":["object"],"additionalProperties":false,"properties":{"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mediaType":{"type":["string"],"enum":["image/png","image/jpeg","image/gif","image/webp"]},"size":{"type":["integer"],"minimum":1,"maximum":5242880}},"required":["digest","mediaType","size"]}',
  IncomingElicitationSupport:
    '{"type":["string"],"enum":["unknown","unsupported","supported_with_correlated_round_trip"]}',
  InstalledPlugin:
    '{"type":["object"],"additionalProperties":false,"properties":{"pluginId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"packageVersion":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"digest":{"$ref":"PluginDigest"},"source":{"$ref":"PluginSource"},"views":{"type":["array"],"items":{"$ref":"PluginView"},"maxItems":4},"commands":{"type":["array"],"items":{"$ref":"PluginCommand"},"maxItems":8},"sessions":{"type":["integer"],"minimum":0},"running":{"type":["integer"],"minimum":0},"keepsSessions":{"type":["boolean"]},"mountedSidebar":{"type":["boolean"]},"setup":{"$ref":"PluginSetupView"}},"required":["pluginId","packageVersion","digest","views","commands"]}',
  InvitesCreateParams:
    '{"type":["object"],"additionalProperties":false,"required":["email","role"],"properties":{"email":{"type":["string"],"minLength":3,"maxLength":254,"x-utf8MaxBytes":254},"role":{"$ref":"MembershipRole"},"displayName":{"$ref":"PersonName"}}}',
  InvitesCreateResult:
    '{"type":["object"],"additionalProperties":false,"required":["inviteId"],"properties":{"inviteId":{"type":["string"],"minLength":5,"maxLength":132,"pattern":"^(inv_[0-9]+|sub_[A-Za-z0-9_.:-]+)$"}}}',
  InvitesListResult:
    '{"type":["object"],"additionalProperties":false,"required":["items"],"properties":{"items":{"type":["array"],"maxItems":32,"items":{"$ref":"PersonInvite"}},"next":{"type":["string"],"minLength":5,"maxLength":132,"pattern":"^(inv_[0-9]+|sub_[A-Za-z0-9_.:-]+)$"}}}',
  Issue:
    '{"type":["object"],"additionalProperties":false,"required":["issueId","number","projectId","title","description","status","priority","labels","external","createdBy","createdAtMs","updatedAtMs","revision","helpers","changeSeq","childCount","doneChildren","entryCount","lastEntryAtMs"],"properties":{"issueId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"number":{"type":["integer"],"minimum":1,"maximum":4294967295},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"description":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"descriptionCut":{"type":["boolean"],"enum":[true]},"descriptionSourceBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"status":{"$ref":"IssueStatus"},"priority":{"$ref":"IssuePriority"},"labels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"parentId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"external":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueExternal"}},"mirrorOf":{"$ref":"IssueExternal"},"createdBy":{"$ref":"IssueActor"},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"changeSeq":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lead":{"$ref":"IssueAssignment"},"helpers":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueAssignment"}},"childCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"doneChildren":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"entryCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastEntryAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueActor:
    '{"type":["object"],"additionalProperties":false,"required":["kind","id"],"properties":{"kind":{"type":["string"],"enum":["person","plugin","session","tracker"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"person":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"allOf":[{"if":{"properties":{"kind":{"const":"plugin"}},"required":["kind"]},"then":{"required":["person"]},"else":{"not":{"required":["person"]}}}]}',
  IssueAssignment:
    '{"type":["object"],"additionalProperties":false,"required":["sessionId","startedAtMs"],"properties":{"sessionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"startedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueCard:
    '{"type":["object"],"additionalProperties":false,"required":["issueId","number","projectId","title","status","priority","labels","external","createdBy","createdAtMs","updatedAtMs","revision","helpers","changeSeq","childCount","doneChildren","descriptionBytes","helperCount","entryCount","lastEntryAtMs"],"properties":{"issueId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"number":{"type":["integer"],"minimum":1,"maximum":4294967295},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"descriptionBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"status":{"$ref":"IssueStatus"},"priority":{"$ref":"IssuePriority"},"labels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"parentId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"external":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueExternal"}},"mirrorOf":{"$ref":"IssueExternal"},"createdBy":{"$ref":"IssueActor"},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"changeSeq":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lead":{"$ref":"IssueAssignment"},"helpers":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueAssignment"}},"childCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"doneChildren":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"helperCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"entryCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastEntryAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueChildrenCursor:
    '{"type":["object"],"additionalProperties":false,"required":["number"],"properties":{"number":{"type":["integer"],"minimum":1,"maximum":4294967295}}}',
  IssueCounts:
    '{"type":["object"],"additionalProperties":false,"required":["projects"],"properties":{"projects":{"type":["array"],"maxItems":1024,"items":{"$ref":"IssueProjectCount"}}}}',
  IssueCursor:
    '{"type":["object"],"additionalProperties":false,"required":["incarnation","changeSeq"],"properties":{"incarnation":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]{1,64}$"},"changeSeq":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueDecision:
    '{"type":["object"],"additionalProperties":false,"required":["sessionId","decisionId"],"properties":{"sessionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"decisionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  IssueEntry:
    '{"type":["object"],"additionalProperties":false,"required":["entryId","atMs","author","kind"],"properties":{"entryId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^ent_[0-9a-f]{32}$"},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"author":{"$ref":"IssueActor"},"kind":{"type":["string"],"enum":["comment","event"]},"body":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"bodyBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"bodyCut":{"type":["boolean"],"enum":[true]},"intent":{"$ref":"IssueIntent"},"decision":{"$ref":"IssueDecision"},"event":{"$ref":"IssueEvent"}}}',
  IssueEvent:
    '{"type":["object"],"additionalProperties":false,"required":["change"],"properties":{"change":{"type":["string"],"enum":["opened","statusChanged","priorityChanged","titleChanged","descriptionChanged","labelsChanged","parentChanged","handedTo","leadRemoved","helperAdded","helperRemoved","linked","unlinked","subIssueOpened"]},"from":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"to":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"fromBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"toBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"fromCut":{"type":["boolean"],"enum":[true]},"toCut":{"type":["boolean"],"enum":[true]},"fromLabels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"toLabels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"sessionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"source":{"type":["string"],"enum":["github","provider"]},"reference":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"childId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"childNumber":{"type":["integer"],"minimum":1,"maximum":4294967295},"opened":{"$ref":"IssueOpenedValues"}}}',
  IssueExternal:
    '{"type":["object"],"additionalProperties":false,"required":["source","reference"],"properties":{"source":{"type":["string"],"enum":["github","provider"]},"reference":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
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
  IssueIntent:
    '{"type":["string"],"enum":["note","plan","update","question","review","done"]}',
  IssueOpenedValues:
    '{"type":["object"],"additionalProperties":false,"required":["title","description","descriptionBytes","status","priority","labels","external"],"properties":{"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"description":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"descriptionBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"descriptionCut":{"type":["boolean"],"enum":[true]},"status":{"$ref":"IssueStatus"},"priority":{"$ref":"IssuePriority"},"labels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"parentId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"external":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueExternal"}},"leadSessionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  IssuePriority: '{"type":["string"],"enum":["none","urgent","high","medium","low"]}',
  IssueProjectCount:
    '{"type":["object"],"additionalProperties":false,"required":["projectId","open"],"properties":{"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"open":{"type":["integer"],"minimum":0,"maximum":4294967295}}}',
  IssueProvidersCheckResult:
    '{"type":["object"],"additionalProperties":false,"required":["readable"],"properties":{"readable":{"type":["boolean"]}}}',
  IssueProvidersCloseIssueResult:
    '{"type":["object"],"additionalProperties":false,"required":["outcome"],"properties":{"outcome":{"$ref":"ProviderCloseOutcome"}}}',
  IssueSlotPage:
    '{"type":["object"],"additionalProperties":false,"required":["uri","html","inputJson"],"properties":{"uri":{"type":["string"],"minLength":7,"maxLength":2048,"x-utf8MaxBytes":2048,"pattern":"^ui://[^\\\\s]+$"},"html":{"type":["string"],"minLength":1,"maxLength":1048576,"x-utf8MaxBytes":1048576},"inputJson":{"type":["string"],"minLength":2,"maxLength":1048576,"x-utf8MaxBytes":1048576},"prefersBorder":{"type":["boolean"]}}}',
  IssueSourceResult:
    '{"type":["object"],"additionalProperties":false,"required":["projectId","source","sync"],"properties":{"availableProvider":{"type":["string"],"minLength":1,"maxLength":2048},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"source":{"$ref":"IssueSourceView"},"sync":{"$ref":"IssueSyncStatus"}}}',
  IssueSourceState:
    '{"type":["object"],"additionalProperties":false,"required":["projectId","source","sync"],"properties":{"availableProvider":{"type":["string"],"minLength":1,"maxLength":2048},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"source":{"$ref":"IssueSourceView"},"sync":{"$ref":"IssueSyncStatus"},"boardRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueSourceView:
    '{"type":["object"],"additionalProperties":false,"required":["kind","state"],"properties":{"kind":{"type":["string"],"enum":["nessa","github","provider"]},"repository":{"type":["string"],"minLength":3,"maxLength":140,"pattern":"^[A-Za-z0-9][A-Za-z0-9-]{0,38}/[A-Za-z0-9._-]{1,100}$"},"repositoryId":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"state":{"type":["string"],"enum":["pending","armed"]}}}',
  IssueStatus:
    '{"type":["string"],"enum":["backlog","todo","working","review","done","canceled"]}',
  IssueSyncStatus:
    '{"type":["object"],"additionalProperties":false,"required":["state","sourceRevision"],"properties":{"state":{"type":["string"],"enum":["off","idle","syncing"]},"sourceRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastSyncedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastOutcome":{"type":["string"],"enum":["complete","paging","not_connected","unauthorized","not_found","unreachable","rate_limited","too_many_changes"]},"lastAttemptAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssuedCredentialResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"credential":{"$ref":"ProductCredentialMetadata"},"secret":{"type":["string"],"minLength":1,"maxLength":16384}},"required":["credential","secret"]}',
  IssuesAddCommentResult:
    '{"type":["object"],"additionalProperties":false,"required":["entryId","issueId","atMs"],"properties":{"entryId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^ent_[0-9a-f]{32}$"},"issueId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssuesCallSlotResult:
    '{"type":["object"],"additionalProperties":false,"required":["outcome"],"properties":{"outcome":{"type":["string"],"enum":["applied","pending","unknown"]},"comment":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512}}}',
  IssuesCreateResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  IssuesFollowed:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"issue":{"$ref":"IssueCard"},"source":{"$ref":"IssueSourceState"},"sourceUnreadable":{"type":["boolean"],"const":true},"counts":{"$ref":"IssueCounts"},"github":{"$ref":"IssueGithubReads"}}}',
  IssuesGetGithubResult:
    '{"type":["object"],"additionalProperties":false,"required":["issueId","readAtMs","fresh","pullRequests","issues","truncated"],"properties":{"issueId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"readAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"fresh":{"type":["boolean"]},"retryAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"pullRequests":{"type":["array"],"maxItems":10,"items":{"$ref":"IssueGithubPull"}},"issues":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueGithubIssue"}},"truncated":{"type":["boolean"]}}}',
  IssuesGetResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue","entries","moreEntries"],"properties":{"issue":{"$ref":"Issue"},"entries":{"type":["array"],"maxItems":100,"items":{"$ref":"IssueEntry"}},"moreEntries":{"type":["boolean"]}}}',
  IssuesGetTextResult:
    '{"type":["object"],"additionalProperties":false,"required":["text","bytes"],"properties":{"text":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"bytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssuesListChildrenResult:
    '{"type":["object"],"additionalProperties":false,"required":["items","complete"],"properties":{"items":{"type":["array"],"maxItems":256,"items":{"$ref":"IssueCard"}},"complete":{"type":["boolean"]},"next":{"$ref":"IssueChildrenCursor"}}}',
  IssuesListResult:
    '{"type":["object"],"additionalProperties":false,"required":["items","head","more"],"properties":{"providerBoard":{"$ref":"ProviderBoard"},"items":{"type":["array"],"maxItems":256,"items":{"$ref":"IssueCard"}},"next":{"$ref":"IssueCursor"},"head":{"$ref":"IssueCursor"},"more":{"type":["boolean"]},"restarted":{"type":["boolean"],"enum":[true]}}}',
  IssuesOpenSlotResult:
    '{"type":["object"],"additionalProperties":false,"required":["issueRevision","sourceRevision"],"properties":{"issueRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sourceRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"pageId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"page":{"$ref":"IssueSlotPage"},"transfer":{"$ref":"PluginTransfer"}}}',
  IssuesSetExternalLinkResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  IssuesSetHelperResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  IssuesSetLeadResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  IssuesSetStatusResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  IssuesSyncSourceResult:
    '{"type":["object"],"additionalProperties":false,"required":["status"],"properties":{"status":{"$ref":"IssueSyncStatus"}}}',
  IssuesUpdateResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  LibraryChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]}},"required":["requestId","applied"]}',
  LinkedFile:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096,"pattern":"^(?:/(?!\\\\.{1,2}(?:/|$))[^/\\\\u0000-\\\\u001f\\\\u007f\\\\u0080-\\\\u009f]+)+$"}},"required":["path"]}',
  LinkedFolder:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096}},"required":["path"]}',
  LinkedFolderList:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":49152,"items":{"$ref":"LinkedFolder"}}},"required":["items"]}',
  ListCursor:
    '{"type":["string"],"minLength":1,"maxLength":512,"pattern":"^[A-Za-z0-9_-]+$"}',
  LiveFeed:
    '{"type":["object"],"additionalProperties":false,"properties":{"ticket":{"type":["string"],"minLength":1,"maxLength":64}},"required":["ticket"]}',
  MachineEntry:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":1020},"path":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"kind":{"$ref":"MachineEntryKind"},"repository":{"type":["boolean"]},"changedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["name","path","kind","repository"]}',
  MachineEntryKind: '{"type":["string"],"enum":["folder","file"]}',
  MachineFoldersListPlacesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":4,"items":{"$ref":"MachinePlace"}}},"required":["items"]}',
  MachineFoldersListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"items":{"type":["array"],"maxItems":500,"items":{"$ref":"MachineEntry"}},"next":{"type":["string"],"minLength":1,"maxLength":2048}},"required":["path","items"]}',
  MachineFoldersSearchResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":60,"items":{"$ref":"MachineEntry"}},"truncated":{"type":["boolean"]}},"required":["items","truncated"]}',
  MachinePlace:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"MachinePlaceKind"},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":1020},"path":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096}},"required":["kind","name","path"]}',
  MachinePlaceKind:
    '{"type":["string"],"enum":["home","desktop","documents","downloads"]}',
  MachinesGetOverviewResult:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"hub":{"$ref":"DeviceMachine"},"listening":{"type":["string"],"maxLength":64}}}',
  McpAppsCallToolResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"resultJson":{"type":["string"],"minLength":2,"maxLength":57344,"x-utf8MaxBytes":57344}},"required":["resultJson"]}',
  McpAppsGetResourceResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"uri":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"mediaType":{"type":["string"],"const":"text/html;profile=mcp-app"},"size":{"type":["integer"],"minimum":0,"maximum":4194304},"sha256":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64},"ticket":{"type":["string"],"pattern":"^[A-Za-z0-9_-]{43}$","minLength":43,"maxLength":43},"expiresInMs":{"type":["integer"],"const":60000},"csp":{"$ref":"McpUiCsp"},"permissions":{"$ref":"McpUiPermissions"},"domain":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"prefersBorder":{"type":["boolean"]}},"required":["uri","mediaType","size","sha256","ticket","expiresInMs","csp","permissions"]}',
  McpAppsSendMessageResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["turnId"]}',
  McpAuthorizationPhase:
    '{"type":["string"],"enum":["unauthenticated","consent_needed","pending_consent","ready","scope_required","authorization_incomplete","revoking","revocation_incomplete"]}',
  McpInspectedTool:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"]},"readOnlyHint":{"type":["boolean"]},"destructiveHint":{"type":["boolean"]},"ui":{"$ref":"McpInspectedUi"}},"required":["name"]}',
  McpInspectedUi:
    '{"type":["object"],"additionalProperties":false,"properties":{"uri":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"csp":{"$ref":"McpUiCsp"},"permissions":{"$ref":"McpUiPermissions"}},"required":["uri","csp","permissions"]}',
  McpRemoteErrorDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["integer"],"minimum":-9007199254740991,"maximum":9007199254740991},"message":{"type":["string"],"maxLength":512,"x-utf8MaxBytes":2048}},"required":["code","message"]}',
  McpRemoteObservation:
    '{"type":["string"],"enum":["acknowledged","unsupported","unconfirmed"]}',
  McpServerAuthorization:
    '{"type":["object"],"additionalProperties":false,"properties":{"phase":{"$ref":"McpAuthorizationPhase"},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"tokenExpired":{"type":["boolean"]},"refreshFailing":{"type":["boolean"]},"scopeRequired":{"type":["boolean"]},"remoteObservation":{"$ref":"McpRemoteObservation"},"domainsDigest":{"type":["string"]}},"required":["phase","generation","tokenExpired","refreshFailing","scopeRequired"]}',
  McpServerKind: '{"type":["string"],"enum":["stdio","remote"]}',
  McpServerListEntry:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"McpServerKind"},"name":{"type":["string"]},"command":{"type":["string"]},"args":{"type":["array"],"items":{"type":["string"]}},"envNames":{"type":["array"],"items":{"type":["string"]}},"enabled":{"type":["boolean"]},"managed":{"type":["boolean"]},"mcpServerId":{"type":["string"]},"url":{"type":["string"]},"authorization":{"$ref":"McpServerAuthorization"}},"required":["kind","name","enabled","managed"]}',
  McpServerProblemCode:
    '{"type":["string"],"enum":["too_many","duplicate_name","name","command","arguments","environment_name","reserved_environment_name","environment_value","environment_value_missing","environment_name_repeated","url","duplicate_server_id"]}',
  McpServersAuditUnavailableDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"applied":{"type":["boolean"]},"code":{"$ref":"McpServersErrorCode"}},"required":["applied"]}',
  McpServersAuthorizeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"status":{"type":["string"],"enum":["not_required","pending_consent","ready"]},"attemptId":{"type":["string"]},"consentUrl":{"type":["string"]},"deadlineMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["status"]}',
  McpServersCheckResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"complete":{"type":["boolean"]},"cut":{"$ref":"McpServersInspectCut"},"tools":{"type":["array"],"items":{"$ref":"McpInspectedTool"}}},"required":["complete","tools"]}',
  McpServersConfigTooLargeDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["string"]}},"required":["revision"]}',
  McpServersErrorCode:
    '{"type":["string"],"enum":["not_supported","mcp_server_invalid","mcp_server_reserved_name","mcp_server_not_found","mcp_config_moved","busy","mcp_config_invalid","mcp_config_too_large","mcp_config_unavailable","audit_unavailable","mcp_server_stopping","mcp_server_start_failed","mcp_server_timed_out","mcp_server_gone","mcp_server_malformed","mcp_server_remote_error","mcp_server_unreachable","mcp_server_unauthorized","mcp_server_insufficient_scope","mcp_server_connection_collision","mcp_server_authorization_held","unavailable","mcp_server_registration_unsupported","mcp_server_discovery_failed","mcp_server_authorization_incomplete"]}',
  McpServersInspectCut: '{"type":["string"],"enum":["tools","ui","bytes","stopping"]}',
  McpServersInvalidDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"problem":{"$ref":"McpServerProblemCode"},"server":{"type":["string"]},"name":{"type":["string"]}},"required":["problem"]}',
  McpServersListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"complete":{"type":["boolean"],"const":true},"revision":{"type":["string"]},"items":{"type":["array"],"items":{"$ref":"McpServerListEntry"}}},"required":["complete","revision","items"]}',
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
    '{"type":["object"],"additionalProperties":false,"properties":{"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"items":{"type":["array"],"maxItems":2,"uniqueItems":true,"items":{"$ref":"ModelProviderName"}},"fallsBackToOrganization":{"type":["boolean"]}},"required":["groupId","revision","items","fallsBackToOrganization"]}',
  ModelChange:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"status":{"type":["string"],"enum":["changing","recovery_required"]},"requestedModel":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["requestId","requestedModel","status"]}',
  ModelChangeEffect: '{"type":["string"],"enum":["subsequentResponses","nextTurn"]}',
  ModelProviderName: '{"type":["string"],"enum":["anthropic","openai"]}',
  ModelSwitchReportingSupport:
    '{"type":["string"],"enum":["unsupported_not_implemented","supported_after_validated_switch"]}',
  ModelUsageOutcome:
    '{"type":["string"],"enum":["settled","forfeit","refused_budget","refused_key_removed","provider_refused"]}',
  ModelUsageRow:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":36,"maxLength":36},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"runEpoch":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"storeIncarnation":{"type":["string"],"minLength":36,"maxLength":36},"providerRequestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"owningGroupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"initiatorId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"originKind":{"type":["string"],"enum":["person","grant","agent","resumed","continued","event","autoPick","decisionHelper","plugin","internal"]},"payerKind":{"type":["string"],"enum":["team","organization"]},"payerId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"payerFallback":{"type":["boolean"]},"provider":{"$ref":"ModelProviderName"},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"usage":{"$ref":"ModelUsageTokens"},"costMicros":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"reservedMicros":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"priceVersion":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"outcome":{"$ref":"ModelUsageOutcome"},"admittedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"settledAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["requestId","sessionId","turnId","runEpoch","storeIncarnation","owningGroupId","initiatorId","originKind","payerKind","payerId","payerFallback","provider","costMicros","reservedMicros","priceVersion","outcome","admittedAtMs"]}',
  ModelUsageTokens:
    '{"type":["object"],"additionalProperties":false,"properties":{"uncachedInput":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"output":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"reasoning":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"cacheRead":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"cacheWrite5m":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"cacheWrite30m":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"cacheWrite1h":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"cacheWrite12h":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"unsplitInput":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"unsplitCeiling":{"type":["string"],"enum":["uncached","cacheWrite5m","cacheWrite30m","cacheWrite1h","cacheWrite12h"]},"serverToolUses":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["uncachedInput","output","reasoning","cacheRead","cacheWrite5m","cacheWrite30m","cacheWrite1h","cacheWrite12h","unsplitInput","serverToolUses"]}',
  NativeHookSuppressionSupport:
    '{"type":["string"],"enum":["unknown","unsupported","supported_for_user_configured_hooks"]}',
  NativeHooksAgent: '{"type":["string"],"enum":["claude","codex"]}',
  NativeHooksChoice: '{"type":["string"],"enum":["off","on"]}',
  NessaCloudAccount:
    '{"type":["object"],"additionalProperties":false,"required":["account"],"properties":{"account":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"name":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"email":{"type":["string"],"minLength":1,"maxLength":320,"x-utf8MaxBytes":320}}}',
  NessaCloudDeadLetter:
    '{"type":["object"],"additionalProperties":false,"required":["deadLetterId","count","atSeconds","reason"],"properties":{"deadLetterId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"hookId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"hookLabel":{"type":["string"],"minLength":1,"maxLength":80,"x-utf8MaxBytes":80},"provider":{"$ref":"NessaCloudHookProvider"},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"count":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"atSeconds":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"reason":{"$ref":"NessaCloudDeadLetterReason"}}}',
  NessaCloudDeadLetterReason:
    '{"type":["string"],"enum":["given_up","unknown_hook","cannot_be_opened","unreadable","no_signing_secret","missing_signature","duplicate_signature","invalid_signature","stale_timestamp","budget_exceeded","unauthorized_creator","session_unavailable","turn_refused","turn_unconfirmed","event_id_reused"]}',
  NessaCloudDeadLettersResult:
    '{"type":["object"],"additionalProperties":false,"required":["items"],"properties":{"items":{"type":["array"],"maxItems":64,"items":{"$ref":"NessaCloudDeadLetter"}}}}',
  NessaCloudDirectoryState:
    '{"type":["object"],"additionalProperties":false,"required":["state"],"properties":{"state":{"type":["string"],"enum":["listed","notListed"]},"listedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"reason":{"type":["string"],"enum":["linkingOff","noRelay","failed","pending"]}}}',
  NessaCloudHookProvider:
    '{"type":["string"],"enum":["github","github_app","linear","stripe","sentry","custom"]}',
  NessaCloudHookSummary:
    '{"type":["object"],"additionalProperties":false,"required":["hookId","label","provider","sessionId","url","createdAtSeconds","deliveredCount","needsSigningSecret"],"properties":{"hookId":{"type":["string"],"minLength":5,"maxLength":64,"x-utf8MaxBytes":64},"label":{"type":["string"],"minLength":1,"maxLength":80,"x-utf8MaxBytes":80},"provider":{"$ref":"NessaCloudHookProvider"},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"url":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"createdAtSeconds":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"lastDeliveredAtSeconds":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"deliveredCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"needsSigningSecret":{"type":["boolean"]}}}',
  NessaCloudHooksListResult:
    '{"type":["object"],"additionalProperties":false,"required":["state","streamState","items"],"properties":{"state":{"type":["string"],"enum":["locked","disconnected","connected"]},"streamState":{"$ref":"NessaCloudHooksStreamState"},"items":{"type":["array"],"maxItems":20,"items":{"$ref":"NessaCloudHookSummary"}}}}',
  NessaCloudHooksStreamState:
    '{"type":["string"],"enum":["idle","connecting","live","reconnecting"]}',
  NessaCloudSignInCause:
    '{"type":["string"],"enum":["denied","expired","rejected","vault_locked","nessa_cloud_unreachable","signed_out_by_nessa_cloud","nessa_cloud_storage_unavailable","nessa_cloud_audit_unavailable"]}',
  NessaCloudSignInState:
    '{"type":["object"],"additionalProperties":false,"required":["state"],"properties":{"state":{"type":["string"],"enum":["waiting","failed"]},"url":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"cause":{"$ref":"NessaCloudSignInCause"},"runId":{"type":["string"],"pattern":"^[0-9A-HJKMNP-TV-Z]{12}$"}}}',
  NessaCloudStatus:
    '{"type":["object"],"additionalProperties":false,"required":["state"],"properties":{"state":{"type":["string"],"enum":["locked","disconnected","connected"]},"account":{"$ref":"NessaCloudAccount"},"signIn":{"$ref":"NessaCloudSignInState"},"directory":{"$ref":"NessaCloudDirectoryState"}}}',
  NessaCloudTier: '{"type":["string"],"enum":["free","pro","max","custom"]}',
  NotAllowedDetails:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"missing":{"type":["string"],"minLength":1,"maxLength":64},"closed":{"type":["boolean"],"const":true}}}',
  OfferSubject:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"type":["string"],"enum":["person","group"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["kind","id"]}',
  OrganizationDirectoryListing: '{"type":["string"],"enum":["listed","hidden"]}',
  OrganizationGetMembershipSourceResult:
    '{"type":["object"],"additionalProperties":false,"required":["managed"],"properties":{"source":{"$ref":"MembershipSource"},"managed":{"type":["boolean"]}}}',
  OrganizationGetPolicyResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","rule","chosen"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"rule":{"$ref":"OrganizationRule"},"chosen":{"type":["boolean"]}}}',
  OrganizationLinkStatusResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"link":{"$ref":"OrganizationLinkView"},"gatewayKey":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64},"sharedWith":{"type":["array"],"maxItems":128,"items":{"$ref":"OfferSubject"}},"sharedWithComplete":{"type":["boolean"]}},"required":[]}',
  OrganizationLinkView:
    '{"type":["object"],"additionalProperties":false,"properties":{"organizationId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"organizationName":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":480},"keys":{"type":["array"],"minItems":1,"maxItems":4,"items":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64}},"registeredUntilMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"renewFromMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"relay":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512}},"required":["organizationId","organizationName","keys","registeredUntilMs","renewFromMs"]}',
  OrganizationListKeysResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"organizationId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"organizationName":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"items":{"type":["array"],"minItems":1,"maxItems":4,"items":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64}},"relay":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255}},"required":["organizationId","organizationName","items"]}',
  OrganizationProveGatewayResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"gatewayKey":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64},"proof":{"type":["string"],"pattern":"^[0-9a-f]{128}$","minLength":128,"maxLength":128,"x-utf8MaxBytes":128},"provedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["gatewayKey","proof","provedAtMs"]}',
  OrganizationRule:
    '{"type":["object"],"additionalProperties":false,"required":["directory","sharingOut","sharingIn"],"properties":{"directory":{"$ref":"OrganizationDirectoryListing"},"sharingOut":{"type":["boolean"]},"sharingIn":{"type":["boolean"]}}}',
  OrganizationSetPolicyResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  OrganizationStatementResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"statement":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"untilMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["statement","untilMs","serverNowMs"]}',
  OrganizationUnlinkResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"removedShares":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["removedShares"]}',
  OwnerAsk:
    '{"type":["object"],"additionalProperties":false,"properties":{"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"question":{"type":["string"],"minLength":1,"maxLength":160,"x-utf8MaxBytes":160},"choices":{"type":["array"],"minItems":2,"maxItems":4,"items":{"$ref":"OwnerAskChoice"}},"recommended":{"type":["integer"],"minimum":0,"maximum":3},"reason":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"askedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"shownAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"callPauseEndedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"access":{"$ref":"OwnerAskAccess"},"summary":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"autoPick":{"type":["string"],"enum":["allowed","never"]},"background":{"type":["string"],"minLength":1,"maxLength":3000,"x-utf8MaxBytes":3000},"steps":{"type":["array"],"maxItems":6,"items":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":120}},"assumptions":{"type":["array"],"maxItems":4,"items":{"$ref":"OwnerAskAssumption"}},"askedOf":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"kind":{"type":["string"],"enum":["rule"]},"screeningDeadlineMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"stakes":{"type":["string"],"enum":["low","medium","high"]},"whyYou":{"type":["string"],"minLength":1,"maxLength":160,"x-utf8MaxBytes":160}},"required":["askId","question","choices","recommended","reason","askedAtMs"]}',
  OwnerAskAccess:
    '{"type":["object"],"additionalProperties":false,"properties":{"mode":{"type":["string"],"enum":["auto","full"]},"grants":{"type":["array"],"minItems":3,"maxItems":3,"items":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200}}},"required":["mode","grants"]}',
  OwnerAskAssumption:
    '{"type":["object"],"additionalProperties":false,"properties":{"text":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"basis":{"type":["string"],"enum":["guess","fact","rule"]},"rule":{"$ref":"OwnerAskRuleRef"}},"required":["text","basis"]}',
  OwnerAskChoice:
    '{"type":["object"],"additionalProperties":false,"properties":{"label":{"type":["string"],"minLength":1,"maxLength":40,"x-utf8MaxBytes":40},"consequence":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"undo":{"type":["string"],"enum":["easy","costly","no"]},"effort":{"type":["string"],"enum":["small","medium","large"]},"pros":{"type":["array"],"maxItems":2,"items":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":120}},"cons":{"type":["array"],"maxItems":2,"items":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":120}},"detail":{"type":["string"],"minLength":1,"maxLength":2000,"x-utf8MaxBytes":2000},"picks":{"type":["string"],"enum":["folder"]}},"required":["label","consequence"]}',
  OwnerAskRuleRef:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["id","revision"]}',
  OwnerChoice:
    '{"type":["object"],"additionalProperties":false,"required":["owner","name","people"],"properties":{"owner":{"$ref":"WorkOwner"},"name":{"type":["string","null"],"minLength":1,"maxLength":80},"people":{"type":["integer"],"minimum":1,"maximum":9007199254740991}}}',
  OwnerDecision:
    '{"type":["object"],"additionalProperties":false,"properties":{"ask":{"$ref":"OwnerAsk"},"outcome":{"$ref":"OwnerDecisionOutcome"},"autoPickPaused":{"type":["boolean"],"const":true},"autoPickDueAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"canShowAnyway":{"type":["boolean"],"const":true}},"required":["ask"]}',
  OwnerDecisionOutcome:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"OwnerDecisionState"},"text":{"type":["string"],"maxLength":1024,"x-utf8MaxBytes":1024},"reason":{"type":["string"],"maxLength":1024,"x-utf8MaxBytes":1024},"choice":{"type":["integer"],"minimum":0,"maximum":3},"by":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"settledBy":{"type":["string"],"enum":["session","pill","voice","auto_pick","helper"]},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["state","atMs"]}',
  OwnerDecisionState:
    '{"type":["string"],"enum":["decided","returned","replaced","withdrawn"]}',
  OwnerPerson:
    '{"type":["object"],"additionalProperties":false,"required":["principalId","you"],"properties":{"principalId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"you":{"type":["boolean"]},"displayName":{"$ref":"PersonName"}}}',
  OwnersListPeopleResult:
    '{"type":["object"],"additionalProperties":false,"required":["items","complete"],"properties":{"items":{"type":["array"],"maxItems":128,"items":{"$ref":"OwnerPerson"}},"complete":{"type":["boolean"]}}}',
  OwnersListResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","items"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"items":{"type":["array"],"minItems":1,"maxItems":65,"items":{"$ref":"OwnerChoice"}}}}',
  OwnersSetResult:
    '{"type":["object"],"additionalProperties":false,"required":["from","to","sessions"],"properties":{"from":{"$ref":"WorkOwner"},"to":{"$ref":"WorkOwner"},"sessions":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  Page: '{"type":["object"],"additionalProperties":false,"properties":{"summary":{"$ref":"PageSummary"},"options":{"$ref":"PageOptions"},"live":{"$ref":"PageLive"},"badge":{"type":["boolean"]},"serverUnlock":{"type":["boolean"]},"accessFixed":{"$ref":"PageAccessFixed"},"draft":{"$ref":"PageDraft"}},"required":["summary","options","live","badge"]}',
  PageAccess: '{"type":["string"],"enum":["public","link","private"]}',
  PageAccessFixed: '{"type":["string"],"enum":["shared_content"]}',
  PageAnyoneRole: '{"type":["string"],"enum":["edit","comment","view"]}',
  PageArtifactResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"release":{"$ref":"CloudReleaseId"}},"required":["requestId","artifactId","version","release"]}',
  PageChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"page":{"$ref":"Page"}},"required":["requestId","page"]}',
  PageDraft:
    '{"type":["object"],"additionalProperties":false,"properties":{"release":{"$ref":"CloudReleaseId"},"url":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024,"pattern":"^https?://[^\\\\s\\"\\\\\\\\<>\\\\u0000-\\\\u001f\\\\u007f]+$"},"artifactId":{"$ref":"ArtifactId"},"artifactVersion":{"$ref":"ArtifactVersion"},"by":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"hasLive":{"type":["boolean"]}},"required":["release","url","atMs","hasLive"]}',
  PageFirst:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":30,"pattern":"^[a-z0-9]+(-[a-z0-9]+)*$"},"access":{"$ref":"PageAccess"},"options":{"$ref":"PageOptions"},"together":{"type":["boolean"]},"anyone":{"$ref":"PageAnyoneRole"}},"required":["access","options","together"]}',
  PageKind: '{"type":["string"],"enum":["app","doc"]}',
  PageLive:
    '{"type":["object"],"additionalProperties":false,"properties":{"together":{"type":["boolean"]},"anyone":{"$ref":"PageAnyoneRole"},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["together","revision"]}',
  PageLiveRelease:
    '{"type":["object"],"additionalProperties":false,"properties":{"release":{"$ref":"CloudReleaseId"},"personId":{"$ref":"PagePersonId"},"by":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["release"]}',
  PageOptions:
    '{"type":["object"],"additionalProperties":false,"properties":{"copies":{"type":["boolean"]},"searchable":{"type":["boolean"]}},"required":["copies","searchable"]}',
  PagePerson:
    '{"type":["object"],"additionalProperties":false,"properties":{"personId":{"$ref":"PagePersonId"},"name":{"type":["string"],"minLength":1,"maxLength":320,"x-utf8MaxBytes":320},"email":{"type":["string"],"minLength":1,"maxLength":320,"x-utf8MaxBytes":320},"role":{"$ref":"PageRole"},"state":{"$ref":"PagePersonState"},"here":{"type":["boolean"]},"checkCode":{"type":["string"],"minLength":4,"maxLength":16,"pattern":"^[0-9 ]+$"},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["personId","name","role","state","here","revision"]}',
  PagePersonId:
    '{"type":["string"],"minLength":39,"maxLength":39,"pattern":"^member_[0-9a-f]{32}$"}',
  PagePersonResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"person":{"$ref":"PagePerson"}},"required":["requestId","person"]}',
  PagePersonState: '{"type":["string"],"enum":["joined","invited","waiting_for_key"]}',
  PageRelease:
    '{"type":["object"],"additionalProperties":false,"properties":{"release":{"$ref":"CloudReleaseId"},"artifactVersion":{"$ref":"ArtifactVersion"},"note":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"by":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastLiveAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"live":{"type":["boolean"]}},"required":["release","atMs","live"]}',
  PageRole: '{"type":["string"],"enum":["owner","build","edit","comment","view"]}',
  PageSave:
    '{"type":["object"],"additionalProperties":false,"properties":{"saveId":{"$ref":"PageSaveId"},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"by":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200}},"required":["saveId","atMs"]}',
  PageSaveId:
    '{"type":["string"],"minLength":37,"maxLength":37,"pattern":"^save_[0-9a-f]{32}$"}',
  PageState: '{"type":["string"],"enum":["unpublished","live","down","stopped"]}',
  PageSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"pageId":{"$ref":"CloudPageId"},"artifactId":{"$ref":"ArtifactId"},"kind":{"$ref":"PageKind"},"title":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"url":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024,"pattern":"^https?://[^\\\\s\\"\\\\\\\\<>\\\\u0000-\\\\u001f\\\\u007f]+$"},"link":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024,"pattern":"^https?://[^\\\\s\\"\\\\\\\\<>\\\\u0000-\\\\u001f\\\\u007f]+$"},"state":{"$ref":"PageState"},"access":{"$ref":"PageAccess"},"role":{"$ref":"PageRole"},"release":{"$ref":"CloudReleaseId"},"artifactVersion":{"$ref":"ArtifactVersion"},"publishedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"seen":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["pageId","kind","title","url","state","access","role","revision","seen"]}',
  PageVisitDay:
    '{"type":["object"],"additionalProperties":false,"properties":{"day":{"type":["string"],"minLength":10,"maxLength":10,"pattern":"^[0-9]{4}-[0-9]{2}-[0-9]{2}$"},"visits":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["day","visits"]}',
  PagesDeleteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"pageId":{"$ref":"CloudPageId"}},"required":["requestId","pageId"]}',
  PagesFindByArtifactResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"page":{"$ref":"Page"}},"required":["artifactId"]}',
  PagesGetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"page":{"$ref":"Page"}},"required":["page"]}',
  PagesGetStandingResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"pageId":{"$ref":"CloudPageId"},"seen":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"artifactId":{"$ref":"ArtifactId"},"newest":{"$ref":"ArtifactVersion"},"hasLive":{"type":["boolean"]},"published":{"type":["boolean"]},"merging":{"$ref":"ArtifactVersion"},"live":{"$ref":"PageLiveRelease"},"you":{"$ref":"PagePersonId"}},"required":["pageId","seen","hasLive","published"]}',
  PagesListPeopleResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"PagePerson"}},"next":{"$ref":"ListCursor"}},"required":["items"]}',
  PagesListReleasesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"PageRelease"}},"next":{"$ref":"ListCursor"}},"required":["items"]}',
  PagesListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"PageSummary"}},"next":{"$ref":"ListCursor"}},"required":["items"]}',
  PagesListSavesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"PageSave"}},"next":{"$ref":"ListCursor"}},"required":["items"]}',
  PagesListVisitsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"PageVisitDay"}},"next":{"$ref":"ListCursor"}},"required":["items"]}',
  PagesRemovePersonResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"personId":{"$ref":"PagePersonId"}},"required":["requestId","personId"]}',
  PagesRestoreSaveResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"replaced":{"$ref":"PageSave"},"page":{"$ref":"Page"}},"required":["requestId","page"]}',
  PairingActivationStop: '{"type":["string"],"enum":["retryable","permanent"]}',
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
  PairingReceiver:
    '{"type":["object"],"additionalProperties":false,"properties":{"receiverId":{"type":["string"],"minLength":1,"maxLength":256},"accessEpoch":{"type":["integer"],"minimum":1}},"required":["receiverId","accessEpoch"]}',
  PairingTerminal:
    '{"type":["object"],"additionalProperties":false,"properties":{"cause":{"$ref":"PairingTerminalCause"},"initiator":{"$ref":"PairingInitiator"}},"required":["cause","initiator"]}',
  PairingTerminalCause:
    '{"type":["string"],"enum":["credential_revoked","denied","cancelled","expired","restarted","signed_out"]}',
  PairingTunnelMode: '{"type":["string"],"enum":["quick","named"]}',
  PairingTunnelStatus: '{"type":["string"],"enum":["off","starting","ready","failed"]}',
  PairingWaiting:
    '{"type":["object"],"additionalProperties":false,"required":["items"],"properties":{"items":{"type":["array"],"maxItems":4,"items":{"$ref":"PairingOwnerStatus"}}}}',
  PairingsApproveResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"status":{"$ref":"PairingOwnerStatus"},"activationStopped":{"$ref":"PairingActivationStop"}},"required":["status"]}',
  PairingsCreateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"],"maxLength":9,"minLength":9},"status":{"$ref":"PairingOwnerStatus"}},"required":["code","status"]}',
  PairingsGetTunnelResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"mode":{"$ref":"PairingTunnelMode"},"hostname":{"type":["string"],"maxLength":270},"hasToken":{"type":["boolean"]},"ingress":{"type":["string"],"maxLength":64},"status":{"$ref":"PairingTunnelStatus"},"address":{"type":["string"],"maxLength":270},"failure":{"type":["string"],"maxLength":32},"relay":{"type":["string"],"minLength":3,"maxLength":255,"x-utf8MaxBytes":255}},"required":["enabled","mode","hasToken","ingress","status"]}',
  PairingsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"complete":{"type":["boolean"],"const":true},"items":{"type":["array"],"items":{"$ref":"PairingOwnerStatus"}}},"required":["complete","items"]}',
  PairingsSetLinkingResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"applies":{"$ref":"PairingLinkingApply"}},"required":["enabled","applies"]}',
  PairingsSetTunnelResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"mode":{"$ref":"PairingTunnelMode"},"applies":{"$ref":"PairingLinkingApply"}},"required":["enabled","mode","applies"]}',
  PeerGateway:
    '{"type":["object"],"additionalProperties":false,"properties":{"peerKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32},"phase":{"$ref":"PeerPhase"},"address":{"type":["string"],"minLength":1,"maxLength":64},"relay":{"type":["string"],"minLength":3,"maxLength":255,"x-utf8MaxBytes":255},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"receiverId":{"type":["string"],"minLength":1,"maxLength":256},"sync":{"$ref":"PeerSync"}},"required":["peerKey","phase"]}',
  PeerGatewaysListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"PeerGateway"},"maxItems":64}},"required":["items"]}',
  PeerGatewaysSetCopiedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"peerKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32},"sessions":{"type":["array"],"items":{"type":["string"],"minLength":36,"maxLength":36},"minItems":0,"maxItems":256},"keepBytes":{"type":["integer"],"minimum":1048576,"maximum":268435456},"replicaReset":{"type":["boolean"]}},"required":["peerKey","sessions","keepBytes","replicaReset"]}',
  PeerPhase: '{"type":["string"],"enum":["pending","active","revoked","unreadable"]}',
  PeerSync:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"PeerSyncState"},"lastSyncedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sessions":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["state"]}',
  PeerSyncState:
    '{"type":["string"],"enum":["waiting","synced","syncing","unreachable","away","failed","quota"]}',
  PeopleRenameResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  PermissionDeferralSupport:
    '{"type":["string"],"enum":["unsupported_not_implemented","unsupported","supported_with_nonterminal_outcome"]}',
  PermissionDenialSupport:
    '{"type":["string"],"enum":["unknown","unsupported","supported_for_offered_permission_reviews"]}',
  PermissionReviewNotice:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"permissionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"tool":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["sessionId","turnId","permissionId","tool"]}',
  PermissionReviewWaiting:
    '{"type":["object"],"additionalProperties":false,"properties":{"reviews":{"type":["array"],"maxItems":128,"items":{"$ref":"PermissionReviewNotice"}}},"required":["reviews"]}',
  PermissionRule:
    '{"type":["object"],"additionalProperties":false,"properties":{"ruleId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"revision":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"workspace":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"source":{"type":["string"],"enum":["claude","codex"]},"tool":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"site":{"type":["string"],"minLength":1,"maxLength":253,"x-utf8MaxBytes":253},"effect":{"$ref":"PermissionRuleEffect"}},"required":["ruleId","revision","workspace","source","tool","effect"]}',
  PermissionRuleEffect: '{"type":["string"],"enum":["allow","deny"]}',
  PermissionRulesListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"items":{"type":["array"],"maxItems":256,"items":{"$ref":"PermissionRule"}}},"required":["requestId","items"]}',
  PermissionRulesRevokeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]}},"required":["requestId","applied"]}',
  PersonChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{},"required":[]}',
  PersonInvite:
    '{"type":["object"],"additionalProperties":false,"required":["inviteId","email","role","invitedAtSeconds"],"properties":{"inviteId":{"type":["string"],"minLength":5,"maxLength":132,"pattern":"^(inv_[0-9]+|sub_[A-Za-z0-9_.:-]+)$"},"email":{"type":["string"],"minLength":3,"maxLength":254,"x-utf8MaxBytes":254},"role":{"$ref":"MembershipRole"},"displayName":{"$ref":"PersonName"},"invitedBy":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"invitedAtSeconds":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"expiresAtSeconds":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  PersonName: '{"type":["string"],"minLength":1,"maxLength":64}',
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
  PluginCatalogueEntry:
    '{"type":["object"],"additionalProperties":false,"properties":{"pluginId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"packageVersion":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"digest":{"$ref":"PluginDigest"},"description":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"trust":{"$ref":"PluginCatalogueTrust"},"requestedCapabilities":{"type":["array"],"items":{"$ref":"PluginRight"},"maxItems":42,"uniqueItems":true},"desktop":{"type":["array"],"items":{"$ref":"PluginDesktopRequest"},"maxItems":3,"uniqueItems":true},"replaces":{"$ref":"PluginDigest"}},"required":["pluginId","name","packageVersion","digest","trust","requestedCapabilities","desktop"]}',
  PluginCatalogueTrust: '{"type":["string"],"enum":["nessa","team"]}',
  PluginCommand:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"title":{"type":["string"],"minLength":1,"maxLength":40},"on":{"type":["array"],"items":{"$ref":"ReferenceKind"},"minItems":1,"maxItems":1,"uniqueItems":true},"view":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32,"pattern":"^[a-z0-9][a-z0-9_-]*$"}},"required":["id","title","on","view"]}',
  PluginDesktopRequest: '{"type":["string"],"enum":["localCode","notifications","tray"]}',
  PluginDigest: '{"type":["string"],"pattern":"^[0-9a-f]{64}$"}',
  PluginPackage:
    '{"type":["object"],"additionalProperties":false,"properties":{"manifest":{"type":["string"],"maxLength":2796204,"pattern":"^[A-Za-z0-9+/]*={0,2}$"},"assets":{"type":["array"],"maxItems":8,"items":{"$ref":"PluginPackageAsset"}}},"required":["manifest","assets"]}',
  PluginPackageAsset:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"bytes":{"type":["string"],"maxLength":2796204,"pattern":"^[A-Za-z0-9+/]*={0,2}$"}},"required":["path","bytes"]}',
  PluginPackageResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"package":{"$ref":"PluginPackage"},"transfer":{"$ref":"PluginTransfer"},"review":{"$ref":"PluginReview"}},"required":["review"]}',
  PluginRecord:
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"type":["string"],"minLength":1,"maxLength":256,"pattern":"^[A-Za-z0-9._-]+(/[A-Za-z0-9._-]+)*$"},"json":{"type":["string"],"minLength":1,"maxLength":24576,"x-utf8MaxBytes":24576},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["key","json","revision"]}',
  PluginRecordCursor:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"deletions":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["revision","deletions"]}',
  PluginReview:
    '{"type":["object"],"additionalProperties":false,"properties":{"pluginId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"packageVersion":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"entrypoint":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"assetCount":{"type":["integer"],"minimum":1,"maximum":8},"digest":{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"},"requestedCapabilities":{"type":["array"],"items":{"$ref":"PluginRight"},"maxItems":42,"uniqueItems":true},"server":{"$ref":"PluginServer"},"desktop":{"type":["array"],"items":{"$ref":"PluginDesktopRequest"},"maxItems":3,"uniqueItems":true},"trust":{"$ref":"PluginTrust"},"source":{"$ref":"PluginSource"},"views":{"type":["array"],"items":{"$ref":"PluginView"},"maxItems":4},"tools":{"type":["array"],"items":{"$ref":"PluginTool"},"maxItems":64}},"required":["pluginId","packageVersion","entrypoint","assetCount","digest","requestedCapabilities","desktop","views","tools","trust"]}',
  PluginRight:
    '{"type":["string"],"enum":["sessions.read","sessions.change","sessions.read.everywhere","sessions.change.everywhere","issues.read","issues.change","issues.read.everywhere","issues.change.everywhere","artifacts.read","artifacts.change","artifacts.read.everywhere","artifacts.change.everywhere","records.read","records.change","window.change","window.read.everywhere","window.change.everywhere","machines.read.everywhere","machines.change.everywhere","terminals.read.everywhere","terminals.change.everywhere","sharing.read","sharing.change","sharing.read.everywhere","sharing.change.everywhere","voice.read.everywhere","voice.change.everywhere","usage.read.everywhere","usage.change.everywhere","agents.read","agents.change.everywhere","projects.read","projects.change","projects.read.everywhere","projects.change.everywhere","compute.read.everywhere","compute.change.everywhere","simulators.read.everywhere","simulators.change.everywhere","workflows.read.everywhere","workflows.change.everywhere","everything"]}',
  PluginServer:
    '{"type":["object"],"additionalProperties":false,"properties":{"entry":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"runtime":{"$ref":"PluginServerRuntime"}},"required":["entry","runtime"]}',
  PluginServerRuntime: '{"type":["string"],"enum":["node","bun"]}',
  PluginSetupView:
    '{"type":["object"],"additionalProperties":false,"properties":{"step":{"type":["string"],"enum":["row","project","live"]},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"trust":{"$ref":"PluginTrust"}},"required":["step","trust"]}',
  PluginSource:
    '{"type":["string"],"minLength":3,"maxLength":253,"x-utf8MaxBytes":253,"pattern":"^([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\\\\.)+[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?$"}',
  PluginTool:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32,"pattern":"^[a-z][a-z0-9-]*$"},"description":{"type":["string"],"minLength":1,"maxLength":400}},"required":["name","description"]}',
  PluginTransfer:
    '{"type":["object"],"additionalProperties":false,"properties":{"transferId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"size":{"type":["integer"],"minimum":1,"maximum":3145728},"digest":{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"}},"required":["transferId","size","digest"]}',
  PluginTrust: '{"type":["string"],"enum":["nessa","team","local","blocked"]}',
  PluginView:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"title":{"type":["string"],"minLength":1,"maxLength":40},"places":{"type":["array"],"items":{"$ref":"PluginViewPlace"},"minItems":1,"maxItems":4,"uniqueItems":true},"opens":{"$ref":"PluginViewOpens"}},"required":["id","places","opens"]}',
  PluginViewOpens: '{"type":["string"],"enum":["here","beside"]}',
  PluginViewPlace: '{"type":["string"],"enum":["sidebar","pane","newTab","focus"]}',
  PluginsBeginTransferResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"transferId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["transferId"]}',
  PluginsGetPermissionsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requested":{"type":["array"],"maxItems":42,"uniqueItems":true,"items":{"$ref":"PluginRight"}},"turnedOff":{"type":["array"],"maxItems":42,"uniqueItems":true,"items":{"$ref":"PluginRight"}}},"required":["requested","turnedOff"]}',
  PluginsInstallResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"plugin":{"$ref":"InstalledPlugin"}},"required":["requestId","plugin"]}',
  PluginsIssueCredentialResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"pluginId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"credentialId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"credential":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"expiresAtSeconds":{"type":["integer"],"minimum":0},"capabilities":{"type":["array"],"items":{"$ref":"PluginRight"},"minItems":1,"maxItems":42,"uniqueItems":true}},"required":["requestId","pluginId","credentialId","credential","expiresAtSeconds","capabilities"]}',
  PluginsListCatalogResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":264,"items":{"$ref":"PluginCatalogueEntry"}}},"required":["items"]}',
  PluginsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":256,"items":{"$ref":"InstalledPlugin"}}},"required":["items"]}',
  PluginsListTrustedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":256,"items":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}},"required":["items"]}',
  PluginsReadTransferResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0,"maximum":3145728},"data":{"type":["string"],"maxLength":43692,"pattern":"^[A-Za-z0-9+/]*={0,2}$"}},"required":["offset","data"]}',
  PluginsRevokeCredentialsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"pluginId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"revoked":{"type":["integer"],"minimum":0}},"required":["requestId","pluginId","revoked"]}',
  PluginsRevokeTrustResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]}},"required":["requestId","applied"]}',
  PluginsSetPermissionResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"turnedOff":{"type":["array"],"maxItems":42,"items":{"$ref":"PluginRight"}}},"required":["requestId","turnedOff"]}',
  PluginsSetPinnedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"plugin":{"$ref":"InstalledPlugin"}},"required":["requestId","plugin"]}',
  PluginsSetSourceBlockedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"ended":{"type":["array"],"maxItems":256,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"}}},"required":["requestId","ended"]}',
  PluginsSetVersionApprovedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"changed":{"type":["boolean"]}},"required":["requestId","changed"]}',
  PluginsStopSessionsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"pluginId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"stopped":{"type":["integer"],"minimum":0}},"required":["requestId","pluginId","stopped"]}',
  PluginsUninstallResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"pluginId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"}},"required":["requestId","pluginId"]}',
  PluginsUpdateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"review":{"$ref":"PluginReview"},"plugin":{"$ref":"InstalledPlugin"},"turnedOff":{"type":["array"],"maxItems":42,"uniqueItems":true,"items":{"$ref":"PluginRight"}},"added":{"type":["array"],"maxItems":42,"uniqueItems":true,"items":{"$ref":"PluginRight"}}},"required":["requestId","review"]}',
  PluginsWriteTransferResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"received":{"type":["integer"],"minimum":0,"maximum":3145728},"complete":{"type":["boolean"]}},"required":["received","complete"]}',
  PolicyCloseAgentSessionSupport:
    '{"type":["string"],"enum":["unknown","unsupported","supported_for_session"]}',
  PolicyEndTurnSupport:
    '{"type":["string"],"enum":["unknown","unsupported","supported_for_current_invocation"]}',
  PreToolPolicySupport:
    '{"type":["string"],"enum":["unknown","unsupported_not_implemented","supported_at_permission_gate"]}',
  PreviewOpenResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"ticket":{"type":["string"],"minLength":1,"maxLength":64}},"required":["ticket"]}',
  ProductCredentialMetadata:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256},"principalId":{"type":["string"],"minLength":1,"maxLength":256},"organizationId":{"type":["string"],"minLength":1,"maxLength":256},"audienceId":{"type":["string"],"minLength":1,"maxLength":256},"issuedAtSeconds":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"expiresAtSeconds":{"type":["integer","null"],"minimum":0,"maximum":9007199254740991},"revokedAtSeconds":{"type":["integer","null"],"minimum":0},"grants":{"type":["array"],"items":{"$ref":"ProductGrant"}}},"required":["id","principalId","organizationId","audienceId","issuedAtSeconds","expiresAtSeconds","revokedAtSeconds","grants"]}',
  ProductGrant:
    '{"type":["object"],"additionalProperties":false,"properties":{"action":{"type":["string"],"minLength":1,"maxLength":256},"resource":{"$ref":"ProductResource"}},"required":["action","resource"]}',
  ProductResource:
    '{"type":["object"],"additionalProperties":false,"properties":{"organizationId":{"type":["string"],"minLength":1,"maxLength":256},"id":{"type":["string"],"minLength":1,"maxLength":256}},"required":["organizationId","id"]}',
  ProfileChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"profileId":{"type":["string"],"pattern":"^pf_[a-z2-7]{10}$","minLength":13,"maxLength":13}},"required":["requestId","applied","revision","profileId"]}',
  Project:
    '{"type":["object"],"additionalProperties":false,"properties":{"owner":{"$ref":"WorkOwner"},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"name":{"type":["string"],"minLength":1,"maxLength":80,"x-utf8MaxBytes":320},"folder":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"folderMade":{"type":["boolean"]},"agent":{"type":["string","null"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"approvalMode":{"$ref":"ApprovalMode"},"notes":{"type":["string"],"maxLength":8192,"x-utf8MaxBytes":8192},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"coordinatorSessionId":{"type":["string","null"]},"coordinatorOn":{"type":["boolean"]},"place":{"$ref":"ProjectPlace"},"twinOf":{"anyOf":[{"$ref":"ProjectTwinOf"},{"type":["null"]}]}},"required":["projectId","name","folder","folderMade","agent","model","approvalMode","notes","createdAtMs","coordinatorSessionId","coordinatorOn","place","twinOf","owner"]}',
  ProjectFolderPack:
    '{"type":["object"],"additionalProperties":false,"properties":{"size":{"type":["integer"],"minimum":1,"maximum":67108864},"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"history":{"type":["boolean"]}},"required":["size","digest","history"]}',
  ProjectIcon:
    '{"type":["object"],"additionalProperties":false,"properties":{"mediaType":{"type":["string"],"enum":["image/png","image/jpeg","image/svg+xml"]},"data":{"type":["string"],"maxLength":87384}},"required":["mediaType","data"]}',
  ProjectPlace:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"homeBox":{"type":["string","null"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"twins":{"type":["array"],"minItems":0,"maxItems":32,"items":{"$ref":"ProjectTwin"}}},"required":["revision","homeBox","twins"]}',
  ProjectRuleHistoryEntry:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"action":{"type":["string"],"enum":["confirm","edit","retire","decline"]},"actor":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"text":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240}},"required":["revision","action","actor","atMs","text"]}',
  ProjectRuleProposal:
    '{"type":["object"],"additionalProperties":false,"properties":{"proposalId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"projectId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"text":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"proposer":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"source":{"$ref":"ProjectRuleSource"},"ruleId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"baseRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"stale":{"type":["boolean"]},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["proposalId","projectId","text","proposer","source","baseRevision","stale","createdAtMs"]}',
  ProjectRuleRecord:
    '{"type":["object"],"additionalProperties":false,"properties":{"ruleId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"projectId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"text":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"state":{"type":["string"],"enum":["confirmed","retired","declined"]},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"source":{"$ref":"ProjectRuleSource"},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"history":{"type":["array"],"maxItems":64,"items":{"$ref":"ProjectRuleHistoryEntry"}}},"required":["ruleId","projectId","text","state","revision","source","updatedAtMs"]}',
  ProjectRuleSource:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"type":["string"],"enum":["vision_doc","decision_ask","confirmed_assumption","rule_question","helper_note","manual"]},"label":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"askId":{"type":["string"],"pattern":"^[0-9a-f]{32}$"},"assumption":{"type":["integer"],"minimum":0,"maximum":3},"visionUrl":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"contentHash":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}},"required":["kind","label"]}',
  ProjectTwin:
    '{"type":["object"],"additionalProperties":false,"properties":{"box":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"project":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"}},"required":["box","project"]}',
  ProjectTwinOf:
    '{"type":["object"],"additionalProperties":false,"properties":{"gateway":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"project":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"coordinator":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"session":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["gateway","project"]}',
  ProjectsChangeRuleResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"projectId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"rule":{"$ref":"ProjectRuleRecord"},"proposal":{"$ref":"ProjectRuleProposal"},"askId":{"type":["string"],"pattern":"^[0-9a-f]{32}$"},"truncated":{"type":["boolean"]}},"required":["projectId","truncated"]}',
  ProjectsCreateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"project":{"$ref":"Project"},"issues":{"$ref":"IssueSourceView"}},"required":["project"]}',
  ProjectsGetIconResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"icon":{"anyOf":[{"$ref":"ProjectIcon"},{"type":["null"]}]}},"required":["icon"]}',
  ProjectsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"minItems":0,"maxItems":1001,"items":{"$ref":"Project"}},"complete":{"type":["boolean"]},"next":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"}},"required":["items","complete"]}',
  ProjectsListRulesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"projectId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"items":{"type":["array"],"maxItems":64,"items":{"$ref":"ProjectRuleRecord"}},"proposals":{"type":["array"],"maxItems":64,"items":{"$ref":"ProjectRuleProposal"}},"truncated":{"type":["boolean"]}},"required":["projectId","items","proposals","truncated"]}',
  ProjectsPackFolderResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"pack":{"$ref":"ProjectFolderPack"}},"required":["pack"]}',
  ProjectsReadFolderPackResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"data":{"type":["string"],"maxLength":43692}},"required":["data"]}',
  ProjectsSetCoordinatorResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"project":{"$ref":"Project"}},"required":["project"]}',
  ProjectsSetDefaultsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"project":{"$ref":"Project"}},"required":["project"]}',
  ProjectsSetHomeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"project":{"$ref":"Project"}},"required":["project"]}',
  ProjectsWriteFolderPackResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"received":{"type":["integer"],"minimum":0,"maximum":67108864},"seeded":{"type":["boolean"]}},"required":["received","seeded"]}',
  ProviderBoard:
    '{"type":["object"],"additionalProperties":false,"required":["sourceRevision","more","issues"],"properties":{"sourceRevision":{"type":["integer"],"minimum":1},"more":{"type":["boolean"]},"issues":{"type":["array"],"items":{"$ref":"ProviderBoardCard"}}}}',
  ProviderBoardCard:
    '{"type":["object"],"additionalProperties":false,"required":["issueId","title","status","native","labels"],"properties":{"closeToken":{"type":["string"]},"reviews":{"type":["array"],"items":{"$ref":"ProviderReviewSummary"}},"discussion":{"$ref":"ProviderIssueDiscussion"},"issueId":{"type":["string"],"minLength":1},"title":{"type":["string"]},"status":{"$ref":"IssueStatus"},"native":{"type":["string"]},"labels":{"type":["array"],"items":{"type":["string"]}}}}',
  ProviderCloseOutcome:
    '{"type":["string"],"enum":["applied","conflict","unknown","unapplied"]}',
  ProviderIssueComment:
    '{"type":["object"],"additionalProperties":false,"required":["author","body"],"properties":{"author":{"type":["string"]},"body":{"type":["string"]}}}',
  ProviderIssueDiscussion:
    '{"type":["object"],"additionalProperties":false,"required":["body","comments"],"properties":{"body":{"type":["string"]},"comments":{"type":["array"],"items":{"$ref":"ProviderIssueComment"}}}}',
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
  QuestionsReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0},"totalBytes":{"type":["integer"],"minimum":0,"maximum":268435456},"data":{"type":["string"],"maxLength":43692}},"required":["offset","totalBytes","data"]}',
  RecordPageRequest:
    '{"type":["object"],"additionalProperties":false,"properties":{"scope":{"$ref":"RecordScope"},"after":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20},"target":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20},"maxRecords":{"type":["integer"],"minimum":1,"maximum":16},"maxPayloadBytes":{"type":["integer"],"minimum":1,"maximum":65546},"maxRecordBytes":{"type":["integer"],"minimum":1,"maximum":65546}},"required":["scope","after","target","maxRecords","maxPayloadBytes","maxRecordBytes"]}',
  RecordScope:
    '{"type":["object"],"additionalProperties":false,"properties":{"receiver":{"type":["string"],"x-utf8MaxBytes":128},"origin":{"type":["string"],"x-utf8MaxBytes":128},"stream":{"type":["string"],"x-utf8MaxBytes":128},"incarnation":{"type":["string"],"x-utf8MaxBytes":128},"schema":{"type":["string"],"x-utf8MaxBytes":128},"accessEpoch":{"type":["string"],"x-utf8MaxBytes":128}},"required":["receiver","origin","stream","incarnation","schema","accessEpoch"]}',
  RecordWireRecord:
    '{"type":["object"],"additionalProperties":false,"properties":{"position":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20},"id":{"type":["string"],"x-utf8MaxBytes":128},"payload":{"type":["string"],"minLength":4,"maxLength":87396,"pattern":"^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$"}},"required":["position","id","payload"]}',
  RecordsDeleteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"deleted":{"type":["boolean"]}},"required":["deleted"]}',
  RecordsGetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"record":{"$ref":"PluginRecord"}},"required":[]}',
  RecordsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":100,"items":{"$ref":"PluginRecord"}},"place":{"$ref":"PluginRecordCursor"},"more":{"type":["boolean"]},"restarted":{"type":["boolean"]}},"required":["items","place","more","restarted"]}',
  RecordsSetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["revision"]}',
  ReferenceKind: '{"type":["string"],"enum":["session"]}',
  RemoteGateway:
    '{"type":["object"],"additionalProperties":false,"properties":{"remoteGatewayId":{"type":["string"],"minLength":1,"maxLength":64},"sshAlias":{"type":["string"],"minLength":1,"maxLength":255,"pattern":"^[A-Za-z0-9._@:][A-Za-z0-9._@:-]*$"},"gatewayId":{"type":["string"],"minLength":1,"maxLength":128,"pattern":"^[A-Za-z0-9._:-]+$"},"buildVersion":{"type":["string"],"minLength":1,"maxLength":128},"localPort":{"type":["integer"],"minimum":1,"maximum":65535},"addedAtSeconds":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["remoteGatewayId","sshAlias","gatewayId","buildVersion","localPort","addedAtSeconds"]}',
  RemoteGatewaysGetCredentialResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"remoteGatewayId":{"type":["string"],"minLength":1,"maxLength":64},"credential":{"type":["string"],"minLength":1,"maxLength":16384}},"required":["remoteGatewayId","credential"]}',
  RemoteGatewaysListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"RemoteGateway"},"maxItems":64}},"required":["items"]}',
  ReplyStyleChoice:
    '{"type":["object"],"additionalProperties":false,"required":["mode"],"properties":{"mode":{"$ref":"ReplyStyleMode"},"text":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096}}}',
  ReplyStyleEffective:
    '{"type":["object"],"additionalProperties":false,"required":["coordinator","session"],"properties":{"coordinator":{"$ref":"ReplyStyleChoice"},"session":{"$ref":"ReplyStyleChoice"}}}',
  ReplyStyleMode: '{"type":["string"],"enum":["plain","off","custom"]}',
  ReplyStyleRoles:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"coordinator":{"$ref":"ReplyStyleChoice"},"session":{"$ref":"ReplyStyleChoice"}}}',
  ReplyStyles:
    '{"type":["object"],"additionalProperties":false,"required":["nessa","effective"],"properties":{"projectId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"nessa":{"$ref":"ReplyStyleRoles"},"project":{"$ref":"ReplyStyleRoles"},"effective":{"$ref":"ReplyStyleEffective"}}}',
  ReviewsReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0},"totalBytes":{"type":["integer"],"minimum":0,"maximum":268435456},"data":{"type":["string"],"maxLength":43692}},"required":["offset","totalBytes","data"]}',
  RuleChanged:
    '{"type":["object"],"additionalProperties":false,"properties":{"projectId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"ruleId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["projectId","revision"]}',
  Secret:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Z][A-Z0-9_]*$"},"service":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"lastFour":{"type":["string"],"minLength":4,"maxLength":4},"keptIn":{"type":["string"],"enum":["memory","vault"]},"endsAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["name","lastFour","keptIn"]}',
  Secrets:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":128,"items":{"$ref":"Secret"}},"vaultLocked":{"type":["boolean"]}},"required":["items","vaultLocked"]}',
  Sequence:
    '{"type":["object"],"additionalProperties":false,"properties":{"actors":{"type":["array"],"items":{"$ref":"SequenceActor"},"maxItems":8,"minItems":1},"steps":{"type":["array"],"items":{"$ref":"SequenceStep"},"maxItems":14,"minItems":1}},"required":["actors","steps"]}',
  SequenceActor:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32,"pattern":"^[A-Za-z][A-Za-z0-9_]*$"},"label":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"mark":{"type":["string"],"enum":["new","removed"]}},"required":["id","label"]}',
  SequenceStep:
    '{"type":["object"],"additionalProperties":false,"properties":{"from":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"to":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"label":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":120},"reply":{"type":["boolean"]}},"required":["from","to","label"]}',
  ServerHealthResult:
    '{"type":["object"],"additionalProperties":false,"required":["ok","runtimeStatus","uptimeMs"],"properties":{"ok":{"type":["boolean"]},"runtimeStatus":{"$ref":"GatewayRuntimeStatus"},"uptimeMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"webhook":{"$ref":"WebhookStatus"}}}',
  SessionAgentExit:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["integer"],"minimum":-2147483648,"maximum":2147483647},"signal":{"type":["integer"],"minimum":1,"maximum":2147483647}},"required":[]}',
  SessionAgentFeatures:
    '{"type":["object"],"additionalProperties":false,"properties":{"permissionDenial":{"$ref":"PermissionDenialSupport"},"nativeHookSuppression":{"$ref":"NativeHookSuppressionSupport"},"nativeHooks":{"$ref":"NativeHooksChoice"},"compactionReporting":{"$ref":"CompactionReportingSupport"},"modelSwitchReporting":{"$ref":"ModelSwitchReportingSupport"},"permissionDeferral":{"$ref":"PermissionDeferralSupport"},"elicitationForwarding":{"$ref":"ElicitationForwardingSupport"},"preToolPolicy":{"$ref":"PreToolPolicySupport"},"policyEndTurn":{"$ref":"PolicyEndTurnSupport"},"policyCloseAgentSession":{"$ref":"PolicyCloseAgentSessionSupport"},"incomingElicitation":{"$ref":"IncomingElicitationSupport"}},"required":["permissionDenial","nativeHookSuppression","nativeHooks","compactionReporting","modelSwitchReporting","permissionDeferral","elicitationForwarding","preToolPolicy","policyEndTurn","policyCloseAgentSession","incomingElicitation"]}',
  SessionAgentPlan:
    '{"type":["object"],"additionalProperties":false,"properties":{"version":{"type":["string"],"minLength":3,"maxLength":513,"x-utf8MaxBytes":513},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"steps":{"type":["array"],"items":{"$ref":"SessionPlanStep"},"minItems":1,"maxItems":64},"running":{"type":["boolean"]}},"required":["version","turnId","steps","running"]}',
  SessionAgentSource:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["sessionId","turnId"]}',
  SessionAnswerOption:
    '{"type":["object"],"additionalProperties":false,"properties":{"value":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"label":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"description":{"type":["string","null"],"maxLength":1024,"x-utf8MaxBytes":1024}},"required":["value","label"]}',
  SessionArtifact:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"source":{"$ref":"ArtifactSource"},"actor":{"$ref":"ArtifactActor"},"recordedAtMs":{"type":["integer"],"minimum":0},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"title":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mediaType":{"type":["string"],"minLength":3,"maxLength":127,"x-utf8MaxBytes":127},"size":{"type":["integer"],"minimum":1,"maximum":67108864},"commentId":{"$ref":"ArtifactCommentId"}},"required":["artifactId","version","source","actor","recordedAtMs","name","digest","mediaType","size"]}',
  SessionArtifactReference:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"quote":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"commentId":{"$ref":"ArtifactCommentId"}},"required":["artifactId","version"]}',
  SessionAsked:
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"prompt":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"header":{"type":["string","null"],"maxLength":1024,"x-utf8MaxBytes":1024},"multiSelect":{"type":["boolean"]},"freeText":{"type":["boolean"]},"required":{"type":["boolean"]},"options":{"type":["array"],"maxItems":32,"items":{"$ref":"SessionAnswerOption"}}},"required":["key","prompt","multiSelect","freeText","required","options"]}',
  SessionAttachmentEvidenceFailure:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"],"const":"audit"},"message":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048}},"required":["code","message"]}',
  SessionBrowserAsk:
    '{"type":["object"],"additionalProperties":false,"properties":{"tool":{"$ref":"SessionBrowserTool"},"site":{"type":["string"],"minLength":1,"maxLength":253,"x-utf8MaxBytes":253},"sites":{"type":["array"],"maxItems":64,"items":{"type":["string"],"minLength":1,"maxLength":253,"x-utf8MaxBytes":253}},"tab":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"document":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"request":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"url":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"steps":{"type":["array"],"maxItems":16,"items":{"$ref":"SessionBrowserStep"}},"tabs":{"type":["array"],"maxItems":16,"items":{"$ref":"SessionBrowserTab"}},"tabsOmitted":{"type":["integer"],"minimum":1,"maximum":4294967295}},"required":["tool"]}',
  SessionBrowserStep:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"SessionBrowserStepKind"},"element":{"type":["integer"],"minimum":1,"maximum":4294967295},"text":{"type":["string"],"maxLength":480,"x-utf8MaxBytes":480},"omitted":{"type":["integer"],"minimum":1,"maximum":4294967295},"key":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"deltaY":{"type":["integer"],"minimum":-2147483648,"maximum":2147483647}},"required":["kind"]}',
  SessionBrowserStepKind:
    '{"type":["string"],"enum":["click","type","press","scroll","select","waitForLoad"]}',
  SessionBrowserTab:
    '{"type":["object"],"additionalProperties":false,"properties":{"title":{"type":["string"],"maxLength":480,"x-utf8MaxBytes":480},"site":{"type":["string"],"minLength":1,"maxLength":253,"x-utf8MaxBytes":253}},"required":["title","site"]}',
  SessionBrowserTool:
    '{"type":["string"],"enum":["browser_tabs","browser_read","browser_screenshot","browser_navigate","browser_act"]}',
  SessionBudgetExhausted:
    '{"type":["object"],"additionalProperties":false,"required":["scope","period","periodEndMs"],"properties":{"scope":{"type":["string"],"enum":["organization","team","person"]},"period":{"$ref":"BudgetPeriod"},"periodEndMs":{"type":["integer"],"minimum":1704067200000,"maximum":4102444800000}}}',
  SessionCapabilities:
    '{"type":["object"],"additionalProperties":false,"properties":{"queue":{"type":["boolean"]},"steer":{"type":["boolean"]},"resume":{"type":["boolean"]},"permissions":{"type":["boolean"]},"imageInput":{"type":["boolean"]},"agentFeatures":{"$ref":"SessionAgentFeatures"}},"required":["queue","steer","resume","permissions","imageInput","agentFeatures"]}',
  SessionCapability: '{"type":["string"],"enum":["read","comment","drive"]}',
  SessionCard:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"approvalMode":{"$ref":"ApprovalMode"}},"required":["agent","model","approvalMode"]}',
  SessionCarriedTurn:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"$ref":"SessionAgentSource"},"plugin":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"said":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192},"reply":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192}},"required":[]}',
  SessionChild:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"title":{"type":["string"],"maxLength":2048},"agent":{"type":["string"],"maxLength":256},"model":{"type":["string"],"maxLength":1024},"open":{"type":["boolean"]}},"required":["sessionId","model","open"]}',
  SessionCommandOutcome:
    '{"type":["string"],"enum":["dispatched","withdrawn","cancelled","already_final","no_effect","refused_after_save","unavailable_after_save"]}',
  SessionCommandReceipt:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"stage":{"$ref":"SessionCommandStage"},"outcome":{"$ref":"SessionCommandOutcome"}},"required":["requestId","stage"]}',
  SessionCommandStage:
    '{"type":["string"],"enum":["accepted","attempted","ready","settled"]}',
  SessionCompanion:
    '{"type":["object"],"additionalProperties":false,"properties":{"pluginId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"view":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"at":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"title":{"type":["string"],"minLength":1,"maxLength":80,"x-utf8MaxBytes":320},"status":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":480},"lends":{"$ref":"CompanionLends"},"lastUse":{"$ref":"SessionCompanionUse"}},"required":["view","title","lends"]}',
  SessionCompanionUse:
    '{"type":["object"],"additionalProperties":false,"properties":{"number":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"tool":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"sent":{"type":["array"],"maxItems":16,"items":{"$ref":"SessionCompanionUseNumber"}}},"required":["number","tool","sent"]}',
  SessionCompanionUseNumber:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"value":{"type":["integer"],"minimum":-9007199254740991,"maximum":9007199254740991}},"required":["name","value"]}',
  SessionCopiesPackResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"card":{"$ref":"SessionCard"}},"required":["card"]}',
  SessionCopy:
    '{"type":["object"],"additionalProperties":false,"properties":{"stands":{"$ref":"SessionCopyStands"},"trip":{"type":["integer","null"],"minimum":1,"maximum":4294967295},"agents":{"type":["array","null"],"items":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"maxItems":64}},"required":["stands","trip","agents"]}',
  SessionCopyStands: '{"type":["string"],"enum":["none","held","open"]}',
  SessionCreateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["sessionId"]}',
  SessionDisposition: '{"type":["string"],"enum":["queued","injected","settled"]}',
  SessionEarlier:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"messages":{"type":["array"],"items":{"$ref":"SessionMessage"},"maxItems":128},"tools":{"type":["array"],"items":{"$ref":"SessionTool"},"maxItems":128},"handoffs":{"type":["array"],"items":{"$ref":"SessionHandoff"},"maxItems":256},"more":{"type":["boolean"]},"truncated":{"type":["boolean"]}},"required":["sessionId","messages","tools","handoffs","more","truncated"]}',
  SessionEvent:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":4096},"kind":{"$ref":"SessionEventKind"},"turnId":{"type":["string"],"minLength":1,"maxLength":256},"toolId":{"type":["string"],"minLength":1,"maxLength":256},"name":{"type":["string"],"minLength":1,"maxLength":1024},"status":{"type":["string"],"minLength":1,"maxLength":256},"outcome":{"type":["string"],"minLength":1,"maxLength":256,"enum":["completed","output_limit","request_limit","refused","cancelled","failed"]}},"required":["id","kind"],"allOf":[{"if":{"properties":{"kind":{"const":"turn.accepted"}}},"then":{"required":["turnId","status"],"properties":{"status":{"const":"accepted"}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]},{"required":["outcome"]}]}}},{"if":{"properties":{"kind":{"const":"turn.started"}}},"then":{"required":["turnId","status"],"properties":{"status":{"const":"running"}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]},{"required":["outcome"]}]}}},{"if":{"properties":{"kind":{"const":"turn.ended"}}},"then":{"required":["turnId","status","outcome"],"properties":{"status":{"const":"settled"}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]}]}}},{"if":{"properties":{"kind":{"const":"tool.updated"}}},"then":{"required":["turnId","toolId"],"properties":{"status":{"enum":["pending","running","completed","failed"]}},"not":{"anyOf":[{"required":["outcome"]}]}}},{"if":{"properties":{"kind":{"const":"state.changed"}}},"then":{"oneOf":[{"required":["status"],"properties":{"status":{"const":"opened"}},"not":{"anyOf":[{"required":["turnId"]},{"required":["toolId"]},{"required":["name"]},{"required":["outcome"]}]}},{"required":["turnId","status","outcome"],"properties":{"status":{"const":"settlement_updated"}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]}]}},{"required":["turnId","status"],"properties":{"status":{"enum":["queued","injected","settled","cancelled","not_resumed","waiting_permission","permission_cancelled","permission_declined","permission_deadline_answered","waiting_question","question_closed","stop_requested"]}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]},{"required":["outcome"]}]}}]}}]}',
  SessionEventKind:
    '{"type":["string"],"enum":["turn.accepted","turn.started","turn.ended","tool.updated","state.changed"]}',
  SessionExpectedSelection:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["agent","model"]}',
  SessionFolderAsk:
    '{"type":["object"],"additionalProperties":false,"properties":{"askId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"path":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"why":{"type":["string"],"minLength":1,"maxLength":500,"x-utf8MaxBytes":2000}},"required":["askId","path","why"]}',
  SessionHandoff:
    '{"type":["object"],"additionalProperties":false,"properties":{"handoffId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"kind":{"type":["string"],"enum":["switch","restart","fork"]},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"afterTurnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"from":{"$ref":"SessionHandoffAgent"},"to":{"$ref":"SessionHandoffAgent"},"turns":{"type":["array"],"items":{"$ref":"SessionCarriedTurn"},"maxItems":256},"omittedTurns":{"type":["integer"],"minimum":0,"maximum":4294967295}},"required":["handoffId","kind","atMs"]}',
  SessionHandoffAgent:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["model"]}',
  SessionIdentity:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"title":{"type":["string"],"maxLength":2048},"rootSessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"parentSessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"delegatedBy":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"agent":{"type":["string"],"maxLength":256},"model":{"type":["string"],"maxLength":1024},"approvalMode":{"type":["string"],"maxLength":64},"activeTurnId":{"type":["string"],"maxLength":1024},"subagents":{"type":["array"],"items":{"$ref":"SessionChild"},"maxItems":50},"truncated":{"type":["boolean"]},"ownershipKnown":{"type":["boolean"]},"guidance":{"type":["string"],"maxLength":2048}},"required":["sessionId","rootSessionId","model","approvalMode","subagents","truncated","ownershipKnown","guidance"]}',
  SessionLease:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["live","ending","ended","interrupted","refused","unreadable"]},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"environment":{"type":["string"],"enum":["here","ssh","peer","boat","org_sandbox"]},"host":{"type":["string"],"minLength":1,"maxLength":253,"x-utf8MaxBytes":253},"sandbox":{"type":["string"],"enum":["harness_default","none"]},"cause":{"type":["string"],"enum":["stopped","closed","revoked","expired","lost","idle"]},"cleanup":{"type":["string"],"enum":["confirmed","forced","not_held"]},"refusal":{"type":["string"],"enum":["sandbox_unavailable","environment_unreachable","environment_version_mismatch","environment_busy","agent_unavailable","environment_platform_unsupported","environment_install_failed"]},"droppedEvents":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"commands":{"type":["integer"],"minimum":1,"maximum":4}},"required":["state","droppedEvents"]}',
  SessionLifecycle:
    '{"type":["object"],"additionalProperties":false,"properties":{"phase":{"$ref":"SessionLifecyclePhase"},"failure":{"$ref":"SessionStartupFailure"},"evidenceFailure":{"$ref":"SessionAttachmentEvidenceFailure"}},"required":["phase"],"allOf":[{"if":{"properties":{"phase":{"const":"failed"}},"required":["phase"]},"then":{"required":["failure"]},"else":{"not":{"required":["failure"]}}}]}',
  SessionLifecyclePhase:
    '{"type":["string"],"enum":["absent","starting","attached","failed"]}',
  SessionLive:
    '{"type":["object"],"additionalProperties":false,"required":["sessionId","running"],"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"running":{"type":["boolean"]},"runningSinceMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"plan":{"$ref":"SessionPlanProgress"},"questions":{"type":["array"],"maxItems":16,"items":{"$ref":"SessionQuestionEntry"}}}}',
  SessionMcpTool:
    '{"type":["object"],"additionalProperties":false,"properties":{"server":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"tool":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"resourceUri":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"argumentsJson":{"type":["string"],"maxLength":32768,"x-utf8MaxBytes":32768}},"required":["server","tool"]}',
  SessionMessage:
    '{"type":["object"],"additionalProperties":false,"properties":{"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"turn":{"type":["integer"],"minimum":0,"maximum":4294967295},"userText":{"type":["string"],"minLength":0,"maxLength":65536,"x-utf8MaxBytes":65536},"retried":{"type":["boolean"]},"resumedFrom":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"resumeAttempt":{"type":["integer"],"minimum":1,"maximum":255},"retryOwed":{"type":["boolean"]},"notSent":{"type":["boolean"]},"retryAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"attachments":{"type":["array"],"maxItems":10,"items":{"$ref":"ImageAttachment"}},"uploads":{"type":["array"],"maxItems":10,"items":{"$ref":"UploadedFileAttachment"}},"files":{"type":["array"],"maxItems":10,"items":{"$ref":"LinkedFile"}},"artifact":{"$ref":"SessionArtifactReference"},"personWords":{"type":["array"],"items":{"$ref":"SessionPersonWords"},"minItems":1,"maxItems":4},"mcpApp":{"$ref":"SessionMessageMcpApp"},"agent":{"$ref":"SessionAgentSource"},"plugin":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"status":{"$ref":"SessionMessageStatus"},"error":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"authenticationRequired":{"type":["boolean"]},"requiredWorkFailed":{"type":["boolean"]},"usageLimit":{"$ref":"SessionUsageLimit"},"budgetExhausted":{"$ref":"SessionBudgetExhausted"},"turnFacts":{"$ref":"SessionTurnFacts"},"steeringTarget":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"parts":{"type":["array"],"maxItems":4096,"items":{"$ref":"SessionPart"}},"steeringOffset":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"startsAt":{"$ref":"SessionPartPosition"},"plan":{"$ref":"SessionAgentPlan"}},"required":["turnId","turn","userText","attachments","files","status","parts"]}',
  SessionMessageDelivery: '{"type":["string"],"enum":["record_only","next_turn"]}',
  SessionMessageMcpApp:
    '{"type":["object"],"additionalProperties":false,"properties":{"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"toolId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"server":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"tool":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}},"required":["turnId","toolId","server","tool"]}',
  SessionMessageReceipt:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"messageId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"acceptedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"deliveryState":{"$ref":"SessionMessageState"},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"retiredReason":{"$ref":"SessionMessageRetiredReason"}},"required":["requestId","messageId","acceptedAtMs","deliveryState"]}',
  SessionMessageRetiredReason:
    '{"type":["string"],"enum":["expired","permission_lost","withdrawn"]}',
  SessionMessageState:
    '{"type":["string"],"enum":["recorded","pending","assigned","retired"]}',
  SessionMessageStatus:
    '{"type":["string"],"enum":["queued","running","completed","cancelled","failed","injected","unresolved"]}',
  SessionMutationResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]}},"required":["requestId","applied"]}',
  SessionNote:
    '{"type":["object"],"additionalProperties":false,"properties":{"messageId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"text":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192},"acceptedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"delivery":{"$ref":"SessionMessageDelivery"},"deliveryState":{"$ref":"SessionMessageState"},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"retiredReason":{"$ref":"SessionMessageRetiredReason"},"afterTurnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"author":{"$ref":"SessionNoteAuthor"}},"required":["messageId","text","acceptedAtMs","delivery","deliveryState","author"]}',
  SessionNoteAuthor:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"SessionNoteAuthorKind"},"surface":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"person":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"personName":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":256},"you":{"type":["boolean"]},"agent":{"$ref":"SessionAgentSource"}},"required":["kind","surface"]}',
  SessionNoteAuthorKind: '{"type":["string"],"enum":["owner","grant","agent"]}',
  SessionNoticeKind: '{"type":["string"],"enum":["review","hook","deadline"]}',
  SessionObserveCursor:
    '{"type":["object"],"additionalProperties":false,"properties":{"incarnation":{"type":["string"],"minLength":1,"x-utf8MaxBytes":128},"boundary":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"creation":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"id":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"owner":{"$ref":"WorkOwner"}},"required":["incarnation","boundary","creation","id"]}',
  SessionPart:
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"kind":{"type":["string"],"enum":["text","thought","tool","local_notice"]},"text":{"type":["string"],"maxLength":65536,"x-utf8MaxBytes":65536},"toolId":{"type":["string"],"maxLength":256,"x-utf8MaxBytes":256},"noticeId":{"type":["string"],"maxLength":20,"x-utf8MaxBytes":20,"pattern":"^[1-9][0-9]{0,19}$|^$"},"noticeKind":{"$ref":"SessionNoticeKind"},"messageId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["offset","kind","text","toolId","noticeId"]}',
  SessionPartPosition:
    '{"type":["object"],"additionalProperties":false,"properties":{"part":{"type":["integer"],"minimum":0,"maximum":4294967295},"byte":{"type":["integer"],"minimum":0,"maximum":4294967295}},"required":["part","byte"]}',
  SessionPending:
    '{"type":["object"],"additionalProperties":false,"properties":{"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"text":{"type":["string"],"minLength":0,"maxLength":8192,"x-utf8MaxBytes":8192},"attachments":{"type":["array"],"maxItems":10,"items":{"$ref":"ImageAttachment"}},"uploads":{"type":["array"],"maxItems":10,"items":{"$ref":"UploadedFileAttachment"}},"files":{"type":["array"],"maxItems":10,"items":{"$ref":"LinkedFile"}},"mcpApp":{"$ref":"SessionMessageMcpApp"},"agent":{"$ref":"SessionAgentSource"},"plugin":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"mode":{"$ref":"SessionPendingMode"}},"required":["turnId","text","attachments","files","mode"]}',
  SessionPendingMode: '{"type":["string"],"enum":["queued","steering"]}',
  SessionPermission:
    '{"type":["object"],"additionalProperties":false,"properties":{"reviewId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"permissionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"toolId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"minLength":0,"maxLength":2048,"x-utf8MaxBytes":2048},"options":{"type":["array"],"items":{"$ref":"SessionPermissionOption"},"maxItems":64,"minItems":1},"toolName":{"type":["string"],"maxLength":256,"x-utf8MaxBytes":256},"origin":{"$ref":"SessionPermissionOrigin"},"ask":{"$ref":"SessionPermissionAsk"},"argumentsJson":{"type":["string"],"maxLength":33554432,"x-utf8MaxBytes":33554432},"deadline":{"$ref":"SessionPermissionDeadline"},"browser":{"$ref":"SessionBrowserAsk"},"publish":{"$ref":"SessionPublishAsk"}},"required":["reviewId","turnId","permissionId","toolId","title","options","toolName","argumentsJson","origin","ask"]}',
  SessionPermissionAsk: '{"type":["string"],"enum":["tool","message"]}',
  SessionPermissionDeadline:
    '{"type":["object"],"additionalProperties":false,"properties":{"waitMs":{"type":["integer"],"minimum":1,"maximum":86400000},"dueAtMs":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"effect":{"$ref":"SessionPermissionOptionEffect"},"reason":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f-\\\\u009f]*[^\\\\s\\\\u0000-\\\\u001f\\\\u007f-\\\\u009f][^\\\\u0000-\\\\u001f\\\\u007f-\\\\u009f]*$"},"stopsTurn":{"type":["boolean"]}},"required":["waitMs","dueAtMs","effect","reason","stopsTurn"],"allOf":[{"if":{"properties":{"effect":{"const":"allow"}},"required":["effect"]},"then":{"properties":{"stopsTurn":{"const":false}}}}]}',
  SessionPermissionOption:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"label":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"effect":{"$ref":"SessionPermissionOptionEffect"},"remembers":{"type":["boolean"]}},"required":["id","label","effect","remembers"]}',
  SessionPermissionOptionEffect: '{"type":["string"],"enum":["allow","deny"]}',
  SessionPermissionOrigin:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"SessionPermissionOriginKind"},"server":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"tool":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}},"required":["kind"]}',
  SessionPermissionOriginKind: '{"type":["string"],"enum":["harness","mcpApp"]}',
  SessionPersonWords:
    '{"type":["object"],"additionalProperties":false,"properties":{"turnId":{"type":["string"],"minLength":1,"maxLength":256},"text":{"type":["string"],"maxLength":8192}},"required":["turnId","text"]}',
  SessionPlace:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"work":{"$ref":"SessionWork"},"boxId":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"trouble":{"type":["string","null"],"minLength":1,"maxLength":2000},"told":{"type":["string","null"],"minLength":1,"maxLength":2000},"folderAsk":{"anyOf":[{"$ref":"SessionFolderAsk"},{"type":["null"]}]}},"required":["sessionId","work","boxId","trouble","told","folderAsk"]}',
  SessionPlaceList:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"SessionPlace"},"maxItems":500},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  SessionPlacesMoveResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"place":{"anyOf":[{"$ref":"SessionPlace"},{"type":["null"]}]},"stays":{"type":["string","null"],"minLength":1,"maxLength":2000}},"required":["place","stays"]}',
  SessionPlanProgress:
    '{"type":["object"],"additionalProperties":false,"properties":{"completed":{"type":["integer"],"minimum":0,"maximum":256},"inProgress":{"type":["integer"],"minimum":0,"maximum":256},"total":{"type":["integer"],"minimum":1,"maximum":256}},"required":["completed","inProgress","total"]}',
  SessionPlanStep:
    '{"type":["object"],"additionalProperties":false,"properties":{"text":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":800},"status":{"type":["string"],"enum":["pending","in_progress","done","failed","skipped"]},"note":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":800}},"required":["text","status"]}',
  SessionPublishAsk:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"title":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"kind":{"$ref":"PageKind"},"access":{"$ref":"PageAccess"},"name":{"type":["string"],"minLength":1,"maxLength":30,"pattern":"^[a-z0-9]+(-[a-z0-9]+)*$"},"together":{"type":["boolean"]},"pageId":{"$ref":"CloudPageId"},"url":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024,"pattern":"^https?://[^\\\\s\\"\\\\\\\\<>\\\\u0000-\\\\u001f\\\\u007f]+$"},"takenDown":{"type":["boolean"]},"note":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["artifactId","version","title","kind","access","together","takenDown"]}',
  SessionQuestion:
    '{"type":["object"],"additionalProperties":false,"properties":{"questionSetId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"questionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"message":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"questions":{"type":["array"],"maxItems":16,"items":{"$ref":"SessionAsked"}}},"required":["questionSetId","turnId","questionId","message","questions"]}',
  SessionQuestionEntry:
    '{"type":["object"],"additionalProperties":false,"properties":{"questionSetId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"message":{"type":["string"],"minLength":1,"maxLength":48,"x-utf8MaxBytes":48}},"required":["questionSetId","message"]}',
  SessionReceipt:
    '{"type":["object"],"additionalProperties":false,"properties":{"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"disposition":{"$ref":"SessionDisposition"}},"required":["turnId","disposition"]}',
  SessionReorderOutcome:
    '{"type":["string"],"enum":["applied","unchanged","queue_changed","priority_conflict"]}',
  SessionReviewEntry:
    '{"type":["object"],"additionalProperties":false,"properties":{"reviewId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"origin":{"type":["string"],"enum":["harness","mcpApp"]},"toolName":{"type":["string"],"maxLength":64,"x-utf8MaxBytes":64}},"required":["reviewId","origin","toolName"]}',
  SessionRow:
    '{"type":["object"],"additionalProperties":false,"required":["sessionId","title","preview","createdAtMs","updatedAtMs","archived"],"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"title":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"preview":{"type":["string","null"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"archived":{"type":["boolean"]},"projectId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"ask":{"$ref":"OwnerAsk"}}}',
  SessionRuntime:
    '{"type":["object"],"additionalProperties":false,"properties":{"model":{"type":["string"],"maxLength":4096,"x-utf8MaxBytes":4096},"provider":{"type":["string"],"maxLength":4096,"x-utf8MaxBytes":4096},"workspace":{"type":["string"],"maxLength":4096,"x-utf8MaxBytes":4096},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"modelName":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"contextWindowTokens":{"type":["integer"],"minimum":1,"maximum":4294967295},"reasoning":{"type":["boolean"]}},"required":["model","provider","workspace","agent","modelName","contextWindowTokens","reasoning"]}',
  SessionSandbox:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["asleep","waking","awake","sleeping","unavailable"]},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sinceMs":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"wakeBudgetMs":{"type":["integer"],"minimum":1,"maximum":600000}},"required":["state","generation","sinceMs"]}',
  SessionSelectionErrorDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"selectionOutcome":{"$ref":"SessionSelectionOutcome"}},"required":["selectionOutcome"]}',
  SessionSelectionOutcome: '{"type":["string"],"enum":["notApplied"]}',
  SessionSetup:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["running","ready","failed"]},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"steps":{"type":["array"],"minItems":1,"maxItems":8,"items":{"$ref":"SessionSetupStep"}}},"required":["state","steps"]}',
  SessionSetupStep:
    '{"type":["object"],"additionalProperties":false,"properties":{"step":{"type":["string"],"enum":["creating","waking","installing","connecting","starting"]},"startedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"endedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["step","startedAtMs"]}',
  SessionShare:
    '{"type":["object"],"additionalProperties":false,"properties":{"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"capabilities":{"type":["array"],"minItems":1,"maxItems":3,"uniqueItems":true,"items":{"$ref":"SessionCapability"}},"policy":{"$ref":"SessionToolPolicy"},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"grantedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["credentialId","capabilities","revision","grantedAtMs"]}',
  SessionSharesCursor:
    '{"type":["object"],"additionalProperties":false,"properties":{"grantedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"credentialId":{"type":["string"],"minLength":1,"maxLength":256}},"required":["grantedAtMs","credentialId"]}',
  SessionStartupFailure:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"$ref":"SessionStartupFailureCode"},"message":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"exit":{"$ref":"SessionAgentExit"}},"required":["code","message"]}',
  SessionStartupFailureCode:
    '{"type":["string"],"enum":["audit","provider","storage","cleanup","agent_unavailable","context_not_restored","agent_exited"]}',
  SessionSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"title":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"preview":{"type":["string","null"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"running":{"type":["boolean"]},"runningSinceMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"plan":{"$ref":"SessionPlanProgress"},"archived":{"type":["boolean"]},"projectId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"ask":{"$ref":"OwnerAsk"},"questions":{"type":["array"],"maxItems":16,"items":{"$ref":"SessionQuestionEntry"}}},"required":["sessionId","title","preview","createdAtMs","updatedAtMs","running","archived"]}',
  SessionTool:
    '{"type":["object"],"additionalProperties":false,"properties":{"backgroundTaskId":{"type":["string"],"minLength":1,"maxLength":128,"pattern":"^[A-Za-z0-9_-]+$"},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"toolId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"minLength":0,"maxLength":2048,"x-utf8MaxBytes":2048},"kind":{"type":["string"],"enum":["","read","edit","search","fetch","execute","think","delete","move","switch_mode","other"]},"status":{"type":["string"],"minLength":0,"maxLength":64,"x-utf8MaxBytes":64},"details":{"type":["string"],"maxLength":16384,"x-utf8MaxBytes":16384},"input":{"type":["string"],"maxLength":32768,"x-utf8MaxBytes":32768},"mcp":{"$ref":"SessionMcpTool"},"structuredContent":{"type":["string"],"maxLength":16384,"x-utf8MaxBytes":16384},"nativeHooks":{"$ref":"NativeHooksChoice"},"startedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"endedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"changes":{"type":["array"],"maxItems":16,"items":{"$ref":"SessionToolChange"}},"changesCut":{"type":["boolean"]},"steps":{"type":["array"],"maxItems":32,"items":{"$ref":"SessionToolStep"}},"stepsCut":{"type":["boolean"]}},"required":["turnId","toolId","title","kind","status","details","input"]}',
  SessionToolChange:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"before":{"type":["string"],"maxLength":7000,"x-utf8MaxBytes":7000},"after":{"type":["string"],"maxLength":7000,"x-utf8MaxBytes":7000},"cut":{"type":["boolean"]}},"required":["path","after","cut"]}',
  SessionToolPolicy:
    '{"type":["object"],"additionalProperties":false,"properties":{"preset":{"$ref":"SessionToolPreset"},"allow":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":48,"x-utf8MaxBytes":48}},"deny":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":48,"x-utf8MaxBytes":48}}},"required":[]}',
  SessionToolPreset:
    '{"type":["string"],"enum":["read_only_tools","no_shell","ask_everything","all"]}',
  SessionToolStep:
    '{"type":["object"],"additionalProperties":false,"properties":{"toolId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"minLength":0,"maxLength":2048,"x-utf8MaxBytes":2048},"kind":{"type":["string"],"enum":["","read","edit","search","fetch","execute","think","delete","move","switch_mode","other"]},"status":{"type":["string"],"minLength":0,"maxLength":64,"x-utf8MaxBytes":64},"startedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"endedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["toolId","title","kind","status"]}',
  SessionTurnFacts:
    '{"type":["object"],"additionalProperties":false,"properties":{"initiatorId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"owningGroupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"payerKind":{"type":["string"],"enum":["team","organization"]},"payerId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"payerFallback":{"type":["boolean"]},"profileId":{"type":["string"],"pattern":"^pf_[a-z2-7]{10}$","minLength":13,"maxLength":13},"profileRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["initiatorId","owningGroupId","payerKind","payerId","payerFallback","profileId","profileRevision"]}',
  SessionUnreadable:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]*)$"},"afterTurnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["id"]}',
  SessionUsageLimit:
    '{"type":["object"],"additionalProperties":false,"properties":{"provider":{"type":["string"],"enum":["claude","codex","antigravity"]},"recovery":{"type":["string"],"enum":["timed_reset","user_action","unknown"]},"resetsAtMs":{"type":["integer"],"minimum":1704067200000,"maximum":4102444800000},"autoResuming":{"type":["boolean"]},"planName":{"type":["string"],"minLength":1,"maxLength":80},"upgradeUrl":{"type":["string"],"maxLength":512,"x-utf8MaxBytes":512,"pattern":"^https://[A-Za-z0-9.-]+(?::[0-9]{1,5})?(?:[/?#][!-~]*)?$"}},"required":["provider","recovery"]}',
  SessionView:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"revision":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"serverNowMs":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"messages":{"type":["array"],"items":{"$ref":"SessionMessage"},"maxItems":128},"pending":{"type":["array"],"items":{"$ref":"SessionPending"},"maxItems":128},"permissions":{"type":["array"],"items":{"$ref":"SessionReviewEntry"},"maxItems":144},"tools":{"type":["array"],"items":{"$ref":"SessionTool"},"maxItems":128},"plan":{"$ref":"SessionAgentPlan"},"capabilities":{"$ref":"SessionCapabilities"},"lifecycle":{"$ref":"SessionLifecycle"},"truncated":{"type":["boolean"]},"earlier":{"type":["boolean"]},"interactionViewError":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"queueComplete":{"type":["boolean"]},"transcriptState":{"type":["string"],"enum":["not_loaded","partial","complete_empty","complete","stale","unknown"]},"runtime":{"$ref":"SessionRuntime"},"setup":{"type":["array"],"maxItems":2,"items":{"$ref":"SessionSetup"}},"companions":{"type":["array"],"maxItems":8,"items":{"$ref":"SessionCompanion"}},"lease":{"$ref":"SessionLease"},"artifacts":{"type":["array"],"items":{"$ref":"SessionArtifact"},"maxItems":64},"artifactsTotal":{"type":["integer"],"minimum":0,"maximum":4294967295},"artifactsUnread":{"type":["boolean"]},"notes":{"type":["array"],"items":{"$ref":"SessionNote"},"maxItems":64},"handoffs":{"type":["array"],"items":{"$ref":"SessionHandoff"},"maxItems":256},"unreadable":{"type":["array"],"items":{"$ref":"SessionUnreadable"},"maxItems":32},"unreadableTruncated":{"type":["boolean"]},"title":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"questions":{"type":["array"],"maxItems":8,"items":{"$ref":"SessionQuestionEntry"}},"approvalMode":{"$ref":"ApprovalMode"},"approvalModes":{"type":["array"],"items":{"$ref":"ApprovalModeChoice"},"maxItems":3},"approvalModeChange":{"$ref":"ApprovalModeChange"},"modelChange":{"$ref":"ModelChange"},"usageLimitAutoContinue":{"type":["boolean"]},"modelChangeEffect":{"$ref":"ModelChangeEffect"},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"sideOf":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"postsOnly":{"type":["boolean"],"const":true},"sandbox":{"$ref":"SessionSandbox"}},"required":["sessionId","revision","serverNowMs","messages","pending","permissions","tools","capabilities","lifecycle","truncated","earlier","queueComplete","transcriptState","title","questions","artifacts","artifactsTotal","notes","handoffs","unreadable","unreadableTruncated","approvalMode","approvalModes","agent","model"]}',
  SessionViewCursor:
    '{"type":["object"],"additionalProperties":false,"properties":{"incarnation":{"type":["string"],"minLength":1,"maxLength":128},"position":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20}},"required":["incarnation","position"]}',
  SessionViewFollowed:
    '{"type":["object"],"additionalProperties":false,"properties":{"cursor":{"$ref":"SessionViewCursor"},"view":{"$ref":"SessionView"}},"required":["cursor","view"]}',
  SessionWork: '{"type":["string"],"enum":["here","going","there","returning"]}',
  SessionsGetActiveTurnResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"turnId":{"type":["string","null"],"minLength":1,"maxLength":256}},"required":["sessionId","turnId"]}',
  SessionsGetCatalogEntryResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"pass":{"$ref":"CataloguePass"},"descriptor":{"$ref":"CatalogueDescriptor"},"entry":{"$ref":"CatalogueDescriptor"},"payload":{"type":["string"],"pattern":"^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$","maxLength":1398104}},"required":["pass","descriptor","entry","payload"]}',
  SessionsGetCatalogHeadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"scope":{"$ref":"RecordScope"},"head":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"}},"required":["scope","head"]}',
  SessionsGetNoteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"found":{"type":["boolean"]},"ofRequestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"messageId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"acceptedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"deliveryState":{"$ref":"SessionMessageState"},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"retiredReason":{"$ref":"SessionMessageRetiredReason"}},"required":["found","ofRequestId"]}',
  SessionsGetReceiptResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"found":{"type":["boolean"]},"ofRequestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"stage":{"$ref":"SessionCommandStage"},"outcome":{"$ref":"SessionCommandOutcome"}},"required":["found","ofRequestId"]}',
  SessionsGetRecordsHeadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"scope":{"$ref":"RecordScope"},"head":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20}},"required":["scope","head"]}',
  SessionsGetWebhookCursorResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"scope":{"$ref":"RecordScope"},"position":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20},"resetRequired":{"type":["boolean"]},"requestId":{"type":["string","null"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"observedSourceHead":{"$ref":"SessionsGetRecordsHeadResult"}},"required":["scope","position","resetRequired","requestId"]}',
  SessionsListAllResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"SessionSummary"},"maxItems":256},"complete":{"type":["boolean"]},"next":{"$ref":"SessionObserveCursor"}},"required":["items","complete"]}',
  SessionsListCatalogResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"request":{"$ref":"CatalogueManifestRequest"},"items":{"type":["array"],"items":{"$ref":"CatalogueDescriptor"},"maxItems":256},"hasMore":{"type":["boolean"]}},"required":["request","items","hasMore"]}',
  SessionsListDecisionsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":100,"items":{"$ref":"OwnerDecision"}},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  SessionsListFollowed:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"rows":{"type":["array"],"items":{"$ref":"SessionRow"},"maxItems":500},"removed":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"live":{"$ref":"SessionsLive"},"shared":{"$ref":"SessionsShared"}}}',
  SessionsListRecordsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"request":{"$ref":"RecordPageRequest"},"items":{"type":["array"],"minItems":1,"maxItems":16,"items":{"$ref":"RecordWireRecord"}}},"required":["request","items"]}',
  SessionsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"SessionSummary"},"maxItems":500},"complete":{"type":["boolean"]},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sharedSessionIds":{"type":["array"],"items":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"maxItems":256,"uniqueItems":true}},"required":["items","complete","serverNowMs"]}',
  SessionsLive:
    '{"type":["object"],"additionalProperties":false,"required":["part","of","serverNowMs","sessions"],"properties":{"part":{"type":["integer"],"minimum":0,"maximum":4095},"of":{"type":["integer"],"minimum":1,"maximum":4096},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sessions":{"type":["array"],"items":{"$ref":"SessionLive"},"maxItems":500}}}',
  SessionsReorderTurnsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"outcome":{"$ref":"SessionReorderOutcome"}},"required":["requestId","outcome"]}',
  SessionsResetSandboxResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"sandbox":{"$ref":"SessionSandbox"}},"required":["requestId","sandbox"]}',
  SessionsResetWebhookCursorResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"receiptId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"scope":{"$ref":"RecordScope"},"position":{"type":["string"],"const":"0"},"appliedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["requestId","receiptId","scope","position","appliedAtMs"]}',
  SessionsSetAgentResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]},"approvalMode":{"$ref":"ApprovalMode"}},"required":["requestId","applied"],"if":{"properties":{"applied":{"const":true}}},"then":{"required":["approvalMode"]},"else":{"not":{"required":["approvalMode"]}}}',
  SessionsSetApprovalModeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"mode":{"$ref":"ApprovalMode"}},"required":["requestId","mode"]}',
  SessionsSetModelResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"approvalMode":{"$ref":"ApprovalMode"},"effect":{"$ref":"ModelChangeEffect"}},"required":["requestId","model","approvalMode","effect"]}',
  SessionsShared:
    '{"type":["object"],"additionalProperties":false,"required":["part","of","complete","sessions"],"properties":{"part":{"type":["integer"],"minimum":0,"maximum":4095},"of":{"type":["integer"],"minimum":1,"maximum":4096},"complete":{"type":["boolean"]},"sessions":{"type":["array"],"items":{"$ref":"SessionSummary"},"maxItems":500}}}',
  ShareAccessLevel: '{"type":["string"],"enum":["read","comment","use"]}',
  ShareCandidateOrganization:
    '{"type":["object"],"additionalProperties":false,"properties":{"organization":{"$ref":"DirectoryOrganization"},"people":{"type":["array"],"maxItems":128,"items":{"$ref":"ShareCandidatePerson"}},"teams":{"type":["array"],"maxItems":256,"items":{"$ref":"ShareCandidateOutsideTeam"}}},"required":["organization","people","teams"]}',
  ShareCandidateOutsideTeam:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["id","name"]}',
  ShareCandidatePerson:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"name":{"$ref":"PersonName"}},"required":["id","name"]}',
  ShareCandidateTeam:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"people":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["id","name","people"]}',
  ShareChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["requestId","applied"]}',
  ShareOfferView:
    '{"type":["object"],"additionalProperties":false,"properties":{"offerId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"gatewayKey":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64,"x-utf8MaxBytes":64},"relay":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"from":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"subject":{"$ref":"OfferSubject"},"title":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"offeredAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["offerId","gatewayKey","from","subject","offeredAtMs"]}',
  ShareOffersCreateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"offerId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"required":["offerId"]}',
  ShareOffersListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":1024,"items":{"$ref":"ShareOfferView"}}},"required":["items"]}',
  ShareReceivedCursor:
    '{"type":["object"],"additionalProperties":false,"properties":{"resource":{"$ref":"SharedResourceRef"},"subject":{"$ref":"ShareSubjectRef"}},"required":["resource","subject"]}',
  ShareSubjectRef:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"type":["string"],"enum":["person","group"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"organizationId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["kind","id"]}',
  ShareView:
    '{"type":["object"],"additionalProperties":false,"properties":{"resource":{"$ref":"SharedResourceRef"},"owner":{"$ref":"WorkOwner"},"title":{"type":["string"],"maxLength":512,"x-utf8MaxBytes":512},"lead":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"subject":{"$ref":"ShareSubjectRef"},"access":{"$ref":"ShareAccessLevel"},"endsAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sharedBy":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"sharedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["resource","subject","access","sharedBy","sharedAtMs","revision"]}',
  SharedResourceRef:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"type":["string"],"enum":["project","session","issue"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["kind","id"]}',
  SharesGetCandidatesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"people":{"type":["array"],"maxItems":128,"items":{"$ref":"OwnerPerson"}},"teams":{"type":["array"],"maxItems":256,"items":{"$ref":"ShareCandidateTeam"}},"elsewhere":{"type":["array"],"maxItems":256,"items":{"$ref":"ShareCandidateOrganization"}},"complete":{"type":["boolean"]}},"required":["people","teams","complete"]}',
  SharesListReceivedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":32,"items":{"$ref":"ShareView"}},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"next":{"$ref":"ShareReceivedCursor"}},"required":["items","serverNowMs"]}',
  SharesListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":64,"items":{"$ref":"ShareView"}},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["items","serverNowMs"]}',
  SharesListSessionsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":200,"items":{"$ref":"SessionSummary"}},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  Simulator:
    '{"type":["object"],"additionalProperties":false,"properties":{"simulatorId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{12}$"},"name":{"type":["string"],"maxLength":1024},"system":{"type":["string"],"maxLength":64},"power":{"$ref":"SimulatorPower"}},"required":["simulatorId","name","system","power"]}',
  SimulatorElement:
    '{"type":["object"],"additionalProperties":false,"properties":{"elementId":{"type":["string"],"minLength":1,"maxLength":64},"role":{"type":["string"],"maxLength":256},"label":{"type":["string"],"maxLength":2048},"value":{"type":["string"],"maxLength":2048},"enabled":{"type":["boolean"]},"x":{"type":["integer"],"minimum":0,"maximum":10000},"y":{"type":["integer"],"minimum":0,"maximum":10000},"width":{"type":["integer"],"minimum":0,"maximum":10000},"height":{"type":["integer"],"minimum":0,"maximum":10000}},"required":["elementId","role","enabled","x","y","width","height"]}',
  SimulatorPicture:
    '{"type":["object"],"additionalProperties":false,"properties":{"mediaType":{"type":["string"],"enum":["image/jpeg"]},"data":{"type":["string"],"minLength":1,"maxLength":65536}},"required":["mediaType","data"]}',
  SimulatorPower: '{"type":["string"],"enum":["off","starting","on","stopping"]}',
  SimulatorScreen:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"SimulatorElement"},"maxItems":2000},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  Simulators:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"Simulator"},"maxItems":200},"complete":{"type":["boolean"]},"missing":{"$ref":"SimulatorsMissing"},"install":{"$ref":"SimulatorsInstall"},"freeMegabytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["items","complete"]}',
  SimulatorsInstall:
    '{"type":["object"],"additionalProperties":false,"properties":{"part":{"$ref":"SimulatorsPart"},"percent":{"type":["integer"],"minimum":0,"maximum":100},"failed":{"type":["string"],"maxLength":2400}},"required":["part"]}',
  SimulatorsMissing:
    '{"type":["string"],"enum":["mac","silicon","macos","xcode","xcode_opened","system","phone","node","helper"]}',
  SimulatorsPart: '{"type":["string"],"enum":["system","phone","helper"]}',
  StepAgent:
    '{"type":["object"],"additionalProperties":false,"required":["step"],"properties":{"step":{"$ref":"WorkStep"},"suggested":{"$ref":"StepPick"},"picked":{"$ref":"StepPick"},"used":{"$ref":"StepPick"}}}',
  StepAgents:
    '{"type":["object"],"additionalProperties":false,"required":["projectId","steps"],"properties":{"projectId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"steps":{"type":["array"],"items":{"$ref":"StepAgent"},"minItems":5,"maxItems":5}}}',
  StepPick:
    '{"type":["object"],"additionalProperties":false,"required":["agent","model"],"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"effort":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32}}}',
  TabKind:
    '{"type":["string"],"enum":["page","session","artifact","view","browser","terminal","artifacts","sessions","newSession"]}',
  TeamConnector:
    '{"type":["object"],"additionalProperties":false,"properties":{"connectorId":{"type":["string"],"pattern":"^cn_[a-z2-7]{10}$","minLength":13,"maxLength":13},"ownerId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"kind":{"$ref":"ConnectorKind"},"name":{"type":["string"],"minLength":1,"maxLength":80},"url":{"type":["string"],"maxLength":2048},"installationId":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"status":{"$ref":"ConnectorStatus"},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"attachedTo":{"type":["array"],"maxItems":256,"items":{"type":["string"],"pattern":"^pf_[a-z2-7]{10}$","minLength":13,"maxLength":13}}},"required":["connectorId","ownerId","kind","name","status","attachedTo"]}',
  TeamProfileModel:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"enum":["claude","codex"]},"modelId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"displayName":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["agent","modelId","displayName"]}',
  TerminalId:
    '{"type":["string"],"minLength":34,"maxLength":34,"pattern":"^t_[0-9a-f]{32}$"}',
  TerminalListed:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminals":{"type":["array"],"maxItems":64,"items":{"$ref":"TerminalSummary"}}},"required":["terminals"]}',
  TerminalOutput:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"},"viewId":{"$ref":"TerminalViewId"},"message":{"type":["string"],"minLength":2,"maxLength":60000,"x-utf8MaxBytes":60000}},"required":["terminalId","viewId","message"]}',
  TerminalProgramStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["idle","working","done","blocked","error"]},"kind":{"type":["string"],"enum":["permission","question","auth"]},"progress":{"type":["integer"],"minimum":0,"maximum":100},"app":{"type":["string"],"minLength":1,"maxLength":32},"title":{"type":["string"],"minLength":1,"maxLength":192,"x-utf8MaxBytes":192},"msg":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["state","updatedAtMs"]}',
  TerminalResumeRule:
    '{"type":["object"],"additionalProperties":false,"properties":{"program":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"folder":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"args":{"type":["array"],"maxItems":16,"items":{"type":["string"],"maxLength":1024,"x-utf8MaxBytes":1024}},"action":{"type":["string"],"enum":["allow","never"]}},"required":["program","action"]}',
  TerminalResumeState:
    '{"type":["object"],"additionalProperties":false,"properties":{"settings":{"$ref":"TerminalsSetResumeSettingsParams"},"saved":{"type":["array"],"maxItems":64,"items":{"$ref":"TerminalSavedProgram"}},"more":{"type":["boolean"]}},"required":["settings","saved","more"]}',
  TerminalSavedProgram:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"command":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"folder":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"savedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"comesBack":{"type":["boolean"]},"open":{"type":["boolean"]}},"required":["terminalId","title","command","savedAtMs","comesBack","open"]}',
  TerminalSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"kind":{"type":["string"],"enum":["shell","run"]},"projectId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"ofRequestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"folder":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"shell":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"runsOn":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"startedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"state":{"type":["string"],"enum":["running","exited"]},"exitStatus":{"type":["integer"],"minimum":-2147483648,"maximum":2147483647},"endedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"programStatus":{"$ref":"TerminalProgramStatus"},"resumeCommand":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"resumedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["terminalId","title","kind","ofRequestId","folder","shell","runsOn","startedAtMs","state"]}',
  TerminalViewId:
    '{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"}',
  TerminalsGetTextResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"start":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lines":{"type":["array"],"maxItems":500,"items":{"type":["string"]}},"total":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["start","lines","total"]}',
  TerminalsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":64,"items":{"$ref":"TerminalSummary"}}},"required":["items"]}',
  TerminalsOpenResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"terminal":{"$ref":"TerminalSummary"}},"required":["terminal"]}',
  TerminalsSetResumeSettingsParams:
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"rules":{"type":["array"],"maxItems":64,"items":{"$ref":"TerminalResumeRule"}}},"required":["enabled","rules"]}',
  TranscriptAttachment:
    '{"type":["object"],"additionalProperties":false,"properties":{"attachmentId":{"type":["string"],"maxLength":71,"minLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mediaType":{"type":["string"],"maxLength":256},"size":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"name":{"type":["string"],"maxLength":1024}},"required":["attachmentId","mediaType","size"]}',
  TranscriptAttachmentRange:
    '{"type":["object"],"additionalProperties":false,"properties":{"attachmentId":{"type":["string"],"maxLength":71,"minLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mediaType":{"type":["string"],"maxLength":256},"size":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"offset":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"data":{"type":["string"],"maxLength":32768},"nextOffset":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["attachmentId","mediaType","size","offset","data"]}',
  TranscriptPage:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"rootSessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"parentSessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"omittedTurns":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"items":{"type":["array"],"items":{"$ref":"TranscriptTurn"},"maxItems":50},"next":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["sessionId","rootSessionId","omittedTurns","items"]}',
  TranscriptTool:
    '{"type":["object"],"additionalProperties":false,"properties":{"toolId":{"type":["string"],"maxLength":32768},"title":{"type":["string"],"maxLength":32768},"status":{"type":["string"],"maxLength":32768},"input":{"type":["string"],"maxLength":32768},"details":{"type":["string"],"maxLength":32768}},"required":["toolId","title","status","input","details"]}',
  TranscriptTurn:
    '{"type":["object"],"additionalProperties":false,"properties":{"turn":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"turnId":{"type":["string"],"maxLength":32768},"said":{"type":["string"],"maxLength":32768},"reply":{"type":["string"],"maxLength":32768},"tools":{"type":["array"],"items":{"$ref":"TranscriptTool"},"maxItems":100},"attachments":{"type":["array"],"items":{"$ref":"TranscriptAttachment"},"maxItems":100},"personWords":{"type":["array"],"items":{"$ref":"SessionPersonWords"},"minItems":1,"maxItems":4},"clipped":{"type":["boolean"]}},"required":["turn","said","reply","clipped"]}',
  TurnFollowed:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"TurnState"},"turnId":{"type":["string"],"minLength":1,"maxLength":256},"outcome":{"$ref":"TurnOutcome"},"text":{"type":["string"]}},"required":["state"]}',
  TurnOutcome:
    '{"type":["string"],"enum":["completed","output_limit","request_limit","refused","cancelled","failed"]}',
  TurnState: '{"type":["string"],"enum":["working","waiting_for_person","ended"]}',
  UploadedFileAttachment:
    '{"type":["object"],"additionalProperties":false,"properties":{"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mediaType":{"type":["string"],"minLength":3,"maxLength":127,"pattern":"^[a-z0-9][a-z0-9!#$&^_.+-]*/[a-z0-9][a-z0-9!#$&^_.+-]*$"},"size":{"type":["integer"],"minimum":1,"maximum":67108864},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^/\\\\\\\\\\\\u0000-\\\\u001f\\\\u007f-\\\\u009f]+$"}},"required":["digest","mediaType","size","name"]}',
  UsageGetSummaryResult:
    '{"type":["object"],"additionalProperties":false,"required":["from","to","asOfMs","reconciledThrough","rows","total"],"properties":{"from":{"type":["string"]},"to":{"type":["string"]},"asOfMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"reconciledThrough":{"type":["string","null"]},"unattributedMicros":{"$ref":"CostMicros"},"rows":{"type":["array"],"maxItems":1000,"items":{"$ref":"UsageRow"}},"total":{"$ref":"UsageRow"},"next":{"type":["string"],"minLength":1,"maxLength":512}}}',
  UsageListModelRequestsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":500,"items":{"$ref":"ModelUsageRow"}},"next":{"type":["string"],"maxLength":512}},"required":["items"]}',
  UsageRow:
    '{"type":["object"],"additionalProperties":false,"required":["subject","costMicros","requests","turns","sessionsActive","sessionsCreated","issuesCreated","issuesClosed"],"properties":{"subject":{"$ref":"BudgetScopeRef"},"costMicros":{"$ref":"CostMicros"},"requests":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"turns":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sessionsActive":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sessionsCreated":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"issuesCreated":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"issuesClosed":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  VaultPassphraseChangeState: '{"type":["string"],"enum":["locked"]}',
  VaultPassphraseChangeStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"VaultPassphraseChangeState"}},"required":["state"]}',
  VaultRecoveryCode:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"],"minLength":1,"maxLength":256}},"required":["code"]}',
  VaultState: '{"type":["string"],"enum":["unconfigured","locked","unlocked"]}',
  VaultStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"VaultState"},"shortPassword":{"type":["boolean"]},"retryAfterSeconds":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"recoveryCodeSetAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["state","shortPassword","retryAfterSeconds"]}',
  VisitorOffer:
    '{"type":["object"],"additionalProperties":false,"properties":{"organization":{"$ref":"DirectoryOrganization"},"subject":{"$ref":"ShareSubjectRef"},"offerRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["organization","subject","offerRevision"]}',
  VisitorsAttestResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"statement":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"untilMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"origin":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["statement","untilMs","origin","serverNowMs"]}',
  VisitorsListOffersResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":256,"items":{"$ref":"VisitorOffer"}},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"complete":{"type":["boolean"]}},"required":["items","serverNowMs","complete"]}',
  VoiceCall:
    '{"type":["object"],"additionalProperties":false,"properties":{"transport":{"$ref":"VoiceTransport"},"callUrl":{"type":["string"],"minLength":1,"maxLength":2048},"clientSecret":{"type":["string"],"minLength":1,"maxLength":4096},"expiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"model":{"type":["string"],"minLength":1,"maxLength":128},"grantId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"leaseExpiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["transport","callUrl","clientSecret","expiresAtMs","model"]}',
  VoiceCallToolResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"text":{"type":["string"],"maxLength":16384,"x-utf8MaxBytes":16384},"next":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["text"]}',
  VoiceRenewCallResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"expiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["expiresAtMs"]}',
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
  WebhooksCreateResult:
    '{"type":["object"],"additionalProperties":false,"required":["hook","signatureHeader"],"properties":{"hook":{"$ref":"NessaCloudHookSummary"},"signingSecret":{"type":["string"],"minLength":64,"maxLength":64,"x-utf8MaxBytes":64},"signatureHeader":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}}}',
  WindowAnswerResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"settled":{"type":["boolean"]}},"required":["settled"]}',
  WindowAsk:
    '{"type":["object"],"additionalProperties":false,"properties":{"windowId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"commandId":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"action":{"$ref":"WorkspaceAction"}},"required":["windowId","commandId","action"]}',
  WindowOpenTabResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"opens":{"type":["array"],"minItems":1,"maxItems":9,"items":{"$ref":"TabKind"}}},"required":["opens"]}',
  WindowPublishResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"applied":{"type":["boolean"]}},"required":["revision","applied"]}',
  WindowShowResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ReferenceKind"},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["kind","sessionId"]}',
  WorkOwner:
    '{"type":["object"],"additionalProperties":false,"required":["kind","id"],"properties":{"kind":{"type":["string"],"enum":["person","group"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  WorkStep:
    '{"type":["string"],"enum":["planning","plan_review","work","work_review","docs"]}',
  WorkflowForm:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":80},"steps":{"type":["array"],"maxItems":64,"items":{"$ref":"WorkflowStep"}},"links":{"type":["array"],"maxItems":192,"items":{"$ref":"WorkflowLink"}},"starts":{"$ref":"WorkflowStarts"}},"required":["name","steps","links"]}',
  WorkflowGap:
    '{"type":["object"],"additionalProperties":false,"properties":{"stepId":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"},"missing":{"$ref":"WorkflowMissing"}},"required":["stepId","missing"]}',
  WorkflowLink:
    '{"type":["object"],"additionalProperties":false,"properties":{"from":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"},"to":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"},"when":{"$ref":"WorkflowWay"}},"required":["from","to"]}',
  WorkflowMissing:
    '{"type":["string"],"enum":["nothing_after_start","nothing_leads_here","no_script","no_words","yes_leads_nowhere","no_leads_nowhere"]}',
  WorkflowPlace:
    '{"type":["object"],"additionalProperties":false,"properties":{"x":{"type":["integer"],"minimum":-32768,"maximum":32767},"y":{"type":["integer"],"minimum":-32768,"maximum":32767}},"required":["x","y"]}',
  WorkflowRun:
    '{"type":["object"],"additionalProperties":false,"properties":{"runId":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"},"workflowId":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"standing":{"$ref":"WorkflowRunStanding"},"tries":{"type":["integer"],"minimum":1,"maximum":4294967295},"startedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"dueAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"endedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"steps":{"type":["array"],"maxItems":64,"items":{"$ref":"WorkflowRunStep"}}},"required":["runId","workflowId","revision","standing","tries","startedAtMs","steps"]}',
  WorkflowRunStanding:
    '{"type":["string"],"enum":["running","stopping","done","failed","stopped"]}',
  WorkflowRunStep:
    '{"type":["object"],"additionalProperties":false,"properties":{"stepId":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"},"standing":{"$ref":"WorkflowStepStanding"},"way":{"$ref":"WorkflowWay"},"gave":{"type":["string"],"maxLength":240},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"failure":{"$ref":"WorkflowStepFailure"},"reason":{"type":["string"],"maxLength":400}},"required":["stepId","standing"]}',
  WorkflowRunSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"runId":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"},"standing":{"$ref":"WorkflowRunStanding"},"tries":{"type":["integer"],"minimum":1,"maximum":4294967295},"startedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"dueAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"endedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["runId","standing","tries","startedAtMs"]}',
  WorkflowRunsGetStepResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"json":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384}},"required":[]}',
  WorkflowRunsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"WorkflowRunSummary"}},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  WorkflowScheduleOff:
    '{"type":["string"],"enum":["not_allowed","unfinished","failing","daily_limit"]}',
  WorkflowStarts:
    '{"type":["object"],"additionalProperties":false,"properties":{"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"cron":{"type":["string"],"minLength":1,"maxLength":128},"timeZone":{"type":["string"],"minLength":1,"maxLength":64}},"required":[]}',
  WorkflowStep:
    '{"type":["object"],"additionalProperties":false,"properties":{"stepId":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"},"name":{"type":["string"],"minLength":1,"maxLength":80},"kind":{"$ref":"WorkflowStepKind"},"text":{"type":["string"],"maxLength":16384},"code":{"type":["string"],"maxLength":16384},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"place":{"$ref":"WorkflowPlace"}},"required":["stepId","name","kind"]}',
  WorkflowStepFailure:
    '{"type":["string"],"enum":["script_threw","script_too_slow","script_too_big","not_json","not_yes_or_no","gave_too_much","scripts_unavailable","agent_unavailable","agent_failed","broken"]}',
  WorkflowStepKind:
    '{"type":["string"],"enum":["start","script","agent","if","ask","stop"]}',
  WorkflowStepStanding:
    '{"type":["string"],"enum":["next","now","asking","done","passed_by","failed","cut_off"]}',
  WorkflowSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"workflowId":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"},"name":{"type":["string"]},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"changedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"starts":{"$ref":"WorkflowStarts"},"nextAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"off":{"$ref":"WorkflowScheduleOff"}},"required":["workflowId","name","revision","changedAtMs"]}',
  WorkflowWay: '{"type":["string"],"enum":["yes","no"]}',
  WorkflowsGetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"workflowId":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"form":{"$ref":"WorkflowForm"},"gaps":{"maxItems":256,"type":["array"],"items":{"$ref":"WorkflowGap"}},"nextAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"off":{"$ref":"WorkflowScheduleOff"}},"required":["workflowId","revision","form","gaps"]}',
  WorkflowsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"WorkflowSummary"}},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  WorkflowsRunScriptResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"json":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"failure":{"$ref":"WorkflowStepFailure"},"reason":{"type":["string"],"maxLength":400}},"required":[]}',
  WorkflowsSaveResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"gaps":{"maxItems":256,"type":["array"],"items":{"$ref":"WorkflowGap"}}},"required":["revision","gaps"]}',
  WorkspaceAction:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"WorkspaceActionKind"},"open":{"type":["boolean"]},"view":{"$ref":"WorkspaceView"},"widget":{"$ref":"WorkspaceWidget"},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"place":{"$ref":"WorkspaceOpenPlace"}},"required":["kind"]}',
  WorkspaceActionKind:
    '{"type":["string"],"enum":["sidebar","session_list","panel","panel_tab","show","open_session","focus_pane","close_pane"]}',
  WorkspaceArrangement: '{"type":["string"],"enum":["columns","sidebar"]}',
  WorkspaceColumn:
    '{"type":["object"],"additionalProperties":false,"properties":{"widthPercent":{"type":["integer"],"minimum":0,"maximum":100},"panes":{"type":["array"],"minItems":1,"maxItems":8,"items":{"$ref":"WorkspacePane"}}},"required":["widthPercent","panes"]}',
  WorkspaceControlResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"windowId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"changed":{"type":["boolean"]}},"required":["windowId","revision","changed"]}',
  WorkspaceOpenPlace: '{"type":["string"],"enum":["beside","right","below","here"]}',
  WorkspaceOpenWindow:
    '{"type":["object"],"additionalProperties":false,"properties":{"windowId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"window":{"$ref":"WorkspaceWindow"}},"required":["windowId","revision","window"]}',
  WorkspacePane:
    '{"type":["object"],"additionalProperties":false,"properties":{"heightPercent":{"type":["integer"],"minimum":0,"maximum":100},"focused":{"type":["boolean"]},"item":{"$ref":"WorkspacePaneItem"}},"required":["heightPercent","focused","item"]}',
  WorkspacePaneItem:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"WorkspacePaneKind"},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"widget":{"$ref":"WorkspaceWidget"},"plugin":{"$ref":"WorkspacePluginView"}},"required":["kind"]}',
  WorkspacePaneKind:
    '{"type":["string"],"enum":["session","draft","widget","terminal","plugin"]}',
  WorkspacePanel:
    '{"type":["object"],"additionalProperties":false,"properties":{"open":{"type":["boolean"]},"tabs":{"type":["array"],"minItems":0,"maxItems":16,"items":{"$ref":"WorkspaceWidget"}},"front":{"$ref":"WorkspaceWidget"}},"required":["open","tabs"]}',
  WorkspacePluginView:
    '{"type":["object"],"additionalProperties":false,"properties":{"pluginId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"view":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32,"pattern":"^[a-z0-9][a-z0-9_-]*$"}},"required":["pluginId","view"]}',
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
