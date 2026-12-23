/**
 * Presentation layer — stable public API for product code.
 *
 * Surfaces and plugins import `NessaClient` from here (via package root).
 * No wire types or WebSocket details leak into UI code.
 *
 * ```
 * NessaClient.connect(options)
 *      │
 *      ├── client.productSession (ProductSessionReady)
 *      ├── client.createThread() / sendMessage() / subscribe() / stopThread()
 *      ├── client.server.health()
 *      └── client.on("session.challenge", …)
 *
 * conversation-read-tools.ts adapts an injected conversation list/read API to
 * model tool descriptors and validated dispatch. It owns no socket or authority;
 * conversation-read-tools.test.ts checks that boundary with substituted APIs.
 * ```
 */
export { GatewayClient } from "./gateway-client.js"
export type { AuthApi } from "./auth-api.js"
export type {
  CredentialApi,
  CredentialGrant,
  CredentialMetadata,
  IssueCredentialParams,
  IssueCredentialResult,
  PrincipalKind,
} from "./credential-api.js"
export type { NessaClientConnectOptions } from "../application/options.js"
export type { AttachmentApi } from "./attachment-api.js"
export type { McpAppsApi } from "./mcp-apps-api.js"
export type { McpServersApi } from "./mcp-servers-api.js"
export type { GithubApi } from "./github-api.js"
export type { ComputeApi } from "./compute-api.js"
export type { VoiceApi } from "./voice-api.js"
export type { PairingApi } from "./pairing-api.js"
export type { ConversationApi } from "./conversation-api.js"
export {
  createConversationReadTools,
  type ConversationReadToolDescriptor,
  type ConversationReadTools,
  type ConversationReadToolsOptions,
} from "./conversation-read-tools.js"
export type {
  SendMessageOptions,
  StopThreadOptions,
  StopThreadResult,
  ThreadMessageMode,
  ThreadMessageReceipt,
} from "./thread-api.js"
export {
  NessaThreadSubscriptionError,
  type ThreadEventBatch,
  type ThreadSubscribeOptions,
  type ThreadSubscription,
} from "./thread-subscription.js"
export type { AppRecordsApi } from "./app-records-api.js"
export type { NessaPage, PageOpenOptions } from "./nessa-page.js"
export type { RecordReadApi } from "./record-read-api.js"
export type { AgentEnablementChoice, AgentsApi } from "./agents-api.js"
export type { AgentAccountsApi } from "./agent-accounts-api.js"
export type { ServerApi } from "./server-api.js"
export type { WorkspaceApi } from "./workspace-api.js"
export type { TerminalApi } from "./terminal-api.js"
export { terminalInputLimit } from "./terminal-api.js"
export type { AppsApi } from "./apps-api.js"
export type { ChannelApi } from "./channel-api.js"
export type { AppRelayApi } from "./app-relay-api.js"
export { channelRefusal } from "./channel-api.js"

export type { CatalogueReadApi } from "./catalogue-read-api.js"

export {
  createSubscriptionGate,
  type GatedSubscription,
  type SubscriptionGate,
} from "./subscription-gate.js"
export type {
  AgentsSubscriptionHandlers,
  ArtifactSubscription,
  ArtifactSubscriptionHandlers,
  ListSubscriptionHandlers,
  Subscription,
  SubscriptionApi,
  SubscriptionEnd,
  ViewFrame,
  ViewSubscriptionHandlers,
  EventSubscriptionHandlers,
  IssueChangesFrame,
  IssueFeedHandlers,
  IssueSourceFrame,
  IssueCountsFrame,
  IssueGithubFrame,
  IssueFeedSubscription,
} from "./subscription-api.js"
export type { IssueApi, IssueSlotOpened, IssueSlotRead } from "./issue-api.js"
export { issueBounds } from "./issue-api.js"
export { credentialBounds } from "./credential-api.js"

export type { VaultApi } from "./vault-api.js"
export type { AccountKeyApi } from "./account-key-api.js"
export type { DocsApi, DocsListener, JoinedDoc } from "./docs-api.js"
export type { CopiesApi } from "./copies-api.js"
export type { PagesApi } from "./pages-api.js"
export type { NessaCloudApi } from "./nessa-cloud-api.js"
export type { NessaCloudHooksApi } from "./nessa-cloud-hooks-api.js"
