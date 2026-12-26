export {
  connectClient as connect,
  type ConnectedClient,
} from "./entrances/connected-client.js"
export { defaultUrl } from "./entrances/session.js"
export { FileMismatch } from "./application/client-files.js"
export type {
  AppResourceParams,
  ChatFiles,
  ClientFiles,
  FileOptions,
  FileUpload,
  HeldFileParams,
} from "./application/client-files.js"
export type { ClientGroups, PluginGroups } from "./presentation/client-groups.js"
export {
  createConversationReadTools,
  type ConversationReadToolDescriptor,
  type ConversationReadTools,
  type ConversationReadToolsOptions,
  type NessaPage,
  type PageOpenOptions,
} from "./presentation/index.js"
export {
  type PageCommand,
  type PageContext,
  type PageReference,
  type PageTheme,
} from "./protocol/page-messages.js"
export { refusalAmong, refusalCode, refusalDetails } from "./application/refusal-code.js"
export { notAllowedDetails } from "./application/not-allowed.js"
export {
  cloudLimitOf,
  publishingPausedForEveryone,
} from "./application/page-refusal-details.js"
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
  type IssuesListChildrenResult,
  type IssuesFollowed,
  type IssueSourceState,
  type IssueProjectCount,
  type IssueGithubMark,
  type IssuesGetGithubResult,
  type IssuesGetResult,
  type IssueSource,
  type IssueSourceResult,
  type ProviderBoard,
  type ProviderBoardCard,
  type ProviderIssueDiscussion,
  type IssueSlotCall,
  type IssuesCallSlotResult,
  type IssueSlotPage,
  type IssuesOpenSlotResult,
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
  NessaRpcError,
  NessaProtocolCompatibilityError,
  NessaConnectionClosedError,
  RetryableConnectError,
  NessaEndpointDiscoveryError,
  StageConfigError,
  Stage,
} from "./application/index.js"
export type {
  ClientInfo,
  GatewayError,
  SurfaceInfo,
  ConnectionReady,
  ConnectionChallenge,
} from "./protocol/index.js"
export { ProductEvent, ProductMethod } from "./protocol/index.js"
export type { ProductConnectRetryOptions } from "./application/connect-retry.js"
export { NessaClientConfig, type NessaClientConfigOptions } from "./application/index.js"
export {
  PrincipalKind,
  MembershipRole,
  MembershipState,
  ConnectionCloseReason,
} from "./generated/product.js"
export {
  NessaGatewayIdentityError,
  NessaSessionUnavailableError,
  type ConnectionState,
} from "./application/managed-session.js"
export { ClientRole, ClientPlatform, SurfaceKind, Scope } from "./generated/protocol.js"
export const ConnectionProfile = { Product: "product" } as const
export type { CommonConnectOptions } from "./application/options.js"
export type { EventHandler } from "./application/events.js"
export {
  permissionTargets,
  permissionTargetConversation,
  type PermissionTarget,
} from "./domain/permission-target.js"
export {
  captureQuestionChoices,
  questionTargets,
  questionTargetConversation,
  type QuestionTarget,
  type QuestionChoice,
} from "./domain/question-target.js"
export type {
  ProductGrant,
  ProductCredentialMetadata,
  CredentialsIssueParams,
  IssuedCredentialResult,
  CredentialsIssueResult,
  ProductClientMetadata,
  ProductSurface,
  ProductSurfaceKind,
  CredentialsListResult,
  CredentialsRevokeResult,
} from "./generated/product.js"
export type { ConnectionEnded } from "./generated/product.js"
export type {
  EnterpriseOrganization,
  EnterpriseRole,
  EnterpriseGetResult,
  EnterpriseViewAge,
} from "./generated/product.js"
export { RecordReadErrorCode } from "./generated/product.js"
export {
  PluginRecordErrorCode,
  type PluginRecord,
  type PluginRecordCursor,
  type RecordsDeleteParams,
  type RecordsDeleteResult,
  type RecordsListParams,
  type RecordsListResult,
  type RecordsGetParams,
  type RecordsGetResult,
  type RecordsSetParams,
  type RecordsSetResult,
  type ArtifactsCreateParams,
  type ArtifactsCreateResult,
} from "./generated/product.js"
export { PairingEnrollee } from "./generated/product.js"
export {
  channelRules,
  mcpAppCallTiming,
  productMethodGrants,
} from "./generated/product.js"
export type {
  SessionsGetRecordsHeadResult,
  RecordScope,
  RecordPageRequest,
} from "./generated/product.js"
export { nessaRelay } from "./generated/product.js"
export type { SessionViewCursor, SessionViewFollowed } from "./generated/product.js"
export type {
  ProductMembership,
  ProductPrincipal,
  ProductResource,
} from "./generated/product.js"
export {
  NessaCredentialUnavailableError,
  type CredentialSource,
} from "./ports/credential-source.js"
export type {
  IdentityProviderDiscovery,
  AuthorizeParameter,
} from "./generated/product.js"
export { type UploadRefusalCode } from "./application/attachment-upload.js"
export {
  GithubConnectEnd,
  GithubConnectState,
  GithubErrorCode,
  type GithubAccount,
  type GithubAddCommentParams,
  type GithubAddCommentResult,
  type GithubCode,
  type GithubGetDescriptionParams,
  type GithubGetDescriptionResult,
  type GithubListIssuesParams,
  type GithubListIssuesResult,
  type GithubListCommentsParams,
  type GithubListCommentsResult,
  type GithubConnection,
  type GithubFeedCheckRun,
  type GithubFeedComment,
  type GithubFeedIssue,
  type GithubGetFeedParams,
  type GithubFeedPull,
  type GithubGetFeedResult,
  type GithubAddReactionParams,
  type GithubAddReactionResult,
  type GithubListRepositoriesResult,
  type GithubRemoveReactionParams,
  type GithubRemoveReactionResult,
} from "./generated/product.js"
export {
  PluginErrorCode,
  PluginRight,
  appRightsIncluded,
  gatewayReaderPermissions,
  ownerPhonePermissions,
  pairedReaderPermissions,
  managePermissions,
  readPermissions,
  workPermissions,
  appRightsStartOff,
  type PluginCatalogueEntry,
  type PluginPackage,
  type PluginPackageAsset,
  type PluginReview,
  type PluginDesktopRequest,
  type PluginTrust,
  type PluginSetupView,
  type PluginCommand,
  type PluginView,
  PluginServerRuntime,
  type PluginServer,
  type PluginsIssueCredentialResult,
  type PluginsGetPermissionsResult,
  type InstalledPlugin,
} from "./generated/product.js"
export {
  ComputeCloud,
  ComputeErrorCode,
  ComputeJobState,
  ComputeMachineState,
  type ComputeAccount,
  type AwayKeys,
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
export {
  WorkflowErrorCode,
  WorkflowMissing,
  WorkflowProblem,
  WorkflowRunStanding,
  WorkflowScheduleOff,
  WorkflowStepFailure,
  WorkflowStepKind,
  WorkflowStepStanding,
  WorkflowWay,
  type WorkflowForm,
  type WorkflowGap,
  type WorkflowInvalidDetails,
  type WorkflowLink,
  type WorkflowRun,
  type WorkflowRunChangeParams,
  type WorkflowRunParams,
  type WorkflowRunStep,
  type WorkflowRunSummary,
  type WorkflowRunsAnswerParams,
  type WorkflowRunsGetStepParams,
  type WorkflowRunsGetStepResult,
  type WorkflowRunsListParams,
  type WorkflowRunsListResult,
  type WorkflowRunsStartParams,
  type WorkflowPlace,
  type WorkflowStarts,
  type WorkflowStep,
  type WorkflowSummary,
  type WorkflowsDeleteParams,
  type WorkflowsGetParams,
  type WorkflowsGetResult,
  type WorkflowsListResult,
  type WorkflowsSaveParams,
  type WorkflowsSaveResult,
} from "./generated/product.js"
export {
  VoiceErrorCode,
  VoiceReadTool,
  VoiceToolName,
  VoiceTransport,
  type VoiceCall,
  type VoiceReadArguments,
  type VoiceCallToolResult,
  type VoiceStatus,
} from "./generated/product.js"
export type {
  NessaCloudDirectoryState,
  PairingIntroduction,
  PairingOwnerStatus,
  PairingWaiting,
} from "./generated/product.js"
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
  McpServersCheckResult,
  McpServersInvalidDetails,
  McpServersListResult,
  McpServersDeleteParams,
  McpServersRevisionConflictDetails,
  McpServersSaveParams,
  McpServersStorageUnavailableDetails,
  McpServersWriteResult,
} from "./generated/product.js"
export { CallFailed, Refusal } from "./application/call-errors.js"
export type { Following, FollowOptions } from "./application/following.js"
export type { Answer, AnswerOptions, AnswerState } from "./application/answer.js"
export type { TurnToFollow } from "./presentation/client-follows.js"
export type { FollowState, Taken } from "./domain/model/follow.js"
export { isRefusal } from "./application/product-refusal.js"
export type { Applied, CallFailure } from "./domain/model/call.js"
export type { CallOptions } from "./ports/requester.js"
export type { ProductMethods } from "./generated/product-methods.js"
export { NessaRequestTooLargeError } from "./ports/request-too-large-error.js"
export type {
  McpAppReference,
  McpAppsCallToolResult,
  McpAppsGetResourceResult,
  McpRemoteErrorDetails,
  McpAppsSendMessageResult,
  McpUiCsp,
  McpUiPermissions,
} from "./generated/product.js"
export {
  asImageAttachment,
  IMAGE_ATTACHMENT_TYPES,
  MAX_IMAGE_ATTACHMENT_BYTES,
  MAX_MESSAGE_IMAGE_BYTES,
  MAX_MESSAGE_IMAGES,
  MAX_MESSAGE_TEXT_BYTES,
} from "./protocol/attachment-validate.js"
export {
  AgentLaunchSource,
  AgentStartedSource,
  NativeHooksAgent,
} from "./generated/product.js"
export type {
  SessionView,
  SessionEarlier,
  SessionPoint,
  SessionPartPosition,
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
  AgentsListRuntimesResult,
  AgentsCheckRuntimesResult,
  AgentsSetExecutablePathResult,
  AgentExecutableInvalidDetails,
  AgentRuntimeRateLimitedDetails,
  AgentsListResult,
  ArtifactsFollowed,
  AgentsListDetailsResult,
  AgentDescription,
  AgentAccountKind,
  AgentAccount,
  AgentAccountsListResult,
  SessionsSetApprovalModeResult,
  SessionsListResult,
  SessionObserveCursor,
  SessionsListAllResult,
  SessionSummary,
  SessionsListDecisionsResult,
  SessionsGetTranscriptParams,
  SessionsSearchTranscriptParams,
  AttachmentsReadParams,
  SessionIdentity,
  SessionChild,
  SessionsGetIdentityParams,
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
  DecisionsExplainParams,
  DecisionsExplainResult,
  DecisionHelperChange,
  DecisionHelperFlags,
  DecisionsGetHelperParams,
  DecisionHelperSettingsState,
  DecisionsListSettledParams,
  DecisionsListSettledResult,
  DecisionLogRow,
  DecisionsGetOverviewParams,
  DecisionsGetOverviewResult,
  DecisionOverviewTotals,
  DecisionProjectSummary,
  DecisionRecentActor,
  DecisionRecentRow,
  DecisionRuleQuestion,
  DecisionsDeleteHelperNoteParams,
  DecisionsDeleteHelperNoteResult,
  DecisionHelperAnswered,
  DecisionHelperNote,
  DecisionsGetHelperQueueParams,
  DecisionsGetHelperQueueResult,
  DecisionHelperReturn,
  DecisionsSetHelperParams,
  DecisionsSetHelperResult,
  DecisionsShowAnywayParams,
  DecisionsShowAnywayResult,
  ProjectRuleHistoryEntry,
  ProjectRuleProposal,
  ProjectRuleRecord,
  ProjectRuleSource,
  ProjectsListRulesParams,
  ProjectsListRulesResult,
  RuleChanged,
  ProjectsChangeRuleParams,
  ProjectsChangeRuleResult,
  SessionLifecycle,
  SessionLifecyclePhase,
  SessionStartupFailure,
  SessionStartupFailureCode,
  SessionAttachmentEvidenceFailure,
  ImageAttachment,
  LinkedFile,
  UploadedFileAttachment,
  SessionMessage,
  SessionAgentSource,
  SessionMessageMcpApp,
  SessionPart,
  SessionRuntime,
  SessionPending,
  SessionPermission,
  SessionQuestion,
  SessionQuestionEntry,
  SessionReviewEntry,
  SessionPermissionOption,
  SessionTool,
  SessionToolChange,
  SessionToolStep,
  SessionCapabilities,
  SessionAgentFeatures,
  PermissionDenialSupport,
  NativeHookSuppressionSupport,
  CompactionReportingSupport,
  ModelSwitchReportingSupport,
  PermissionDeferralSupport,
  ElicitationForwardingSupport,
  PreToolPolicySupport,
  PolicyEndTurnSupport,
  PolicyCloseAgentSessionSupport,
  IncomingElicitationSupport,
  SessionMessageStatus,
  SessionDisposition,
  SessionPendingMode,
  SessionMutationResult,
  SessionsSetAgentResult,
  SessionExpectedSelection,
  SessionsReorderTurnsResult,
  SessionReorderOutcome,
  SessionCreateResult,
  SessionReceipt,
  SessionPermissionSelectionState,
  PermissionRule,
  PermissionRuleEffect,
  PermissionRulesListResult,
  PermissionRulesRevokeResult,
  PermissionReviewNotice,
  PermissionReviewWaiting,
  SessionShare,
  GrantsSetResult,
  SessionSharesCursor,
  GrantsListResult,
  SessionsGetWebhookCursorParams,
  SessionsGetWebhookCursorResult,
  SessionsResetWebhookCursorParams,
  SessionsResetWebhookCursorResult,
  SessionToolPolicy,
} from "./generated/product.js"
export {
  SessionErrorCode,
  SessionCapability,
  SessionToolPreset,
  RuleChangeAction,
} from "./generated/product.js"
export { conversationErrorCode } from "./domain/conversation-error-code.js"
export type { SessionLease } from "./generated/product.js"
export { isRetryableConnectionError } from "./application/connect-retry.js"
export type {
  CataloguePass,
  CatalogueDescriptor,
  CatalogueEntryKey,
  CatalogueManifestRequest,
  SessionsGetCatalogHeadParams,
  SessionsGetCatalogHeadResult,
  SessionsListCatalogParams,
  SessionsListCatalogResult,
  SessionsGetCatalogEntryParams,
  SessionsGetCatalogEntryResult,
} from "./generated/product.js"
export { CatalogueReadErrorCode } from "./generated/product.js"
export {
  executionTargets,
  executionTargetConversation,
  type ExecutionTarget,
} from "./domain/execution-target.js"
export type {
  SessionEvent,
  SessionEventKind,
  SessionMessageReceipt,
} from "./generated/product.js"
export type {
  Project,
  ProjectsCreateParams,
  ProjectsListResult,
} from "./generated/product.js"
export { ProjectErrorCode } from "./generated/product.js"
export type {
  WorkspaceAction,
  WorkspaceActionKind,
  WorkspaceAnswerOutcome,
  WindowAnswerParams,
  WindowAnswerResult,
  WorkspaceArrangement,
  WorkspaceColumn,
  WindowAsk,
  WorkspaceCommandRefusal,
  WorkspaceOpenPlace,
  WorkspaceView,
  WorkspacePane,
  WorkspacePaneItem,
  WorkspacePaneKind,
  WorkspacePanel,
  WindowPublishResult,
  WorkspaceShowing,
  WorkspaceWidget,
  WorkspaceWindow,
} from "./generated/product.js"
export type {
  BrowserAgentChanged,
  TerminalListed,
  TerminalsOpenParams,
  TerminalOutput,
  TerminalProgramStatus,
  TerminalResumeRule,
  TerminalsSetResumeSettingsParams,
  TerminalResumeState,
  TerminalSavedProgram,
  TerminalSummary,
  TerminalViewParams,
} from "./generated/product.js"
export {
  VaultErrorCode,
  VaultState,
  VaultPassphraseChangeState,
  type VaultStatus,
  type VaultPassphraseChangeStatus,
  type VaultRecoveryCode,
} from "./generated/product.js"
export { AwsSetupErrorCode, AwsSignInCause, AwsSignInStep } from "./generated/product.js"
export type {
  AwsChange,
  AwsProfile,
  AwsRegion,
  AwsSetupForm,
  AwsSetupTrouble,
  AwsSetupView,
  AwsSignInAccount,
  AwsSignInView,
} from "./generated/product.js"
export { BudgetErrorCode } from "./generated/product.js"
export {
  DirectoryErrorCode,
  EnterpriseErrorCode,
  EnterpriseLeaveErrorCode,
  OrganizationPolicyErrorCode,
  OrganizationErrorCode,
  OrganizationLinkErrorCode,
  ShareErrorCode,
} from "./generated/product.js"
export { bounds as productBounds } from "./generated/product.js"
export type {
  ShareAccessLevel,
  SharesGetCandidatesResult,
  ShareCandidateTeam,
  SharesListResult,
  SharesListReceivedResult,
  ShareView,
  SharedResourceRef,
  ShareSubjectRef,
} from "./generated/product.js"
export {
  GroupErrorCode,
  type GroupChangeResult,
  type GroupsListResult,
  type GroupsListMembersResult,
  type GroupMemberView,
  type GroupView,
} from "./generated/product.js"
export { PersonErrorCode, type PeopleRenameResult } from "./generated/product.js"
export {
  LibraryErrorCode,
  type ArtifactFolder,
  type ArtifactPlace,
  type ArtifactPlacement,
} from "./generated/product.js"
export {
  ArtifactKind,
  type ArtifactLibraryCursor,
  type ArtifactsListParams,
  type ArtifactsListResult,
  type ArtifactLibraryRow,
  type ArtifactReach,
} from "./generated/product.js"
export type { SessionArtifactReference } from "./generated/product.js"
export {
  ChangedStatus,
  ChangesErrorCode,
  type ChangesErrorDetails,
  type ChangedFile,
  type ChangeGuide,
  type ChangesReadFileParams,
  type ChangesReadFileResult,
  type ChangesGetGuideResult,
  type ChangesSetGuideParams,
  type ChangesSetGuideResult,
  type ChangesListParams,
  type ChangesListResult,
  type ChangesRepository,
  type ChangesTotals,
} from "./generated/product.js"
export type {
  DeviceDisk,
  DeviceMachine,
  MachinesGetOverviewResult,
} from "./generated/product.js"
export type { RemoteGateway, RemoteGatewaysListResult } from "./generated/product.js"
export type {
  ReplyStyleChoice,
  ReplyStyleMode,
  ReplyStyleRole,
  ReplyStyleRoles,
  ReplyStyles,
} from "./generated/product.js"
export {
  Agent37ErrorCode,
  BoatErrorCode,
  type BoatStatus,
  type BoatSignInState,
  type Agent37Status,
  type Agent37ConnectParams,
  type Cloud,
  type CloudChoice,
  CloudErrorCode,
  CloudBoxErrorCode,
  CloudBoxState,
  CloudBoxRefusedFor,
  type CloudBoxSummary,
  type BoxesCreateParams,
  type CloudBoxCreateResult,
  type BoxesWakeResult,
  type BoxesDeleteResult,
  type BoxesRemoveParams,
  type BoxesRemoveResult,
  type BoxesListResult,
  type CloudMachine,
  type VmLifetimeSeconds,
  VmLifetimeMode,
  BoatRuntimeSelection,
  vmLifetimeSeconds,
  type BoatConnectParams,
} from "./generated/product.js"
export {
  DocEndReason,
  DocErrorCode,
  DocPersonKind,
  type DocPerson,
} from "./generated/product.js"
export {
  PageErrorCode,
  type Page,
  type PageLiveRelease,
  type PagePerson,
  type PageRelease,
  type PagesGetStandingResult,
  type PageSummary,
} from "./generated/product.js"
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
  NessaCloudSignInCause,
  NessaCloudTier,
  type CloudUsage as NessaCloudUsage,
  type CloudUsageAmount as NessaCloudUsageAmount,
  type NessaCloudAccount,
  type NessaCloudDeadLetter,
  type NessaCloudDeadLettersResult,
  type WebhooksRemoveDeadLetterParams,
  type WebhooksCreateParams,
  type WebhooksCreateResult,
  type WebhooksRevokeParams,
  type WebhooksSetSigningSecretParams,
  type NessaCloudHookSummary,
  type NessaCloudHooksListResult,
  type NessaCloudSignInState,
  type NessaCloudStatus,
} from "./generated/product.js"
export { conversationWorkspaceTimeoutMs, ordinaryWaitMs } from "./domain/method-waits.js"
export { isLoopbackWebSocketUrl } from "./application/index.js"
export { type McpServersRefusal } from "./application/mcp-servers-error.js"
export {
  MAX_MCP_ARGUMENTS_BYTES,
  MAX_MCP_CONTEXT_BYTES,
  MAX_MCP_MESSAGE_BYTES,
  MAX_MCP_RESOURCE_BYTES,
  mcpAppRequestProblem,
} from "./protocol/mcp-app-validate.js"
export { type StoredAttachment } from "./protocol/attachment-validate.js"
export type { ServerHealthResult } from "./generated/product.js"
