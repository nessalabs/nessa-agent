/**
 * @nessa/client — typed WebSocket SDK for the Nessa Server Client API.
 *
 * ```text
 *                    connectClient (composition)
 *                           │
 *           ┌───────────────┼───────────────┐
 *           │               │               │
 *    presentation      application     transport
 *    (NessaClient)     (handshake)     (WireSession)
 *           │               │               │
 *           └───────────────┴───────────────┘
 *                           │
 *                      protocol (typed frames)
 * ```
 */
export {
  NessaClient,
  createSubscriptionGate,
  createConversationReadTools,
  type ConversationReadToolDescriptor,
  type ConversationReadTools,
  type ConversationReadToolsOptions,
  type SubscriptionGate,
  type AuthApi,
  type CredentialApi,
  type CredentialGrant,
  type CredentialMetadata,
  type IssueCredentialParams,
  type IssueCredentialResult,
  type ServerApi,
  type WorkspaceApi,
  type TerminalApi,
  terminalInputLimit,
  type ChannelApi,
  type AppRecordsApi,
  type AppRelayApi,
  type NessaPage,
  type PageOpenOptions,
  type AppsApi,
  channelRefusal,
  type AgentEnablementChoice,
  type AgentsApi,
  type AgentAccountsApi,
  type RecordReadApi,
  type ArtifactSubscription,
  type ArtifactSubscriptionHandlers,
  type ListSubscriptionHandlers,
  type Subscription,
  type SubscriptionApi,
  type SubscriptionEnd,
  type ViewFrame,
  type ViewSubscriptionHandlers,
  type EventSubscriptionHandlers,
  type IssueApi,
  type IssueSlotOpened,
  type IssueSlotRead,
  type IssueChangesFrame,
  type IssueFeedHandlers,
  type IssueSourceFrame,
  type IssueCountsFrame,
  type IssueGithubFrame,
  type IssueFeedSubscription,
} from "./presentation/index.js"
export {
  pageMessages,
  pageTokensCss,
  pageTokensStyleId,
  type PageCommand,
  type PageContext,
  type PageHostContext,
  type PageReference,
  type PageTheme,
} from "./protocol/page-messages.js"
export { longestTimerMs } from "./domain/longest-timer.js"
export { refusalCode } from "./application/refusal-code.js"
export { issueRefusal } from "./application/issue-error.js"
export { issueBounds, credentialBounds } from "./presentation/index.js"
export {
  AgentRuntimeCommandErrorCode,
  AgentRuntimeInvalidReason,
  ModelProviderName,
} from "./generated/product.js"
export {
  IssueErrorCode,
  IssuePriority,
  IssueStatus,
  type Issue,
  type IssueActor,
  type IssueAssignment,
  type IssueCard,
  type IssueCursor,
  type IssueEntry,
  type IssueEntryAck,
  type IssueEvent,
  type IssueExternal,
  type IssueGithubCheck,
  type IssueGithubIssue,
  type IssueGithubPull,
  type IssueGithubRefresh,
  type IssuePageResult,
  type IssueReadGithubResult,
  type IssueReadResult,
  type IssueSource,
  type IssueSourceResult,
  type ProviderBoard,
  type ProviderBoardCard,
  type ProviderIssueDiscussion,
  type IssueSlotCall,
  type IssueSlotCallResult,
  type IssueSlotPage,
  type IssueSlotResult,
} from "./generated/product.js"
export type {
  NessaClientConnectOptions,
  ProductConnectOptions,
  GatewayEndpointContext,
  GatewayEndpointSource,
} from "./application/index.js"
export type { NessaClientEvents } from "./application/index.js"
export { errorCode } from "./protocol/run-id.js"
export {
  isLoopbackWebSocketUrl,
  isStage,
  NessaRpcError,
  NessaProtocolCompatibilityError,
  NessaConnectionClosedError,
  RetryableConnectError,
  NessaEndpointDiscoveryError,
  resolveConnectOptions,
  stageAllowsDefaultUrl,
  StageConfigError,
  STAGES,
  Stage,
} from "./application/index.js"
export type {
  ClientInfo,
  EventFrame,
  Frame,
  GatewayError,
  HealthResult,
  ReqFrame,
  ResFrame,
  ShortcutArgs,
  ShortcutBinding,
  ShortcutsDocument,
  SurfaceInfo,
  ProductSessionReady,
  SessionAuthenticateParams,
  SessionChallenge,
} from "./protocol/index.js"
export type { EventName, MethodName } from "./protocol/index.js"
export { Event, Method } from "./protocol/index.js"
export { ProductEvent, ProductMethod } from "./protocol/index.js"

export type { ProductConnectRetryOptions } from "./application/connect-retry.js"

export { NessaClientConfig, type NessaClientConfigOptions } from "./application/index.js"

export {
  PrincipalKind,
  MembershipRole,
  MembershipState,
  SessionCloseReason,
} from "./generated/product.js"
export {
  NessaGatewayIdentityError,
  NessaSessionUnavailableError,
  type ConnectionState,
} from "./application/managed-session.js"

export {
  ClientRole,
  ClientPlatform,
  SurfaceKind,
  Scope,
  ShortcutAction,
  ShortcutScope,
  ShortcutSurface,
} from "./generated/protocol.js"
export const ConnectionProfile = { Product: "product" } as const

export type { CommonConnectOptions } from "./application/options.js"
export type { EventHandler } from "./application/events.js"
export {
  permissionTargets,
  permissionTargetConversation,
  type PermissionTarget,
} from "./domain/permission-target.js"
export {
  interactionDetails,
  questionDetails,
  reviewDetails,
  REVIEW_RETRY_FIRST_MS,
  REVIEW_RETRY_MOST_MS,
  type InteractionDetail,
  type QuestionDetail,
  type QuestionDetails,
  type ReviewDetail,
  type ReviewDetails,
  type ReviewDetailsTimer,
} from "./domain/review-details.js"

export {
  captureQuestionChoices,
  questionTargets,
  questionTargetConversation,
  type QuestionTarget,
  type QuestionChoice,
} from "./domain/question-target.js"
export type { ClientEventMap } from "./protocol/types.js"
export type { ResolvedConnectRetryOptions } from "./application/connect-retry.js"
export type {
  ResolvedConnectOptions,
  ResolvedProductConnectOptions,
} from "./application/resolve-options.js"
export type {
  ProductGrant,
  ProductCredentialMetadata,
  CredentialIssueParams,
  IssuedCredentialResult,
  ExistingCredentialResult,
  ProductClientMetadata,
  ProductSurface,
  ProductSurfaceKind,
  CredentialListResult,
  CredentialRevokeResult,
} from "./generated/product.js"

export type { ArtifactChanged, SessionTermination } from "./generated/product.js"
export type {
  EnterpriseOrganization,
  EnterpriseRole,
  EnterpriseStatusResult,
  EnterpriseViewAge,
} from "./generated/product.js"
export { RecordReadErrorCode } from "./generated/product.js"
export {
  AppRecordErrorCode,
  type AppRecord,
  type AppRecordConflict,
  type AppRecordCursor,
  type AppRecordDeleteParams,
  type AppRecordDeleteResult,
  type AppRecordListParams,
  type AppRecordListResult,
  type AppRecordReadParams,
  type AppRecordReadResult,
  type AppRecordWriteParams,
  type AppRecordWriteResult,
  type ArtifactSaveParams,
  type ArtifactSaveResult,
} from "./generated/product.js"
export { PairingEnrollee } from "./generated/product.js"
export {
  channelRules,
  mcpAppCallTiming,
  productMethodGrants,
} from "./generated/product.js"
export type {
  ConversationRecordsHeadResult,
  RecordScope,
  RecordPageRequest,
} from "./generated/product.js"
export type { DecodedRecord, DecodedRecordPage } from "./protocol/record-read-validate.js"
export {
  ConversationSubscriptionEndReason,
  ConversationSubscriptionErrorCode,
  subscriptionLimits,
  nessaRelay,
} from "./generated/product.js"
export type { ConversationViewCursor } from "./generated/product.js"

export { NessaMutationError } from "./application/mutation-error.js"
export type {
  ProductMembership,
  ProductPrincipal,
  ProductResource,
} from "./generated/product.js"

export {
  NessaCredentialUnavailableError,
  type CredentialSource,
} from "./ports/credential-source.js"
export { LocalFileCredentialSource } from "./transport/local-credential-source.js"
export {
  HostedSignIn,
  HostedSignInError,
  MemoryHostedTokenStore,
  HOSTED_REDIRECT_REFUSED_MESSAGE,
  HOSTED_REFRESH_LEAD_SECONDS,
  discoverHostedSignIn,
  gatewayOrigin,
  tokenTimes,
  type HostedTokens,
  type HostedTokenStore,
  type HostedRedirectProbe,
  type HostedRedirectProbeAnswer,
  type PendingHostedSignIn,
  type HostedAuthorizationRequest,
} from "./application/hosted-sign-in.js"
export type {
  IdentityProviderDiscovery,
  AuthorizeParameter,
} from "./generated/product.js"

export type {
  ConversationApi,
  ConversationActionOptions,
  ConversationCreateOptions,
  ConversationDeleteOptions,
  ConversationListOptions,
  ConversationPrepareOptions,
  ConversationSubmitOptions,
  PreparedSubmission,
  SubmissionInput,
  ConversationShareOptions,
  ConversationSubmission,
} from "./presentation/conversation-api.js"
export type {
  AttachmentApi,
  AttachmentBeginning,
  AttachmentDescription,
} from "./presentation/attachment-api.js"
export {
  NessaAttachmentError,
  type AttachmentBeginRefusal,
  type AttachmentFailureCode,
} from "./application/attachment-upload.js"
export {
  HELD_FILE_BUSY_RETRY_DELAYS_MS,
  HELD_FILE_RANGE_BYTES,
  NessaHeldFileError,
  type HeldFileFailureCode,
} from "./application/held-file-read.js"
export {
  mcpAppDeadlines,
  type McpAppsApi,
  type McpResourceDescription,
} from "./presentation/mcp-apps-api.js"
export { NessaMcpAppError } from "./application/mcp-app-call.js"
export {
  carriesMcpServersGrant,
  type McpServersApi,
} from "./presentation/mcp-servers-api.js"
export { type GithubApi } from "./presentation/github-api.js"
export {
  GithubRefusalCode,
  NessaGithubError,
  type GithubMethod,
} from "./application/github-error.js"
export {
  GithubConnectEnd,
  GithubConnectState,
  GithubErrorCode,
  type GithubAccount,
  type GithubAddCommentParams,
  type GithubAddCommentResult,
  type GithubCode,
  type GithubCommentsParams,
  type GithubCommentsResult,
  type GithubConnection,
  type GithubFeedCheckRun,
  type GithubFeedComment,
  type GithubFeedIssue,
  type GithubFeedParams,
  type GithubFeedPull,
  type GithubFeedResult,
  type GithubReactCommentParams,
  type GithubReactCommentResult,
  type GithubRepositoriesResult,
  type GithubUnreactCommentParams,
  type GithubUnreactCommentResult,
} from "./generated/product.js"
export {
  type AppSetupChoice,
  type AppUpdate,
  type AppUpdateApproval,
  type AppVersionApproval,
  type CheckedAppPackage,
} from "./presentation/apps-api.js"
export {
  AppsErrorCode,
  AppRight,
  appRightsIncluded,
  type AppCatalogueEntry,
  type AppPackage,
  type AppPackageAsset,
  type AppReview,
  type AppDesktopRequest,
  type AppTrust,
  type AppSetupView,
  type AppCommand,
  type AppView,
  AppServerRuntime,
  type AppServer,
  type AppsIssueCredentialResult,
  type AppsPermissionsResult,
  type InstalledApp,
} from "./generated/product.js"
export { type ComputeApi } from "./presentation/compute-api.js"
export { ComputeRefusalCode, NessaComputeError } from "./application/compute-error.js"
export {
  ComputeCloud,
  ComputeErrorCode,
  ComputeJobState,
  ComputeMachineState,
  type ComputeAccount,
  type ComputeAccounts,
  type ComputeAddress,
  type ComputeAddresses,
  type ComputeCloudParams,
  type ComputeConnectParams,
  type ComputeDisconnectParams,
  type ComputeGroup,
  type ComputeGroupParams,
  type ComputeGroupSummary,
  type ComputeGroups,
  type ComputeJobParams,
  type ComputeJobRead,
  type ComputeMachine,
  type ComputeOffer,
  type ComputeOffers,
  type ComputeReadJobParams,
  type ComputeRunParams,
  type ComputeRunResult,
  type ComputeStartJobParams,
  type ComputeStartParams,
  type ComputeStopResult,
} from "./generated/product.js"
export { type VoiceApi } from "./presentation/voice-api.js"
export {
  NessaVoiceError,
  VoiceRefusalCode,
  type VoiceMethod,
} from "./application/voice-error.js"
export {
  VoiceErrorCode,
  VoiceReadTool,
  VoiceToolName,
  VoiceTransport,
  type VoiceCall,
  type VoiceReadArguments,
  type VoiceReadResult,
  type VoiceStatus,
} from "./generated/product.js"
export { type PairingApi } from "./presentation/pairing-api.js"
export { pairingWaiting } from "./protocol/pairing-validate.js"
export type {
  NessaCloudDirectoryState,
  PairingIntroduction,
  PairingOwnerStatus,
  PairingWaiting,
} from "./generated/product.js"
export {
  NessaPairingError,
  PairingRefusalCode,
  type PairingMethod,
} from "./application/pairing-error.js"
export {
  NessaMcpServersError,
  type McpServersMethod,
  type McpServersRefusal,
} from "./application/mcp-servers-error.js"
export {
  McpServerKind,
  McpServerProblemCode,
  McpServersErrorCode,
  McpServersInspectCut,
  mcpServerInspect,
} from "./generated/product.js"
export type {
  McpInspectedTool,
  McpInspectedUi,
  McpServerEnvEntry,
  McpServerInput,
  McpServerListEntry,
  McpServersAuditUnavailableDetails,
  McpServersConfigTooLargeDetails,
  McpServersInspectResult,
  McpServersInvalidDetails,
  McpServersListResult,
  McpServersRemoveParams,
  McpServersRevisionConflictDetails,
  McpServersSaveParams,
  McpServersStorageUnavailableDetails,
  McpServersWriteResult,
} from "./generated/product.js"
export { CallFailed, Refusal } from "./application/call-errors.js"
export { following, type Following, type FollowOptions } from "./application/following.js"
export type { FollowHeard, FollowLink, LinkHeard } from "./ports/follow-link.js"
export type { FollowState, Taken } from "./domain/model/follow.js"
export { isRefusal } from "./application/product-refusal.js"
export type { Applied, CallFailure } from "./domain/model/call.js"
export type { CallOptions, Requester } from "./ports/requester.js"
export type { ProductMethods } from "./generated/product-methods.js"
export { NessaRequestTooLargeError } from "./ports/request-too-large-error.js"
export {
  NessaMcpResourceError,
  type McpResourceFailureCode,
} from "./application/mcp-resource-fetch.js"
export {
  MAX_MCP_ARGUMENTS_BYTES,
  MAX_MCP_CONTEXT_BYTES,
  MAX_MCP_MESSAGE_BYTES,
  MAX_MCP_RESOURCE_BYTES,
  MAX_MCP_RESULT_BYTES,
  mcpAppRequestProblem,
  type McpAppModelContext,
} from "./protocol/mcp-app-validate.js"
export type {
  McpAppReference,
  McpCallToolResult,
  McpReadResourceResult,
  McpRemoteErrorDetails,
  McpSendMessageResult,
  McpUiCsp,
  McpUiPermissions,
} from "./generated/product.js"
export {
  asImageAttachment,
  imageAttachmentsProblem,
  linkedFileProblem,
  linkedFilesProblem,
  IMAGE_ATTACHMENT_TYPES,
  MAX_FILE_PATH_BYTES,
  MAX_IMAGE_ATTACHMENT_BYTES,
  MAX_MESSAGE_FILES,
  MAX_MESSAGE_IMAGE_BYTES,
  MAX_MESSAGE_IMAGES,
  MAX_UPLOAD_BYTES,
  type StoredAttachment,
  uploadedFileName,
  uploadMediaType,
  validUploadedFileName,
} from "./protocol/attachment-validate.js"
export { clientDueAtMs, deadlinePendingLine } from "./protocol/deadline-pending.js"
export { agentsDescribe } from "./protocol/agents-validate.js"
export {
  AgentLaunchSource,
  AgentStartedSource,
  NativeHooksAgent,
} from "./generated/product.js"
export type {
  ConversationView,
  ConversationEarlier,
  ConversationPoint,
  ConversationPartPosition,
  ApprovalMode,
  ApprovalModeChoice,
  AgentModelOption,
  AgentOption,
  AgentsSetNativeHooksResult,
  AgentLaunchSourceChoice,
  AgentsSetLaunchSourceResult,
  AgentsApplyLaunchSourcesResult,
  AgentCatalogStatus,
  AgentRuntimeState,
  AgentRuntimeNote,
  AgentRuntimeNoteKind,
  AgentRuntimeStatus,
  AgentRuntimeGeneration,
  AgentsRuntimeStatusResult,
  AgentsRecheckRuntimesResult,
  AgentsSetExecutablePathResult,
  AgentExecutableInvalidDetails,
  AgentRuntimeRateLimitedDetails,
  AgentsListResult,
  AgentsDescribeResult,
  AgentDescription,
  AgentAccountKind,
  AgentAccount,
  AgentAccountListResult,
  ConversationSetApprovalModeResult,
  ConversationListResult,
  ConversationObserveCursor,
  ConversationObserveResult,
  ConversationSummary,
  ConversationDecisionsResult,
  ConversationReadTranscriptParams,
  ConversationSearchTranscriptParams,
  ConversationReadAttachmentParams,
  SessionIdentity,
  SessionChild,
  ConversationWhoamiParams,
  TranscriptPage,
  TranscriptAttachment,
  TranscriptTool,
  TranscriptTurn,
  TranscriptAttachmentRange,
  OwnerAsk,
  OwnerAskAssumption,
  OwnerAskChoice,
  OwnerAskRuleRef,
  OwnerDecision,
  OwnerDecisionOutcome,
  DecisionAgentGuess,
  DecisionChangeNote,
  DecisionDayBucket,
  DecisionExplainParams,
  DecisionExplainResult,
  DecisionHelperChange,
  DecisionHelperFlags,
  DecisionHelperSettingsParams,
  DecisionHelperSettingsState,
  DecisionLogParams,
  DecisionLogResult,
  DecisionLogRow,
  DecisionOverviewParams,
  DecisionOverviewResult,
  DecisionOverviewTotals,
  DecisionProjectSummary,
  DecisionRecentActor,
  DecisionRecentRow,
  DecisionRuleQuestion,
  DecisionForgetNoteParams,
  DecisionForgetNoteResult,
  DecisionHelperAnswered,
  DecisionHelperNote,
  DecisionHelperQueueParams,
  DecisionHelperQueueResult,
  DecisionHelperReturn,
  DecisionSetHelperParams,
  DecisionSetHelperResult,
  DecisionShowAnywayParams,
  DecisionShowAnywayResult,
  ProjectRuleHistoryEntry,
  ProjectRuleProposal,
  ProjectRuleRecord,
  ProjectRuleSource,
  ProjectRulesParams,
  ProjectRulesResult,
  RuleChanged,
  RuleChangeParams,
  RuleChangeResult,
  ConversationLifecycle,
  ConversationLifecyclePhase,
  ConversationStartupFailure,
  ConversationStartupFailureCode,
  ConversationAttachmentEvidenceFailure,
  ImageAttachment,
  LinkedFile,
  UploadedFileAttachment,
  ConversationMessage,
  ConversationAgentSource,
  ConversationMessageApp,
  ConversationPart,
  ConversationRuntime,
  ConversationPending,
  ConversationPermission,
  ConversationQuestion,
  ConversationQuestionEntry,
  ConversationReviewEntry,
  ConversationPermissionOption,
  ConversationTool,
  ConversationToolChange,
  ConversationToolStep,
  ConversationCapabilities,
  ConversationAgentFeatures,
  PermissionDenialSupport,
  NativeHookSuppressionSupport,
  CompactionReportingSupport,
  ModelSwitchReportingSupport,
  PermissionDeferralSupport,
  ElicitationForwardingSupport,
  PreToolPolicySupport,
  PolicyEndTurnSupport,
  PolicyCloseSessionSupport,
  IncomingElicitationSupport,
  ConversationMessageStatus,
  ConversationDisposition,
  ConversationPendingMode,
  ConversationMutationResult,
  ConversationSwitchAgentResult,
  ConversationExpectedSelection,
  ConversationReorderResult,
  ConversationReorderOutcome,
  ConversationCreateResult,
  ConversationReceipt,
  ConversationPermissionSelectionState,
  PermissionRule,
  PermissionRuleEffect,
  ConversationPermissionRulesResult,
  ConversationRevokePermissionRuleResult,
  PermissionReviewNotice,
  PermissionReviewWaiting,
  ConversationShare,
  ConversationShareResult,
  ConversationSharesCursor,
  ConversationSharesResult,
  ConversationWebhookCursorParams,
  ConversationWebhookCursorResult,
  ConversationWebhookResetParams,
  ConversationWebhookResetResult,
  ConversationToolPolicy,
} from "./generated/product.js"
export {
  ConversationErrorCode,
  ConversationCapability,
  ConversationToolPreset,
  RuleChangeAction,
} from "./generated/product.js"
export {
  decisionWordsKept,
  ruleChanged,
  sharePage,
  toolPolicyBounds,
  viewEntryBounds,
} from "./protocol/conversation-validate.js"
export { conversationErrorCode } from "./domain/conversation-error-code.js"
export type { ConversationLease } from "./generated/product.js"
export {
  conversationLeasePlace,
  environmentPlace,
  isPairedEnvironment,
  conversationLeaseStatus,
} from "./domain/conversation-lease.js"
export {
  NessaConversationMutationError,
  NessaConversationControlError,
} from "./application/conversation-mutation-error.js"

export { isRetryableConnectionError } from "./application/connect-retry.js"

export type { CatalogueReadApi } from "./presentation/catalogue-read-api.js"
export type { DecodedCatalogueResolve } from "./protocol/catalogue-read-validate.js"
export type {
  CataloguePass,
  CatalogueDescriptor,
  CatalogueEntryKey,
  CatalogueManifestRequest,
  ConversationCatalogueHeadParams,
  ConversationCatalogueHeadResult,
  ConversationCatalogueManifestParams,
  ConversationCatalogueManifestResult,
  ConversationCatalogueResolveParams,
  ConversationCatalogueResolveResult,
} from "./generated/product.js"
export { CatalogueReadErrorCode } from "./generated/product.js"

export {
  conversationTitle,
  prepareSubmission,
  preparedSubmissionFields,
} from "./presentation/conversation-api.js"
export {
  executionTargets,
  executionTargetConversation,
  type ExecutionTarget,
} from "./domain/execution-target.js"
export type {
  SendMessageOptions,
  ThreadMessageMode,
  ThreadMessageReceipt,
  StopThreadOptions,
  StopThreadResult,
} from "./presentation/thread-api.js"
export {
  NessaThreadSubscriptionError,
  type ThreadEventBatch,
  type ThreadSubscribeOptions,
  type ThreadSubscription,
} from "./presentation/thread-subscription.js"
export type {
  ConversationEvent,
  ConversationEventKind,
  ConversationEvents,
  ConversationMessageReceipt,
} from "./generated/product.js"
export type {
  Channel,
  ChannelCreateParams,
  ChannelListResult,
} from "./generated/product.js"
export { ChannelErrorCode } from "./generated/product.js"
export type {
  WorkspaceAction,
  WorkspaceActionKind,
  WorkspaceAnswerOutcome,
  WorkspaceAnswerParams,
  WorkspaceAnswerResult,
  WorkspaceArrangement,
  WorkspaceColumn,
  WorkspaceCommand,
  WorkspaceCommandRefusal,
  WorkspaceOpenPlace,
  WorkspaceView,
  WorkspacePane,
  WorkspacePaneItem,
  WorkspacePaneKind,
  WorkspacePanel,
  WorkspacePublishResult,
  WorkspaceShowing,
  WorkspaceWidget,
  WorkspaceWindow,
} from "./generated/product.js"
export type {
  TerminalListed,
  TerminalOpenParams,
  TerminalOutput,
  TerminalProgramStatus,
  TerminalResumeRule,
  TerminalResumeSettings,
  TerminalResumeState,
  TerminalSavedProgram,
  TerminalSummary,
  TerminalViewParams,
} from "./generated/product.js"

export { type VaultApi } from "./presentation/vault-api.js"
export { NessaVaultError } from "./application/vault-error.js"
export {
  VaultErrorCode,
  VaultState,
  VaultPassphraseChangeState,
  type VaultStatus,
  type VaultPassphraseChangeStatus,
  type VaultRecoveryCode,
} from "./generated/product.js"

export type { DevicesApi } from "./presentation/devices-api.js"
export type { RemoteApi } from "./presentation/remote-api.js"
export type { ReplyStyleApi } from "./presentation/reply-style-api.js"
export { type BudgetApi, budgetRefusal } from "./presentation/budget-api.js"
export { type AwsSetupApi, awsSetupRefusal } from "./presentation/aws-setup-api.js"
export { AwsSetupErrorCode } from "./generated/product.js"
export type {
  AwsChange,
  AwsProfile,
  AwsSetupForm,
  AwsSetupTrouble,
  AwsSetupView,
} from "./generated/product.js"
export { BudgetErrorCode } from "./generated/product.js"
export { type UsageApi } from "./presentation/usage-api.js"
export {
  type ModelAccountApi,
  modelAccountRefusal,
} from "./presentation/model-account-api.js"
export { type GroupApi, groupRefusal } from "./presentation/group-api.js"
export {
  type ConnectorDraft,
  type ProfileDraft,
  type ProfileTarget,
  type TeamApi,
  teamRefusal,
} from "./presentation/team-api.js"
export {
  type PeopleApi,
  type PersonInviteFault,
  personInviteFault,
  personRefusal,
} from "./presentation/people-api.js"
export { type ShareApi, shareRefusal } from "./presentation/share-api.js"
export { type OrgApi, orgRefusal, orgLinkRefusal } from "./presentation/org-api.js"
export { type EnterpriseApi, enterpriseRefusal } from "./presentation/enterprise-api.js"
export { type GuestApi, guestDialRefusal } from "./presentation/guest-api.js"
export {
  guestReaches,
  guestReachPorts,
  type GuestReachOptions,
} from "./presentation/guest-reach.js"
export {
  GuestReaches,
  guestReachOutcome,
  GUEST_AWAY_PAUSE_MS,
  GUEST_REFRESH_MIN_MS,
  guestRefreshDelay,
  GUEST_RETRY_MAX_MS,
  type GuestReachOutcome,
  type GuestReachPorts,
  type GuestReachShown,
  type GuestReachView,
} from "./application/guest-reach.js"
export {
  DirectoryErrorCode,
  EnterpriseErrorCode,
  EnterpriseLeaveErrorCode,
  OrgPolicyErrorCode,
  OrgErrorCode,
  OrgLinkErrorCode,
  ShareErrorCode,
} from "./generated/product.js"
export { bounds as productBounds } from "./generated/product.js"
export type {
  ShareAccessLevel,
  ShareCandidatesResult,
  ShareCandidateTeam,
  ShareListResult,
  ShareReceivedResult,
  ShareView,
  SharedResourceRef,
  ShareSubjectRef,
} from "./generated/product.js"
export {
  GroupErrorCode,
  type GroupChangeResult,
  type GroupListResult,
  type GroupMembersResult,
  type GroupMemberView,
  type GroupView,
} from "./generated/product.js"
export { PersonErrorCode, type PersonRenameResult } from "./generated/product.js"
export type { ChangesApi } from "./presentation/changes-api.js"
export { artifactBounds } from "./presentation/artifacts-api.js"
export type { ArtifactsApi } from "./presentation/artifacts-api.js"
export type { LibraryApi } from "./presentation/library-api.js"
export { NessaLibraryError } from "./presentation/library-api.js"
export {
  LibraryErrorCode,
  type ArtifactFolder,
  type ArtifactPlace,
  type ArtifactPlacement,
} from "./generated/product.js"
export {
  ArtifactKind,
  type ArtifactLibraryCursor,
  type ArtifactLibraryParams,
  type ArtifactLibraryResult,
  type ArtifactLibraryRow,
  type ArtifactReach,
} from "./generated/product.js"
export type { ConversationArtifactReference } from "./generated/product.js"
export {
  ChangedStatus,
  ChangesErrorCode,
  type ChangedFile,
  type ChangeGuide,
  type ChangesFileParams,
  type ChangesFileResult,
  type ChangesGuideReadResult,
  type ChangesGuideSetParams,
  type ChangesGuideSetResult,
  type ChangesReadParams,
  type ChangesReadResult,
  type ChangesRepository,
  type ChangesTotals,
} from "./generated/product.js"
export type { DeviceDisk, DeviceMachine, DevicesListResult } from "./generated/product.js"
export type { RemoteGateway, RemoteListResult } from "./generated/product.js"
export type {
  ReplyStyleChoice,
  ReplyStyleMode,
  ReplyStyleRole,
  ReplyStyleRoles,
  ReplyStyles,
} from "./generated/product.js"
export type { Agent37Api } from "./presentation/agent37-api.js"
export { NessaAgent37Error } from "./presentation/agent37-api.js"
export type { CloudApi, CloudBoxesApi } from "./presentation/cloud-api.js"
export { NessaCloudError, NessaCloudBoxError } from "./presentation/cloud-api.js"
export type { BoatApi } from "./presentation/boat-api.js"
export {
  BoatErrorCode,
  type BoatStatus,
  type BoatSignInState,
  type Agent37Status,
  type Agent37SaveParams,
  type Cloud,
  type CloudChoice,
  CloudErrorCode,
  CloudBoxErrorCode,
  CloudBoxState,
  type CloudBoxSummary,
  type CloudBoxCreateParams,
  type CloudBoxCreateResult,
  type CloudBoxWakeResult,
  type CloudBoxDeleteResult,
  type VmLifetimeSeconds,
  VmLifetimeMode,
  BoatRuntimeSelection,
  vmLifetimeSeconds,
  type BoatSaveParams,
} from "./generated/product.js"

export { NessaBoatError } from "./presentation/boat-api.js"
export type { AccountKeyApi } from "./presentation/account-key-api.js"
export { NessaAccountKeyError } from "./presentation/account-key-api.js"
export type { DocsApi, DocsListener, JoinedDoc } from "./presentation/docs-api.js"
export { NessaDocError } from "./presentation/docs-api.js"
export {
  DocEndReason,
  DocErrorCode,
  DocPersonKind,
  type DocPerson,
} from "./generated/product.js"
export type { CopiesApi } from "./presentation/copies-api.js"
export { copiesBounds, NessaCopiesError } from "./presentation/copies-api.js"
export type { PagesApi, PagesFailure } from "./presentation/pages-api.js"
export { NessaPagesError, pageBounds } from "./presentation/pages-api.js"
export {
  PageErrorCode,
  type Page,
  type PageLiveRelease,
  type PagePerson,
  type PageRelease,
  type PageStandingResult,
  type PageSummary,
} from "./generated/product.js"
export type { NessaCloudApi } from "./presentation/nessa-cloud-api.js"
export {
  NessaCloudAccountError,
  NessaCloudUsageError,
} from "./presentation/nessa-cloud-api.js"
export type { NessaCloudHooksApi } from "./presentation/nessa-cloud-hooks-api.js"
export { NessaCloudHooksError } from "./presentation/nessa-cloud-hooks-api.js"
export {
  AccountDeviceKind,
  AccountKeyErrorCode,
  AccountKeyState,
  type AccountApproval,
  type AccountDevice,
  type AccountKeyChangeResult,
  type AccountKeyStatus,
  ArtifactCopyState,
  CopiesErrorCode,
  CopiesState,
  type ArtifactCopy,
  type CopiesChangeResult,
  type CopiesStatus,
  type CopyComputer,
  type CopyRow,
  CloudUsageErrorCode,
  NessaCloudDeadLetterReason,
  NessaCloudErrorCode,
  NessaCloudHookProvider,
  NessaCloudHooksErrorCode,
  NessaCloudHooksStreamState,
  NessaCloudProvider,
  NessaCloudSignInCause,
  NessaCloudTier,
  type CloudUsage as NessaCloudUsage,
  type CloudUsageAmount as NessaCloudUsageAmount,
  type NessaCloudAccount,
  type NessaCloudDeadLetter,
  type NessaCloudDeadLettersResult,
  type NessaCloudDismissDeadLetterParams,
  type NessaCloudHookCreateParams,
  type NessaCloudHookCreateResult,
  type NessaCloudHookRevokeParams,
  type NessaCloudHookSummary,
  type NessaCloudHooksListResult,
  type NessaCloudHooksQuotaResult,
  type NessaCloudSignInParams,
  type NessaCloudSignInState,
  type NessaCloudStatus,
} from "./generated/product.js"
export { conversationWorkspaceTimeoutMs } from "./domain/agent-budgets.js"
