export {
  connectClient as connect,
  type ConnectedClient,
} from "../entrances/connected-client.js"
export { defaultUrl } from "../entrances/session.js"
export { FileMismatch } from "../application/client-files.js"
export type {
  AppResourceParams,
  ChatFiles,
  ClientFiles,
  FileOptions,
  FileUpload,
  HeldFileParams,
} from "../application/client-files.js"
export type {
  OpenedFeed,
  LiveFeedEnd,
  LiveFeedReader,
  LiveFeeds,
} from "../ports/live-feeds.js"
export type { ClientGroups, PluginGroups } from "../presentation/client-groups.js"
export {
  createConversationReadTools,
  type ConversationReadToolDescriptor,
  type ConversationReadTools,
  type ConversationReadToolsOptions,
  type NessaPage,
  type PageOpenOptions,
} from "../presentation/index.js"
export {
  type PageCommand,
  type PageContext,
  type PageFolder,
  type PageModel,
  type PageAccess,
  type PageAccountService,
  type PagePickedAccess,
  type PagePickedAccount,
  type PagePickedModel,
  type PagePick,
  type PagePicked,
  type PagePickedFolder,
  type PageReference,
  type PageTheme,
} from "../protocol/page-messages.js"
export { refusalAmong, refusalCode, refusalDetails } from "../application/refusal-code.js"
export { notAllowedDetails } from "../application/not-allowed.js"
export {
  cloudLimitOf,
  publishingPausedForEveryone,
} from "../application/page-refusal-details.js"
export type {
  NessaClientConnectOptions,
  ProductConnectOptions,
  GatewayEndpointContext,
  GatewayEndpointSource,
} from "../application/index.js"
export type { NessaClientEvents } from "../application/index.js"
export { errorCode } from "../protocol/run-id.js"
export {
  NessaRpcError,
  NessaProtocolCompatibilityError,
  NessaConnectionClosedError,
  RetryableConnectError,
  NessaEndpointDiscoveryError,
  StageConfigError,
  Stage,
} from "../application/index.js"
export type {
  ClientInfo,
  GatewayError,
  SurfaceInfo,
  ConnectionReady,
  ConnectionChallenge,
} from "../protocol/index.js"
export { ProductEvent, ProductMethod } from "../protocol/index.js"
export type { ProductConnectRetryOptions } from "../application/connect-retry.js"
export { NessaClientConfig, type NessaClientConfigOptions } from "../application/index.js"
export {
  NessaGatewayIdentityError,
  NessaSessionUnavailableError,
  type ConnectionState,
} from "../application/managed-session.js"
export { ClientRole, ClientPlatform, SurfaceKind, Scope } from "../generated/protocol.js"
export type { CommonConnectOptions } from "../application/options.js"
export type { EventHandler } from "../application/events.js"
export {
  permissionTargets,
  permissionTargetConversation,
  type PermissionTarget,
} from "../domain/permission-target.js"
export {
  captureQuestionChoices,
  questionTargets,
  questionTargetConversation,
  type QuestionTarget,
  type QuestionChoice,
} from "../domain/question-target.js"
export {
  NessaCredentialUnavailableError,
  type CredentialSource,
} from "../ports/credential-source.js"
export { type UploadRefusalCode } from "../application/attachment-upload.js"
export { CallFailed, Refusal } from "../application/call-errors.js"
export type { Following, FollowOptions } from "../application/following.js"
export type { Answer, AnswerOptions, AnswerState } from "../application/answer.js"
export type { TurnToFollow } from "../presentation/client-follows.js"
export type { FollowState, Taken } from "../domain/model/follow.js"
export { isRefusal } from "../application/product-refusal.js"
export type { Applied, CallFailure } from "../domain/model/call.js"
export type { CallOptions } from "../ports/requester.js"
export type { ProductMethods } from "../generated/product-methods.js"
export { NessaRequestTooLargeError } from "../ports/request-too-large-error.js"
export {
  asImageAttachment,
  IMAGE_ATTACHMENT_TYPES,
  MAX_IMAGE_ATTACHMENT_BYTES,
  MAX_MESSAGE_IMAGE_BYTES,
  MAX_MESSAGE_IMAGES,
  MAX_MESSAGE_JSON_BYTES,
  MAX_MESSAGE_TEXT_BYTES,
  messageTextFits,
} from "../protocol/attachment-validate.js"
export { conversationErrorCode } from "../domain/conversation-error-code.js"
export { isRetryableConnectionError } from "../application/connect-retry.js"
export {
  executionTargets,
  executionTargetConversation,
  type ExecutionTarget,
} from "../domain/execution-target.js"
export { conversationWorkspaceTimeoutMs, ordinaryWaitMs } from "../domain/method-waits.js"
export { isLoopbackWebSocketUrl } from "../application/index.js"
export { type McpServersRefusal } from "../application/mcp-servers-error.js"
export {
  MAX_MCP_ARGUMENTS_BYTES,
  MAX_MCP_CONTEXT_BYTES,
  MAX_MCP_MESSAGE_BYTES,
  MAX_MCP_RESOURCE_BYTES,
  mcpAppRequestProblem,
} from "../protocol/mcp-app-validate.js"
export { type StoredAttachment } from "../protocol/attachment-validate.js"
export const ConnectionProfile = { Product: "product" } as const
export { productMethodGrants } from "../generated/product.js"
export {
  type ApprovalMode,
  type ApprovalModeChoice,
  ArtifactKind,
  type ArtifactPlace,
  bounds as productBounds,
  ConnectionCloseReason,
  type ConnectionEnded,
  gatewayReaderPermissions,
  type IssueSource,
  managePermissions,
  mcpAppCallTiming,
  type McpRemoteErrorDetails,
  mcpServerInspect,
  nessaRelay,
  type OwnerAsk,
  type OwnerAskAssumption,
  type OwnerAskChoice,
  type OwnerAskRuleRef,
  ownerPhonePermissions,
  pairedReaderPermissions,
  type ProductClientMetadata,
  type ProductGrant,
  type ProductResource,
  type ProductSurface,
  type ProductSurfaceKind,
  ProjectErrorCode,
  readPermissions,
  type RecordScope,
  SessionErrorCode,
  type SessionMutationResult,
  type SessionQuestionEntry,
  type SessionSummary,
  type SessionViewCursor,
  workPermissions,
} from "../generated/areas/shared/types.js"
