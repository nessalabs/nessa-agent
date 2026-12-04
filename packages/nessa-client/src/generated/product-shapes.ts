/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
/** The name of a schema definition in productShapes. */
export type ProductShapeName =
  | "Agent37ErrorCode"
  | "Agent37SaveParams"
  | "Agent37Status"
  | "AgentInstallOffer"
  | "AgentInstallOptionsResult"
  | "AgentInstallParams"
  | "AgentInstallResult"
  | "AgentModelOption"
  | "AgentOption"
  | "AgentsListResult"
  | "AgentsListed"
  | "AgentsNativeHooks"
  | "AgentsSetNativeHooksParams"
  | "AgentsSetNativeHooksResult"
  | "AppCapability"
  | "AppPackage"
  | "AppPackageAsset"
  | "AppReview"
  | "AppServer"
  | "AppServerRuntime"
  | "AppTransfer"
  | "ApprovalMode"
  | "ApprovalModeChange"
  | "ApprovalModeChoice"
  | "AppsErrorCode"
  | "AppsInstallParams"
  | "AppsInstallResult"
  | "AppsInstalledResult"
  | "AppsIssueCredentialParams"
  | "AppsIssueCredentialResult"
  | "AppsPackageResult"
  | "AppsReadParams"
  | "AppsReviewParams"
  | "AppsRevokeCredentialsParams"
  | "AppsRevokeCredentialsResult"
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
  | "ArtifactReadParams"
  | "ArtifactReadResult"
  | "ArtifactUnpublishParams"
  | "AttachmentBeginParams"
  | "AttachmentBeginResult"
  | "AttachmentWriteParams"
  | "AttachmentWriteResult"
  | "BoatErrorCode"
  | "BoatRuntimeSelection"
  | "BoatSaveParams"
  | "BoatSignInState"
  | "BoatStatus"
  | "BrowserLoginCodeResult"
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
  | "ChannelListParams"
  | "ChannelListResult"
  | "ChannelPlace"
  | "ChannelSetCoordinatorParams"
  | "ChannelSetCoordinatorResult"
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
  | "CloudErrorCode"
  | "CompactionReportingSupport"
  | "ConversationAgentFeatures"
  | "ConversationAgentPlan"
  | "ConversationAgentSource"
  | "ConversationAnswerOption"
  | "ConversationAnswerParams"
  | "ConversationAnswerQuestionParams"
  | "ConversationArchiveParams"
  | "ConversationArtifact"
  | "ConversationAsked"
  | "ConversationAttachmentEvidenceFailure"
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
  | "ConversationDecisionSettingsParams"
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
  | "ConversationQuestion"
  | "ConversationQuestionChoice"
  | "ConversationQuestionEntry"
  | "ConversationQuestionReviewParams"
  | "ConversationQuestionReviewResult"
  | "ConversationReadEarlierParams"
  | "ConversationReadParams"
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
  | "ConversationReviewEntry"
  | "ConversationRevokePermissionRuleParams"
  | "ConversationRevokePermissionRuleResult"
  | "ConversationRuntime"
  | "ConversationSendParams"
  | "ConversationSetApprovalModeParams"
  | "ConversationSetApprovalModeResult"
  | "ConversationSetModelParams"
  | "ConversationSetModelResult"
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
  | "ConversationTool"
  | "ConversationToolChange"
  | "ConversationToolPolicy"
  | "ConversationToolPreset"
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
  | "CredentialIssueParams"
  | "CredentialListParams"
  | "CredentialListResult"
  | "CredentialRevokeParams"
  | "CredentialRevokeResult"
  | "DecisionSettings"
  | "DeviceDisk"
  | "DeviceMachine"
  | "DevicesListResult"
  | "DirectoryCapability"
  | "DirectoryGrant"
  | "DirectoryGrantsResult"
  | "DirectoryRevokeParams"
  | "DirectoryRevokeResult"
  | "DirectoryShareParams"
  | "DirectoryShareResult"
  | "ElicitationForwardingSupport"
  | "EmptyResult"
  | "ExistingCredentialResult"
  | "FileLines"
  | "FileRef"
  | "GithubAccount"
  | "GithubCode"
  | "GithubConnectEnd"
  | "GithubConnectState"
  | "GithubConnection"
  | "GithubErrorCode"
  | "GithubLiveEvents"
  | "GithubLiveEventsParams"
  | "GithubRepositoriesResult"
  | "GithubRepository"
  | "GrantFrameEntry"
  | "GrantStreamCursor"
  | "GrantsChanged"
  | "GrantsPageParams"
  | "GrantsSubscribeParams"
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
  | "GuidePart"
  | "IdentityProviderDiscovery"
  | "ImageAttachment"
  | "IncomingElicitationSupport"
  | "InstallableAgent"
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
  | "LinkedFile"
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
  | "MembershipState"
  | "ModelChange"
  | "ModelChangeEffect"
  | "ModelSwitchReportingSupport"
  | "NativeHookSuppressionSupport"
  | "NativeHooksAgent"
  | "NativeHooksChoice"
  | "OwnerAsk"
  | "OwnerAskAccess"
  | "OwnerAskChoice"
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
  | "PairingActivationStop"
  | "PairingApproveParams"
  | "PairingApproveResult"
  | "PairingCreateParams"
  | "PairingCreateResult"
  | "PairingEnrollee"
  | "PairingErrorCode"
  | "PairingInitiator"
  | "PairingInitiatorKind"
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
  | "RecordPageRequest"
  | "RecordReadErrorCode"
  | "RecordScope"
  | "RecordWireRecord"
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
  | "Sequence"
  | "SequenceActor"
  | "SequenceStep"
  | "ServerActivityResult"
  | "ServerDrainResult"
  | "ServerReachResult"
  | "SessionAuthenticateParams"
  | "SessionChallenge"
  | "SessionCloseReason"
  | "SessionRefreshParams"
  | "SessionTermination"
  | "ShareAccessLevel"
  | "ShareCandidateTeam"
  | "ShareCandidatesParams"
  | "ShareCandidatesResult"
  | "ShareChangeResult"
  | "ShareErrorCode"
  | "ShareGrantParams"
  | "ShareListParams"
  | "ShareListResult"
  | "ShareReceivedCursor"
  | "ShareReceivedParams"
  | "ShareReceivedResult"
  | "ShareRevokeParams"
  | "ShareSubjectRef"
  | "ShareView"
  | "SharedResourceRef"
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
  | "UploadedFileAttachment"
  | "VaultErrorCode"
  | "VaultPassphraseChangeState"
  | "VaultPassphraseChangeStatus"
  | "VaultPassphraseParams"
  | "VaultState"
  | "VaultStatus"
  | "VmLifetimeMode"
  | "VmLifetimeSeconds"
  | "VoiceCall"
  | "VoiceErrorCode"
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
  "server.health": null,
  "server.reach": ["ServerReachResult"],
  "server.activity": ["ServerActivityResult"],
  "server.drain": ["ServerDrainResult"],
  "server.reopen": ["EmptyResult"],
  "credential.issue": ["IssuedCredentialResult", "ExistingCredentialResult"],
  "credential.list": ["CredentialListResult"],
  "credential.revoke": ["CredentialRevokeResult"],
  "group.list": ["GroupListResult"],
  "group.members": ["GroupMembersResult"],
  "group.create": ["GroupChangeResult"],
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
  "conversation.decisionSettings": ["DecisionSettings"],
  "conversation.pauseAutoPick": ["ConversationPauseAutoPickResult"],
  "conversation.setDecisionSettings": ["DecisionSettings"],
  "conversation.delete": ["ConversationMutationResult"],
  "conversation.reorder": ["ConversationReorderResult"],
  "artifact.read": ["ArtifactReadResult"],
  "artifact.unpublish": ["ConversationMutationResult"],
  "attachment.begin": ["AttachmentBeginResult"],
  "attachment.write": ["AttachmentWriteResult"],
  "agents.list": ["AgentsListResult"],
  "agents.setNativeHooks": ["AgentsSetNativeHooksResult"],
  "agents.subscribe": ["ConversationSubscribeResult"],
  "agents.unsubscribe": ["ConversationSubscribeResult"],
  "conversation.setApprovalMode": ["ConversationSetApprovalModeResult"],
  "conversation.setUsageLimitAutoContinue": [
    "ConversationSetUsageLimitAutoContinueResult",
  ],
  "agents.installOptions": ["AgentInstallOptionsResult"],
  "agents.install": ["AgentInstallResult"],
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
  "apps.installed": ["AppsInstalledResult"],
  "apps.read": ["AppsPackageResult"],
  "apps.uninstall": ["AppsUninstallResult"],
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
  "peer.enroll": ["PeerGateway"],
  "peer.list": ["PeerListResult"],
  "peer.forget": ["PeerGateway"],
  "peer.relay": ["PeerGateway"],
  "peer.follow": ["PeerFollowResult"],
  "remote.list": ["RemoteListResult"],
  "remote.add": ["RemoteGateway"],
  "remote.remove": ["RemoteGateway"],
  "remote.credential": ["RemoteCredentialResult"],
  "grants.subscribe": ["ConversationSubscribeResult"],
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
  "channel.setHome": ["ChannelSetHomeResult"],
  "channel.folderPack": ["ChannelFolderPackResult"],
  "channel.folderRead": ["ChannelFolderReadResult"],
  "channel.folderSeed": ["ChannelFolderSeedResult"],
  "replyStyle.read": ["ReplyStyles"],
  "replyStyle.set": ["ReplyStyles"],
  "conversation.subscribeEvents": ["ConversationSubscribeResult"],
  "conversation.readEarlier": ["ConversationEarlier"],
  "conversation.peek": ["ConversationPeekResult"],
  "conversation.setModel": ["ConversationSetModelResult"],
  "conversation.switchAgent": ["ConversationMutationResult"],
  "conversation.fork": ["ConversationCreateResult"],
  "vault.status": ["VaultStatus"],
  "vault.setup": ["VaultStatus"],
  "vault.unlock": ["VaultStatus"],
  "vault.changePassphrase": ["VaultPassphraseChangeStatus"],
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
  "cloud.boxes.list": ["CloudBoxesListResult"],
  "cloud.boxes.create": ["CloudBoxCreateResult"],
  "cloud.boxes.ensure": ["CloudBoxCreateResult"],
  "cloud.boxes.wake": ["CloudBoxWakeResult"],
  "cloud.boxes.sleep": ["CloudBoxResult"],
  "cloud.boxes.rename": ["CloudBoxResult"],
  "cloud.boxes.delete": ["CloudBoxDeleteResult"],
  "conversation.webhook.cursor": ["ConversationWebhookCursorResult"],
  "conversation.webhook.reset": ["ConversationWebhookResetResult"],
  "voice.status": ["VoiceStatus"],
  "voice.saveKey": ["VoiceStatus"],
  "voice.forgetKey": ["VoiceStatus"],
  "voice.startCall": ["VoiceCall"],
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
  "share.candidates": ["ShareCandidatesResult"],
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
  "workspace.command": ["WorkspaceCommand"],
  "conversation.events": ["ConversationEvents"],
  "terminal.output": ["TerminalOutput"],
  "terminal.listed": ["TerminalListed"],
}
/** Every schema definition, annotations left out; references name a definition. */
export const productShapes: Readonly<Record<ProductShapeName, ProductShapeNode>> = {
  Agent37ErrorCode: JSON.parse(
    '{"type":["string"],"enum":["vault_locked","agent37_not_configured","invalid_request","agent37_storage_unavailable","agent37_resource_missing","agent37_unreachable","agent37_unavailable","agent37_provisioning_uncertain","agent37_cleanup_uncertain"]}',
  ),
  Agent37SaveParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"type":["string"],"minLength":1,"maxLength":512}},"required":["key"]}',
  ),
  Agent37Status: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["locked","disconnected","connected"]},"template":{"type":["string"]}},"required":["state"]}',
  ),
  AgentInstallOffer: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"$ref":"InstallableAgent"},"version":{"type":["string"],"minLength":1,"x-utf8MaxBytes":128},"archiveBytes":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"installed":{"type":["boolean"]}},"required":["agent","version","archiveBytes","installed"]}',
  ),
  AgentInstallOptionsResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"agents":{"type":["array"],"items":{"$ref":"AgentInstallOffer"},"maxItems":4}},"required":["agents"]}',
  ),
  AgentInstallParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"$ref":"InstallableAgent"},"requestId":{"type":["string"],"minLength":1,"x-utf8MaxBytes":256}},"required":["agent","requestId"]}',
  ),
  AgentInstallResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"$ref":"InstallableAgent"},"version":{"type":["string"],"minLength":1,"x-utf8MaxBytes":128},"downloaded":{"type":["boolean"]},"cleanupPending":{"type":["boolean"]}},"required":["agent","version","downloaded","cleanupPending"]}',
  ),
  AgentModelOption: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"modelId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"displayName":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"maxContextWindowTokens":{"type":["integer"],"minimum":1,"maximum":4294967295},"reasoning":{"type":["boolean"]},"imageInput":{"type":["boolean"]},"approvalModes":{"type":["array"],"items":{"$ref":"ApprovalModeChoice"},"maxItems":3}},"required":["modelId","displayName","maxContextWindowTokens","reasoning","imageInput","approvalModes"]}',
  ),
  AgentOption: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"defaultModel":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"models":{"type":["array"],"items":{"$ref":"AgentModelOption"},"maxItems":256}},"required":["agent","defaultModel","models"]}',
  ),
  AgentsListResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"agents":{"type":["array"],"items":{"$ref":"AgentOption"},"maxItems":4},"nativeHooks":{"$ref":"AgentsNativeHooks"}},"required":["agents","nativeHooks"]}',
  ),
  AgentsListed: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"catalog":{"$ref":"AgentsListResult"}},"required":["subscriptionId","catalog"]}',
  ),
  AgentsNativeHooks: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"claude":{"$ref":"NativeHooksChoice"},"codex":{"$ref":"NativeHooksChoice"}},"required":["claude","codex"]}',
  ),
  AgentsSetNativeHooksParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"agent":{"$ref":"NativeHooksAgent"},"enabled":{"type":["boolean"]}},"required":["requestId","agent","enabled"]}',
  ),
  AgentsSetNativeHooksResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"agent":{"$ref":"NativeHooksAgent"},"enabled":{"type":["boolean"]}},"required":["requestId","agent","enabled"]}',
  ),
  AppCapability: JSON.parse(
    '{"type":["string"],"enum":["list","read","create","subscribe","stop","send"]}',
  ),
  AppPackage: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"manifest":{"type":["string"],"maxLength":2796204,"pattern":"^[A-Za-z0-9+/]*={0,2}$"},"assets":{"type":["array"],"maxItems":8,"items":{"$ref":"AppPackageAsset"}}},"required":["manifest","assets"]}',
  ),
  AppPackageAsset: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"bytes":{"type":["string"],"maxLength":2796204,"pattern":"^[A-Za-z0-9+/]*={0,2}$"}},"required":["path","bytes"]}',
  ),
  AppReview: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"packageVersion":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"entrypoint":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"assetCount":{"type":["integer"],"minimum":1,"maximum":8},"digest":{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"},"requestedCapabilities":{"type":["array"],"items":{"$ref":"AppCapability"},"maxItems":6,"uniqueItems":true},"server":{"$ref":"AppServer"}},"required":["appId","packageVersion","entrypoint","assetCount","digest","requestedCapabilities"]}',
  ),
  AppServer: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"entry":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"runtime":{"$ref":"AppServerRuntime"}},"required":["entry","runtime"]}',
  ),
  AppServerRuntime: JSON.parse('{"type":["string"],"enum":["node","bun"]}'),
  AppTransfer: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"transferId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"size":{"type":["integer"],"minimum":1,"maximum":3145728},"digest":{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"}},"required":["transferId","size","digest"]}',
  ),
  ApprovalMode: JSON.parse('{"type":["string"],"enum":["ask","auto","full"]}'),
  ApprovalModeChange: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"requestedMode":{"$ref":"ApprovalMode"},"status":{"type":["string"],"enum":["changing","recovery_required"]}},"required":["requestId","requestedMode","status"]}',
  ),
  ApprovalModeChoice: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"$ref":"ApprovalMode"},"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"description":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512}},"required":["id","name","description"]}',
  ),
  AppsErrorCode: JSON.parse(
    '{"type":["string"],"enum":["apps_not_configured","app_package_invalid","app_package_too_large","app_review_stale","app_already_installed","apps_limit_reached","app_not_installed","apps_storage_unavailable","apps_audit_unavailable","app_requests_nothing","app_credential_conflict","app_credentials_unavailable","app_conversations_unavailable","app_transfer_not_found","app_transfer_mismatch","app_transfer_capacity"]}',
  ),
  AppsInstallParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"package":{"$ref":"AppPackage"},"transfer":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"reviewedDigest":{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"}},"required":["requestId","reviewedDigest"]}',
  ),
  AppsInstallResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"app":{"$ref":"InstalledApp"}},"required":["requestId","app"]}',
  ),
  AppsInstalledResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"apps":{"type":["array"],"maxItems":256,"items":{"$ref":"InstalledApp"}}},"required":["apps"]}',
  ),
  AppsIssueCredentialParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"}},"required":["requestId","appId"]}',
  ),
  AppsIssueCredentialResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"credentialId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"credential":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"expiresAt":{"type":["integer"],"minimum":0},"capabilities":{"type":["array"],"items":{"$ref":"AppCapability"},"minItems":1,"maxItems":6,"uniqueItems":true}},"required":["requestId","appId","credentialId","credential","expiresAt","capabilities"]}',
  ),
  AppsPackageResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"package":{"$ref":"AppPackage"},"transfer":{"$ref":"AppTransfer"},"review":{"$ref":"AppReview"}},"required":["review"]}',
  ),
  AppsReadParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"}},"required":["appId"]}',
  ),
  AppsReviewParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"package":{"$ref":"AppPackage"},"transfer":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":[]}',
  ),
  AppsRevokeCredentialsParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"}},"required":["requestId","appId"]}',
  ),
  AppsRevokeCredentialsResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"revoked":{"type":["integer"],"minimum":0}},"required":["requestId","appId","revoked"]}',
  ),
  AppsStarterParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"packageVersion":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"server":{"$ref":"AppServerRuntime"},"page":{"type":["string"],"minLength":4,"maxLength":2796204,"pattern":"^[A-Za-z0-9+/]*={0,2}$"},"pageTransfer":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["appId","packageVersion"]}',
  ),
  AppsStopParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"}},"required":["requestId","appId"]}',
  ),
  AppsStopResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"stopped":{"type":["integer"],"minimum":0}},"required":["requestId","appId","stopped"]}',
  ),
  AppsTransferBeginParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"size":{"type":["integer"],"minimum":1,"maximum":3145728},"digest":{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"}},"required":["size","digest"]}',
  ),
  AppsTransferBeginResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"transferId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["transferId"]}',
  ),
  AppsTransferReadParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"transferId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"offset":{"type":["integer"],"minimum":0,"maximum":3145728},"maxBytes":{"type":["integer"],"minimum":1,"maximum":32768}},"required":["transferId","offset","maxBytes"]}',
  ),
  AppsTransferReadResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0,"maximum":3145728},"data":{"type":["string"],"maxLength":43692,"pattern":"^[A-Za-z0-9+/]*={0,2}$"}},"required":["offset","data"]}',
  ),
  AppsTransferWriteParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"transferId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"offset":{"type":["integer"],"minimum":0,"maximum":3145728},"data":{"type":["string"],"maxLength":43692,"pattern":"^[A-Za-z0-9+/]*={0,2}$"},"last":{"type":["boolean"]}},"required":["transferId","offset","data","last"]}',
  ),
  AppsTransferWriteResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"received":{"type":["integer"],"minimum":0,"maximum":3145728},"complete":{"type":["boolean"]}},"required":["received","complete"]}',
  ),
  AppsTrustedResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"servers":{"type":["array"],"maxItems":256,"items":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}},"required":["servers"]}',
  ),
  AppsUninstallParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"}},"required":["requestId","appId"]}',
  ),
  AppsUninstallResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"}},"required":["requestId","appId"]}',
  ),
  AppsUntrustParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"server":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["requestId","server"]}',
  ),
  AppsUntrustResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]}},"required":["requestId","applied"]}',
  ),
  ArtifactReadParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mimeType":{"type":["string"],"minLength":3,"maxLength":127,"pattern":"^[a-z0-9][a-z0-9!#$&^_.+-]*/[a-z0-9][a-z0-9!#$&^_.+-]*$"},"size":{"type":["integer"],"minimum":1,"maximum":67108864},"offset":{"type":["integer"],"minimum":0,"maximum":67108863},"maxBytes":{"type":["integer"],"minimum":1,"maximum":32768}},"required":["conversationId","digest","mimeType","size","offset","maxBytes"]}',
  ),
  ArtifactReadResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0},"data":{"type":["string"],"maxLength":43692}},"required":["offset","data"]}',
  ),
  ArtifactUnpublishParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mimeType":{"type":["string"],"minLength":3,"maxLength":127,"pattern":"^[a-z0-9][a-z0-9!#$&^_.+-]*/[a-z0-9][a-z0-9!#$&^_.+-]*$"},"size":{"type":["integer"],"minimum":1,"maximum":67108864}},"required":["conversationId","requestId","digest","mimeType","size"]}',
  ),
  AttachmentBeginParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mimeType":{"type":["string"],"minLength":3,"maxLength":127,"pattern":"^[a-z0-9][a-z0-9!#$&^_.+-]*/[a-z0-9][a-z0-9!#$&^_.+-]*$"},"size":{"type":["integer"],"minimum":1,"maximum":67108864}},"required":["conversationId","requestId","digest","mimeType","size"]}',
  ),
  AttachmentBeginResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"state":{"type":["string"],"enum":["stored","upload_required"]},"ticket":{"type":["string","null"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"},"expiresAtMs":{"type":["integer","null"],"minimum":0},"digest":{"type":["string","null"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mimeType":{"type":["string","null"],"minLength":3,"maxLength":127},"size":{"type":["integer","null"],"minimum":1}},"required":["requestId","state","ticket","expiresAtMs","digest","mimeType","size"]}',
  ),
  AttachmentWriteParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"ticket":{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"},"offset":{"type":["integer"],"minimum":0,"maximum":67108864},"data":{"type":["string"],"maxLength":43692},"last":{"type":["boolean"]}},"required":["ticket","offset","data","last"]}',
  ),
  AttachmentWriteResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"received":{"type":["integer"],"minimum":0},"digest":{"type":["string","null"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mimeType":{"type":["string","null"],"minLength":3,"maxLength":127},"size":{"type":["integer","null"],"minimum":1}},"required":["received","digest","mimeType","size"]}',
  ),
  BoatErrorCode: JSON.parse(
    '{"type":["string"],"enum":["vault_locked","boat_not_configured","invalid_request","boat_storage_unavailable","boat_resource_missing","boat_unreachable","boat_worker_unavailable","boat_environment_blocks_credentials","boat_provisioning_uncertain","boat_cleanup_uncertain","boat_sign_in_unavailable"]}',
  ),
  BoatRuntimeSelection: JSON.parse(
    '{"type":["string"],"enum":["default","never","after"]}',
  ),
  BoatSaveParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"token":{"type":["string"],"minLength":1,"maxLength":4096}},"required":["token"]}',
  ),
  BoatSignInState: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["waiting","failed"]},"url":{"type":["string"],"maxLength":4096},"cause":{"type":["string"],"maxLength":64}},"required":["state"]}',
  ),
  BoatStatus: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["locked","disconnected","connected"]},"environment":{"type":["string"]},"image":{"type":["string"]},"via":{"type":["string"],"enum":["signIn","token"]},"login":{"type":["string"],"maxLength":256},"signInAvailable":{"type":["boolean"]},"signIn":{"$ref":"BoatSignInState"}},"required":["state"]}',
  ),
  BrowserLoginCodeResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"],"pattern":"^[0-9a-f]{64}$"},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"expiresAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["code","credentialId","expiresAt"]}',
  ),
  CatalogueDescriptor: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"$ref":"CatalogueEntryKey"},"revision":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"deleted":{"type":["boolean"]}},"required":["key","revision","deleted"]}',
  ),
  CatalogueEntryKey: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"creation":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"id":{"type":["string"],"minLength":1,"x-utf8MaxBytes":128}},"required":["creation","id"]}',
  ),
  CatalogueManifestRequest: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"pass":{"$ref":"CataloguePass"},"maxEntries":{"type":["integer"],"minimum":1,"maximum":256}},"required":["pass","maxEntries"]}',
  ),
  CataloguePass: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"scope":{"$ref":"RecordScope"},"completed":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"boundary":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"cursor":{"$ref":"CatalogueEntryKey"},"generation":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"}},"required":["scope","completed","boundary","generation"]}',
  ),
  CatalogueReadErrorCode: JSON.parse(
    '{"type":["string"],"enum":["invalid_request","unauthorized","forbidden","wrong_owner","wrong_receiver","stale_epoch","unverifiable","identity_changed","source_unavailable","oversized_entry","read_timeout","response_too_large","server_busy"]}',
  ),
  ChangeFlow: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"before":{"$ref":"Sequence"},"after":{"$ref":"Sequence"},"unchanged":{"type":["string"],"minLength":1,"maxLength":600,"x-utf8MaxBytes":600}},"required":[],"allOf":[{"oneOf":[{"required":["before","after"],"not":{"required":["unchanged"]}},{"required":["unchanged"],"not":{"anyOf":[{"required":["before"]},{"required":["after"]}]}}]}]}',
  ),
  ChangeGuide: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"overview":{"$ref":"ChangeOverview"},"parts":{"type":["array"],"items":{"$ref":"GuidePart"},"maxItems":64},"smaller":{"$ref":"ChangeSmaller"}},"required":["overview","parts"]}',
  ),
  ChangeOverview: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"title":{"type":["string"],"minLength":1,"maxLength":80,"x-utf8MaxBytes":320},"summary":{"type":["string"],"minLength":1,"maxLength":600,"x-utf8MaxBytes":2400},"points":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":800},"maxItems":5,"minItems":3},"flow":{"$ref":"ChangeFlow"}},"required":["title","summary","points","flow"]}',
  ),
  ChangeSmaller: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"summary":{"type":["string"],"minLength":1,"maxLength":600,"x-utf8MaxBytes":2400},"groups":{"type":["array"],"items":{"$ref":"ChangeSmallerGroup"},"maxItems":16,"minItems":0},"rest":{"$ref":"ChangeSmallerRest"}},"required":["summary","groups"],"allOf":[{"if":{"not":{"required":["rest"]}},"then":{"properties":{"groups":{"minItems":1}}}}]}',
  ),
  ChangeSmallerGroup: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"label":{"type":["string"],"minLength":1,"maxLength":80,"x-utf8MaxBytes":320},"files":{"type":["array"],"items":{"$ref":"FileRef"},"maxItems":2000,"minItems":1}},"required":["label","files"]}',
  ),
  ChangeSmallerRest: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"label":{"type":["string"],"minLength":1,"maxLength":80,"x-utf8MaxBytes":320}},"required":["label"]}',
  ),
  ChangedFile: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"$ref":"ChangesPath"},"oldPath":{"type":["string","null"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024,"pattern":"^(?!\\\\.{1,2}(?:/|$))[^/\\\\u0000]+(?:/(?!\\\\.{1,2}(?:/|$))[^/\\\\u0000]+)*$"},"status":{"$ref":"ChangedStatus"},"additions":{"type":["integer"],"minimum":0},"deletions":{"type":["integer"],"minimum":0},"binary":{"type":["boolean"]},"newBlob":{"type":["string","null"],"minLength":40,"maxLength":64,"pattern":"^([0-9a-f]{40}|[0-9a-f]{64})$"},"oldBlob":{"type":["string","null"],"minLength":40,"maxLength":64,"pattern":"^([0-9a-f]{40}|[0-9a-f]{64})$"},"largeStamp":{"type":["string","null"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[0-9]+:[0-9]+$"}},"required":["path","oldPath","status","additions","deletions","binary","newBlob","oldBlob","largeStamp"],"allOf":[{"if":{"properties":{"status":{"const":"renamed"}},"required":["status"]},"then":{"properties":{"oldPath":{"type":["string"]}}},"else":{"if":{"properties":{"status":{"const":"submodule"}},"required":["status"]},"else":{"properties":{"oldPath":{"type":["null"]}}}}},{"if":{"properties":{"status":{"const":"added"}},"required":["status"]},"then":{"properties":{"oldBlob":{"type":["null"]}}},"else":{"if":{"properties":{"status":{"enum":["modified","deleted","renamed"]}},"required":["status"]},"then":{"properties":{"oldBlob":{"type":["string"]}}}}},{"if":{"properties":{"status":{"const":"deleted"}},"required":["status"]},"then":{"properties":{"newBlob":{"type":["null"]},"largeStamp":{"type":["null"]}}},"else":{"if":{"properties":{"status":{"const":"submodule"}},"required":["status"]},"then":{"properties":{"largeStamp":{"type":["null"]}}}}},{"oneOf":[{"properties":{"largeStamp":{"type":["null"]}}},{"properties":{"largeStamp":{"type":["string"]},"newBlob":{"type":["null"]},"status":{"enum":["added","modified"]}}}]},{"if":{"properties":{"status":{"enum":["added","modified","renamed"]}},"required":["status"]},"then":{"not":{"properties":{"newBlob":{"type":["null"]},"largeStamp":{"type":["null"]}}}}}]}',
  ),
  ChangedStatus: JSON.parse(
    '{"type":["string"],"enum":["added","modified","deleted","renamed","submodule"]}',
  ),
  ChangesErrorCode: JSON.parse(
    '{"type":["string"],"enum":["invalid_request","conversation_not_found","changes_unavailable","changes_git_unavailable","changes_git_failed","guide_stale","guide_unknown_path","guide_incomplete","guide_parts_out_of_range","guide_bad_range","guide_bad_sequence","guide_too_large"]}',
  ),
  ChangesFileParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"version":{"$ref":"ChangesVersion"},"path":{"$ref":"ChangesPath"},"side":{"type":["string"],"enum":["old","new"]},"oldBlob":{"type":["string","null"],"minLength":40,"maxLength":64,"pattern":"^([0-9a-f]{40}|[0-9a-f]{64})$"},"newBlob":{"type":["string","null"],"minLength":40,"maxLength":64,"pattern":"^([0-9a-f]{40}|[0-9a-f]{64})$"},"offset":{"type":["integer"],"minimum":0,"maximum":524287},"maxBytes":{"type":["integer"],"minimum":1,"maximum":32768}},"required":["conversationId","version","path","side","oldBlob","newBlob","offset","maxBytes"]}',
  ),
  ChangesFileResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["ready","binary","tooLarge","changed","missing","moved"]},"size":{"type":["integer"],"minimum":0,"maximum":524288},"offset":{"type":["integer"],"minimum":0,"maximum":524287},"data":{"type":["string"],"maxLength":43692},"limit":{"type":["integer"],"const":524288}},"required":["state"],"allOf":[{"if":{"properties":{"state":{"const":"ready"}},"required":["state"]},"then":{"required":["size","offset","data"]},"else":{"not":{"anyOf":[{"required":["size"]},{"required":["offset"]},{"required":["data"]}]}}},{"if":{"properties":{"state":{"const":"tooLarge"}},"required":["state"]},"then":{"required":["limit"]},"else":{"not":{"anyOf":[{"required":["limit"]}]}}}]}',
  ),
  ChangesGuideReadParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["conversationId"]}',
  ),
  ChangesGuideReadResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"root":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"guide":{"$ref":"ChangeGuide"},"version":{"$ref":"ChangesVersion"}},"required":[],"allOf":[{"oneOf":[{"required":["root","guide","version"]},{"not":{"anyOf":[{"required":["guide"]},{"required":["version"]}]}}]}]}',
  ),
  ChangesGuideSetParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"version":{"$ref":"ChangesVersion"},"guide":{"$ref":"ChangeGuide"}},"required":["conversationId","version","guide"]}',
  ),
  ChangesGuideSetResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"root":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"version":{"$ref":"ChangesVersion"}},"required":["root","version"]}',
  ),
  ChangesPath: JSON.parse(
    '{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024,"pattern":"^(?!\\\\.{1,2}(?:/|$))[^/\\\\u0000]+(?:/(?!\\\\.{1,2}(?:/|$))[^/\\\\u0000]+)*$"}',
  ),
  ChangesReadPage: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"version":{"$ref":"ChangesVersion"},"offset":{"type":["integer"],"minimum":1,"maximum":1999}},"required":["version","offset"]}',
  ),
  ChangesReadParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"page":{"$ref":"ChangesReadPage"}},"required":["conversationId"]}',
  ),
  ChangesReadResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["ready","moved","notRepository","elsewhere","folderMissing"]},"version":{"$ref":"ChangesVersion"},"root":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"repository":{"$ref":"ChangesRepository"},"files":{"type":["array"],"items":{"$ref":"ChangedFile"},"maxItems":256},"offset":{"type":["integer"],"minimum":0,"maximum":1999},"next":{"type":["integer"],"minimum":1,"maximum":1999},"totals":{"$ref":"ChangesTotals"},"truncated":{"type":["boolean"]}},"required":["state"],"allOf":[{"if":{"properties":{"state":{"const":"ready"}},"required":["state"]},"then":{"required":["version","root","repository","files","offset","totals","truncated"]},"else":{"not":{"anyOf":[{"required":["version"]},{"required":["root"]},{"required":["repository"]},{"required":["files"]},{"required":["offset"]},{"required":["next"]},{"required":["totals"]},{"required":["truncated"]}]}}}]}',
  ),
  ChangesRepository: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"branch":{"type":["string","null"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"baseRef":{"type":["string","null"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"baseCommit":{"type":["string","null"],"minLength":40,"maxLength":64,"pattern":"^([0-9a-f]{40}|[0-9a-f]{64})$"}},"required":["name","branch","baseRef","baseCommit"]}',
  ),
  ChangesTotals: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"files":{"type":["integer"],"minimum":0},"additions":{"type":["integer"],"minimum":0},"deletions":{"type":["integer"],"minimum":0}},"required":["files","additions","deletions"]}',
  ),
  ChangesVersion: JSON.parse(
    '{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"}',
  ),
  Channel: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"owner":{"$ref":"WorkOwner"},"channelId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"name":{"type":["string"],"minLength":1,"maxLength":80,"x-utf8MaxBytes":320},"folder":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"folderMade":{"type":["boolean"]},"agent":{"type":["string","null"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"approvalMode":{"$ref":"ApprovalMode"},"notes":{"type":["string"],"maxLength":8192,"x-utf8MaxBytes":8192},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"coordinatorConversationId":{"type":["string","null"]},"coordinatorOn":{"type":["boolean"]},"place":{"$ref":"ChannelPlace"},"twinOf":{"anyOf":[{"$ref":"ChannelTwinOf"},{"type":["null"]}]}},"required":["channelId","name","folder","folderMade","agent","model","approvalMode","notes","createdAtMs","coordinatorConversationId","coordinatorOn","place","twinOf","owner"]}',
  ),
  ChannelCreateParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":320,"x-utf8MaxBytes":320},"folder":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"approvalMode":{"$ref":"ApprovalMode"},"notes":{"type":["string"],"maxLength":8192,"x-utf8MaxBytes":8192},"resources":{"type":["array"],"maxItems":32,"items":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096}},"coordinator":{"type":["boolean"]},"issues":{"$ref":"IssueSource"},"twinOf":{"$ref":"ChannelTwinOf"},"owner":{"$ref":"WorkOwner"}},"required":["requestId","name","agent","model"]}',
  ),
  ChannelCreateResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"channel":{"$ref":"Channel"},"issues":{"$ref":"IssueSourceView"}},"required":["channel"]}',
  ),
  ChannelErrorCode: JSON.parse(
    '{"type":["string"],"enum":["invalid_request","forbidden","conversations_not_configured","channel_folder_not_found","channel_folder_not_a_directory","channel_folder_refused","channel_resource_not_found","channel_limit_reached","channel_request_conflict","channel_storage_unavailable","temporarily_unavailable","channel_issues_source_not_found","channel_issues_source_not_connected","channel_issues_source_unauthorized","channel_issues_source_unreachable","place_changed","box_not_found","channel_folder_too_large","channel_copy_gone","channel_copy_mismatch","channel_holds_issues"]}',
  ),
  ChannelFolderPack: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"size":{"type":["integer"],"minimum":1,"maximum":67108864},"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"history":{"type":["boolean"]}},"required":["size","digest","history"]}',
  ),
  ChannelFolderPackParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"channelId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"}},"required":["requestId","channelId"]}',
  ),
  ChannelFolderPackResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"pack":{"$ref":"ChannelFolderPack"}},"required":["pack"]}',
  ),
  ChannelFolderReadParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"channelId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"offset":{"type":["integer"],"minimum":0,"maximum":67108864}},"required":["channelId","digest","offset"]}',
  ),
  ChannelFolderReadResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"data":{"type":["string"],"maxLength":43692}},"required":["data"]}',
  ),
  ChannelFolderSeedParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"channelId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"size":{"type":["integer"],"minimum":1,"maximum":67108864},"offset":{"type":["integer"],"minimum":0,"maximum":67108864},"data":{"type":["string"],"maxLength":43692}},"required":["requestId","channelId","digest","size","offset","data"]}',
  ),
  ChannelFolderSeedResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"received":{"type":["integer"],"minimum":0,"maximum":67108864},"seeded":{"type":["boolean"]}},"required":["received","seeded"]}',
  ),
  ChannelListParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"after":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"}}}',
  ),
  ChannelListResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"channels":{"type":["array"],"minItems":0,"maxItems":1001,"items":{"$ref":"Channel"}},"complete":{"type":["boolean"]},"cursor":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"}},"required":["channels","complete"]}',
  ),
  ChannelPlace: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"version":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"homeBox":{"type":["string","null"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"twins":{"type":["array"],"minItems":0,"maxItems":32,"items":{"$ref":"ChannelTwin"}}},"required":["version","homeBox","twins"]}',
  ),
  ChannelSetCoordinatorParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"channelId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"on":{"type":["boolean"]}},"required":["requestId","channelId","on"]}',
  ),
  ChannelSetCoordinatorResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"channel":{"$ref":"Channel"}},"required":["channel"]}',
  ),
  ChannelSetHomeParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"channelId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"expectedVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"home":{"anyOf":[{"$ref":"ChannelTwin"},{"type":["null"]}]}},"required":["requestId","channelId","expectedVersion","home"]}',
  ),
  ChannelSetHomeResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"channel":{"$ref":"Channel"}},"required":["channel"]}',
  ),
  ChannelTwin: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"box":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"channel":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"}},"required":["box","channel"]}',
  ),
  ChannelTwinOf: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"gateway":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"channel":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"coordinator":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["gateway","channel"]}',
  ),
  Cloud: JSON.parse('{"type":["string"],"enum":["boat","agent37"]}'),
  CloudBoxCreateParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"boxId":{"type":["string"],"minLength":1},"name":{"type":["string"],"minLength":1,"maxLength":64},"cloud":{"$ref":"Cloud"}},"required":["boxId","name","cloud"]}',
  ),
  CloudBoxCreateResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"cloudBox":{"$ref":"CloudBoxSummary"},"credential":{"type":["string"]}},"required":["cloudBox","credential"]}',
  ),
  CloudBoxDeleteResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"boxId":{"type":["string"]},"deleted":{"type":["boolean"]}},"required":["boxId","deleted"]}',
  ),
  CloudBoxEnsureParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"cloud":{"$ref":"Cloud"}},"required":["cloud"]}',
  ),
  CloudBoxErrorCode: JSON.parse(
    '{"type":["string"],"enum":["invalid_request","vault_locked","cloud_not_configured","cloud_box_not_found","cloud_box_already_exists","cloud_box_not_active","cloud_box_active_work","cloud_box_in_use","cloud_box_stopping","cloud_box_admission_refused","cloud_box_bootstrap_failed","cloud_box_provider_failed","cloud_box_storage_unavailable"]}',
  ),
  CloudBoxIdParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"boxId":{"type":["string"],"minLength":1}},"required":["boxId"]}',
  ),
  CloudBoxRenameParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"boxId":{"type":["string"],"minLength":1},"name":{"type":["string"],"minLength":1,"maxLength":64}},"required":["boxId","name"]}',
  ),
  CloudBoxResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"cloudBox":{"$ref":"CloudBoxSummary"}},"required":["cloudBox"]}',
  ),
  CloudBoxState: JSON.parse(
    '{"type":["string"],"enum":["provisioning","running","sleeping","refused","deleted"]}',
  ),
  CloudBoxSummary: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"boxId":{"type":["string"]},"name":{"type":["string"]},"cloud":{"$ref":"Cloud"},"vm":{"type":["string"]},"url":{"type":["string"]},"state":{"$ref":"CloudBoxState"},"createdAtMs":{"type":["integer"],"minimum":0},"updatedAtMs":{"type":["integer"],"minimum":0}},"required":["boxId","name","cloud","vm","url","state","createdAtMs","updatedAtMs"]}',
  ),
  CloudBoxWakeResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"boxId":{"type":["string"]},"url":{"type":["string"]}},"required":["boxId","url"]}',
  ),
  CloudBoxesListResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"boxes":{"type":["array"],"items":{"$ref":"CloudBoxSummary"}}},"required":["boxes"]}',
  ),
  CloudChoice: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"cloud":{"$ref":"Cloud"}},"required":["cloud"]}',
  ),
  CloudChooseParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"cloud":{"$ref":"Cloud"}},"required":["cloud"]}',
  ),
  CloudErrorCode: JSON.parse(
    '{"type":["string"],"enum":["vault_locked","cloud_not_configured","invalid_request","cloud_storage_unavailable"]}',
  ),
  CompactionReportingSupport: JSON.parse(
    '{"type":["string"],"enum":["unsupported_not_implemented","supported_with_invocation_correlation"]}',
  ),
  ConversationAgentFeatures: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"permissionDenial":{"$ref":"PermissionDenialSupport"},"nativeHookSuppression":{"$ref":"NativeHookSuppressionSupport"},"nativeHooks":{"$ref":"NativeHooksChoice"},"compactionReporting":{"$ref":"CompactionReportingSupport"},"modelSwitchReporting":{"$ref":"ModelSwitchReportingSupport"},"permissionDeferral":{"$ref":"PermissionDeferralSupport"},"elicitationForwarding":{"$ref":"ElicitationForwardingSupport"},"preToolPolicy":{"$ref":"PreToolPolicySupport"},"policyEndTurn":{"$ref":"PolicyEndTurnSupport"},"policyCloseSession":{"$ref":"PolicyCloseSessionSupport"},"incomingElicitation":{"$ref":"IncomingElicitationSupport"}},"required":["permissionDenial","nativeHookSuppression","nativeHooks","compactionReporting","modelSwitchReporting","permissionDeferral","elicitationForwarding","preToolPolicy","policyEndTurn","policyCloseSession","incomingElicitation"]}',
  ),
  ConversationAgentPlan: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"version":{"type":["string"],"minLength":3,"maxLength":513,"x-utf8MaxBytes":513},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"steps":{"type":["array"],"items":{"$ref":"ConversationPlanStep"},"minItems":1,"maxItems":64},"running":{"type":["boolean"]}},"required":["version","executionId","steps","running"]}',
  ),
  ConversationAgentSource: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["conversationId","executionId"]}',
  ),
  ConversationAnswerOption: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"value":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"label":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"description":{"type":["string","null"],"maxLength":1024,"x-utf8MaxBytes":1024}},"required":["value","label"]}',
  ),
  ConversationAnswerParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"review":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"permissionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"optionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["conversationId","requestId","executionId","review","permissionId","optionId"]}',
  ),
  ConversationAnswerQuestionParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"question":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"questionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"choices":{"type":["array","null"],"maxItems":16,"items":{"$ref":"ConversationQuestionChoice"}}},"required":["conversationId","requestId","executionId","question","questionId"]}',
  ),
  ConversationArchiveParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["conversationId","requestId"]}',
  ),
  ConversationArtifact: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"lease":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mimeType":{"type":["string"],"minLength":3,"maxLength":127,"x-utf8MaxBytes":127},"size":{"type":["integer"],"minimum":1,"maximum":67108864}},"required":["lease","name","digest","mimeType","size"]}',
  ),
  ConversationAsked: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"prompt":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"header":{"type":["string","null"],"maxLength":1024,"x-utf8MaxBytes":1024},"multiSelect":{"type":["boolean"]},"freeText":{"type":["boolean"]},"required":{"type":["boolean"]},"options":{"type":["array"],"maxItems":32,"items":{"$ref":"ConversationAnswerOption"}}},"required":["key","prompt","multiSelect","freeText","required","options"]}',
  ),
  ConversationAttachmentEvidenceFailure: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"],"const":"audit"},"message":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048}},"required":["code","message"]}',
  ),
  ConversationCancelParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"review":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"permissionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"reason":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024}},"required":["conversationId","requestId","executionId","review","permissionId","reason"]}',
  ),
  ConversationCapabilities: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"queue":{"type":["boolean"]},"steer":{"type":["boolean"]},"resume":{"type":["boolean"]},"permissions":{"type":["boolean"]},"imageInput":{"type":["boolean"]},"agentFeatures":{"$ref":"ConversationAgentFeatures"}},"required":["queue","steer","resume","permissions","imageInput","agentFeatures"]}',
  ),
  ConversationCapability: JSON.parse(
    '{"type":["string"],"enum":["read","comment","drive"]}',
  ),
  ConversationCarriedTurn: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"$ref":"ConversationAgentSource"},"said":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192},"reply":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192}},"required":[]}',
  ),
  ConversationCatalogueHeadParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"receiverId":{"type":["string"],"minLength":1,"x-utf8MaxBytes":128},"accessEpoch":{"type":["string"],"pattern":"^[1-9][0-9]{0,19}$","maxLength":20}},"required":["receiverId","accessEpoch"]}',
  ),
  ConversationCatalogueHeadResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"scope":{"$ref":"RecordScope"},"head":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"}},"required":["scope","head"]}',
  ),
  ConversationCatalogueManifestParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"request":{"$ref":"CatalogueManifestRequest"},"accessEpoch":{"type":["string"],"pattern":"^[1-9][0-9]{0,19}$","maxLength":20}},"required":["request","accessEpoch"]}',
  ),
  ConversationCatalogueManifestResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"request":{"$ref":"CatalogueManifestRequest"},"entries":{"type":["array"],"items":{"$ref":"CatalogueDescriptor"},"maxItems":256},"hasMore":{"type":["boolean"]}},"required":["request","entries","hasMore"]}',
  ),
  ConversationCatalogueResolveParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"pass":{"$ref":"CataloguePass"},"descriptor":{"$ref":"CatalogueDescriptor"},"maxPayloadBytes":{"type":["integer"],"minimum":1,"maximum":1048576},"accessEpoch":{"type":["string"],"pattern":"^[1-9][0-9]{0,19}$","maxLength":20}},"required":["pass","descriptor","maxPayloadBytes","accessEpoch"]}',
  ),
  ConversationCatalogueResolveResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"pass":{"$ref":"CataloguePass"},"descriptor":{"$ref":"CatalogueDescriptor"},"entry":{"$ref":"CatalogueDescriptor"},"payload":{"type":["string"],"pattern":"^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$","maxLength":1398104}},"required":["pass","descriptor","entry","payload"]}',
  ),
  ConversationCloseParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["conversationId","requestId"]}',
  ),
  ConversationCommandOperation: JSON.parse(
    '{"type":["string"],"enum":["create","submit","steer","stop"]}',
  ),
  ConversationCommandOutcome: JSON.parse(
    '{"type":["string"],"enum":["dispatched","withdrawn","cancelled","already_final","no_effect","refused_after_save","unavailable_after_save"]}',
  ),
  ConversationCommandReceipt: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"stage":{"$ref":"ConversationCommandStage"},"outcome":{"$ref":"ConversationCommandOutcome"}},"required":["requestId","stage"]}',
  ),
  ConversationCommandStage: JSON.parse(
    '{"type":["string"],"enum":["accepted","attempted","ready","settled"]}',
  ),
  ConversationCreateParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"approvalMode":{"$ref":"ApprovalMode"},"environment":{"type":["string"],"minLength":1,"maxLength":253,"x-utf8MaxBytes":253},"channelId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"}},"required":["conversationId","requestId"]}',
  ),
  ConversationCreateResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["conversationId"]}',
  ),
  ConversationDecisionSettingsParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{}}',
  ),
  ConversationDecisionsParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["conversationId"]}',
  ),
  ConversationDecisionsResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"decisions":{"type":["array"],"maxItems":100,"items":{"$ref":"OwnerDecision"}}},"required":["decisions"]}',
  ),
  ConversationDeleteParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["conversationId","requestId"]}',
  ),
  ConversationDisposition: JSON.parse(
    '{"type":["string"],"enum":["queued","injected","settled"]}',
  ),
  ConversationEarlier: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"messages":{"type":["array"],"items":{"$ref":"ConversationMessage"},"maxItems":128},"tools":{"type":["array"],"items":{"$ref":"ConversationTool"},"maxItems":128},"handoffs":{"type":["array"],"items":{"$ref":"ConversationHandoff"},"maxItems":256},"more":{"type":["boolean"]},"truncated":{"type":["boolean"]}},"required":["conversationId","messages","tools","handoffs","more","truncated"]}',
  ),
  ConversationErrorCode: JSON.parse(
    '{"type":["string"],"enum":["agent_not_configured","agent_unsupported","sandbox_unavailable","environment_not_configured","environment_unavailable","model_unavailable","approval_mode_unavailable","approval_mode_not_applied","approval_mode_uncertain","model_change_not_applied","model_change_uncertain","agent_sign_in_required","approval_request_conflict","turn_running","conversations_not_configured","unknown_method","invalid_request","conversation_not_found","conversation_capacity","conversation_closed","conversation_configuration_changed","conversation_state_unreadable","deferred_source_unavailable","deferred_source_changed","conversation_storage_unavailable","temporarily_unavailable","audit_unavailable","submission_conflict","submission_unresolved","stale_permission","agent_startup_deadline","agent_operation_failed","image_input_unsupported","attachment_not_found","attachment_unavailable","attachment_capacity","attachment_storage_unavailable","attachment_cleanup_unavailable","upload_ticket_invalid","upload_failed","unsupported_image","image_too_large","conversation_deleted","conversation_erasure_incomplete","mcp_app_unknown","mcp_server_mismatch","mcp_tool_not_for_app","mcp_session_unavailable","mcp_approval_denied","mcp_approval_expired","mcp_cancelled","mcp_request_too_large","mcp_result_too_large","mcp_timed_out","mcp_remote_error","mcp_unauthorized","mcp_unreachable","mcp_insufficient_scope","capabilities_refused","share_target_not_paired","share_grant_changed","idempotency_conflict","message_quota_exceeded","drive_policy_unenforceable","revoked","revoked_after_save","unavailable_after_save","channel_not_found","app_limit_reached"]}',
  ),
  ConversationEvent: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"$ref":"ConversationEventCursor"},"cursor":{"$ref":"ConversationEventCursor"},"kind":{"$ref":"ConversationEventKind"},"executionId":{"type":["string"],"minLength":1,"maxLength":256},"toolId":{"type":["string"],"minLength":1,"maxLength":256},"name":{"type":["string"],"minLength":1,"maxLength":1024},"status":{"type":["string"],"minLength":1,"maxLength":256},"outcome":{"type":["string"],"minLength":1,"maxLength":256,"enum":["completed","output_limit","request_limit","refused","cancelled","failed"]}},"required":["id","cursor","kind"],"allOf":[{"if":{"properties":{"kind":{"const":"turn.accepted"}}},"then":{"required":["executionId","status"],"properties":{"status":{"const":"accepted"}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]},{"required":["outcome"]}]}}},{"if":{"properties":{"kind":{"const":"turn.started"}}},"then":{"required":["executionId","status"],"properties":{"status":{"const":"running"}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]},{"required":["outcome"]}]}}},{"if":{"properties":{"kind":{"const":"turn.ended"}}},"then":{"required":["executionId","status","outcome"],"properties":{"status":{"const":"settled"}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]}]}}},{"if":{"properties":{"kind":{"const":"tool.updated"}}},"then":{"required":["executionId","toolId"],"properties":{"status":{"enum":["pending","running","completed","failed"]}},"not":{"anyOf":[{"required":["outcome"]}]}}},{"if":{"properties":{"kind":{"const":"state.changed"}}},"then":{"oneOf":[{"required":["status"],"properties":{"status":{"const":"opened"}},"not":{"anyOf":[{"required":["executionId"]},{"required":["toolId"]},{"required":["name"]},{"required":["outcome"]}]}},{"required":["executionId","status","outcome"],"properties":{"status":{"const":"settlement_updated"}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]}]}},{"required":["executionId","status"],"properties":{"status":{"enum":["queued","injected","settled","cancelled","waiting_permission","permission_cancelled","permission_declined","permission_deadline_answered","waiting_question","question_closed","stop_requested"]}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]},{"required":["outcome"]}]}}]}}]}',
  ),
  ConversationEventCursor: JSON.parse(
    '{"type":["string"],"minLength":1,"maxLength":4096}',
  ),
  ConversationEventKind: JSON.parse(
    '{"type":["string"],"enum":["turn.accepted","turn.started","turn.ended","tool.updated","state.changed"]}',
  ),
  ConversationEvents: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"cursor":{"$ref":"ConversationEventCursor"},"events":{"type":["array"],"items":{"$ref":"ConversationEvent"},"maxItems":64}},"required":["subscriptionId","cursor","events"]}',
  ),
  ConversationForkParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"sourceConversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["conversationId","requestId","sourceConversationId"]}',
  ),
  ConversationHandoff: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"handoffId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"kind":{"type":["string"],"enum":["switch","fork"]},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"afterExecutionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"from":{"$ref":"ConversationHandoffAgent"},"to":{"$ref":"ConversationHandoffAgent"},"turns":{"type":["array"],"items":{"$ref":"ConversationCarriedTurn"},"maxItems":256},"omittedTurns":{"type":["integer"],"minimum":0,"maximum":4294967295}},"required":["handoffId","kind","atMs"]}',
  ),
  ConversationHandoffAgent: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["model"]}',
  ),
  ConversationLease: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["live","ending","ended","interrupted","refused","unreadable"]},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"environment":{"type":["string"],"enum":["here","ssh","peer","boat"]},"host":{"type":["string"],"minLength":1,"maxLength":253,"x-utf8MaxBytes":253},"sandbox":{"type":["string"],"enum":["harness_default","none"]},"cause":{"type":["string"],"enum":["stopped","closed","revoked","expired","lost","idle"]},"cleanup":{"type":["string"],"enum":["confirmed","forced","not_held"]},"refusal":{"type":["string"],"enum":["sandbox_unavailable","environment_unreachable","environment_version_mismatch","environment_busy","agent_unavailable","environment_platform_unsupported","environment_install_failed"]},"droppedEvents":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"commands":{"type":["integer"],"minimum":1,"maximum":4}},"required":["state","droppedEvents"]}',
  ),
  ConversationLifecycle: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"phase":{"$ref":"ConversationLifecyclePhase"},"failure":{"$ref":"ConversationStartupFailure"},"evidenceFailure":{"$ref":"ConversationAttachmentEvidenceFailure"}},"required":["phase"],"allOf":[{"if":{"properties":{"phase":{"const":"failed"}},"required":["phase"]},"then":{"required":["failure"]},"else":{"not":{"required":["failure"]}}}]}',
  ),
  ConversationLifecyclePhase: JSON.parse(
    '{"type":["string"],"enum":["absent","starting","attached","failed"]}',
  ),
  ConversationListParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"archived":{"type":["boolean"]}},"required":[]}',
  ),
  ConversationListResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversations":{"type":["array"],"items":{"$ref":"ConversationSummary"},"maxItems":500},"complete":{"type":["boolean"]},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sharedConversationIds":{"type":["array"],"items":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"maxItems":256,"uniqueItems":true}},"required":["conversations","complete","serverNowMs"]}',
  ),
  ConversationListed: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"list":{"$ref":"ConversationListResult"}},"required":["subscriptionId","list"]}',
  ),
  ConversationMcpTool: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"server":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"tool":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"resourceUri":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"argumentsJson":{"type":["string"],"maxLength":32768,"x-utf8MaxBytes":32768}},"required":["server","tool"]}',
  ),
  ConversationMessage: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"userText":{"type":["string"],"minLength":0,"maxLength":65536,"x-utf8MaxBytes":65536},"retried":{"type":["boolean"]},"resumedFrom":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"resumeAttempt":{"type":["integer"],"minimum":1,"maximum":255},"retryOwed":{"type":["boolean"]},"retryAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"attachments":{"type":["array"],"maxItems":10,"items":{"$ref":"ImageAttachment"}},"uploads":{"type":["array"],"maxItems":10,"items":{"$ref":"UploadedFileAttachment"}},"files":{"type":["array"],"maxItems":10,"items":{"$ref":"LinkedFile"}},"app":{"$ref":"ConversationMessageApp"},"agent":{"$ref":"ConversationAgentSource"},"status":{"$ref":"ConversationMessageStatus"},"error":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"authenticationRequired":{"type":["boolean"]},"requiredWorkFailed":{"type":["boolean"]},"usageLimit":{"$ref":"ConversationUsageLimit"},"steeringTarget":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"parts":{"type":["array"],"maxItems":4096,"items":{"$ref":"ConversationPart"}},"steeringOffset":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"startsAt":{"$ref":"ConversationPartPosition"}},"required":["executionId","userText","attachments","files","status","parts"]}',
  ),
  ConversationMessageApp: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"toolId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"server":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"tool":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}},"required":["executionId","toolId","server","tool"]}',
  ),
  ConversationMessageDelivery: JSON.parse(
    '{"type":["string"],"enum":["record_only","next_turn"]}',
  ),
  ConversationMessageParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"text":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192},"delivery":{"$ref":"ConversationMessageDelivery"}},"required":["conversationId","requestId","text","delivery"]}',
  ),
  ConversationMessageReceipt: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"messageId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"acceptedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"deliveryState":{"$ref":"ConversationMessageState"},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"retiredReason":{"$ref":"ConversationMessageRetiredReason"}},"required":["requestId","messageId","acceptedAtMs","deliveryState"]}',
  ),
  ConversationMessageRetiredReason: JSON.parse(
    '{"type":["string"],"enum":["expired","permission_lost","withdrawn"]}',
  ),
  ConversationMessageState: JSON.parse(
    '{"type":["string"],"enum":["recorded","pending","assigned","retired"]}',
  ),
  ConversationMessageStatus: JSON.parse(
    '{"type":["string"],"enum":["queued","running","completed","cancelled","failed","injected","unresolved"]}',
  ),
  ConversationMessageStatusParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["conversationId","requestId"]}',
  ),
  ConversationMessageStatusResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"found":{"type":["boolean"]},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"messageId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"acceptedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"deliveryState":{"$ref":"ConversationMessageState"},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"retiredReason":{"$ref":"ConversationMessageRetiredReason"}},"required":["found","requestId"]}',
  ),
  ConversationMutationResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]}},"required":["requestId","applied"]}',
  ),
  ConversationNote: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"messageId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"text":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192},"acceptedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"delivery":{"$ref":"ConversationMessageDelivery"},"deliveryState":{"$ref":"ConversationMessageState"},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"retiredReason":{"$ref":"ConversationMessageRetiredReason"},"afterExecutionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"author":{"$ref":"ConversationNoteAuthor"}},"required":["messageId","text","acceptedAtMs","delivery","deliveryState","author"]}',
  ),
  ConversationNoteAuthor: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ConversationNoteAuthorKind"},"surface":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"agent":{"$ref":"ConversationAgentSource"}},"required":["kind","surface"]}',
  ),
  ConversationNoteAuthorKind: JSON.parse(
    '{"type":["string"],"enum":["owner","grant","agent"]}',
  ),
  ConversationNoticeKind: JSON.parse(
    '{"type":["string"],"enum":["review","hook","deadline"]}',
  ),
  ConversationObserveCursor: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"incarnation":{"type":["string"],"minLength":1,"x-utf8MaxBytes":128},"boundary":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"creation":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"id":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"owner":{"$ref":"WorkOwner"}},"required":["incarnation","boundary","creation","id"]}',
  ),
  ConversationObserveParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"archived":{"type":["boolean"]},"cursor":{"$ref":"ConversationObserveCursor"}},"required":[]}',
  ),
  ConversationObserveResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversations":{"type":["array"],"items":{"$ref":"ConversationSummary"},"maxItems":256},"complete":{"type":["boolean"]},"cursor":{"$ref":"ConversationObserveCursor"}},"required":["conversations","complete"]}',
  ),
  ConversationPart: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"kind":{"type":["string"],"enum":["text","thought","tool","local_notice"]},"text":{"type":["string"],"maxLength":65536,"x-utf8MaxBytes":65536},"toolId":{"type":["string"],"maxLength":256,"x-utf8MaxBytes":256},"noticeId":{"type":["string"],"maxLength":20,"x-utf8MaxBytes":20,"pattern":"^[1-9][0-9]{0,19}$|^$"},"noticeKind":{"$ref":"ConversationNoticeKind"},"messageId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["offset","kind","text","toolId","noticeId"]}',
  ),
  ConversationPartPosition: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"part":{"type":["integer"],"minimum":0,"maximum":4294967295},"byte":{"type":["integer"],"minimum":0,"maximum":4294967295}},"required":["part","byte"]}',
  ),
  ConversationPauseAutoPickParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"paused":{"type":["boolean"]}},"required":["conversationId","askId","paused"]}',
  ),
  ConversationPauseAutoPickResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"applied":{"type":["boolean"]}},"required":["applied"]}',
  ),
  ConversationPeekResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"executionId":{"type":["string","null"],"minLength":1,"maxLength":256}},"required":["conversationId","executionId"]}',
  ),
  ConversationPending: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"text":{"type":["string"],"minLength":0,"maxLength":8192,"x-utf8MaxBytes":8192},"attachments":{"type":["array"],"maxItems":10,"items":{"$ref":"ImageAttachment"}},"uploads":{"type":["array"],"maxItems":10,"items":{"$ref":"UploadedFileAttachment"}},"files":{"type":["array"],"maxItems":10,"items":{"$ref":"LinkedFile"}},"app":{"$ref":"ConversationMessageApp"},"agent":{"$ref":"ConversationAgentSource"},"mode":{"$ref":"ConversationPendingMode"}},"required":["executionId","text","attachments","files","mode"]}',
  ),
  ConversationPendingMode: JSON.parse('{"type":["string"],"enum":["queued","steering"]}'),
  ConversationPermission: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"review":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"permissionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"toolId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"minLength":0,"maxLength":2048,"x-utf8MaxBytes":2048},"options":{"type":["array"],"items":{"$ref":"ConversationPermissionOption"},"maxItems":64,"minItems":1},"toolName":{"type":["string"],"maxLength":256,"x-utf8MaxBytes":256},"origin":{"$ref":"ConversationPermissionOrigin"},"ask":{"$ref":"ConversationPermissionAsk"},"argumentsJson":{"type":["string"],"maxLength":33554432,"x-utf8MaxBytes":33554432},"deadline":{"$ref":"ConversationPermissionDeadline"}},"required":["review","executionId","permissionId","toolId","title","options","toolName","argumentsJson","origin","ask"]}',
  ),
  ConversationPermissionAnswerErrorDetails: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"selectionState":{"$ref":"ConversationPermissionSelectionState"}},"required":["selectionState"]}',
  ),
  ConversationPermissionAsk: JSON.parse('{"type":["string"],"enum":["tool","message"]}'),
  ConversationPermissionDeadline: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"waitMs":{"type":["integer"],"minimum":1,"maximum":86400000},"dueAtMs":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"effect":{"$ref":"ConversationPermissionOptionEffect"},"reason":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f-\\\\u009f]*[^\\\\s\\\\u0000-\\\\u001f\\\\u007f-\\\\u009f][^\\\\u0000-\\\\u001f\\\\u007f-\\\\u009f]*$"},"stopsTurn":{"type":["boolean"]}},"required":["waitMs","dueAtMs","effect","reason","stopsTurn"],"allOf":[{"if":{"properties":{"effect":{"const":"allow"}},"required":["effect"]},"then":{"properties":{"stopsTurn":{"const":false}}}}]}',
  ),
  ConversationPermissionOption: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"label":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"effect":{"$ref":"ConversationPermissionOptionEffect"}},"required":["id","label","effect"]}',
  ),
  ConversationPermissionOptionEffect: JSON.parse(
    '{"type":["string"],"enum":["allow","deny"]}',
  ),
  ConversationPermissionOrigin: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ConversationPermissionOriginKind"},"server":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"tool":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}},"required":["kind"]}',
  ),
  ConversationPermissionOriginKind: JSON.parse(
    '{"type":["string"],"enum":["harness","app"]}',
  ),
  ConversationPermissionReviewParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"review":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"offset":{"type":["integer"],"minimum":0,"maximum":268435455},"maxBytes":{"type":["integer"],"minimum":1,"maximum":32768}},"required":["conversationId","review","offset","maxBytes"]}',
  ),
  ConversationPermissionReviewResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0},"totalBytes":{"type":["integer"],"minimum":0,"maximum":268435456},"data":{"type":["string"],"maxLength":43692}},"required":["offset","totalBytes","data"]}',
  ),
  ConversationPermissionRulesParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["requestId"]}',
  ),
  ConversationPermissionRulesResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"rules":{"type":["array"],"maxItems":256,"items":{"$ref":"PermissionRule"}}},"required":["requestId","rules"]}',
  ),
  ConversationPermissionSelectionState: JSON.parse(
    '{"type":["string"],"enum":["pending","consumed","unknown"]}',
  ),
  ConversationPlanProgress: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"completed":{"type":["integer"],"minimum":0,"maximum":256},"inProgress":{"type":["integer"],"minimum":0,"maximum":256},"total":{"type":["integer"],"minimum":1,"maximum":256}},"required":["completed","inProgress","total"]}',
  ),
  ConversationPlanStep: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"text":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":800},"status":{"type":["string"],"enum":["pending","in_progress","done","failed","skipped"]},"note":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":800}},"required":["text","status"]}',
  ),
  ConversationPoint: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"at":{"$ref":"ConversationPartPosition"}},"required":["executionId"]}',
  ),
  ConversationQuestion: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"question":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"questionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"message":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"questions":{"type":["array"],"maxItems":16,"items":{"$ref":"ConversationAsked"}}},"required":["question","executionId","questionId","message","questions"]}',
  ),
  ConversationQuestionChoice: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"values":{"type":["array"],"maxItems":32,"items":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024}},"ownWords":{"type":["string","null"],"maxLength":1024,"x-utf8MaxBytes":1024}},"required":["key","values"]}',
  ),
  ConversationQuestionEntry: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"question":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"message":{"type":["string"],"minLength":1,"maxLength":48,"x-utf8MaxBytes":48}},"required":["question","message"]}',
  ),
  ConversationQuestionReviewParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"question":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"offset":{"type":["integer"],"minimum":0,"maximum":268435455},"maxBytes":{"type":["integer"],"minimum":1,"maximum":32768}},"required":["conversationId","question","offset","maxBytes"]}',
  ),
  ConversationQuestionReviewResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0},"totalBytes":{"type":["integer"],"minimum":0,"maximum":268435456},"data":{"type":["string"],"maxLength":43692}},"required":["offset","totalBytes","data"]}',
  ),
  ConversationReadEarlierParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"before":{"$ref":"ConversationPoint"},"after":{"$ref":"ConversationPoint"}},"required":["conversationId","before"]}',
  ),
  ConversationReadParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["conversationId"]}',
  ),
  ConversationReceipt: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"disposition":{"$ref":"ConversationDisposition"}},"required":["executionId","disposition"]}',
  ),
  ConversationReceiptParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"operation":{"$ref":"ConversationCommandOperation"},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"text":{"type":["string"],"minLength":0,"maxLength":8192,"x-utf8MaxBytes":8192},"attachments":{"type":["array"],"maxItems":10,"items":{"$ref":"ImageAttachment"}},"uploads":{"type":["array"],"maxItems":10,"items":{"$ref":"UploadedFileAttachment"}},"files":{"type":["array"],"maxItems":10,"items":{"$ref":"LinkedFile"}},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"approvalMode":{"$ref":"ApprovalMode"},"environment":{"type":["string"],"minLength":1,"maxLength":253,"x-utf8MaxBytes":253},"channelId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"}},"required":["conversationId","requestId","operation"]}',
  ),
  ConversationReceiptResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"found":{"type":["boolean"]},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"stage":{"$ref":"ConversationCommandStage"},"outcome":{"$ref":"ConversationCommandOutcome"}},"required":["found","requestId"]}',
  ),
  ConversationRecordsHeadParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"accessEpoch":{"type":["string"],"pattern":"^[1-9][0-9]{0,19}$","maxLength":20},"receiverId":{"type":["string"],"x-utf8MaxBytes":128}},"required":["conversationId","accessEpoch","receiverId"]}',
  ),
  ConversationRecordsHeadResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"scope":{"$ref":"RecordScope"},"head":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20}},"required":["scope","head"]}',
  ),
  ConversationRecordsPageParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"accessEpoch":{"type":["string"],"pattern":"^[1-9][0-9]{0,19}$","maxLength":20},"request":{"$ref":"RecordPageRequest"}},"required":["conversationId","accessEpoch","request"]}',
  ),
  ConversationRecordsPageResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"request":{"$ref":"RecordPageRequest"},"records":{"type":["array"],"minItems":1,"maxItems":16,"items":{"$ref":"RecordWireRecord"}}},"required":["request","records"]}',
  ),
  ConversationRemoveParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["conversationId","requestId","executionId"]}',
  ),
  ConversationRenameParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"minLength":1,"maxLength":48,"x-utf8MaxBytes":192}},"required":["conversationId","requestId","title"]}',
  ),
  ConversationReorderOutcome: JSON.parse(
    '{"type":["string"],"enum":["applied","unchanged","queue_changed","priority_conflict"]}',
  ),
  ConversationReorderParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"executionIds":{"type":["array"],"maxItems":64,"uniqueItems":true,"items":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}},"required":["conversationId","requestId","executionIds"]}',
  ),
  ConversationReorderResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"outcome":{"$ref":"ConversationReorderOutcome"}},"required":["requestId","outcome"]}',
  ),
  ConversationReviewEntry: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"review":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"origin":{"type":["string"],"enum":["harness","app"]},"toolName":{"type":["string"],"maxLength":64,"x-utf8MaxBytes":64}},"required":["review","origin","toolName"]}',
  ),
  ConversationRevokePermissionRuleParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"ruleId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["requestId","ruleId"]}',
  ),
  ConversationRevokePermissionRuleResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]}},"required":["requestId","applied"]}',
  ),
  ConversationRuntime: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"model":{"type":["string"],"maxLength":4096,"x-utf8MaxBytes":4096},"provider":{"type":["string"],"maxLength":4096,"x-utf8MaxBytes":4096},"workspace":{"type":["string"],"maxLength":4096,"x-utf8MaxBytes":4096},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"modelName":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"contextWindowTokens":{"type":["integer"],"minimum":1,"maximum":4294967295},"reasoning":{"type":["boolean"]}},"required":["model","provider","workspace","agent","modelName","contextWindowTokens","reasoning"]}',
  ),
  ConversationSendParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"text":{"type":["string"],"minLength":0,"maxLength":8192,"x-utf8MaxBytes":8192},"attachments":{"type":["array"],"maxItems":10,"items":{"$ref":"ImageAttachment"}},"uploads":{"type":["array"],"maxItems":10,"items":{"$ref":"UploadedFileAttachment"}},"files":{"type":["array"],"maxItems":10,"items":{"$ref":"LinkedFile"}},"spoken":{"type":["boolean"]}},"required":["conversationId","requestId","executionId","text","attachments","files"]}',
  ),
  ConversationSetApprovalModeParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"mode":{"$ref":"ApprovalMode"}},"required":["conversationId","requestId","mode"]}',
  ),
  ConversationSetApprovalModeResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"mode":{"$ref":"ApprovalMode"}},"required":["requestId","mode"]}',
  ),
  ConversationSetModelParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["conversationId","requestId","model"]}',
  ),
  ConversationSetModelResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"approvalMode":{"$ref":"ApprovalMode"},"effect":{"$ref":"ModelChangeEffect"}},"required":["requestId","model","approvalMode","effect"]}',
  ),
  ConversationSetUsageLimitAutoContinueParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"enabled":{"type":["boolean"]}},"required":["requestId","enabled"]}',
  ),
  ConversationSetUsageLimitAutoContinueResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"enabled":{"type":["boolean"]}},"required":["requestId","enabled"]}',
  ),
  ConversationSetup: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["running","ready","failed"]},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"steps":{"type":["array"],"minItems":1,"maxItems":8,"items":{"$ref":"ConversationSetupStep"}}},"required":["state","steps"]}',
  ),
  ConversationSetupStep: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"step":{"type":["string"],"enum":["creating","waking","installing","connecting","starting"]},"startedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"endedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["step","startedAtMs"]}',
  ),
  ConversationShare: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"capabilities":{"type":["array"],"minItems":1,"maxItems":3,"uniqueItems":true,"items":{"$ref":"ConversationCapability"}},"policy":{"$ref":"ConversationToolPolicy"},"policyRevision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"grantedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["credentialId","capabilities","policyRevision","grantedAtMs"]}',
  ),
  ConversationShareParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"capabilities":{"type":["array"],"minItems":1,"maxItems":3,"uniqueItems":true,"items":{"$ref":"ConversationCapability"}},"policy":{"$ref":"ConversationToolPolicy"},"expectedPolicyRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["conversationId","requestId","credentialId","capabilities"]}',
  ),
  ConversationShareResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]},"policyRevision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["requestId","applied","policyRevision"]}',
  ),
  ConversationSharesCursor: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"grantedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"credentialId":{"type":["string"],"minLength":1,"maxLength":256}},"required":["grantedAtMs","credentialId"]}',
  ),
  ConversationSharesParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"cursor":{"$ref":"ConversationSharesCursor"},"pageSize":{"type":["integer"],"minimum":1,"maximum":8}},"required":["conversationId","pageSize"]}',
  ),
  ConversationSharesResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"ConversationShare"},"maxItems":8},"changeRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"cursor":{"$ref":"ConversationSharesCursor"}},"required":["items","changeRevision"]}',
  ),
  ConversationStartupFailure: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"$ref":"ConversationStartupFailureCode"},"message":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048}},"required":["code","message"]}',
  ),
  ConversationStartupFailureCode: JSON.parse(
    '{"type":["string"],"enum":["audit","provider","storage","cleanup"]}',
  ),
  ConversationStopParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["conversationId","requestId","executionId"]}',
  ),
  ConversationSubscribeEventsParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"after":{"$ref":"ConversationEventCursor"},"replay":{"type":["boolean"]},"kinds":{"type":["array"],"items":{"$ref":"ConversationEventKind"},"minItems":1,"maxItems":5,"uniqueItems":true}},"required":["conversationId"],"not":{"required":["after","replay"]}}',
  ),
  ConversationSubscribeListParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"archived":{"type":["boolean"]}},"required":[]}',
  ),
  ConversationSubscribeParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"after":{"$ref":"ConversationViewCursor"}},"required":["conversationId"]}',
  ),
  ConversationSubscribeResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"}},"required":["subscriptionId"]}',
  ),
  ConversationSubscriptionEndReason: JSON.parse(
    '{"type":["string"],"enum":["lagging","refused","source_closed","too_large"]}',
  ),
  ConversationSubscriptionEnded: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"reason":{"$ref":"ConversationSubscriptionEndReason"},"code":{"type":["string"],"minLength":1,"maxLength":64},"lastEventCursor":{"$ref":"ConversationEventCursor"},"lastDelivered":{"$ref":"ConversationViewCursor"}},"required":["subscriptionId","reason"]}',
  ),
  ConversationSubscriptionErrorCode: JSON.parse(
    '{"type":["string"],"enum":["subscription_capacity","subscription_duplicate","unknown_subscription","cursor_ahead","incarnation_changed","grant_log_floor"]}',
  ),
  ConversationSubscriptionId: JSON.parse(
    '{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^[1-9][0-9]{0,19}$"}',
  ),
  ConversationSummary: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"title":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"preview":{"type":["string","null"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"running":{"type":["boolean"]},"runningSinceMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"plan":{"$ref":"ConversationPlanProgress"},"archived":{"type":["boolean"]},"channelId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"ask":{"$ref":"OwnerAsk"},"questions":{"type":["array"],"maxItems":16,"items":{"$ref":"ConversationQuestionEntry"}}},"required":["conversationId","title","preview","createdAtMs","updatedAtMs","running","archived"]}',
  ),
  ConversationSwitchAgentParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["conversationId","requestId","agent","model"]}',
  ),
  ConversationTool: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"backgroundTaskId":{"type":["string"],"minLength":1,"maxLength":128,"pattern":"^[A-Za-z0-9_-]+$"},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"toolId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"minLength":0,"maxLength":2048,"x-utf8MaxBytes":2048},"kind":{"type":["string"],"enum":["","read","edit","search","fetch","execute","think","delete","move","switch_mode","other"]},"status":{"type":["string"],"minLength":0,"maxLength":64,"x-utf8MaxBytes":64},"details":{"type":["string"],"maxLength":16384,"x-utf8MaxBytes":16384},"input":{"type":["string"],"maxLength":32768,"x-utf8MaxBytes":32768},"mcp":{"$ref":"ConversationMcpTool"},"structuredContent":{"type":["string"],"maxLength":16384,"x-utf8MaxBytes":16384},"nativeHooks":{"$ref":"NativeHooksChoice"},"startedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"endedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"changes":{"type":["array"],"maxItems":16,"items":{"$ref":"ConversationToolChange"}},"changesCut":{"type":["boolean"]}},"required":["executionId","toolId","title","kind","status","details","input"]}',
  ),
  ConversationToolChange: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"before":{"type":["string"],"maxLength":7000,"x-utf8MaxBytes":7000},"after":{"type":["string"],"maxLength":7000,"x-utf8MaxBytes":7000},"cut":{"type":["boolean"]}},"required":["path","after","cut"]}',
  ),
  ConversationToolPolicy: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"preset":{"$ref":"ConversationToolPreset"},"allow":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":48,"x-utf8MaxBytes":48}},"deny":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":48,"x-utf8MaxBytes":48}}},"required":[]}',
  ),
  ConversationToolPreset: JSON.parse(
    '{"type":["string"],"enum":["read_only_tools","no_shell","ask_everything","all"]}',
  ),
  ConversationUnreadable: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]*)$"},"afterExecutionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["id"]}',
  ),
  ConversationUnshareParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"expectedPolicyRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["conversationId","requestId","credentialId"]}',
  ),
  ConversationUnsubscribeParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"}},"required":["subscriptionId"]}',
  ),
  ConversationUsageLimit: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"provider":{"type":["string"],"enum":["claude","codex"]},"recovery":{"type":["string"],"enum":["timed_reset","user_action","unknown"]},"resetsAtMs":{"type":["integer"],"minimum":1704067200000,"maximum":4102444800000},"autoResuming":{"type":["boolean"]}},"required":["provider","recovery"]}',
  ),
  ConversationView: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"revision":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"serverNowMs":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"messages":{"type":["array"],"items":{"$ref":"ConversationMessage"},"maxItems":128},"pending":{"type":["array"],"items":{"$ref":"ConversationPending"},"maxItems":128},"permissions":{"type":["array"],"items":{"$ref":"ConversationReviewEntry"},"maxItems":144},"tools":{"type":["array"],"items":{"$ref":"ConversationTool"},"maxItems":128},"plan":{"$ref":"ConversationAgentPlan"},"capabilities":{"$ref":"ConversationCapabilities"},"lifecycle":{"$ref":"ConversationLifecycle"},"truncated":{"type":["boolean"]},"earlier":{"type":["boolean"]},"interactionViewError":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"queueComplete":{"type":["boolean"]},"transcriptState":{"type":["string"],"enum":["not_loaded","partial","complete_empty","complete","stale","unknown"]},"runtime":{"$ref":"ConversationRuntime"},"setup":{"type":["array"],"maxItems":2,"items":{"$ref":"ConversationSetup"}},"lease":{"$ref":"ConversationLease"},"artifacts":{"type":["array"],"items":{"$ref":"ConversationArtifact"},"maxItems":64},"artifactsTotal":{"type":["integer"],"minimum":0,"maximum":4294967295},"notes":{"type":["array"],"items":{"$ref":"ConversationNote"},"maxItems":64},"handoffs":{"type":["array"],"items":{"$ref":"ConversationHandoff"},"maxItems":256},"unreadable":{"type":["array"],"items":{"$ref":"ConversationUnreadable"},"maxItems":32},"unreadableTruncated":{"type":["boolean"]},"title":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"questions":{"type":["array"],"maxItems":8,"items":{"$ref":"ConversationQuestionEntry"}},"approvalMode":{"$ref":"ApprovalMode"},"approvalModes":{"type":["array"],"items":{"$ref":"ApprovalModeChoice"},"maxItems":3},"approvalModeChange":{"$ref":"ApprovalModeChange"},"modelChange":{"$ref":"ModelChange"},"usageLimitAutoContinue":{"type":["boolean"]},"modelChangeEffect":{"$ref":"ModelChangeEffect"},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["conversationId","revision","serverNowMs","messages","pending","permissions","tools","capabilities","lifecycle","truncated","earlier","queueComplete","transcriptState","title","questions","artifacts","artifactsTotal","notes","handoffs","unreadable","unreadableTruncated","approvalMode","approvalModes","model"]}',
  ),
  ConversationViewCursor: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"incarnation":{"type":["string"],"minLength":1,"maxLength":128},"position":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20}},"required":["incarnation","position"]}',
  ),
  ConversationViewed: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"cursor":{"$ref":"ConversationViewCursor"},"view":{"$ref":"ConversationView"}},"required":["subscriptionId","cursor","view"]}',
  ),
  ConversationWebhookCursorParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"includeSourceHead":{"type":["boolean"]}},"required":["conversationId","credentialId"]}',
  ),
  ConversationWebhookCursorResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"scope":{"$ref":"RecordScope"},"position":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20},"resetRequired":{"type":["boolean"]},"requestId":{"type":["string","null"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"observedSourceHead":{"$ref":"ConversationRecordsHeadResult"}},"required":["scope","position","resetRequired","requestId"]}',
  ),
  ConversationWebhookResetParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"requestId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["conversationId","credentialId","requestId"]}',
  ),
  ConversationWebhookResetResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"receiptId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"scope":{"$ref":"RecordScope"},"position":{"type":["string"],"const":"0"},"appliedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["requestId","receiptId","scope","position","appliedAtMs"]}',
  ),
  CredentialIssueParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256},"principal":{"$ref":"ProductPrincipal"},"membership":{"$ref":"ProductMembership"},"expiresAt":{"type":["integer","null"],"minimum":0,"maximum":9007199254740991},"grants":{"type":["array"],"items":{"$ref":"ProductGrant"},"minItems":1,"maxItems":16}},"required":["requestId","principal","membership","grants"]}',
  ),
  CredentialListParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{},"required":[]}',
  ),
  CredentialListResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"credentials":{"type":["array"],"items":{"$ref":"ProductCredentialMetadata"},"maxItems":1000}},"required":["credentials"]}',
  ),
  CredentialRevokeParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256},"credentialId":{"type":["string"],"minLength":1,"maxLength":256}},"required":["requestId","credentialId"]}',
  ),
  CredentialRevokeResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["credentialId","revision"]}',
  ),
  DecisionSettings: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"autoPick":{"type":["boolean"]},"autoPickAfterSeconds":{"type":["integer"],"minimum":60,"maximum":86400}},"required":["autoPick","autoPickAfterSeconds"]}',
  ),
  DeviceDisk: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["mount","totalBytes","usedBytes"],"properties":{"mount":{"type":["string"],"maxLength":128},"totalBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"usedBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  ),
  DeviceMachine: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["hostname","os","osVersion","arch","cpus","cpuPermille","memoryTotalBytes","memoryUsedBytes","diskTotalBytes","diskUsedBytes"],"properties":{"hostname":{"type":["string"],"maxLength":128},"os":{"type":["string"],"maxLength":128},"osVersion":{"type":["string"],"maxLength":128},"arch":{"type":["string"],"maxLength":128},"cpus":{"type":["integer"],"minimum":0,"maximum":4294967295},"cpuPermille":{"type":["integer"],"minimum":0,"maximum":1000},"memoryTotalBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"memoryUsedBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"diskTotalBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"diskUsedBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"disks":{"type":["array"],"items":{"$ref":"DeviceDisk"},"maxItems":16}}}',
  ),
  DevicesListResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"hub":{"$ref":"DeviceMachine"},"listening":{"type":["string"],"maxLength":64}}}',
  ),
  DirectoryCapability: JSON.parse('{"type":["string"],"enum":["read","write"]}'),
  DirectoryGrant: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"receiverId":{"type":["string"],"minLength":1,"maxLength":256},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"path":{"type":["string"],"minLength":1,"maxLength":4096},"capabilities":{"type":["array"],"maxItems":2,"items":{"$ref":"DirectoryCapability"}}},"required":["receiverId","revision","capabilities"]}',
  ),
  DirectoryGrantsResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"grants":{"type":["array"],"maxItems":1000,"items":{"$ref":"DirectoryGrant"}}},"required":["grants"]}',
  ),
  DirectoryRevokeParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"credentialId":{"type":["string"],"minLength":1,"maxLength":256}},"required":["requestId","credentialId"]}',
  ),
  DirectoryRevokeResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":[]}',
  ),
  DirectoryShareParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"path":{"type":["string"],"minLength":1,"maxLength":4096},"capabilities":{"type":["array"],"minItems":1,"maxItems":2,"uniqueItems":true,"items":{"$ref":"DirectoryCapability"}}},"required":["requestId","credentialId","path","capabilities"]}',
  ),
  DirectoryShareResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["revision"]}',
  ),
  ElicitationForwardingSupport: JSON.parse(
    '{"type":["string"],"enum":["unknown","unsupported","supported_with_correlated_round_trip"]}',
  ),
  EmptyResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{},"required":[]}',
  ),
  ExistingCredentialResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"credential":{"$ref":"ProductCredentialMetadata"},"secretUnavailable":{"type":["boolean"],"const":true}},"required":["credential","secretUnavailable"]}',
  ),
  FileLines: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"start":{"type":["integer"],"minimum":1},"end":{"type":["integer"],"minimum":1}},"required":["start","end"]}',
  ),
  FileRef: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"$ref":"ChangesPath"},"lines":{"$ref":"FileLines"}},"required":["path"]}',
  ),
  GithubAccount: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["integer"],"minimum":0},"login":{"type":["string"],"minLength":1,"maxLength":256}},"required":["id","login"]}',
  ),
  GithubCode: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"userCode":{"type":["string"],"minLength":1,"maxLength":64},"verificationUri":{"type":["string"],"minLength":1,"maxLength":2048},"expiresInSeconds":{"type":["integer"],"minimum":0}},"required":["userCode","verificationUri","expiresInSeconds"]}',
  ),
  GithubConnectEnd: JSON.parse(
    '{"type":["string"],"enum":["expired","denied","cancelled","rejected","unreachable","store_unavailable","audit_unavailable"]}',
  ),
  GithubConnectState: JSON.parse(
    '{"type":["string"],"enum":["signed_out","connecting","connected"]}',
  ),
  GithubConnection: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"GithubConnectState"},"liveEvents":{"$ref":"GithubLiveEvents"},"account":{"$ref":"GithubAccount"},"code":{"$ref":"GithubCode"},"last":{"$ref":"GithubConnectEnd"},"unrecorded":{"type":["boolean"],"const":true},"installUrl":{"type":["string"],"minLength":1,"maxLength":2048}},"required":["state","installUrl"]}',
  ),
  GithubErrorCode: JSON.parse(
    '{"type":["string"],"enum":["github_not_configured","github_unreachable","github_rejected","github_storage_unavailable","github_audit_unavailable","github_live_unavailable","github_live_capacity","vault_locked","github_not_connected"]}',
  ),
  GithubLiveEvents: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"repositories":{"type":["integer"],"minimum":0,"maximum":16},"gaps":{"type":["integer"],"minimum":0,"maximum":16}},"required":["enabled","repositories","gaps"]}',
  ),
  GithubLiveEventsParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"acceptGaps":{"type":["boolean"]}},"required":["enabled"]}',
  ),
  GithubRepositoriesResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["repositories","complete","installUrl"],"properties":{"repositories":{"type":["array"],"maxItems":1000,"items":{"$ref":"GithubRepository"}},"complete":{"type":["boolean"]},"installUrl":{"type":["string"],"minLength":1,"maxLength":2048}}}',
  ),
  GithubRepository: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["id","fullName","private","archived"],"properties":{"id":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"fullName":{"type":["string"],"minLength":3,"maxLength":140,"pattern":"^[A-Za-z0-9][A-Za-z0-9-]{0,38}/[A-Za-z0-9._-]{1,100}$"},"private":{"type":["boolean"]},"archived":{"type":["boolean"]}}}',
  ),
  GrantFrameEntry: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"absent":{"type":["boolean"]},"capabilities":{"type":["string"],"enum":["read","comment","use"]},"policyRevision":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20}},"required":["conversationId","absent"]}',
  ),
  GrantStreamCursor: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"incarnation":{"type":["string"],"minLength":1,"maxLength":128},"position":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20}},"required":["incarnation","position"]}',
  ),
  GrantsChanged: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"cursor":{"$ref":"GrantStreamCursor"},"complete":{"type":["boolean"]},"replaces":{"type":["boolean"]},"snapshotId":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^[1-9][0-9]{0,19}$"},"grants":{"type":["array"],"items":{"$ref":"GrantFrameEntry"}}},"required":["subscriptionId","cursor","complete","replaces","grants"]}',
  ),
  GrantsPageParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"snapshotId":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^[1-9][0-9]{0,19}$"},"after":{"$ref":"GrantStreamCursor"}},"required":["subscriptionId","snapshotId"]}',
  ),
  GrantsSubscribeParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"after":{"$ref":"GrantStreamCursor"}},"required":[]}',
  ),
  GrantsUnsubscribeParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"}},"required":["subscriptionId"]}',
  ),
  GroupChangeResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["revision","groupId"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  ),
  GroupCreateParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["revision","parentId","name"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"parentId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":80}}}',
  ),
  GroupDeleteParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["revision","groupId"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  ),
  GroupErrorCode: JSON.parse(
    '{"type":["string"],"enum":["invalid_request","revision_conflict","group_not_found","group_parent_not_found","group_root_fixed","group_cycle","group_too_deep","group_has_children","group_owns_resources","group_has_shares","group_member_not_found","group_already_member","group_not_member","group_capacity","group_store_unavailable"]}',
  ),
  GroupListResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["revision","groups"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"groups":{"type":["array"],"maxItems":64,"items":{"$ref":"GroupView"}}}}',
  ),
  GroupMemberParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["revision","groupId","membershipId"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"membershipId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  ),
  GroupMemberView: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["membershipId","principalId"],"properties":{"membershipId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"principalId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  ),
  GroupMembersParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["groupId"],"properties":{"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  ),
  GroupMembersResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["revision","groupId","members"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"members":{"type":["array"],"maxItems":32,"items":{"$ref":"GroupMemberView"}}}}',
  ),
  GroupMoveParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["revision","groupId","parentId"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"parentId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  ),
  GroupRenameParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["revision","groupId","name"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":80}}}',
  ),
  GroupRevisionConflictDetails: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["revision"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  ),
  GroupView: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["id","parentId","name","memberCount"],"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"parentId":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":80},"memberCount":{"type":["integer"],"minimum":0,"maximum":32}}}',
  ),
  GuidePart: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"title":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":480},"body":{"type":["string"],"minLength":1,"maxLength":4000,"x-utf8MaxBytes":16000},"files":{"type":["array"],"items":{"$ref":"FileRef"},"maxItems":2000,"minItems":1}},"required":["title","body","files"]}',
  ),
  IdentityProviderDiscovery: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"issuer":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"clientId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"audience":{"type":["string"],"minLength":1,"maxLength":63,"pattern":"^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$"},"scopes":{"type":["array"],"minItems":1,"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":128}}},"required":["issuer","clientId","audience","scopes"]}',
  ),
  ImageAttachment: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mimeType":{"type":["string"],"enum":["image/png","image/jpeg","image/gif","image/webp"]},"size":{"type":["integer"],"minimum":1,"maximum":5242880}},"required":["digest","mimeType","size"]}',
  ),
  IncomingElicitationSupport: JSON.parse(
    '{"type":["string"],"enum":["unknown","unsupported","supported_with_correlated_round_trip"]}',
  ),
  InstallableAgent: JSON.parse(
    '{"type":["string"],"enum":["claude","codex","opencode","kiro"]}',
  ),
  InstalledApp: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"appId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"packageVersion":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"conversations":{"type":["integer"],"minimum":0},"running":{"type":["integer"],"minimum":0}},"required":["appId","packageVersion"]}',
  ),
  Issue: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["issueId","number","projectId","title","description","status","priority","labels","external","createdBy","createdAt","updatedAt","version","helpers","changeSeq","childCount","doneChildren","entryCount","lastEntryAt"],"properties":{"issueId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"number":{"type":["integer"],"minimum":1,"maximum":4294967295},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"description":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"descriptionCut":{"type":["boolean"],"enum":[true]},"descriptionSourceBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"status":{"$ref":"IssueStatus"},"priority":{"$ref":"IssuePriority"},"labels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"parentId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"external":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueExternal"}},"mirrorOf":{"$ref":"IssueExternal"},"createdBy":{"$ref":"IssueActor"},"createdAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"version":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"changeSeq":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lead":{"$ref":"IssueAssignment"},"helpers":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueAssignment"}},"childCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"doneChildren":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"entryCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastEntryAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  ),
  IssueActor: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["kind","id"],"properties":{"kind":{"type":["string"],"enum":["person","thread","tracker"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  ),
  IssueAssignment: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["threadId","startedAt"],"properties":{"threadId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"startedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  ),
  IssueCard: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["issueId","number","projectId","title","status","priority","labels","external","createdBy","createdAt","updatedAt","version","helpers","changeSeq","childCount","doneChildren","descriptionBytes","helperCount","entryCount","lastEntryAt"],"properties":{"issueId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"number":{"type":["integer"],"minimum":1,"maximum":4294967295},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"descriptionBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"status":{"$ref":"IssueStatus"},"priority":{"$ref":"IssuePriority"},"labels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"parentId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"external":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueExternal"}},"mirrorOf":{"$ref":"IssueExternal"},"createdBy":{"$ref":"IssueActor"},"createdAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"version":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"changeSeq":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lead":{"$ref":"IssueAssignment"},"helpers":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueAssignment"}},"childCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"doneChildren":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"helperCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"entryCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastEntryAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  ),
  IssueChanged: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["subscriptionId","after","cursor","issues"],"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"after":{"$ref":"IssueCursor"},"cursor":{"$ref":"IssueCursor"},"issues":{"type":["array"],"minItems":1,"maxItems":64,"items":{"$ref":"IssueCard"}}}}',
  ),
  IssueCommentParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["issue","body"],"properties":{"owner":{"$ref":"WorkOwner"},"issue":{"type":["string"],"minLength":1,"maxLength":36,"pattern":"^(iss_[0-9a-f]{32}|[1-9][0-9]{0,8})$"},"body":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"intent":{"$ref":"IssueIntent"}}}',
  ),
  IssueCommentResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["entryId","issueId","at"],"properties":{"entryId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^ent_[0-9a-f]{32}$"},"issueId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"at":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  ),
  IssueCounts: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["subscriptionId","projects"],"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"projects":{"type":["array"],"maxItems":1024,"items":{"$ref":"IssueProjectCount"}}}}',
  ),
  IssueCreateParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["projectId","title"],"properties":{"owner":{"$ref":"WorkOwner"},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"description":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"priority":{"$ref":"IssuePriority"},"labels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"parent":{"type":["string"],"minLength":1,"maxLength":36,"pattern":"^(iss_[0-9a-f]{32}|[1-9][0-9]{0,8})$"},"external":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueExternal"}},"leadThreadId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"startLead":{"$ref":"IssueStartLead"}}}',
  ),
  IssueCreateResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  ),
  IssueCursor: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["incarnation","changeSeq"],"properties":{"incarnation":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]{1,64}$"},"changeSeq":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  ),
  IssueDecision: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["threadId","decisionId"],"properties":{"threadId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"decisionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  ),
  IssueEntry: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["entryId","at","author","kind"],"properties":{"entryId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^ent_[0-9a-f]{32}$"},"at":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"author":{"$ref":"IssueActor"},"kind":{"type":["string"],"enum":["comment","event"]},"body":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"bodyBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"bodyCut":{"type":["boolean"],"enum":[true]},"intent":{"$ref":"IssueIntent"},"decision":{"$ref":"IssueDecision"},"event":{"$ref":"IssueEvent"}}}',
  ),
  IssueEntryAck: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["entryId","issueId","at"],"properties":{"entryId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^ent_[0-9a-f]{32}$"},"issueId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"at":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  ),
  IssueErrorCode: JSON.parse(
    '{"type":["string"],"enum":["invalid_request","issue_not_found","issue_stale","issue_closed","issue_status_move","issue_already_there","issue_not_there","issue_unchanged","issue_own_parent","issue_too_many_links","issue_thread_not_found","issue_project_external","issue_project_not_external","issue_source_not_connected","issue_source_not_found","issue_source_unauthorized","issue_source_unreachable","issue_not_permitted","issues_unavailable","issue_parent_cycle","issue_parent_too_deep","issue_parent_other_project","issue_too_many_helpers","issue_mirror_field","issue_source_stale","issue_source_changed","issue_link_taken","issue_link_from_source","issue_source_pending","issue_source_rate_limited","issue_thread_not_started"]}',
  ),
  IssueEvent: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["change"],"properties":{"change":{"type":["string"],"enum":["opened","statusChanged","priorityChanged","titleChanged","descriptionChanged","labelsChanged","parentChanged","handedTo","leadRemoved","helperAdded","helperRemoved","linked","unlinked","subIssueOpened"]},"from":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"to":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"fromBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"toBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"fromCut":{"type":["boolean"],"enum":[true]},"toCut":{"type":["boolean"],"enum":[true]},"fromLabels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"toLabels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"threadId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"source":{"type":["string"],"enum":["github"]},"reference":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"childId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"childNumber":{"type":["integer"],"minimum":1,"maximum":4294967295},"opened":{"$ref":"IssueOpenedValues"}}}',
  ),
  IssueExternal: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["source","reference"],"properties":{"source":{"type":["string"],"enum":["github"]},"reference":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  ),
  IssueGithubChanged: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["subscriptionId","issueId"],"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"issueId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"}}}',
  ),
  IssueGithubCheck: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["name","state"],"properties":{"name":{"type":["string"],"maxLength":256,"x-utf8MaxBytes":256,"minLength":1},"state":{"type":["string"],"enum":["passed","failed","running","queued","skipped"]},"seconds":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  ),
  IssueGithubIssue: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["reference","title","closed"],"properties":{"reference":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"maxLength":1024,"x-utf8MaxBytes":1024},"closed":{"type":["boolean"]}}}',
  ),
  IssueGithubPull: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["reference","title","state","roll","commits","base","reviewers","review","checks","checksTruncated","checking"],"properties":{"reference":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"maxLength":1024,"x-utf8MaxBytes":1024},"state":{"type":["string"],"enum":["open","draft","merged","closed"]},"roll":{"type":["string"],"enum":["merged","failed","passed","running","noChecks"]},"commits":{"type":["integer"],"minimum":0,"maximum":1000000},"base":{"type":["string"],"maxLength":256,"x-utf8MaxBytes":256},"mergedBy":{"type":["string"],"minLength":1,"maxLength":39,"x-utf8MaxBytes":39},"conflicts":{"type":["boolean"]},"reviewers":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":39,"x-utf8MaxBytes":39}},"review":{"type":["string"],"enum":["none","commented","approved","changesRequested","unknown"]},"checks":{"type":["array"],"maxItems":50,"items":{"$ref":"IssueGithubCheck"}},"checksTruncated":{"type":["boolean"]},"checking":{"type":["boolean"]}}}',
  ),
  IssueGithubRefresh: JSON.parse('{"type":["string"],"enum":["cached","now"]}'),
  IssueHandOffParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["issue","version"],"properties":{"owner":{"$ref":"WorkOwner"},"issue":{"type":["string"],"minLength":1,"maxLength":36,"pattern":"^(iss_[0-9a-f]{32}|[1-9][0-9]{0,8})$"},"version":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"threadId":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"startLead":{"$ref":"IssueStartLead"}}}',
  ),
  IssueHandOffResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  ),
  IssueIntent: JSON.parse(
    '{"type":["string"],"enum":["note","plan","update","question","review","done"]}',
  ),
  IssueLinkExternalParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["issue","version","external","linked"],"properties":{"owner":{"$ref":"WorkOwner"},"issue":{"type":["string"],"minLength":1,"maxLength":36,"pattern":"^(iss_[0-9a-f]{32}|[1-9][0-9]{0,8})$"},"version":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"external":{"$ref":"IssueExternal"},"linked":{"type":["boolean"]}}}',
  ),
  IssueLinkExternalResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  ),
  IssueListParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"owner":{"$ref":"WorkOwner"},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"status":{"$ref":"IssueStatus"},"includeClosed":{"type":["boolean"]},"before":{"$ref":"IssueCursor"}}}',
  ),
  IssueListResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["issues","head","more"],"properties":{"issues":{"type":["array"],"maxItems":256,"items":{"$ref":"IssueCard"}},"before":{"$ref":"IssueCursor"},"head":{"$ref":"IssueCursor"},"more":{"type":["boolean"]},"restarted":{"type":["boolean"],"enum":[true]}}}',
  ),
  IssueOpenedValues: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["title","description","descriptionBytes","status","priority","labels","external"],"properties":{"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"description":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"descriptionBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"descriptionCut":{"type":["boolean"],"enum":[true]},"status":{"$ref":"IssueStatus"},"priority":{"$ref":"IssuePriority"},"labels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"parentId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"external":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueExternal"}},"leadThreadId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  ),
  IssuePageCursor: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["number"],"properties":{"number":{"type":["integer"],"minimum":1,"maximum":4294967295}}}',
  ),
  IssuePageParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["subscriptionId"],"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"cursor":{"$ref":"IssuePageCursor"},"closedSince":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"parent":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"}}}',
  ),
  IssuePageResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["issues","complete"],"properties":{"issues":{"type":["array"],"maxItems":256,"items":{"$ref":"IssueCard"}},"complete":{"type":["boolean"]},"cursor":{"$ref":"IssuePageCursor"}}}',
  ),
  IssuePriority: JSON.parse(
    '{"type":["string"],"enum":["none","urgent","high","medium","low"]}',
  ),
  IssueProjectCount: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["projectId","open"],"properties":{"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"open":{"type":["integer"],"minimum":0,"maximum":4294967295}}}',
  ),
  IssueReadGithubParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["issue","refresh"],"properties":{"owner":{"$ref":"WorkOwner"},"issue":{"type":["string"],"minLength":1,"maxLength":36,"pattern":"^(iss_[0-9a-f]{32}|[1-9][0-9]{0,8})$"},"refresh":{"$ref":"IssueGithubRefresh"}}}',
  ),
  IssueReadGithubResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["issueId","readAt","fresh","pullRequests","issues","truncated"],"properties":{"issueId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"readAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"fresh":{"type":["boolean"]},"retryAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"pullRequests":{"type":["array"],"maxItems":10,"items":{"$ref":"IssueGithubPull"}},"issues":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueGithubIssue"}},"truncated":{"type":["boolean"]}}}',
  ),
  IssueReadParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"owner":{"$ref":"WorkOwner"},"issue":{"type":["string"],"minLength":1,"maxLength":36,"pattern":"^(iss_[0-9a-f]{32}|[1-9][0-9]{0,8})$"},"before":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^ent_[0-9a-f]{32}$"}}}',
  ),
  IssueReadResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["issue","entries","moreEntries"],"properties":{"issue":{"$ref":"Issue"},"entries":{"type":["array"],"maxItems":100,"items":{"$ref":"IssueEntry"}},"moreEntries":{"type":["boolean"]}}}',
  ),
  IssueReadSourceParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["projectId"],"properties":{"owner":{"$ref":"WorkOwner"},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"}}}',
  ),
  IssueReadTextParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"owner":{"$ref":"WorkOwner"},"issue":{"type":["string"],"minLength":1,"maxLength":36,"pattern":"^(iss_[0-9a-f]{32}|[1-9][0-9]{0,8})$"},"entryId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^ent_[0-9a-f]{32}$"},"field":{"type":["string"],"enum":["description","body","from","to"]}}}',
  ),
  IssueReadTextResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["text","bytes"],"properties":{"text":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"bytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  ),
  IssueSetHelperParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["issue","version","threadId","helping"],"properties":{"owner":{"$ref":"WorkOwner"},"issue":{"type":["string"],"minLength":1,"maxLength":36,"pattern":"^(iss_[0-9a-f]{32}|[1-9][0-9]{0,8})$"},"version":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"threadId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"helping":{"type":["boolean"]}}}',
  ),
  IssueSetHelperResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  ),
  IssueSetSourceParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["projectId","source"],"properties":{"owner":{"$ref":"WorkOwner"},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"source":{"$ref":"IssueSource"},"sourceVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  ),
  IssueSetStatusParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["issue","version","action"],"properties":{"owner":{"$ref":"WorkOwner"},"issue":{"type":["string"],"minLength":1,"maxLength":36,"pattern":"^(iss_[0-9a-f]{32}|[1-9][0-9]{0,8})$"},"version":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"action":{"type":["string"],"enum":["close","cancel","reopen","park","unpark"]}}}',
  ),
  IssueSetStatusResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  ),
  IssueSource: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["kind"],"properties":{"kind":{"type":["string"],"enum":["nessa","github"]},"repository":{"type":["string"],"minLength":3,"maxLength":140,"pattern":"^[A-Za-z0-9][A-Za-z0-9-]{0,38}/[A-Za-z0-9._-]{1,100}$"}}}',
  ),
  IssueSourceChanged: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["subscriptionId","projectId","source","sync"],"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"source":{"$ref":"IssueSourceView"},"sync":{"$ref":"IssueSyncStatus"}}}',
  ),
  IssueSourceResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["projectId","source","sync"],"properties":{"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"source":{"$ref":"IssueSourceView"},"sync":{"$ref":"IssueSyncStatus"}}}',
  ),
  IssueSourceView: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["kind","state"],"properties":{"kind":{"type":["string"],"enum":["nessa","github"]},"repository":{"type":["string"],"minLength":3,"maxLength":140,"pattern":"^[A-Za-z0-9][A-Za-z0-9-]{0,38}/[A-Za-z0-9._-]{1,100}$"},"repositoryId":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"state":{"type":["string"],"enum":["pending","armed"]}}}',
  ),
  IssueStartLead: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  ),
  IssueStatus: JSON.parse(
    '{"type":["string"],"enum":["backlog","todo","working","review","done","canceled"]}',
  ),
  IssueSubscribeParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"owner":{"$ref":"WorkOwner"},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"after":{"$ref":"IssueCursor"}}}',
  ),
  IssueSubscribeResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["subscriptionId","head","resumed"],"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"},"head":{"$ref":"IssueCursor"},"resumed":{"type":["boolean"]}}}',
  ),
  IssueSyncParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["projectId"],"properties":{"owner":{"$ref":"WorkOwner"},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"}}}',
  ),
  IssueSyncResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["status"],"properties":{"status":{"$ref":"IssueSyncStatus"}}}',
  ),
  IssueSyncStatus: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["state","sourceVersion"],"properties":{"state":{"type":["string"],"enum":["off","idle","syncing"]},"sourceVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastSyncedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastOutcome":{"type":["string"],"enum":["complete","paging","not_connected","unauthorized","not_found","unreachable","rate_limited","too_many_changes"]},"lastAttemptAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"readSoFar":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  ),
  IssueUnsubscribeParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["subscriptionId"],"properties":{"subscriptionId":{"$ref":"ConversationSubscriptionId"}}}',
  ),
  IssueUpdateParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["issue","version"],"properties":{"owner":{"$ref":"WorkOwner"},"issue":{"type":["string"],"minLength":1,"maxLength":36,"pattern":"^(iss_[0-9a-f]{32}|[1-9][0-9]{0,8})$"},"version":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"description":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"priority":{"$ref":"IssuePriority"},"labels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"parent":{"type":["string","null"],"minLength":1,"maxLength":36,"pattern":"^(iss_[0-9a-f]{32}|[1-9][0-9]{0,8})$"}}}',
  ),
  IssueUpdateResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  ),
  IssuedCredentialResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"credential":{"$ref":"ProductCredentialMetadata"},"secret":{"type":["string"],"minLength":1,"maxLength":16384}},"required":["credential","secret"]}',
  ),
  LinkedFile: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096,"pattern":"^(?:/(?!\\\\.{1,2}(?:/|$))[^/\\\\u0000-\\\\u001f\\\\u007f\\\\u0080-\\\\u009f]+)+$"}},"required":["path"]}',
  ),
  McpAppReference: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"toolId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"instanceId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["executionId","toolId","instanceId"]}',
  ),
  McpAuthorizationPhase: JSON.parse(
    '{"type":["string"],"enum":["unauthenticated","consent_needed","pending_consent","ready","scope_required","authorization_incomplete","revoking","revocation_incomplete"]}',
  ),
  McpCallToolParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"app":{"$ref":"McpAppReference"},"server":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"tool":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"argumentsJson":{"type":["string"],"maxLength":32768,"x-utf8MaxBytes":32768}},"required":["conversationId","requestId","app","server","tool"]}',
  ),
  McpCallToolResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"resultJson":{"type":["string"],"minLength":2,"maxLength":57344,"x-utf8MaxBytes":57344}},"required":["resultJson"]}',
  ),
  McpInspectedTool: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"]},"readOnlyHint":{"type":["boolean"]},"destructiveHint":{"type":["boolean"]},"ui":{"$ref":"McpInspectedUi"}},"required":["name"]}',
  ),
  McpInspectedUi: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"uri":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"csp":{"$ref":"McpUiCsp"},"permissions":{"$ref":"McpUiPermissions"}},"required":["uri","csp","permissions"]}',
  ),
  McpReadResourceParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"app":{"$ref":"McpAppReference"},"server":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"uri":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048}},"required":["conversationId","requestId","app","server","uri"]}',
  ),
  McpReadResourceResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"uri":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"mimeType":{"type":["string"],"const":"text/html;profile=mcp-app"},"size":{"type":["integer"],"minimum":0,"maximum":4194304},"sha256":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64},"ticket":{"type":["string"],"pattern":"^[A-Za-z0-9_-]{43}$","minLength":43,"maxLength":43},"expiresInMs":{"type":["integer"],"const":60000},"csp":{"$ref":"McpUiCsp"},"permissions":{"$ref":"McpUiPermissions"},"domain":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"prefersBorder":{"type":["boolean"]}},"required":["uri","mimeType","size","sha256","ticket","expiresInMs","csp","permissions"]}',
  ),
  McpReleaseAppParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"app":{"$ref":"McpAppReference"}},"required":["conversationId","requestId","app"]}',
  ),
  McpRemoteErrorDetails: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["integer"],"minimum":-9007199254740991,"maximum":9007199254740991},"message":{"type":["string"],"maxLength":512,"x-utf8MaxBytes":2048}},"required":["code","message"]}',
  ),
  McpRemoteObservation: JSON.parse(
    '{"type":["string"],"enum":["acknowledged","unsupported","unconfirmed"]}',
  ),
  McpSendMessageParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"app":{"$ref":"McpAppReference"},"server":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"text":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192}},"required":["conversationId","requestId","app","server","text"]}',
  ),
  McpSendMessageResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["executionId"]}',
  ),
  McpServerAuthorization: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"phase":{"$ref":"McpAuthorizationPhase"},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"tokenExpired":{"type":["boolean"]},"refreshFailing":{"type":["boolean"]},"scopeRequired":{"type":["boolean"]},"remoteObservation":{"$ref":"McpRemoteObservation"},"domainsDigest":{"type":["string"]}},"required":["phase","generation","tokenExpired","refreshFailing","scopeRequired"]}',
  ),
  McpServerEnvEntry: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"]},"value":{"type":["string","null"]}},"required":["name","value"]}',
  ),
  McpServerInput: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"McpServerKind"},"name":{"type":["string"]},"command":{"type":["string"]},"args":{"type":["array"],"items":{"type":["string"]}},"env":{"type":["array"],"items":{"$ref":"McpServerEnvEntry"}},"enabled":{"type":["boolean"]},"url":{"type":["string"]}},"required":["kind","name","enabled"]}',
  ),
  McpServerKind: JSON.parse('{"type":["string"],"enum":["stdio","remote"]}'),
  McpServerListEntry: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"McpServerKind"},"name":{"type":["string"]},"command":{"type":["string"]},"args":{"type":["array"],"items":{"type":["string"]}},"envNames":{"type":["array"],"items":{"type":["string"]}},"enabled":{"type":["boolean"]},"managed":{"type":["boolean"]},"id":{"type":["string"]},"url":{"type":["string"]},"authorization":{"$ref":"McpServerAuthorization"}},"required":["kind","name","enabled","managed"]}',
  ),
  McpServerProblemCode: JSON.parse(
    '{"type":["string"],"enum":["too_many","duplicate_name","name","command","arguments","environment_name","reserved_environment_name","environment_value","environment_value_missing","environment_name_repeated","url","duplicate_server_id"]}',
  ),
  McpServersAuditUnavailableDetails: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"applied":{"type":["boolean"]},"code":{"$ref":"McpServersErrorCode"}},"required":["applied"]}',
  ),
  McpServersAuthorizationHeldDetails: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"applied":{"type":["boolean"]}},"required":["applied"]}',
  ),
  McpServersAuthorizeParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["string"]},"id":{"type":["string"]}},"required":["revision","id"]}',
  ),
  McpServersAuthorizeResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"status":{"type":["string"],"enum":["not_required","pending_consent","ready"]},"attemptId":{"type":["string"]},"consentUrl":{"type":["string"]},"deadlineMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["status"]}',
  ),
  McpServersConfigTooLargeDetails: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["string"]}},"required":["revision"]}',
  ),
  McpServersErrorCode: JSON.parse(
    '{"type":["string"],"enum":["mcp_servers_not_configured","mcp_servers_invalid","mcp_servers_reserved_name","mcp_servers_not_found","mcp_servers_revision_conflict","mcp_servers_busy","mcp_servers_config_invalid","mcp_servers_config_too_large","mcp_servers_storage_unavailable","audit_unavailable","mcp_servers_stopping","mcp_server_start_failed","mcp_server_timed_out","mcp_server_gone","mcp_server_malformed","mcp_server_remote_error","mcp_server_unreachable","mcp_server_unauthorized","mcp_server_insufficient_scope","mcp_server_session_collision","mcp_servers_authorization_held","mcp_servers_store_unavailable","mcp_servers_registration_unsupported","mcp_servers_discovery_failed","mcp_servers_authorization_incomplete"]}',
  ),
  McpServersInspectCut: JSON.parse(
    '{"type":["string"],"enum":["tools","ui","bytes","stopping"]}',
  ),
  McpServersInspectParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"]}},"required":["name"]}',
  ),
  McpServersInspectResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"complete":{"type":["boolean"]},"cut":{"$ref":"McpServersInspectCut"},"tools":{"type":["array"],"items":{"$ref":"McpInspectedTool"}}},"required":["complete","tools"]}',
  ),
  McpServersInvalidDetails: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"problem":{"$ref":"McpServerProblemCode"},"server":{"type":["string"]},"name":{"type":["string"]}},"required":["problem"]}',
  ),
  McpServersListResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["string"]},"servers":{"type":["array"],"items":{"$ref":"McpServerListEntry"}}},"required":["revision","servers"]}',
  ),
  McpServersRemoveParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["string"]},"name":{"type":["string"]}},"required":["revision","name"]}',
  ),
  McpServersRevisionConflictDetails: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["string"]}},"required":["revision"]}',
  ),
  McpServersRevokeParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["string"]},"id":{"type":["string"]}},"required":["revision","id"]}',
  ),
  McpServersRevokeResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"settled":{"type":["boolean"]},"localDrained":{"type":["boolean"]},"secretDeleted":{"type":["boolean"]},"remoteObservation":{"$ref":"McpRemoteObservation"},"evidenceAcknowledged":{"type":["boolean"]}},"required":["settled","localDrained","secretDeleted","evidenceAcknowledged"]}',
  ),
  McpServersSaveParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["string"]},"previousName":{"type":["string"]},"server":{"$ref":"McpServerInput"}},"required":["revision","server"]}',
  ),
  McpServersStorageUnavailableDetails: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"applied":{"type":["boolean"]}},"required":["applied"]}',
  ),
  McpServersWriteResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["string"]},"live":{"type":["boolean"]}},"required":["revision","live"]}',
  ),
  McpUiCsp: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"connectDomains":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"maxItems":64},"resourceDomains":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"maxItems":64},"frameDomains":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"maxItems":64},"baseUriDomains":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"maxItems":64}},"required":["connectDomains","resourceDomains","frameDomains","baseUriDomains"]}',
  ),
  McpUiPermissions: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"camera":{"type":["boolean"]},"microphone":{"type":["boolean"]},"geolocation":{"type":["boolean"]},"clipboardWrite":{"type":["boolean"]}},"required":["camera","microphone","geolocation","clipboardWrite"]}',
  ),
  McpUpdateModelContextParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"app":{"$ref":"McpAppReference"},"server":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"text":{"type":["string"],"maxLength":8192,"x-utf8MaxBytes":8192},"structuredContentJson":{"type":["string"],"maxLength":8192,"x-utf8MaxBytes":8192}},"required":["conversationId","requestId","app","server"]}',
  ),
  MembershipRole: JSON.parse('{"type":["string"],"enum":["admin","member"]}'),
  MembershipState: JSON.parse('{"type":["string"],"enum":["active","disabled"]}'),
  ModelChange: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"status":{"type":["string"],"enum":["changing","recovery_required"]},"requestedModel":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["requestId","requestedModel","status"]}',
  ),
  ModelChangeEffect: JSON.parse(
    '{"type":["string"],"enum":["subsequentResponses","nextTurn"]}',
  ),
  ModelSwitchReportingSupport: JSON.parse(
    '{"type":["string"],"enum":["unsupported_not_implemented","supported_after_validated_switch"]}',
  ),
  NativeHookSuppressionSupport: JSON.parse(
    '{"type":["string"],"enum":["unknown","unsupported","supported_for_user_configured_hooks"]}',
  ),
  NativeHooksAgent: JSON.parse('{"type":["string"],"enum":["claude","codex"]}'),
  NativeHooksChoice: JSON.parse('{"type":["string"],"enum":["off","on"]}'),
  OwnerAsk: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"question":{"type":["string"],"minLength":1,"maxLength":160,"x-utf8MaxBytes":160},"choices":{"type":["array"],"minItems":2,"maxItems":4,"items":{"$ref":"OwnerAskChoice"}},"recommended":{"type":["integer"],"minimum":0,"maximum":3},"reason":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"askedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"access":{"$ref":"OwnerAskAccess"},"summary":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"autoPick":{"type":["string"],"enum":["allowed","never"]},"background":{"type":["string"],"minLength":1,"maxLength":3000,"x-utf8MaxBytes":3000},"steps":{"type":["array"],"maxItems":6,"items":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":120}},"askedOf":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["askId","question","choices","recommended","reason","askedAtMs"]}',
  ),
  OwnerAskAccess: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"mode":{"type":["string"],"enum":["auto","full"]},"grants":{"type":["array"],"minItems":3,"maxItems":3,"items":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200}}},"required":["mode","grants"]}',
  ),
  OwnerAskChoice: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"label":{"type":["string"],"minLength":1,"maxLength":40,"x-utf8MaxBytes":40},"consequence":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"undo":{"type":["string"],"enum":["easy","costly","no"]},"effort":{"type":["string"],"enum":["small","medium","large"]},"pros":{"type":["array"],"maxItems":2,"items":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":120}},"cons":{"type":["array"],"maxItems":2,"items":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":120}}},"required":["label","consequence"]}',
  ),
  OwnerChoice: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["owner","name","people"],"properties":{"owner":{"$ref":"WorkOwner"},"name":{"type":["string","null"],"minLength":1,"maxLength":80},"people":{"type":["integer"],"minimum":1,"maximum":9007199254740991}}}',
  ),
  OwnerChoicesResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["revision","owners"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"owners":{"type":["array"],"minItems":1,"maxItems":65,"items":{"$ref":"OwnerChoice"}}}}',
  ),
  OwnerDecision: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"ask":{"$ref":"OwnerAsk"},"outcome":{"$ref":"OwnerDecisionOutcome"},"autoPickPaused":{"type":["boolean"],"const":true},"autoPickDueAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["ask"]}',
  ),
  OwnerDecisionOutcome: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"OwnerDecisionState"},"text":{"type":["string"],"maxLength":1024,"x-utf8MaxBytes":1024},"choice":{"type":["integer"],"minimum":0,"maximum":3},"by":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"auto":{"type":["boolean"],"const":true},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["state","atMs"]}',
  ),
  OwnerDecisionState: JSON.parse(
    '{"type":["string"],"enum":["decided","replaced","withdrawn"]}',
  ),
  OwnerPeopleParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["owner"],"properties":{"owner":{"$ref":"WorkOwner"}}}',
  ),
  OwnerPeopleResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["people","complete"],"properties":{"people":{"type":["array"],"maxItems":128,"items":{"$ref":"OwnerPerson"}},"complete":{"type":["boolean"]}}}',
  ),
  OwnerPerson: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["principalId","you"],"properties":{"principalId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"you":{"type":["boolean"]}}}',
  ),
  OwnerTransferParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["requestId","to"],"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"channelId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"to":{"$ref":"WorkOwner"}}}',
  ),
  OwnerTransferResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["from","to","conversations"],"properties":{"from":{"$ref":"WorkOwner"},"to":{"$ref":"WorkOwner"},"conversations":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  ),
  PairingActivationStop: JSON.parse(
    '{"type":["string"],"enum":["retryable","permanent"]}',
  ),
  PairingApproveParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"invitationId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":16,"minItems":16},"deviceKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32}},"required":["invitationId","deviceKey"]}',
  ),
  PairingApproveResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"status":{"$ref":"PairingOwnerStatus"},"activationStopped":{"$ref":"PairingActivationStop"}},"required":["status"]}',
  ),
  PairingCreateParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"samePerson":{"type":["boolean"]},"enrollee":{"$ref":"PairingEnrollee"}},"required":[]}',
  ),
  PairingCreateResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"],"maxLength":9,"minLength":9},"status":{"$ref":"PairingOwnerStatus"}},"required":["code","status"]}',
  ),
  PairingEnrollee: JSON.parse(
    '{"type":["string"],"enum":["device","ownerPhone","gateway"]}',
  ),
  PairingErrorCode: JSON.parse(
    '{"type":["string"],"enum":["pairing_not_configured","pairing_not_found","pairing_slot_occupied","pairing_capacity","pairing_conflict","pairing_ineligible","pairing_busy","pairing_unavailable","pairing_address_in_use","pairing_audit_unavailable","pairing_linking_off","pairing_tunnel_incomplete"]}',
  ),
  PairingInitiator: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"PairingInitiatorKind"},"principalId":{"type":["string"],"minLength":1,"maxLength":256},"deviceKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32}},"required":["kind"]}',
  ),
  PairingInitiatorKind: JSON.parse(
    '{"type":["string"],"enum":["local_operator","principal","device","system"]}',
  ),
  PairingInvitationParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"invitationId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":16,"minItems":16}},"required":["invitationId"]}',
  ),
  PairingLinkingApply: JSON.parse(
    '{"type":["string"],"enum":["unchanged","restarting"]}',
  ),
  PairingOwnerPhase: JSON.parse(
    '{"type":["string"],"enum":["available","claimed","approved","staging","active","terminal"]}',
  ),
  PairingOwnerStatus: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"samePerson":{"type":["boolean"]},"invitationId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":16,"minItems":16},"consentId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":16,"minItems":16},"generation":{"type":["integer"],"minimum":1},"class":{"type":["string"],"minLength":1,"maxLength":64},"grant":{"$ref":"ProductGrant"},"createdAtMs":{"type":["integer"],"minimum":0},"expiresAtMs":{"type":["integer"],"minimum":0},"phase":{"$ref":"PairingOwnerPhase"},"claimedDeviceKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"receiver":{"$ref":"PairingReceiver"},"terminal":{"$ref":"PairingTerminal"},"cleanupPending":{"type":["boolean"]}},"required":["invitationId","consentId","generation","class","grant","createdAtMs","expiresAtMs","phase","cleanupPending"]}',
  ),
  PairingPendingResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"PairingOwnerStatus"}}},"required":["items"]}',
  ),
  PairingReceiver: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"receiverId":{"type":["string"],"minLength":1,"maxLength":256},"accessEpoch":{"type":["integer"],"minimum":1}},"required":["receiverId","accessEpoch"]}',
  ),
  PairingSetLinkingParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]}},"required":["enabled"]}',
  ),
  PairingSetLinkingResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"applies":{"$ref":"PairingLinkingApply"}},"required":["enabled","applies"]}',
  ),
  PairingSetTunnelParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"mode":{"$ref":"PairingTunnelMode"},"hostname":{"type":["string"],"minLength":1,"maxLength":270},"token":{"type":["string"],"minLength":1,"maxLength":4096}},"required":["enabled"]}',
  ),
  PairingSetTunnelResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"mode":{"$ref":"PairingTunnelMode"},"applies":{"$ref":"PairingLinkingApply"}},"required":["enabled","mode","applies"]}',
  ),
  PairingTerminal: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"cause":{"$ref":"PairingTerminalCause"},"initiator":{"$ref":"PairingInitiator"}},"required":["cause","initiator"]}',
  ),
  PairingTerminalCause: JSON.parse(
    '{"type":["string"],"enum":["credential_revoked","denied","cancelled","expired","restarted"]}',
  ),
  PairingTunnelMode: JSON.parse('{"type":["string"],"enum":["quick","named"]}'),
  PairingTunnelResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"mode":{"$ref":"PairingTunnelMode"},"hostname":{"type":["string"],"maxLength":270},"hasToken":{"type":["boolean"]},"ingress":{"type":["string"],"maxLength":64},"status":{"$ref":"PairingTunnelStatus"},"address":{"type":["string"],"maxLength":270},"failure":{"type":["string"],"maxLength":32}},"required":["enabled","mode","hasToken","ingress","status"]}',
  ),
  PairingTunnelStatus: JSON.parse(
    '{"type":["string"],"enum":["off","starting","ready","failed"]}',
  ),
  PeerEnrollParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"address":{"type":["string"],"minLength":1,"maxLength":64},"code":{"type":["string"],"maxLength":9,"minLength":9},"relay":{"type":["string"],"minLength":3,"maxLength":255,"x-utf8MaxBytes":255}},"required":["address","code"]}',
  ),
  PeerErrorCode: JSON.parse(
    '{"type":["string"],"enum":["peer_not_configured","peer_not_found","peer_exists","peer_capacity","peer_busy","peer_unreachable","peer_invitation_refused","peer_wrong_invitation","peer_own_gateway","peer_unavailable","peer_audit_unavailable"]}',
  ),
  PeerFollowParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"peerKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32},"conversations":{"type":["array"],"items":{"type":["string"],"minLength":36,"maxLength":36},"minItems":0,"maxItems":256,"uniqueItems":true},"keepBytes":{"type":["integer"],"minimum":1048576,"maximum":268435456}},"required":["peerKey","conversations","keepBytes"]}',
  ),
  PeerFollowResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"peerKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32},"conversations":{"type":["array"],"items":{"type":["string"],"minLength":36,"maxLength":36},"minItems":0,"maxItems":256},"keepBytes":{"type":["integer"],"minimum":1048576,"maximum":268435456},"replicaReset":{"type":["boolean"]}},"required":["peerKey","conversations","keepBytes","replicaReset"]}',
  ),
  PeerForgetParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"peerKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32}},"required":["peerKey"]}',
  ),
  PeerGateway: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"peerKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32},"phase":{"$ref":"PeerPhase"},"address":{"type":["string"],"minLength":1,"maxLength":64},"relay":{"type":["string"],"minLength":3,"maxLength":255,"x-utf8MaxBytes":255},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"receiverId":{"type":["string"],"minLength":1,"maxLength":256},"sync":{"$ref":"PeerSync"}},"required":["peerKey","phase"]}',
  ),
  PeerListResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"PeerGateway"},"maxItems":64}},"required":["items"]}',
  ),
  PeerPhase: JSON.parse(
    '{"type":["string"],"enum":["pending","active","revoked","unreadable"]}',
  ),
  PeerRelayParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"peerKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32},"relay":{"type":["string","null"],"minLength":3,"maxLength":255,"x-utf8MaxBytes":255}},"required":["peerKey","relay"]}',
  ),
  PeerSync: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"PeerSyncState"},"lastSyncedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"conversations":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["state"]}',
  ),
  PeerSyncState: JSON.parse(
    '{"type":["string"],"enum":["waiting","synced","syncing","unreachable","away","failed","quota"]}',
  ),
  PermissionDeferralSupport: JSON.parse(
    '{"type":["string"],"enum":["unsupported_not_implemented","unsupported","supported_with_nonterminal_outcome"]}',
  ),
  PermissionDenialSupport: JSON.parse(
    '{"type":["string"],"enum":["unknown","unsupported","supported_for_offered_permission_reviews"]}',
  ),
  PermissionReviewNotice: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"executionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"permissionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"tool":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["conversationId","executionId","permissionId","tool"]}',
  ),
  PermissionReviewWaiting: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"reviews":{"type":["array"],"maxItems":128,"items":{"$ref":"PermissionReviewNotice"}}},"required":["reviews"]}',
  ),
  PermissionRule: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"revision":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"workspace":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"source":{"type":["string"],"enum":["claude","codex"]},"tool":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"effect":{"$ref":"PermissionRuleEffect"}},"required":["id","revision","workspace","source","tool","effect"]}',
  ),
  PermissionRuleEffect: JSON.parse('{"type":["string"],"enum":["allow","deny"]}'),
  PhoneAuthorizationStatus: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"original":{"$ref":"PhoneOriginal"},"originalDigest":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":32,"maxItems":32},"invitationId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":16,"maxItems":16},"consentId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":16,"maxItems":16},"generation":{"type":["integer"],"minimum":1},"createdAtMs":{"type":["integer"],"minimum":0},"expiresAtMs":{"type":["integer"],"minimum":0},"phase":{"$ref":"PairingOwnerPhase"},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"receiver":{"$ref":"PairingReceiver"},"terminal":{"$ref":"PairingTerminal"},"cleanupPending":{"type":["boolean"]},"activationStopped":{"$ref":"PairingActivationStop"}},"required":["original","originalDigest","invitationId","consentId","generation","createdAtMs","expiresAtMs","phase","cleanupPending"]}',
  ),
  PhoneAuthorizeParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"original":{"$ref":"PhoneOriginal"},"signature":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":64,"maxItems":64}},"required":["original","signature"]}',
  ),
  PhoneConsent: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"class":{"type":["string"],"minLength":1,"maxLength":64},"grants":{"type":["array"],"items":{"$ref":"ProductGrant"},"minItems":1,"maxItems":16}},"required":["class","grants"]}',
  ),
  PhoneDiscovery: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"source":{"$ref":"PhoneOwnerSource"},"nativeEndpoint":{"type":["string"],"minLength":1,"maxLength":256},"gatewayKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":44,"maxItems":44},"consent":{"$ref":"PhoneConsent"}},"required":["source","nativeEndpoint","gatewayKey","consent"]}',
  ),
  PhoneEndpointParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{},"required":[]}',
  ),
  PhoneOriginal: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":16,"maxItems":16},"discovery":{"$ref":"PhoneDiscovery"},"deviceKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":32,"maxItems":32}},"required":["requestId","discovery","deviceKey"]}',
  ),
  PhoneOwnerSource: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"ownerId":{"type":["string"],"minLength":1,"maxLength":256},"organizationId":{"type":["string"],"minLength":1,"maxLength":256},"membershipId":{"type":["string"],"minLength":1,"maxLength":256},"audience":{"type":["string"],"minLength":1,"maxLength":256},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"resourceId":{"type":["string"],"minLength":1,"maxLength":256}},"required":["ownerId","organizationId","membershipId","audience","credentialId","resourceId"]}',
  ),
  PhoneStatusParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":16,"maxItems":16},"originalDigest":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":32,"maxItems":32}},"required":["requestId","originalDigest"]}',
  ),
  PolicyCloseSessionSupport: JSON.parse(
    '{"type":["string"],"enum":["unknown","unsupported","supported_for_session"]}',
  ),
  PolicyEndTurnSupport: JSON.parse(
    '{"type":["string"],"enum":["unknown","unsupported","supported_for_current_invocation"]}',
  ),
  PreToolPolicySupport: JSON.parse(
    '{"type":["string"],"enum":["unknown","unsupported_not_implemented","supported_at_permission_gate"]}',
  ),
  PreviewOpenParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"port":{"type":["integer"],"minimum":1,"maximum":65535}},"required":["conversationId","port"]}',
  ),
  PrincipalKind: JSON.parse(
    '{"type":["string"],"enum":["human","integration","agent","gateway"]}',
  ),
  ProductClientMetadata: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256}},"required":["id"]}',
  ),
  ProductCredentialMetadata: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256},"principalId":{"type":["string"],"minLength":1,"maxLength":256},"organizationId":{"type":["string"],"minLength":1,"maxLength":256},"audienceId":{"type":["string"],"minLength":1,"maxLength":256},"issuedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"expiresAt":{"type":["integer","null"],"minimum":0,"maximum":9007199254740991},"revokedAt":{"type":["integer","null"],"minimum":0},"grants":{"type":["array"],"items":{"$ref":"ProductGrant"},"maxItems":16}},"required":["id","principalId","organizationId","audienceId","issuedAt","expiresAt","revokedAt","grants"]}',
  ),
  ProductGrant: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"action":{"type":["string"],"minLength":1,"maxLength":256},"resource":{"$ref":"ProductResource"}},"required":["action","resource"]}',
  ),
  ProductMembership: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256},"principalId":{"type":["string"],"minLength":1,"maxLength":256},"organizationId":{"type":["string"],"minLength":1,"maxLength":256},"role":{"$ref":"MembershipRole"},"state":{"$ref":"MembershipState"}},"required":["id","principalId","organizationId","role","state"]}',
  ),
  ProductPrincipal: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"kind":{"$ref":"PrincipalKind"}},"required":["id","kind"]}',
  ),
  ProductResource: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"organizationId":{"type":["string"],"minLength":1,"maxLength":256},"id":{"type":["string"],"minLength":1,"maxLength":256}},"required":["organizationId","id"]}',
  ),
  ProductSessionReady: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"version":{"type":["integer"],"const":1},"gatewayId":{"type":["string"],"minLength":1,"maxLength":256},"buildVersion":{"type":["string"],"minLength":1,"maxLength":64},"principalId":{"type":["string"],"minLength":1,"maxLength":256},"organizationId":{"type":["string"],"minLength":1,"maxLength":256},"membershipId":{"type":["string"],"minLength":1,"maxLength":256},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"audienceId":{"type":["string"],"minLength":1,"maxLength":256},"expiresAt":{"type":["integer","null"],"minimum":0,"maximum":9007199254740991},"grants":{"type":["array"],"items":{"$ref":"ProductGrant"},"maxItems":16},"methods":{"type":["array"],"items":{"type":["string"]},"maxItems":218}},"required":["version","gatewayId","buildVersion","principalId","organizationId","membershipId","credentialId","audienceId","expiresAt","grants","methods"]}',
  ),
  ProductSurface: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ProductSurfaceKind"},"instance":{"type":["string"],"minLength":1,"maxLength":256}},"required":["kind","instance"]}',
  ),
  ProductSurfaceKind: JSON.parse(
    '{"type":["string"],"enum":["panel","web","desktop","cli"]}',
  ),
  RecordPageRequest: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"scope":{"$ref":"RecordScope"},"after":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20},"target":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20},"maxRecords":{"type":["integer"],"minimum":1,"maximum":16},"maxPayloadBytes":{"type":["integer"],"minimum":1,"maximum":65546},"maxRecordBytes":{"type":["integer"],"minimum":1,"maximum":65546}},"required":["scope","after","target","maxRecords","maxPayloadBytes","maxRecordBytes"]}',
  ),
  RecordReadErrorCode: JSON.parse(
    '{"type":["string"],"enum":["invalid_request","unauthorized","forbidden","wrong_owner","wrong_receiver","stale_epoch","unverifiable","identity_changed","history_pruned","record_too_large","response_too_large","temporarily_unavailable","read_timeout","source_preparing"]}',
  ),
  RecordScope: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"receiver":{"type":["string"],"x-utf8MaxBytes":128},"origin":{"type":["string"],"x-utf8MaxBytes":128},"stream":{"type":["string"],"x-utf8MaxBytes":128},"incarnation":{"type":["string"],"x-utf8MaxBytes":128},"schema":{"type":["string"],"x-utf8MaxBytes":128},"accessEpoch":{"type":["string"],"x-utf8MaxBytes":128}},"required":["receiver","origin","stream","incarnation","schema","accessEpoch"]}',
  ),
  RecordWireRecord: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"position":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20},"id":{"type":["string"],"x-utf8MaxBytes":128},"payload":{"type":["string"],"minLength":4,"maxLength":87396,"pattern":"^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$"}},"required":["position","id","payload"]}',
  ),
  RemoteAddParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"sshAlias":{"type":["string"],"minLength":1,"maxLength":255,"pattern":"^[A-Za-z0-9._@:][A-Za-z0-9._@:-]*$"},"gatewayId":{"type":["string"],"minLength":1,"maxLength":128,"pattern":"^[A-Za-z0-9._:-]+$"},"buildVersion":{"type":["string"],"minLength":1,"maxLength":128},"credential":{"type":["string"],"minLength":1,"maxLength":16384}},"required":["sshAlias","gatewayId","buildVersion","credential"]}',
  ),
  RemoteCredentialResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":64},"credential":{"type":["string"],"minLength":1,"maxLength":16384}},"required":["id","credential"]}',
  ),
  RemoteGateway: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":64},"sshAlias":{"type":["string"],"minLength":1,"maxLength":255,"pattern":"^[A-Za-z0-9._@:][A-Za-z0-9._@:-]*$"},"gatewayId":{"type":["string"],"minLength":1,"maxLength":128,"pattern":"^[A-Za-z0-9._:-]+$"},"buildVersion":{"type":["string"],"minLength":1,"maxLength":128},"localPort":{"type":["integer"],"minimum":1,"maximum":65535},"addedAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["id","sshAlias","gatewayId","buildVersion","localPort","addedAt"]}',
  ),
  RemoteIdParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":64}},"required":["id"]}',
  ),
  RemoteListResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"RemoteGateway"},"maxItems":64}},"required":["items"]}',
  ),
  ReplyStyleChoice: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["mode"],"properties":{"mode":{"$ref":"ReplyStyleMode"},"text":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096}}}',
  ),
  ReplyStyleEffective: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["coordinator","thread"],"properties":{"coordinator":{"$ref":"ReplyStyleChoice"},"thread":{"$ref":"ReplyStyleChoice"}}}',
  ),
  ReplyStyleMode: JSON.parse('{"type":["string"],"enum":["plain","off","custom"]}'),
  ReplyStyleReadParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"channelId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  ),
  ReplyStyleRole: JSON.parse('{"type":["string"],"enum":["coordinator","thread"]}'),
  ReplyStyleRoles: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"coordinator":{"$ref":"ReplyStyleChoice"},"thread":{"$ref":"ReplyStyleChoice"}}}',
  ),
  ReplyStyleSelection: JSON.parse(
    '{"type":["string"],"enum":["default","plain","off","custom"]}',
  ),
  ReplyStyleSetParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["role","mode"],"properties":{"channelId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"role":{"$ref":"ReplyStyleRole"},"mode":{"$ref":"ReplyStyleSelection"},"text":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096}}}',
  ),
  ReplyStyles: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["nessa","effective"],"properties":{"channelId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"nessa":{"$ref":"ReplyStyleRoles"},"channel":{"$ref":"ReplyStyleRoles"},"effective":{"$ref":"ReplyStyleEffective"}}}',
  ),
  Sequence: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"actors":{"type":["array"],"items":{"$ref":"SequenceActor"},"maxItems":8,"minItems":1},"steps":{"type":["array"],"items":{"$ref":"SequenceStep"},"maxItems":14,"minItems":1}},"required":["actors","steps"]}',
  ),
  SequenceActor: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32,"pattern":"^[A-Za-z][A-Za-z0-9_]*$"},"label":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"mark":{"type":["string"],"enum":["new","removed"]}},"required":["id","label"]}',
  ),
  SequenceStep: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"from":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"to":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"label":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":120},"reply":{"type":["boolean"]}},"required":["from","to","label"]}',
  ),
  ServerActivityResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"busy":{"type":["boolean"]},"runningConversations":{"type":["integer"],"minimum":0},"backgroundCommands":{"type":["integer"],"minimum":0},"appCalls":{"type":["integer"],"minimum":0},"openTerminals":{"type":["integer"],"minimum":0}},"required":["busy","runningConversations","backgroundCommands","appCalls","openTerminals"]}',
  ),
  ServerDrainResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"drained":{"type":["boolean"]},"activity":{"$ref":"ServerActivityResult"}},"required":["drained","activity"]}',
  ),
  ServerReachResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"tunnel":{"type":["string","null"],"maxLength":270}},"required":["tunnel"]}',
  ),
  SessionAuthenticateParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"minVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"maxVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"nonce":{"type":["string"],"minLength":1,"maxLength":256},"credential":{"type":["string"],"minLength":1,"maxLength":16384},"client":{"$ref":"ProductClientMetadata"},"surface":{"$ref":"ProductSurface"}},"required":["minVersion","maxVersion","nonce","credential","client","surface"]}',
  ),
  SessionChallenge: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"minVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"maxVersion":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"nonce":{"type":["string"],"minLength":1,"maxLength":256},"expiresAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["minVersion","maxVersion","nonce","expiresAt"]}',
  ),
  SessionCloseReason: JSON.parse(
    '{"type":["string"],"enum":["authentication_failed","credential_revoked","credential_expired","authorization_lost","protocol_incompatible","handshake_timeout","temporary_unavailable","gateway_restarting","gateway_overloaded","server_shutdown","transport_interrupted"]}',
  ),
  SessionRefreshParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"identityToken":{"type":["string"],"minLength":1,"maxLength":16384}},"required":["identityToken"]}',
  ),
  SessionTermination: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"$ref":"SessionCloseReason"},"retryable":{"type":["boolean"]},"retryAfterMs":{"type":["integer"],"minimum":0,"maximum":60000}},"required":["code","retryable"]}',
  ),
  ShareAccessLevel: JSON.parse('{"type":["string"],"enum":["read","comment","use"]}'),
  ShareCandidateTeam: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"name":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"people":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["id","name","people"]}',
  ),
  ShareCandidatesParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{},"required":[]}',
  ),
  ShareCandidatesResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"people":{"type":["array"],"maxItems":128,"items":{"$ref":"OwnerPerson"}},"teams":{"type":["array"],"maxItems":256,"items":{"$ref":"ShareCandidateTeam"}},"complete":{"type":["boolean"]}},"required":["people","teams","complete"]}',
  ),
  ShareChangeResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["requestId","applied"]}',
  ),
  ShareErrorCode: JSON.parse(
    '{"type":["string"],"enum":["invalid_request","share_not_found","share_subject_not_found","share_changed","share_capacity","share_store_unavailable"]}',
  ),
  ShareGrantParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"resource":{"$ref":"SharedResourceRef"},"subject":{"$ref":"ShareSubjectRef"},"access":{"$ref":"ShareAccessLevel"},"endsAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"expectedRevision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["requestId","resource","subject","access"]}',
  ),
  ShareListParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"resource":{"$ref":"SharedResourceRef"}},"required":["resource"]}',
  ),
  ShareListResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"shares":{"type":["array"],"maxItems":64,"items":{"$ref":"ShareView"}},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["shares","serverNowMs"]}',
  ),
  ShareReceivedCursor: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"resource":{"$ref":"SharedResourceRef"},"subject":{"$ref":"ShareSubjectRef"}},"required":["resource","subject"]}',
  ),
  ShareReceivedParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"cursor":{"$ref":"ShareReceivedCursor"}},"required":[]}',
  ),
  ShareReceivedResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"shares":{"type":["array"],"maxItems":32,"items":{"$ref":"ShareView"}},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"next":{"$ref":"ShareReceivedCursor"}},"required":["shares","serverNowMs"]}',
  ),
  ShareRevokeParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"resource":{"$ref":"SharedResourceRef"},"subject":{"$ref":"ShareSubjectRef"},"expectedRevision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["requestId","resource","subject"]}',
  ),
  ShareSubjectRef: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"type":["string"],"enum":["person","group"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["kind","id"]}',
  ),
  ShareView: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"resource":{"$ref":"SharedResourceRef"},"owner":{"$ref":"WorkOwner"},"title":{"type":["string"],"maxLength":512,"x-utf8MaxBytes":512},"lead":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"subject":{"$ref":"ShareSubjectRef"},"access":{"$ref":"ShareAccessLevel"},"endsAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sharedBy":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"sharedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["resource","subject","access","sharedBy","sharedAtMs","revision"]}',
  ),
  SharedResourceRef: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"type":["string"],"enum":["channel","conversation","issue"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["kind","id"]}',
  ),
  TerminalCloseParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"}},"required":["terminalId"]}',
  ),
  TerminalDetachParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"},"viewId":{"$ref":"TerminalViewId"}},"required":["terminalId","viewId"]}',
  ),
  TerminalForgetSavedParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"}},"required":["terminalId"]}',
  ),
  TerminalHistoryParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"},"viewId":{"$ref":"TerminalViewId"},"start":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"count":{"type":["integer"],"minimum":1,"maximum":500}},"required":["terminalId","viewId","start","count"]}',
  ),
  TerminalId: JSON.parse(
    '{"type":["string"],"minLength":34,"maxLength":34,"pattern":"^t_[0-9a-f]{32}$"}',
  ),
  TerminalInputParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"},"data":{"type":["string"],"minLength":1,"maxLength":43692,"pattern":"^[A-Za-z0-9+/]*={0,2}$"}},"required":["terminalId","data"]}',
  ),
  TerminalListResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"terminals":{"type":["array"],"maxItems":64,"items":{"$ref":"TerminalSummary"}}},"required":["terminals"]}',
  ),
  TerminalListed: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"terminals":{"type":["array"],"maxItems":64,"items":{"$ref":"TerminalSummary"}}},"required":["terminals"]}',
  ),
  TerminalOpenParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"channelId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"command":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192},"cols":{"type":["integer"],"minimum":2,"maximum":1000},"rows":{"type":["integer"],"minimum":1,"maximum":1000}},"required":["requestId","cols","rows"]}',
  ),
  TerminalOpenResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"terminal":{"$ref":"TerminalSummary"}},"required":["terminal"]}',
  ),
  TerminalOutput: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"},"viewId":{"$ref":"TerminalViewId"},"message":{"type":["string"],"minLength":2,"maxLength":60000,"x-utf8MaxBytes":60000}},"required":["terminalId","viewId","message"]}',
  ),
  TerminalProgramStatus: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["idle","working","done","blocked","error"]},"kind":{"type":["string"],"enum":["permission","question","auth"]},"progress":{"type":["integer"],"minimum":0,"maximum":100},"app":{"type":["string"],"minLength":1,"maxLength":32},"title":{"type":["string"],"minLength":1,"maxLength":192,"x-utf8MaxBytes":192},"msg":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["state","updatedAtMs"]}',
  ),
  TerminalRenameParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"},"title":{"type":["string"],"minLength":1,"maxLength":80}},"required":["terminalId","title"]}',
  ),
  TerminalResumeRule: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"program":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"folder":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"args":{"type":["array"],"maxItems":16,"items":{"type":["string"],"maxLength":1024,"x-utf8MaxBytes":1024}},"action":{"type":["string"],"enum":["allow","never"]}},"required":["program","action"]}',
  ),
  TerminalResumeSettings: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"rules":{"type":["array"],"maxItems":64,"items":{"$ref":"TerminalResumeRule"}}},"required":["enabled","rules"]}',
  ),
  TerminalResumeState: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"settings":{"$ref":"TerminalResumeSettings"},"saved":{"type":["array"],"maxItems":64,"items":{"$ref":"TerminalSavedProgram"}}},"required":["settings","saved"]}',
  ),
  TerminalSavedProgram: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"command":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"folder":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"savedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"comesBack":{"type":["boolean"]},"open":{"type":["boolean"]}},"required":["terminalId","title","command","savedAtMs","comesBack","open"]}',
  ),
  TerminalSummary: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"kind":{"type":["string"],"enum":["shell","run"]},"channelId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"folder":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"shell":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"runsOn":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"startedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"state":{"type":["string"],"enum":["running","exited"]},"exitStatus":{"type":["integer"],"minimum":-2147483648,"maximum":2147483647},"endedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"programStatus":{"$ref":"TerminalProgramStatus"},"resumeCommand":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"resumedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["terminalId","title","kind","requestId","folder","shell","runsOn","startedAtMs","state"]}',
  ),
  TerminalViewId: JSON.parse(
    '{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"}',
  ),
  TerminalViewParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"terminalId":{"$ref":"TerminalId"},"viewId":{"$ref":"TerminalViewId"},"cols":{"type":["integer"],"minimum":2,"maximum":1000},"rows":{"type":["integer"],"minimum":1,"maximum":1000}},"required":["terminalId","viewId","cols","rows"]}',
  ),
  UploadedFileAttachment: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mimeType":{"type":["string"],"minLength":3,"maxLength":127,"pattern":"^[a-z0-9][a-z0-9!#$&^_.+-]*/[a-z0-9][a-z0-9!#$&^_.+-]*$"},"size":{"type":["integer"],"minimum":1,"maximum":67108864},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^/\\\\\\\\\\\\u0000-\\\\u001f\\\\u007f-\\\\u009f]+$"}},"required":["digest","mimeType","size","name"]}',
  ),
  VaultErrorCode: JSON.parse(
    '{"type":["string"],"enum":["vault_unavailable","vault_forbidden","vault_locked","vault_passphrase_policy","vault_wrong_passphrase","vault_busy","vault_cooldown","vault_session_closed","vault_session_owned","vault_already_configured","vault_capacity","vault_audit_unavailable","vault_migration_unavailable","vault_change_unchanged","vault_change_unchanged_audit_unavailable","vault_change_not_confirmed","vault_change_not_confirmed_audit_unavailable","vault_changed_audit_unavailable"]}',
  ),
  VaultPassphraseChangeState: JSON.parse('{"type":["string"],"enum":["locked"]}'),
  VaultPassphraseChangeStatus: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"VaultPassphraseChangeState"}},"required":["state"]}',
  ),
  VaultPassphraseParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"passphrase":{"type":["string"]}},"required":["passphrase"]}',
  ),
  VaultState: JSON.parse(
    '{"type":["string"],"enum":["unconfigured","locked","unlocked"]}',
  ),
  VaultStatus: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"VaultState"}},"required":["state"]}',
  ),
  VmLifetimeMode: JSON.parse('{"type":["string"],"enum":["never","after"]}'),
  VmLifetimeSeconds: JSON.parse('{"type":["integer"],"minimum":1,"maximum":4294967295}'),
  VoiceCall: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"transport":{"$ref":"VoiceTransport"},"callUrl":{"type":["string"],"minLength":1,"maxLength":2048},"clientSecret":{"type":["string"],"minLength":1,"maxLength":4096},"expiresAt":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"model":{"type":["string"],"minLength":1,"maxLength":128}},"required":["transport","callUrl","clientSecret","expiresAt","model"]}',
  ),
  VoiceErrorCode: JSON.parse(
    '{"type":["string"],"enum":["voice_not_configured","voice_key_missing","voice_key_rejected","voice_unreachable","voice_storage_unavailable","voice_audit_unavailable","vault_locked"]}',
  ),
  VoiceSaveKeyParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"type":["string"],"minLength":1,"maxLength":256,"pattern":"^[!-~]+$"}},"required":["key"]}',
  ),
  VoiceStartCallParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["conversationId"]}',
  ),
  VoiceStatus: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"keySaved":{"type":["boolean"]},"model":{"type":["string"],"minLength":1,"maxLength":128}},"required":["keySaved","model"]}',
  ),
  VoiceToolName: JSON.parse('{"type":["string"],"enum":["send_to_agent","stop_agent"]}'),
  VoiceTransport: JSON.parse('{"type":["string"],"enum":["webrtc","scripted"]}'),
  WorkOwner: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"required":["kind","id"],"properties":{"kind":{"type":["string"],"enum":["person","group"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  ),
  WorkspaceAction: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"WorkspaceActionKind"},"open":{"type":["boolean"]},"view":{"$ref":"WorkspaceView"},"widget":{"$ref":"WorkspaceWidget"},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"place":{"$ref":"WorkspaceOpenPlace"}},"required":["kind"]}',
  ),
  WorkspaceActionKind: JSON.parse(
    '{"type":["string"],"enum":["sidebar","session_list","panel","panel_tab","show","open_conversation","focus_pane","close_pane"]}',
  ),
  WorkspaceAnswerOutcome: JSON.parse(
    '{"type":["string"],"enum":["applied","unchanged","refused"]}',
  ),
  WorkspaceAnswerParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"windowId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"commandId":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"outcome":{"$ref":"WorkspaceAnswerOutcome"},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"code":{"$ref":"WorkspaceCommandRefusal"}},"required":["windowId","commandId","outcome"]}',
  ),
  WorkspaceAnswerResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"settled":{"type":["boolean"]}},"required":["settled"]}',
  ),
  WorkspaceArrangeAction: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"WorkspaceArrangeKind"},"open":{"type":["boolean"]},"view":{"$ref":"WorkspaceView"},"widget":{"$ref":"WorkspaceWidget"},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"place":{"$ref":"WorkspaceOpenPlace"}},"required":["kind"]}',
  ),
  WorkspaceArrangeKind: JSON.parse(
    '{"type":["string"],"enum":["sidebar","session_list","panel","panel_tab","show","open_conversation","focus_pane"]}',
  ),
  WorkspaceArrangeParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"windowId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"action":{"$ref":"WorkspaceArrangeAction"}},"required":["action"]}',
  ),
  WorkspaceArrangement: JSON.parse('{"type":["string"],"enum":["columns","sidebar"]}'),
  WorkspaceClosePaneParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"windowId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["conversationId"]}',
  ),
  WorkspaceColumn: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"widthPercent":{"type":["integer"],"minimum":0,"maximum":100},"panes":{"type":["array"],"minItems":1,"maxItems":8,"items":{"$ref":"WorkspacePane"}}},"required":["widthPercent","panes"]}',
  ),
  WorkspaceCommand: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"windowId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"commandId":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"action":{"$ref":"WorkspaceAction"}},"required":["windowId","commandId","action"]}',
  ),
  WorkspaceCommandRefusal: JSON.parse(
    '{"type":["string"],"enum":["conversation_not_listed","not_on_screen","tab_not_found","no_session_list","no_chat_focused","no_room","covered"]}',
  ),
  WorkspaceControlResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"windowId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"changed":{"type":["boolean"]}},"required":["windowId","revision","changed"]}',
  ),
  WorkspaceOpenPlace: JSON.parse(
    '{"type":["string"],"enum":["beside","right","below","here"]}',
  ),
  WorkspacePane: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"heightPercent":{"type":["integer"],"minimum":0,"maximum":100},"focused":{"type":["boolean"]},"item":{"$ref":"WorkspacePaneItem"}},"required":["heightPercent","focused","item"]}',
  ),
  WorkspacePaneItem: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"WorkspacePaneKind"},"conversationId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"widget":{"$ref":"WorkspaceWidget"}},"required":["kind"]}',
  ),
  WorkspacePaneKind: JSON.parse(
    '{"type":["string"],"enum":["conversation","draft","widget","terminal"]}',
  ),
  WorkspacePanel: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"open":{"type":["boolean"]},"tabs":{"type":["array"],"minItems":0,"maxItems":16,"items":{"$ref":"WorkspaceWidget"}},"front":{"$ref":"WorkspaceWidget"}},"required":["open","tabs"]}',
  ),
  WorkspacePublishParams: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"windowId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"window":{"$ref":"WorkspaceWindow"}},"required":["windowId","revision"]}',
  ),
  WorkspacePublishResult: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"applied":{"type":["boolean"]}},"required":["revision","applied"]}',
  ),
  WorkspaceShowing: JSON.parse('{"type":["string"],"enum":["panes","agents","widget"]}'),
  WorkspaceView: JSON.parse('{"type":["string"],"enum":["panes","agents"]}'),
  WorkspaceWidget: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"plugin":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["plugin","id"]}',
  ),
  WorkspaceWindow: JSON.parse(
    '{"type":["object"],"additionalProperties":false,"properties":{"arrangement":{"$ref":"WorkspaceArrangement"},"sidebar":{"type":["boolean"]},"sessionList":{"type":["boolean"]},"showing":{"$ref":"WorkspaceShowing"},"widget":{"$ref":"WorkspaceWidget"},"panel":{"$ref":"WorkspacePanel"},"columns":{"type":["array"],"minItems":1,"maxItems":8,"items":{"$ref":"WorkspaceColumn"}}},"required":["arrangement","sidebar","sessionList","showing","panel","columns"]}',
  ),
}
/** One schema node in productShapes. */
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
