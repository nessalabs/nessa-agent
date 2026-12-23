import { createAccountKeyApi, type AccountKeyApi } from "./account-key-api.js"
import { createDocsApi, type DocsApi } from "./docs-api.js"
import { createPagesApi, type PagesApi } from "./pages-api.js"
import { createRemoteApi, type RemoteApi } from "./remote-api.js"
import { createPreviewApi } from "./preview-api.js"
import { createAppsApi, type AppsApi } from "./apps-api.js"
import { createAgent37Api, type Agent37Api } from "./agent37-api.js"
import { createBoatApi, type BoatApi } from "./boat-api.js"
import { createNessaCloudApi, type NessaCloudApi } from "./nessa-cloud-api.js"
import {
  createNessaCloudHooksApi,
  type NessaCloudHooksApi,
} from "./nessa-cloud-hooks-api.js"
import { createCloudApi, type CloudApi } from "./cloud-api.js"
import { createCopiesApi, type CopiesApi } from "./copies-api.js"
import { createDevicesApi, type DevicesApi } from "./devices-api.js"
import { createReplyStyleApi, type ReplyStyleApi } from "./reply-style-api.js"
import { createChangesApi, type ChangesApi } from "./changes-api.js"
import { createArtifactsApi, type ArtifactsApi } from "./artifacts-api.js"
import { createLibraryApi, type LibraryApi } from "./library-api.js"
import type { Follower } from "../application/connection-follows.js"
import { createSubscriptionApi, type SubscriptionApi } from "./subscription-api.js"
import type { ProductSessionReady } from "../protocol/product-types.js"
import type { ConnectionState } from "../application/managed-session.js"
import type { ClientSession } from "../application/client-session.js"
import type { EventHandler, NessaClientEvents } from "../application/events.js"
import type { NessaClientConnectOptions } from "../application/options.js"
import { establishManagedSession } from "../composition/root.js"
import type { AttachmentUploadTransport } from "../ports/attachment-upload.js"
import type { RequestTimer } from "../application/gateway-http.js"
import type { McpResourceTransport } from "../ports/mcp-resource-fetch.js"
import { createAttachmentApi, type AttachmentApi } from "./attachment-api.js"
import { createMcpAppsApi, type McpAppsApi } from "./mcp-apps-api.js"
import { createMcpServersApi, type McpServersApi } from "./mcp-servers-api.js"
import { createConversationApi, type ConversationApi } from "./conversation-api.js"
import { createAgentAccountsApi, type AgentAccountsApi } from "./agent-accounts-api.js"
import { createAgentsApi, type AgentsApi } from "./agents-api.js"
import { createServerApi, type ServerApi } from "./server-api.js"
import { createWorkspaceApi, type WorkspaceApi } from "./workspace-api.js"
import { createTerminalApi, type TerminalApi } from "./terminal-api.js"
import { createChannelApi, type ChannelApi } from "./channel-api.js"
import { createAppRecordsApi, type AppRecordsApi } from "./app-records-api.js"
import { createAppRelayApi, type AppRelayApi } from "./app-relay-api.js"
import { createCredentialApi, type CredentialApi } from "./credential-api.js"
import { createAwsSetupApi, type AwsSetupApi } from "./aws-setup-api.js"
import { createBudgetApi, type BudgetApi } from "./budget-api.js"
import { createUsageApi, type UsageApi } from "./usage-api.js"
import { checkedRequests } from "./checked-requests.js"
import { createModelAccountApi, type ModelAccountApi } from "./model-account-api.js"
import { createGroupApi, type GroupApi } from "./group-api.js"
import { createTeamApi, type TeamApi } from "./team-api.js"
import { createPeopleApi, type PeopleApi } from "./people-api.js"
import { createShareApi, type ShareApi } from "./share-api.js"
import { createOrgApi, type OrgApi } from "./org-api.js"
import { createEnterpriseApi, type EnterpriseApi } from "./enterprise-api.js"
import { createGuestApi, type GuestApi } from "./guest-api.js"
import { createVaultApi, type VaultApi } from "./vault-api.js"
import { createGithubApi, type GithubApi } from "./github-api.js"
import { createIssueApi, type IssueApi } from "./issue-api.js"
import { createComputeApi, type ComputeApi } from "./compute-api.js"
import { createVoiceApi, type VoiceApi } from "./voice-api.js"
import { createPairingApi, type PairingApi } from "./pairing-api.js"
import { createPeerApi, type PeerApi } from "./peer-api.js"
import { createAuthApi, type AuthApi } from "./auth-api.js"
import { createCatalogueReadApi, type CatalogueReadApi } from "./catalogue-read-api.js"
import { createRecordReadApi, type RecordReadApi } from "./record-read-api.js"
import {
  createThreadCommands,
  type SendMessageOptions,
  type ThreadMessageReceipt,
  type StopThreadOptions,
  type StopThreadResult,
} from "./thread-api.js"
import {
  openThreadSubscription,
  type ThreadSubscription,
  type ThreadSubscribeOptions,
} from "./thread-subscription.js"
import type {
  ConversationCreateOptions,
  ConversationSubmission,
} from "./conversation-api.js"
import type {
  ConversationCreateResult,
  ConversationMessageReceipt,
} from "../generated/product.js"

/**
 * Entry point for a connection to the Nessa gateway. Create one with {@link connect},
 * then use its API namespaces to make typed requests over the same WebSocket.
 *
 * Composition validates options and opens the transport. The product handshake
 * checks protocol compatibility before sending credentials. A managed session
 * replaces the transport after eligible failures while retaining API objects and
 * subscriptions. Requests are never queued during recovery or automatically replayed.
 *
 * Call {@link close} when the owning surface is disposed.
 * See {@link NessaClientConfig} for timeout and recovery settings.
 *
 * @example
 * ```ts
 * // After connecting with product options:
 * const health = await client.server.health();
 * const identity = await client.auth.session();
 * client.close();
 * ```
 */
export class NessaClient {
  private readonly threadCommands: ReturnType<typeof createThreadCommands>
  /**
   * Default development gateway address. Non-development stages require an
   * explicit URL.
   *
   * 7421 is the `dev` port in `protocol/defaults/gateway-ports.json`, not 7420:
   * an installed Nessa owns 7420 through a launchd service that outlives the
   * app, so the dev gateway listens next door rather than fighting it for the
   * socket. This literal is checked against that table in `nessa-client.test.ts`
   * — the package stays self-contained, and the number still cannot drift.
   *
   * When `url` is omitted, local Node clients first verify the gateway's private
   * endpoint publication. This value remains the dev-only fallback when that
   * publication is absent or unreadable.
   */
  static readonly defaultUrl = "ws://127.0.0.1:7421"

  /** Encrypted Boat connection setup for cloud workspaces. */
  readonly boat: BoatApi
  /** Encrypted Nessa Cloud account enrollment for hosted relay and webhooks. */
  readonly nessaCloud: NessaCloudApi
  /** The key to what the person keeps private in Nessa Cloud. */
  readonly accountKey: AccountKeyApi
  /** Edit Markdown documents live with others. */
  readonly docs: DocsApi
  /** Encrypted copies of the person's artifacts in Nessa Cloud. */
  readonly copies: CopiesApi
  /** Apps and docs the person published, and who can open them. */
  readonly pages: PagesApi
  /** HPKE encrypted incoming webhooks routed through Nessa Cloud into conversations. */
  readonly nessaCloudHooks: NessaCloudHooksApi
  /** Encrypted Agent37 connection setup for cloud workspaces. */
  readonly agent37: Agent37Api
  /** The cloud new thread VMs are made on: Boat or Agent37. */
  readonly cloud: CloudApi
  /** Setting up a team gateway in the admin's own AWS account. */
  readonly awsSetup: AwsSetupApi
  /** The hub's devices: its own machine and the workers paired to it. */
  readonly devices: DevicesApi
  /** How agents talk, at the Nessa level and per channel. */
  readonly replyStyle: ReplyStyleApi
  /** What changed in the repository that holds a conversation's folder, and its guide. */
  readonly changes: ChangesApi
  /** A chat's artifacts: their newest version, versions, a person's new version, and comments; and the Library of every chat's artifacts the caller may read. */
  readonly artifacts: ArtifactsApi
  /** Folders of the Library, and making, naming and placing artifacts in it. */
  readonly library: LibraryApi
  /** Authorized gateway health. */
  readonly server: ServerApi
  /** Gateways on SSH hosts this Mac added with `nessa host add`, and their credentials. */
  readonly remote: RemoteApi
  /** Authorized agent conversations, live views, and lifecycle controls. */
  readonly conversation: ConversationApi
  /** Bounded committed physical records for an authorized receiver. */
  readonly records: RecordReadApi
  /** The records an installed app keeps, on the app's own session. */
  readonly appRecords: AppRecordsApi
  /** Finite owner catalogue reads under current receiver authority. */
  readonly catalogue: CatalogueReadApi
  /** Replay-to-live conversation views and lists on this connection. */
  readonly subscriptions: SubscriptionApi
  /** Configured agents, models, and provider-specific approval choices. */
  readonly agents: AgentsApi
  /** The agent accounts on this gateway: default and the caller's own. */
  readonly agentAccounts: AgentAccountsApi
  /** Stage files into a conversation so a message can refer to them by digest. */
  readonly attachments: AttachmentApi
  /** An MCP App's calls to its own server, its resources, and its release. */
  readonly mcpApps: McpAppsApi
  /** The gateway's stored MCP servers: list, save, remove, and inspect one. */
  readonly mcpServers: McpServersApi
  /** The apps the person always allows, and a way to stop allowing one. */
  readonly apps: AppsApi
  /** Issue, list, and revoke scoped product credentials, subject to server authorization. */
  readonly credentials: CredentialApi
  /** The organization's groups, for an organization admin. */
  readonly groups: GroupApi
  /** The organization's cost limits and model usage, for an organization admin. */
  readonly budgets: BudgetApi
  /** Spend and work per organization, team or person, for an organization admin. */
  readonly usage: UsageApi
  /** Which model providers each group holds a key for, for an organization admin. */
  readonly modelAccounts: ModelAccountApi
  /** A team's agent profiles and connectors, for its members to pick and its admins to manage. */
  readonly team: TeamApi
  /** The names of the organization's people, for an organization admin. */
  readonly people: PeopleApi
  /** Sharing a chat or a project with a person or a team. */
  readonly shares: ShareApi
  /** The caller's organization: its keys, and statements for gateways and guests. */
  readonly org: OrgApi
  /** The enterprise the organization is in, from the view its gateway holds. */
  readonly enterprise: EnterpriseApi
  /** This gateway's dials to teammates' personal gateways. */
  readonly guest: GuestApi
  /** Owner pairing: create a one-use code, and approve, deny or cancel an invitation. */
  readonly pairing: PairingApi
  /** This gateway's peers: enroll, choose which granted chats to keep, and list them. */
  readonly peer: PeerApi
  /** The gateway's GitHub sign-in: read it, start it, cancel it, or forget it. */
  readonly github: GithubApi
  /** A project's issues: read, write, and page what `subscriptions.issues` follows. */
  readonly issues: IssueApi
  /** The gateway's realtime voice key, and the voice calls it starts. */
  readonly voice: VoiceApi
  /** Rented GPU machines: connect Modal or Lambda, see offers, start and stop groups, and run jobs. */
  readonly compute: ComputeApi
  /** Connection-owned local vault controls; no secret-read API. */
  readonly vault: VaultApi
  /** Fetch a fresh snapshot of the authenticated product identity and restrictions. */
  readonly auth: AuthApi
  /** Tell the gateway what this window shows, for the person's agents to read. */
  readonly workspace: WorkspaceApi
  /** The person's terminals: open, show in a view, type into, close. */
  readonly terminals: TerminalApi
  /** Ask this gateway for a preview belonging to an attached conversation. */
  readonly previews: ReturnType<typeof createPreviewApi>
  /** Make a channel, with its folder and defaults, and list every channel. */
  readonly channels: ChannelApi
  /**
   * Relay a call an installed app's page asked for, on a session the app's
   * own credential opened: the method and params as the page gave them, the
   * answer checked against the result the method declares. The gateway's
   * policy for the app alone decides whether it runs; a person's session
   * never relays as an app.
   */
  readonly appRelay: AppRelayApi

  private constructor(
    private readonly wire: ClientSession,
    /** Authenticated connection profile. */
    readonly profile: "product",
    newRequestId: () => string,
    upload: AttachmentUploadTransport,
    resources: McpResourceTransport,
    httpTimer: RequestTimer,
    follower: Follower,
  ) {
    this.server = createServerApi(wire)
    this.remote = createRemoteApi(wire)
    this.boat = createBoatApi(wire)
    this.nessaCloud = createNessaCloudApi(wire)
    this.accountKey = createAccountKeyApi(wire)
    this.docs = createDocsApi(wire)
    this.copies = createCopiesApi(wire)
    this.pages = createPagesApi(wire)
    this.nessaCloudHooks = createNessaCloudHooksApi(wire)
    this.agent37 = createAgent37Api(wire)
    this.cloud = createCloudApi(wire)
    this.awsSetup = createAwsSetupApi(wire)
    this.devices = createDevicesApi(wire)
    this.replyStyle = createReplyStyleApi(wire)
    this.changes = createChangesApi(wire)
    this.artifacts = createArtifactsApi(wire)
    this.library = createLibraryApi(wire)
    this.conversation = createConversationApi(wire, newRequestId)
    this.threadCommands = createThreadCommands(this.conversation, newRequestId, wire)
    this.records = createRecordReadApi(wire)
    this.appRecords = createAppRecordsApi(wire)
    this.catalogue = createCatalogueReadApi(wire)
    this.subscriptions = createSubscriptionApi(wire)
    this.agents = createAgentsApi(wire, follower)
    this.agentAccounts = createAgentAccountsApi(wire)
    this.attachments = createAttachmentApi(wire, upload, newRequestId, httpTimer)
    this.mcpApps = createMcpAppsApi(wire, resources, newRequestId, httpTimer)
    this.mcpServers = createMcpServersApi(wire)
    this.apps = createAppsApi(wire)
    this.credentials = createCredentialApi(wire, newRequestId)
    this.groups = createGroupApi(wire)
    this.budgets = createBudgetApi(wire)
    this.usage = createUsageApi(checkedRequests(wire))
    this.modelAccounts = createModelAccountApi(wire)
    this.team = createTeamApi(wire, newRequestId)
    this.people = createPeopleApi(wire)
    this.shares = createShareApi(wire)
    this.org = createOrgApi(wire)
    this.enterprise = createEnterpriseApi(wire)
    this.guest = createGuestApi(wire)
    this.pairing = createPairingApi(wire)
    this.peer = createPeerApi(wire)
    this.github = createGithubApi(wire)
    this.issues = createIssueApi(wire)
    this.voice = createVoiceApi(wire)
    this.compute = createComputeApi(wire)
    this.vault = createVaultApi(wire)
    this.auth = createAuthApi(wire)
    this.workspace = createWorkspaceApi(wire)
    this.previews = createPreviewApi(wire)
    this.terminals = createTerminalApi(wire)
    this.channels = createChannelApi(wire)
    this.appRelay = createAppRelayApi(wire)
  }

  /** Validate options, authenticate, and resolve only when a session is ready.
   * Product setup retries eligible transient failures according to config.retry.
   * Authentication and version rejection stop immediately.
   * @param options - Profile, caller metadata, credentials, and optional connection tuning.
   * @returns A connected client that owns its transport and recovery lifecycle.
   * @throws StageConfigError for invalid options, NessaProtocolCompatibilityError for
   * incompatible versions, or an RPC/transport error when setup fails. */
  static async connect(options: NessaClientConnectOptions): Promise<NessaClient> {
    const { managed, ...host } = await establishManagedSession(
      options,
      NessaClient.defaultUrl,
    )
    return NessaClient.overSession(managed, host)
  }

  /** @internal A client over a session composition made; {@link connect} is the public way in. */
  static overSession(
    session: ClientSession,
    host: {
      readonly newRequestId: () => string
      readonly upload: AttachmentUploadTransport
      readonly resources: McpResourceTransport
      readonly httpTimer: RequestTimer
      readonly follower: Follower
    },
  ): NessaClient {
    return new NessaClient(
      session,
      "product",
      host.newRequestId,
      host.upload,
      host.resources,
      host.httpTimer,
      host.follower,
    )
  }

  /**
   * Create a thread using the authenticated owner's gateway defaults, or reopen
   * its original identity. The returned conversationId is the thread ID used by
   * sendMessage and subscribe. The gateway answers when its agent is ready.
   * @param options - Optional stable IDs and agent, model, environment and approval choices.
   * @returns The existing conversation creation receipt.
   * @throws NessaConversationMutationError with original IDs and retry() on failure.
   */
  createThread(options?: ConversationCreateOptions): Promise<ConversationCreateResult> {
    return this.threadCommands.createThread(options)
  }

  /**
   * Send text to a thread. Queued input starts a turn when the agent is ready;
   * steering asks the provider to inject it and preserves its actual admission
   * receipt. Passive saves an attributed record-only note without starting,
   * steering, or arranging delivery to the model.
   * @param threadId - The conversationId returned by createThread.
   * @param text - Nonblank text, at most 8 KiB UTF-8, kept exactly.
   * @param options - Queued by default; reuse requestId with identical inputs for a retry.
   * @returns A turn admission receipt, or a passive note receipt with deliveryState.
   * Neither result promises model consumption or completion.
   * @throws TypeError for invalid input; NessaConversationMutationError retains
   * original immutable inputs for explicit retry(). Reconnection does not replay it.
   */
  sendMessage(
    threadId: string,
    text: string,
    options: SendMessageOptions & { mode: "passive" },
  ): Promise<ConversationMessageReceipt>
  sendMessage(
    threadId: string,
    text: string,
    options?: SendMessageOptions & { mode?: "queued" | "steering" },
  ): Promise<ConversationSubmission>
  sendMessage(
    threadId: string,
    text: string,
    options?: SendMessageOptions,
  ): Promise<ThreadMessageReceipt>
  sendMessage(
    threadId: string,
    text: string,
    options?: SendMessageOptions,
  ): Promise<ThreadMessageReceipt> {
    return this.threadCommands.sendMessage(threadId, text, options)
  }

  /**
   * Follow committed semantic events without opening an agent. Consume each batch
   * in order and save its cursor after applying it. A slow consumer ends with a
   * typed lag error instead of silently dropping events. Connection loss ends the
   * stream; subscribe again from your last applied cursor after recovery.
   * @param threadId - The conversationId returned by createThread.
   * @param options - Resume cursor, optional event kinds, and abort signal.
   * @returns A single-consumer async iterable. for-await break or close releases it.
   * @throws TypeError for invalid input, RPC errors when opening fails, or
   * NessaThreadSubscriptionError during iteration when the stream ends.
   */
  subscribe(
    threadId: string,
    options?: ThreadSubscribeOptions,
  ): Promise<ThreadSubscription> {
    return openThreadSubscription(this.subscriptions, threadId, options)
  }

  /**
   * Stop one captured turn while keeping the thread and its agent attachment.
   * Without executionId, one passive snapshot selects the running turn; if none
   * runs, outcome is no_active_turn and queued work is unchanged. A turn that
   * starts after capture is not substituted for the selected turn.
   * @param threadId - The conversationId returned by createThread.
   * @param options - Optional exact execution and action attribution.
   * @returns Existing stop evidence, or the explicit no_active_turn result.
   * @throws TypeError for invalid input; NessaConversationControlError preserves
   * uncertainty. Read current state before deliberately trying another stop.
   */
  stopThread(threadId: string, options?: StopThreadOptions): Promise<StopThreadResult> {
    return this.threadCommands.stopThread(threadId, options)
  }

  /** Current connected WebSocket endpoint. SDK authentication evidence is sent
   * separately by session.authenticate, not added to this URL. Undefined during
   * recovery or after close. A scoped operation can pin this endpoint rather
   * than rediscovering a different gateway; authenticate and compare gateway /
   * organization identity before sending a mutation on the new connection. */
  get sessionUrl(): string | undefined {
    return this.wire.url
  }

  /** Current authenticated handshake snapshot; available only while connected. */
  get productSession(): ProductSessionReady {
    const ready = this.wire.ready
    if (!ready) throw new Error("session is not connected")
    return ready
  }

  /** Subscribe to a typed protocol event. Returns an unsubscribe function. A registration still held survives transient recovery; a second subscription of the same function shares it, and either unsubscribe removes it, so recovery does not bring a removed registration back. Missed events are not replayed, except `permission.reviewWaiting`, `pairing.waiting`, and `browser.agent`, which each carry the whole current set: a new subscription is handed the latest one this connection received. */
  on<K extends keyof NessaClientEvents>(event: K, handler: EventHandler<K>): () => void {
    return this.wire.onEvent(event, handler as (payload: unknown) => void)
  }

  /** Current lifecycle state. Subscriptions survive transient reconnection. */
  get connectionState(): ConnectionState {
    return this.wire.state
  }

  /** Observe subsequent lifecycle transitions. Read connectionState for the initial snapshot. Returns an unsubscribe function. */
  onConnectionStateChange(handler: (state: ConnectionState) => void): () => void {
    return this.wire.onState(handler)
  }

  /** Observe permanent closure, including explicit close or retry exhaustion. Late subscribers receive the final error immediately. Returns an unsubscribe function. */
  onClose(handler: (error: Error) => void): () => void {
    return this.wire.onClose(handler)
  }

  /** Permanently close this client, cancel recovery, reject pending requests, and release subscriptions. Safe to call repeatedly. Create a new client to connect again. */
  close(): void {
    this.wire.close()
  }
}
