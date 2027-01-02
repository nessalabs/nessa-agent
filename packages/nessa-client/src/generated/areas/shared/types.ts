/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
/** Server challenge received before authentication. The SDK checks version overlap, then returns the nonce with credential evidence; callers normally use connect instead of building this payload. */
export interface ConnectionChallenge {
  /** Lowest protocol version accepted by the gateway. */
  minVersion: number
  /** Highest protocol version accepted by the gateway. */
  maxVersion: number
  /** Single-handshake challenge value to return unchanged when authenticating. */
  nonce: string
  /** Challenge deadline as Unix seconds, rounded up from millisecond wall time. The server enforces one monotonic timeout including challenge delivery; expiry closes with retryable handshake_timeout. */
  expiresAtSeconds: number
}
/** Caller identification sent during the product handshake. This metadata does not grant permissions. */
export interface ProductClientMetadata {
  /** Identifier of the connecting client application or instance. */
  id: string
}
/** Kind of user-facing surface. The same closed set as protocol/schemas/v1/common.json SurfaceKind; generation refuses a drift. Metadata only: it does not grant permissions. */
export const ProductSurfaceKind = {
  Panel: "panel",
  Web: "web",
  Desktop: "desktop",
  Cli: "cli",
} as const
export type ProductSurfaceKind =
  (typeof ProductSurfaceKind)[keyof typeof ProductSurfaceKind]
/** Surface the handshake names so the gateway can tell connections that share a credential apart. The credential still decides identity. */
export interface ProductSurface {
  /** Kind of user-facing surface. */
  kind: ProductSurfaceKind
  /** Identifier distinguishing instances of this surface. */
  instance: string
}
/** Wire request for connection.authenticate. connect builds this after validating the server challenge; a successful response is ConnectionReady. */
export interface ConnectionAuthenticateParams {
  /** Lowest protocol version supported by this client. */
  minVersion: number
  /** Highest protocol version supported by this client. */
  maxVersion: number
  /** Nonce from the current ConnectionChallenge; a reconnect obtains a new one. */
  nonce: string
  /** Opaque secret credential evidence. Send only during authentication; do not log it. */
  credential: string
  /** Descriptive client metadata, separate from authenticated identity. */
  client: ProductClientMetadata
  /** Surface kind and instance. Descriptive only; the credential decides the principal. */
  surface: ProductSurface
}
/** Authenticated connection snapshot returned by the product handshake and connection.get(). Links the principal, organization membership, credential, and gateway. It describes current restrictions; the server checks current authorization again for every command. */
export interface ConnectionReady {
  /** Negotiated product protocol version. */
  version: 1
  /** Identifier of the connected gateway. */
  gatewayId: string
  /** The release version this gateway was built as, such as 0.2.1. A client compares it with its own to tell a gateway that needs updating. It is not the protocol version. */
  buildVersion: string
  /** Authenticated human, integration, agent, or paired peer gateway identity. */
  principalId: string
  /** Organization in which this connection operates. */
  organizationId: string
  /** Membership connecting the principal to this organization. */
  membershipId: string
  /** Credential used to authenticate this connection. */
  credentialId: string
  /** Gateway audience to which the credential is bound. */
  audienceId: string
  /** Exclusive Unix seconds, or null for no expiry. */
  expiresAtSeconds: number | null
  /** Every restriction on the connection credential is included. If the complete snapshot cannot fit, the gateway refuses the response. */
  complete: true
  /** Every current credential restriction. The response must fit an ordinary frame. */
  grants: ProductGrant[]
  /** Registered product methods; permission is checked for every command. */
  methods: string[]
}
/** Organization-scoped authorization target used by ProductGrant. The gateway resolves the actual resource for each operation before checking policy. */
export interface ProductResource {
  /** Organization owning the resource; must match the credential organization. */
  organizationId: string
  /** Resource identifier, such as the gateway ID for server operations. */
  id: string
}
/** One action/resource restriction on a credential. Used in credential issuance, credential metadata, and authenticated connection snapshots. A grant is not a standalone permission: current membership and server policy must also allow the operation.

For example, { action: "machines.read", resource: { organizationId: "personal", id: "gateway" } } scopes that read to that gateway; use the actual organization and gateway identifiers from your installation. */
export interface ProductGrant {
  /** Authorization action, for example machines.read. This is a policy action rather than an RPC method name such as gateway.getHealth. */
  action: string
  /** Exact organization-scoped target on which this action is requested. */
  resource: ProductResource
}
/** What an app is told beside not_allowed. It is read from the method, what the call asks for and the rights held, never from what the call named, so it doesn't tell whether that exists. Neither field is there when the app holds every right the call can need. */
export interface NotAllowedDetails {
  /** A right this call can need that the app's credential doesn't hold, as a package asks for it. */
  missing?: string
  /** The method is open to no app, whatever its rights. */
  closed?: true
}
/** Attached to a refusal coded revision_moved. */
export interface RevisionConflictDetails {
  /** The current revision. Read or list again before retrying the change. */
  revision: number
}
/** Connection termination reasons used to determine whether connection recovery is allowed. Revocation, expiry, authorization loss, and incompatible protocols are terminal; transient transport and gateway failures may retry. A gateway that is draining (a deploy, or a hosted deployment handing its leadership to another replica) closes with temporary_unavailable (4010) and a retryAfterMs hint; the client reconnects to the same address, and a standby replica relays it to the leader. A connection bridged to a teammate's personal gateway (/guest/<key>/session) closes with the bridge's own reasons for anything the personal gateway or the relay decided: guest_away (the relay says the gateway is not connected to it), guest_retry (ask for a fresh statement and open again), guest_ended (the personal gateway refused or ended the guest, or another window of the person took the bridge); the bridged client does not reconnect by itself. */
export const ConnectionCloseReason = {
  AuthenticationFailed: "authentication_failed",
  CredentialRevoked: "credential_revoked",
  CredentialExpired: "credential_expired",
  AuthorizationLost: "authorization_lost",
  ProtocolIncompatible: "protocol_incompatible",
  HandshakeTimeout: "handshake_timeout",
  TemporaryUnavailable: "temporary_unavailable",
  GatewayRestarting: "gateway_restarting",
  GatewayOverloaded: "gateway_overloaded",
  ServerShutdown: "server_shutdown",
  TransportInterrupted: "transport_interrupted",
  GuestAway: "guest_away",
  GuestRetry: "guest_retry",
  GuestEnded: "guest_ended",
} as const
export type ConnectionCloseReason =
  (typeof ConnectionCloseReason)[keyof typeof ConnectionCloseReason]
export const sessionClosePolicy = {
  authentication_failed: { webSocketCode: 4001, retryable: false },
  credential_revoked: { webSocketCode: 4002, retryable: false },
  credential_expired: { webSocketCode: 4003, retryable: false },
  authorization_lost: { webSocketCode: 4004, retryable: false },
  protocol_incompatible: { webSocketCode: 4005, retryable: false },
  handshake_timeout: { webSocketCode: 4006, retryable: true },
  temporary_unavailable: { webSocketCode: 4010, retryable: true },
  gateway_restarting: { webSocketCode: 1012, retryable: true },
  gateway_overloaded: { webSocketCode: 1013, retryable: true },
  server_shutdown: { webSocketCode: 1000, retryable: false },
  transport_interrupted: { webSocketCode: 1006, retryable: true },
  guest_away: { webSocketCode: 4011, retryable: true },
  guest_retry: { webSocketCode: 4012, retryable: true },
  guest_ended: { webSocketCode: 4013, retryable: false },
} as const
/** Structured WebSocket close reason. The SDK derives retry policy from the numeric close code and accepts matching, bounded server delay hints. */
export interface ConnectionEnded {
  /** Product reason corresponding to the WebSocket close code. */
  code: ConnectionCloseReason
  /** Whether the reason permits connection recovery; cannot override numeric-code policy. */
  retryable: boolean
  /** Optional server delay hint in milliseconds, bounded to 60,000. */
  retryAfterMs?: number
}
/** How an agent's process ended before it answered initialize, as the operating system reported it: an exit code, a signal's number, or neither when it is not known. Also the details of a refusal coded agent_exited. */
export interface SessionAgentExit {
  /** The process's exit code, when it exited on its own. */
  code?: number
  /** The number of the signal that ended it (Unix), when a signal did. */
  signal?: number
}
/** Whether this launch allows the harness's own hooks. Off asks the harness to leave them off. On means hooks can approve, deny, or change a tool call and its result without Nessa asking, and can run commands when the agent starts. On does not prove a hook ran, and it does not change nativeHookSuppression. */
export const NativeHooksChoice = { Off: "off", On: "on" } as const
export type NativeHooksChoice = (typeof NativeHooksChoice)[keyof typeof NativeHooksChoice]
/** One artifact in a session: 128 random bits as 32 lowercase hexadecimal digits, minted by the first record of a published name and kept by every later version of it. Never reused: a name published again after its artifact was removed is another artifact. */
export type ArtifactId = string
/** One version of an artifact: 1 for the record that minted its id, then one more for each later record, at most 200 (version_limit_reached refuses another). */
export type ArtifactVersion = number
/** lease: published by the session's agent, or a command, under a lease. person: written by a person from a surface of theirs (artifacts.addVersion). plugin: written by an installed app for the person who set it up (artifacts.create or artifacts.addVersion on the app's own connection); the actor is that person and the app is named beside them. */
export const ArtifactSourceKind = {
  Lease: "lease",
  Person: "person",
  Plugin: "plugin",
} as const
export type ArtifactSourceKind =
  (typeof ArtifactSourceKind)[keyof typeof ArtifactSourceKind]
/** Where a version came from. */
export interface ArtifactSource {
  /** Which kind of source. */
  kind: ArtifactSourceKind
  /** The lease it was published under, present exactly when kind is lease. Which identities are valid is the SDK domain's rule (LeaseId); only its byte bound is repeated here. */
  lease?: string
  /** The installed app that saved it, by app id, present exactly when kind is plugin. */
  plugin?: string
}
/** person: someone acting from a surface of theirs. agent: the session's agent, acting under a turn's lease for the person that turn ran for. */
export const ArtifactActorKind = { Person: "person", Agent: "agent" } as const
export type ArtifactActorKind = (typeof ArtifactActorKind)[keyof typeof ArtifactActorKind]
/** Who wrote a version, a comment or a reply. */
export interface ArtifactActor {
  /** A person, or the agent for one. */
  kind: ArtifactActorKind
  /** The person, by principal id: who acted, or whom the agent acted for. */
  person: string
  /** The verified surface they acted from. */
  surface: string
  /** That person's display name, read from the reader's organization registry as this was read. Absent when the registry holds no name for them. */
  personName?: string
  /** The turn the agent acted in, when kind is agent and a turn was running. */
  turnId?: string
  /** The installed plugin that wrote it for that person, by plugin id. Only on a comment or a reply; a version names its plugin in source. */
  plugin?: string
}
/** What kind of file an artifact is, as the Library groups them, derived by the gateway from its media type (publish_file.rs artifact_kind) and never stored. document is Markdown, page is HTML and dashboard is a Nessa dashboard (application/vnd.nessa.dashboard+json, a .dashboard.json file), as the chat's artifact chip means them; a type the table does not name is other. */
export const ArtifactKind = {
  Document: "document",
  Page: "page",
  Dashboard: "dashboard",
  Investigation: "investigation",
  Text: "text",
  Word: "word",
  Spreadsheet: "spreadsheet",
  Slides: "slides",
  Pdf: "pdf",
  Image: "image",
  Video: "video",
  Audio: "audio",
  Code: "code",
  Data: "data",
  Archive: "archive",
  Other: "other",
} as const
export type ArtifactKind = (typeof ArtifactKind)[keyof typeof ArtifactKind]
/** Where a comment points: a text-quote selector against the commented version's stored bytes, found again in newer versions, else shown as outdated. */
export interface ArtifactAnchor {
  /** The exact text commented on. */
  quote: string
  /** Up to 32 characters right before it. */
  prefix: string
  /** Up to 32 characters right after it. */
  suffix: string
  /** Optional standard base64-encoded Yjs RelativePosition for the start of the anchored range (up to 256 decoded bytes; must be paired with endRelpos). */
  startRelpos?: string
  /** Optional standard base64-encoded Yjs RelativePosition for the end of the anchored range (up to 256 decoded bytes; must be paired with startRelpos). */
  endRelpos?: string
}
/** One comment thread or reply: 128 random bits as 32 lowercase hexadecimal digits. */
export type ArtifactCommentId = string
/** One reply in a comment thread. */
export interface ArtifactCommentReply {
  /** The reply. */
  replyId: ArtifactCommentId
  /** Who wrote it. */
  author: ArtifactActor
  /** What it says. */
  text: string
  /** When it was written, in milliseconds since the Unix epoch. */
  createdAtMs: number
}
/** One comment thread on an artifact. */
export interface ArtifactComment {
  /** The thread. */
  commentId: ArtifactCommentId
  /** The artifact it is on. */
  artifactId: ArtifactId
  /** The version it was written on. */
  version: ArtifactVersion
  /** What it points at; absent for a comment on the whole artifact (always, on an HTML page). */
  anchor?: ArtifactAnchor
  /** True for a thread anchored on an older version when the newest version no longer holds its quote, or cannot take an anchor (not Markdown, or over 4 MiB). Never true for a thread on the newest version or one with no anchor. */
  outdated: boolean
  /** Who wrote it. */
  author: ArtifactActor
  /** What it says. */
  text: string
  /** When it was written, in milliseconds since the Unix epoch. */
  createdAtMs: number
  /** Its newest replies that fit the page, oldest first. A write's answer carries only the reply it wrote. */
  replies: ArtifactCommentReply[]
  /** How many replies the thread has. */
  replyCount: number
  /** Present when the thread has replies older than those carried: pass it to artifacts.listReplies as before. */
  earlier?: ArtifactCommentCursor
  /** Whether it was resolved. */
  resolved: boolean
}
/** A position in creation order. Threads and replies are only added until their artifact goes, so a cursor stays valid; a reader whose pages carry different change numbers starts again from the first page. */
export type ArtifactCommentCursor = string
/** One page of the artifact's comment threads, oldest first. */
export interface ArtifactsListCommentsResult {
  /** The artifact. */
  artifactId: ArtifactId
  /** This page's threads, oldest first, at most 32. */
  items: ArtifactComment[]
  /** Present when later threads remain: pass it as cursor for the next page. */
  next?: ArtifactCommentCursor
  /** The artifact's change number when this was read: the gateway counts every version, comment, name, place and link change, and the removal, of one artifact. A client applies an answer or event only when its change number is higher than the one it shows; a removal is final. Later pages of one listing carry the same number and extend the view; pages whose numbers differ mean the threads changed between them, and the reader starts again from the first page. */
  revision: number
}
/** One question waiting on a person, as a view lists it: its key and the start of the agent's message. A view never leaves one out for its size. Read all it asks with questions.read, and offer no answer until that has loaded. */
export interface SessionQuestionEntry {
  /** The question's own key: new for every question asked, so a question whose identities are reused is a new entry. */
  questionSetId: string
  /** The start of the agent's message, to say what the question is while the rest is read. */
  message: string
}
/** One version of an artifact its session records: a file read, verified by its digest, held, and recorded with its source as its cause. The record outlives the hold. The bytes are never in the view. */
export interface SessionArtifact {
  /** The artifact it is a version of. */
  artifactId: ArtifactId
  /** Which version of it. */
  version: ArtifactVersion
  /** Where it came from. */
  source: ArtifactSource
  /** Who asked for it. */
  actor: ArtifactActor
  /** When it was recorded, in milliseconds since the Unix epoch. */
  recordedAtMs: number
  /** The turn that was running when it was recorded; absent when none was. */
  turnId?: string
  /** The file name it was published under, for people only: it names no place on any machine. Which names are valid is the SDK's rule (ArtifactName: no `/` and no control character); only its byte bound is repeated here. */
  name: string
  /** The title its text's first line with words gives it, as plain text. Absent when its title is its name: its text has no such line, or someone gave it the name. */
  title?: string
  /** SHA-256 of its bytes: `sha256:` and 64 lowercase hexadecimal digits. */
  digest: string
  /** The media type it was declared as, lowercase without parameters. Which types are valid is the SDK domain's rule (MediaType); only its byte bound is repeated here. */
  mediaType: string
  /** Its length in bytes, at most 64 MiB. */
  size: number
  /** The comment thread the agent made this version for, when its edit named one (edit_artifact's commentId); the thread's Edited rows are read from it. Absent for every other version. */
  commentId?: ArtifactCommentId
}
/** A decision an agent asked its session's owner to make: one short question, two to four choices that each say what happens if picked, and the one the agent recommends with why. A client shows it as a card whose choice sends the label as the person's own message, and may post a notice for it. */
export interface OwnerAsk {
  /** New for every ask: a notice or tab is for one ask, and a second ask in the same session is a new one. */
  askId: string
  /** The question, one line of at most 20 words. */
  question: string
  /** The choices, in the order the agent gave them; labels differ. */
  choices: OwnerAskChoice[]
  /** Index into choices of the one the agent recommends. */
  recommended: number
  /** Why the agent recommends it, in one line. */
  reason: string
  /** When it was asked, in Unix milliseconds. */
  askedAtMs: number
  /** When it was shown to the person, in Unix milliseconds; auto-pick's wait counts from here. Absent while it is not shown yet. */
  shownAtMs?: number
  /** When a Decisions voice session lease last ended or expired while this ask was open, in Unix milliseconds. Auto-pick due time counts from max(shownAtMs, callPauseEndedAtMs). */
  callPauseEndedAtMs?: number
  /** Present when the ask is an agent's request to raise the chat's access (request_access). The question and the choices are Nessa's own: Approve, which a client carries out as the person's own sessions.setApprovalMode to mode before sending the label, and Not now, the recommended one. A client draws it as the red access card, and nothing may pick for the person. */
  access?: OwnerAskAccess
  /** One line under the question with what the card is about. */
  summary?: string
  /** Whether the recommended choice may be picked for the person when nobody answers in time. Only allowed when that choice's undo is easy and it picks nothing; absent is never. */
  autoPick?: "allowed" | "never"
  /** What the person needs to know to decide, in Markdown (mermaid fences allowed): what the agent found and the evidence. A client shows it as the Context section of the decision page. */
  background?: string
  /** What the agent did to get to the question, one line each, in order. */
  steps?: string[]
  /** What the agent took for granted in asking, each with where it comes from. A client lists them so the person can say one is not true and send the ask back (Rethink). */
  assumptions?: OwnerAskAssumption[]
  /** In a group's session, the person the ask is for: who started the turn that asked it. Only that person is shown it. Absent in a person's own session. */
  askedOf?: string
  /** Present as rule when this ask is a project rule question rather than a blocking agent decision. */
  kind?: "rule"
  /** When an ask still in decision-helper screening will be surfaced automatically by the gateway clock, in Unix milliseconds. */
  screeningDeadlineMs?: number
  /** Stakes level assigned by the decision helper when surfacing the ask. */
  stakes?: "low" | "medium" | "high"
  /** One-line explanation from the decision helper of why this ask needs the person. */
  whyYou?: string
}
/** Confirmed project rule cited by an ask assumption. */
export interface OwnerAskRuleRef {
  /** Identifier of the cited project rule. */
  id: string
  /** Exact revision of the cited project rule when the ask was created. */
  revision: number
}
/** One thing an agent assumed when it asked. */
export interface OwnerAskAssumption {
  /** The assumption, in one line. */
  text: string
  /** guess when the agent supposed it; fact when it found it (a file, a setting, a log); rule when it rested on a confirmed project rule. */
  basis: "guess" | "fact" | "rule"
  /** Cited project rule and revision when basis is rule; omitted for guess or fact. */
  rule?: OwnerAskRuleRef
}
/** The access an agent asked to raise a chat to, and what approving allows. */
export interface OwnerAskAccess {
  /** The approval mode approving sets. */
  mode: "auto" | "full"
  /** What approving allows, one plain line each, in Nessa's words; shown once the person approves. */
  grants: string[]
}
/** One choice an ask offers. */
export interface OwnerAskChoice {
  /** What the choice is called; picking it sends this as the person's message. */
  label: string
  /** What happens if the person picks it, in one line. */
  consequence: string
  /** How hard the choice is to take back. */
  undo?: "easy" | "costly" | "no"
  /** How much work the choice is. */
  effort?: "small" | "medium" | "large"
  /** Up to two lines for it. */
  pros?: string[]
  /** Up to two lines against it. */
  cons?: string[]
  /** The option written out, in Markdown (mermaid fences allowed): what it changes, how, and why or why not. A client shows it as the option's section of the decision page. */
  detail?: string
  /** What the person picks to complete the choice. folder: a client opens its folder window and sends the label, then ". " and the folder's path with the computer it is on. Nothing may send such a choice for the person. A client without a folder window lets the person write the path, with or without the label. */
  picks?: "folder"
}
/** Step counts of an agent's own plan. Only counts are carried, never the steps' text. */
export interface SessionPlanProgress {
  /** Steps the agent has finished. */
  completed: number
  /** Steps the agent is working on now. */
  inProgress: number
  /** Every step in the plan; at least `completed` plus `inProgress`. */
  total: number
}
/** One session as a list row: what it is called, the last thing said in it, and when. Read from stored summaries and live state; listing never opens or resumes a provider. */
export interface SessionSummary {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Name the gateway derived from the session's first message, or the one a person renamed it to, the same one its view carries; null when none is on record. */
  title: string | null
  /** The last thing said in the session, as one line of plain text, or null when there is none on record. */
  preview: string | null
  /** When the session was created, in Unix milliseconds, as its creator requested it. */
  createdAtMs: number
  /** When something was last said in the session, in Unix milliseconds; the creation time until then. */
  updatedAtMs: number
  /** The session is open on this gateway and an invocation is in progress. */
  running: boolean
  /** When the running turn started, in Unix milliseconds on the gateway's clock. Present exactly while `running` is true; read from the same scheduling edge. Move it onto the reader's clock with the list's `serverNowMs`. */
  runningSinceMs?: number
  /** How far the agent is through the plan it published for its newest turn. Absent until it publishes one for that turn, and while the session is not open on this gateway. */
  plan?: SessionPlanProgress
  /** Somebody archived the session and nothing has been said in it since. */
  archived: boolean
  /** The project the session was created in, one projects.list returns. Absent for a session in no project. */
  projectId?: string
  /** The question an agent in the session asked its owner with ask_owner, waiting for an answer. A person's next message in the session is the answer and removes it; a later ask replaces it. Absent when nothing is asked. */
  ask?: OwnerAsk
  /** The questions the session's live agent waits on its owner to answer, oldest first: the same entries its view lists. Read what each asks with questions.read. Absent or empty while the session is not open on this gateway, and for a reader who is not its owner. */
  questions?: SessionQuestionEntry[]
}
/** Acknowledgement for a control action. */
export interface SessionMutationResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Whether the requested change was applied or already acknowledged. */
  applied: boolean
}
/** The server's own JSON-RPC error, attached to a refusal coded mcp_remote_error, or mcp_server_remote_error from mcpServers.check. */
export interface McpRemoteErrorDetails {
  /** The JSON-RPC error code. */
  code: number
  /** The server's message, at most 512 characters, control characters as spaces. */
  message: string
}
/** What an app's reference may name. session: a session, by sessionId. */
export const ReferenceKind = { Session: "session" } as const
export type ReferenceKind = (typeof ReferenceKind)[keyof typeof ReferenceKind]
/** view_changed means a button of a view was pressed on a version that is no longer the one shown: the agent changed or ended the view, or another press already answered it; nothing was sent, and the session's current view says what can be pressed now. Typed rejection code carried by a session command the gateway dispatched and refused. Branch on these instead of message text. agent_exited means the agent's process ended before it answered initialize, so nothing was sent to it (details: SessionAgentExit, its exit code or signal); what it printed is in the gateway log only, and the same command starts it again. agent_sign_in_required means the agent could not start because it is not signed in where the session runs (the provider answered that it needs authentication): nothing was sent to it, and signing it in there is what changes the answer; a switchAgent refused so leaves the session on its agent. These are not every code a session request can receive: access and routing failures are answered by the connection before a session command is dispatched, and carry their own codes. context_not_restored means the agent refused to reopen this session's saved agent session after a restart, so nothing was sent; every later message is refused the same way until sessions.startFresh carries the session on in a new agent session that is given the earlier turns. agent_unavailable means this gateway does not offer the session's agent right now: its catalog does not list it, it is a catalog agent not enabled here or whose launch changed since it was enabled, or its program is not installed; nothing was sent to it, and the same command fails the same way until the agent is listed, enabled and installed here; an agent already running for a launch that is no longer offered is ended at the next parking sweep (every few seconds) once it is idle with no app review waiting and no background command running (its lease ends revoked), and the next message opens the launch enabled then. A team session runs only agents a team sandbox can run, and asks for another with environment_unavailable, whose LeaseRefusal is agent_unavailable. agent_startup_deadline means the agent was still starting when its budget expired, so nothing reached the provider and the same command is safe to repeat; it normally succeeds once the runtime is warm, but a launch whose process could not be confirmed stopped keeps that session blocked. steering_unconfirmed answers sessions.steer when the agent did not confirm the message inside the running turn (it started a turn of its own for it, took it after the turn ended, or did not answer in time, or the turn was stopped while it waited): the agent may hold it, so it is never sent again, and the agent is restarted before the next message; the person is told it may not have reached the agent. invalid_request and agent_not_configured reject the command until their cause is addressed. agent_not_configured, agent_unsupported and not_supported are three different situations and only one of them is fixed by configuring an agent: the gateway runs no sessions at all, it names no runtime under the agent this session asked for, or no build here can open that session's agent. sandbox_unavailable means no lease could be granted to run the agent because the sandbox it asks for is not one both its agent binding and the place it would run can enforce; nothing ran, the refusal is in the session's records, and repeating the command fails the same way until that configuration changes. environment_not_configured is a create naming any environment other than here, or a command on a session an older build placed on another computer: every gateway runs only its own agents (ADR 1417), so nothing ran, and the session's history stays readable. environment_unavailable is a workspace that could not be opened: no lease was granted, the refusal is in the session's records, and the same command may succeed once it is available. A lease refusal an older build recorded for a session placed on another computer is read in its lease history (ConversationLeaseRefusal), not answered as a code here. The image codes answer `attachments.beginUpload`, a message naming uploads, and `artifacts.read`: image_input_unsupported is a model that takes no images, so no ticket and no message with one will ever be taken; attachment_not_found is an image or artifact this session does not hold — never uploaded or published into it, expired, or released when it closed — which also ends an artifacts.read; attachment_unavailable is one it holds but could not read; attachment_limit_reached is no room for another upload right now; unavailable is the gateway unable to keep the bytes. attachments.writeUpload answers four codes of its own, and each refusal of a piece ends that upload: upload_ticket_invalid is a ticket that cannot be used (never issued, expired, or already spent); upload_failed is an upload that stopped short of being kept (a piece out of order, bytes that did not match the declared size or digest, pieces that stopped past the upload deadline, or a session that let go of its files meanwhile), and beginning again is the whole remedy; unsupported_image is bytes that are not an image the gateway can read; image_too_large is an image past what the model takes even once reduced. attachment_cleanup_unavailable is a close that did happen, whose release of this session's uploads did not, and is the one image code that is not a refusal of the command. session_deleted refuses every command its owner sends on a session somebody deleted, except deleting it again; anyone else is told session_not_found. Its identity is never reused, so a surface still holding it should let it go. session_erase_incomplete is a delete that did happen — the session is gone and every command on it is refused — whose erasure of stored data did not finish; repeating the delete, and each gateway start, tries again, but an agent that keeps refusing to delete its own connection, or a damaged history, needs the operator. The mcp_ codes refuse an MCP App's request (mcpApps.callTool, mcpApps.getResource, mcpApps.sendMessage, mcpApps.setModelContext): mcp_app_unknown, the app is not an MCP tool call with a UI in this session, or the resource is not an app's; mcp_server_mismatch, it names another server than the app's; mcp_tool_not_for_app, the tool is not listed with visibility including app; mcp_server_unavailable, the session has no open connection of that server, or it ended; mcp_approval_denied and mcp_approval_expired, the person refused, or did not answer within x-mcpAppCallTiming.reviewDeadlineMs; mcp_cancelled, the review was withdrawn because the request was cancelled, the app was torn down, or the session ended, or, with no review withdrawn, the app's mount was released or the opening it was drawn in ended (closed, deleted, stopped, another begun, or the gateway stopping) before the request took effect, which for mcpApps.sendMessage sends nothing and opens nothing; mcp_request_too_large and mcp_result_too_large, past a request's bound (the arguments' 32 KiB, a message's input bound or its review's room, a context's 8 KiB) and a result's 56 KiB; turn_running also refuses an app's message while a turn runs or input waits; mcp_timed_out, the server did not answer in time; mcp_remote_error, the server answered with a JSON-RPC error (McpRemoteErrorDetails), or with something that is no MCP answer (no details). mcp_unauthorized, the remote endpoint refused the caller and the tool was not run; the answer carries no token. mcp_unreachable, the remote endpoint could not be reached and nothing was retained. mcp_insufficient_scope, the caller's scope was not enough and the call was not retried. These three are not mcp_server_unavailable: the session was not reported as ended. capabilities_refused: grants.set asked Cedar's grant.comment or grant.drive before writing those capabilities and was denied. details.policies names the Cedar policy ids; it is empty when no permit matched. Nothing was written. The share does not match a gateway principal on its own. device_not_paired: grants.set named a credential that is not an active paired device or peer gateway of the session's owner holding sessions.get. revision_moved: grants.set or grants.revoke named an ifRevision the device's grant no longer holds: it was changed or revoked since that revision was read; nothing was changed, and grants.list says what it holds now. share_comment_only: a person holding only a comment share attempted a Drive command such as sending a turn; nothing was saved or sent, and they can comment on the chat or ask the owner for use access. request_reused: sessions.addNote reused a requestId that already left another note (another text, delivery, surface or authority; the same grant at a later policy revision is the same authority); nothing was saved, and the first note stands. note_limit_reached: sessions.addNote found the session holding its most notes, or its author past its rate; nothing was saved. drive_policy_unenforceable: a Drive grant's sessions.send or sessions.steer where its tools cannot all be checked against the grant's tool policy (an OpenCode session, an approval mode other than ask, or the policy unreadable); nothing was saved or sent, and the same command fails the same way until the owner changes that. revoked: a Drive grant's sessions.send, or a steer that is queued rather than injected, whose grant was revoked or changed after the admitted revision was read and before the turn was saved; nothing was saved, the command receipt is settled as no_effect, and retrying that same request is answered revoked again. A new request is admitted only under the grant as it stands now. revoked_after_save: a native steer that was saved and then refused because the grant moved before injection; the saved attempt is settled as refused and nothing reached the agent. The command receipt is settled as refused_after_save, and retrying that same request is answered revoked_after_save again and is not admitted again. Retrying it as a different initiation is a submission conflict. unavailable_after_save: a native steer that was saved and then could not be checked because the grant record could not be read before injection; nothing reached the agent. The command receipt is settled as unavailable_after_save, and retrying that same request is answered unavailable_after_save again and is not admitted again. A new request is admitted only under the grant as it stands now. project_not_found: sessions.create named a projectId the caller has no project under; nothing was created. not_a_repository, branch_not_found and folder_on_other_branch: sessions.create named a base, and the project's folder is in no git repository, the repository has no such local branch or that branch lacks the project's folder, or the folder is on another branch; nothing was created. definition_not_found: sessions.create named a saved agent or skill the caller does not have, or put away, or a version it does not have; nothing was created. definition_not_usable: the coding agent can not be told a saved agent, or it and its list of skills are too long; nothing was created or changed. own_copy_not_made: the chat's own copy could not be made, or an earlier one could not be cleared, for example because the disk is full; no chat was created, and the same request may succeed once the cause is gone. plugin_limit_reached: an installed app's sessions.create or a send or steer that would start work, refused because the app already keeps 10000 sessions or has 32 at work (Cedar app_use.limits); nothing was created or sent. A replay of a request that already took effect is answered from its receipt, never this. An app whose credential was revoked is answered revoked. deferred_source_unavailable: sessions.get of a restored session whose recorded version is no longer at its source. Nothing was fetched and no agent was started; other sessions are unchanged. deferred_source_changed: that recorded version no longer matches the source. Nothing was fetched and no agent was started; other sessions are unchanged. profile_required: a team-owned session has no profile; bind one with sessions.setProfile. profile_not_usable: the profile is owned by a group other than the session's owner, and not by the organization; also sessions.setModel and sessions.setAgent in a team session, whose agent and model come from its profile. owner_required: on a hosted organization gateway a session cannot be owned by a person; sessions.create or owners.set must name a team or the organization. sandbox_reset_denied: the caller may not reset this session's sandbox (Cedar sandbox.reset); nothing changed. A failed wake is answered environment_unavailable, as today. model_account_missing: neither the owning group nor the organization has a key for the profile's provider. not_supported: this gateway knows the request but does not serve it yet (an artifact method, or a message naming an artifact, before the build that serves it); nothing changed, and the same request fails the same way until the gateway is updated. The artifact codes: artifact_not_found, no version of that artifact is recorded (never published, or removed); revision_moved, the write's base is not the newest version; replace_required, a whole write over a markdown or HTML artifact that did not say replace; edit_not_found and edit_ambiguous, an edit whose old text occurs nowhere or more than once in the text as it stands; not_a_document, an edit of an artifact whose newest version is no longer markdown or HTML; version_limit_reached, the artifact holds its 200 versions; artifact_limit_reached, a comment or reply past its artifact's or thread's room, or bytes past the session's held room; output_limit_reached, the session records its 1,024 artifact versions; comment_target_gone, a comment write on an artifact or thread that was removed; rate_limited, an author past 20 comment writes in 60 seconds. Nothing changed for any of them. selection_changed means the agent or model changed before admission of a send, steer or model choice. model_not_offered_by_provider means the session's model is in the catalog but the account that pays for it does not offer it: for a person's session, by the agent's own whole model list and under no provider ID the catalog names for it; for a team's session, by the whole list its key's provider answered. Nothing was sent, a record of the refusal was kept, and choosing a model the picker offers, or in a team's session another profile, is what changes the answer. */
export const SessionErrorCode = {
  AgentNotConfigured: "agent_not_configured",
  AgentUnsupported: "agent_unsupported",
  SandboxUnavailable: "sandbox_unavailable",
  EnvironmentNotConfigured: "environment_not_configured",
  DefinitionNotFound: "definition_not_found",
  DefinitionNotUsable: "definition_not_usable",
  EnvironmentUnavailable: "environment_unavailable",
  ModelUnavailable: "model_unavailable",
  ModelNotOfferedByProvider: "model_not_offered_by_provider",
  ApprovalModeUnavailable: "approval_mode_unavailable",
  ApprovalModeNotApplied: "approval_mode_not_applied",
  ApprovalModeUncertain: "approval_mode_uncertain",
  ModelChangeNotApplied: "model_change_not_applied",
  ModelChangeUncertain: "model_change_uncertain",
  AgentSignInRequired: "agent_sign_in_required",
  AgentUnavailable: "agent_unavailable",
  RequestReused: "request_reused",
  TurnRunning: "turn_running",
  NotSupported: "not_supported",
  InvalidRequest: "invalid_request",
  SessionNotFound: "session_not_found",
  SessionLimitReached: "session_limit_reached",
  SessionClosed: "session_closed",
  SessionSetupChanged: "session_setup_changed",
  SessionUnreadable: "session_unreadable",
  DeferredSourceUnavailable: "deferred_source_unavailable",
  DeferredSourceChanged: "deferred_source_changed",
  Unavailable: "unavailable",
  Busy: "busy",
  AuditUnavailable: "audit_unavailable",
  SubmissionUnresolved: "submission_unresolved",
  StalePermission: "stale_permission",
  AgentStartupDeadline: "agent_startup_deadline",
  AgentOperationFailed: "agent_operation_failed",
  SteeringUnconfirmed: "steering_unconfirmed",
  ImageInputUnsupported: "image_input_unsupported",
  AttachmentNotFound: "attachment_not_found",
  AttachmentUnavailable: "attachment_unavailable",
  AttachmentLimitReached: "attachment_limit_reached",
  AttachmentCleanupUnavailable: "attachment_cleanup_unavailable",
  UploadTicketInvalid: "upload_ticket_invalid",
  UploadFailed: "upload_failed",
  UnsupportedImage: "unsupported_image",
  ImageTooLarge: "image_too_large",
  SessionDeleted: "session_deleted",
  SessionEraseIncomplete: "session_erase_incomplete",
  McpAppUnknown: "mcp_app_unknown",
  McpServerMismatch: "mcp_server_mismatch",
  McpToolNotForApp: "mcp_tool_not_for_app",
  McpServerUnavailable: "mcp_server_unavailable",
  McpApprovalDenied: "mcp_approval_denied",
  McpApprovalExpired: "mcp_approval_expired",
  McpCancelled: "mcp_cancelled",
  McpRequestTooLarge: "mcp_request_too_large",
  McpResultTooLarge: "mcp_result_too_large",
  McpTimedOut: "mcp_timed_out",
  McpRemoteError: "mcp_remote_error",
  McpUnauthorized: "mcp_unauthorized",
  McpUnreachable: "mcp_unreachable",
  McpInsufficientScope: "mcp_insufficient_scope",
  CapabilitiesRefused: "capabilities_refused",
  DeviceNotPaired: "device_not_paired",
  RevisionMoved: "revision_moved",
  ShareCommentOnly: "share_comment_only",
  NoteLimitReached: "note_limit_reached",
  DrivePolicyUnenforceable: "drive_policy_unenforceable",
  Revoked: "revoked",
  RevokedAfterSave: "revoked_after_save",
  UnavailableAfterSave: "unavailable_after_save",
  ProjectNotFound: "project_not_found",
  PluginLimitReached: "plugin_limit_reached",
  ProfileRequired: "profile_required",
  ProfileNotUsable: "profile_not_usable",
  OwnerRequired: "owner_required",
  SandboxResetDenied: "sandbox_reset_denied",
  ModelAccountMissing: "model_account_missing",
  ArtifactNotFound: "artifact_not_found",
  ReplaceRequired: "replace_required",
  EditNotFound: "edit_not_found",
  EditAmbiguous: "edit_ambiguous",
  NotADocument: "not_a_document",
  VersionLimitReached: "version_limit_reached",
  ArtifactLimitReached: "artifact_limit_reached",
  OutputLimitReached: "output_limit_reached",
  CommentTargetGone: "comment_target_gone",
  RateLimited: "rate_limited",
  ContextNotRestored: "context_not_restored",
  AgentExited: "agent_exited",
  SelectionChanged: "selection_changed",
  ExplainWindowExpired: "explain_window_expired",
  AskNotSettled: "ask_not_settled",
  RuleNotFound: "rule_not_found",
  RuleBasisMoved: "rule_basis_moved",
  RuleLimitReached: "rule_limit_reached",
  RuleQuestionNotAllowed: "rule_question_not_allowed",
  AskNotReturned: "ask_not_returned",
  NotARepository: "not_a_repository",
  BranchNotFound: "branch_not_found",
  FolderOnOtherBranch: "folder_on_other_branch",
  ViewChanged: "view_changed",
  OwnCopyNotMade: "own_copy_not_made",
} as const
export type SessionErrorCode = (typeof SessionErrorCode)[keyof typeof SessionErrorCode]
/** Nessa name of a binding-owned native approval preset. */
export const ApprovalMode = { Ask: "ask", Auto: "auto", Full: "full" } as const
export type ApprovalMode = (typeof ApprovalMode)[keyof typeof ApprovalMode]
/** One preset the binding can honor for this model. */
export interface ApprovalModeChoice {
  /** Nessa identifier for this binding-owned native preset. */
  id: ApprovalMode
  /** Short user-facing mode name. */
  name: string
  /** Precise provider-specific behavior without a universal approval promise. */
  description: string
}
/** The caller's name for one follow, unused on this connection while that follow is open. */
export type FollowId = string
/** Where a follower is in what it follows. Opaque: give back the last one taken. One that no longer counts starts afresh. */
export type FollowPlace = string
/** What a follow is refused with or ends with, beside the shared refusals. follow_limit_reached: this connection follows as much as it may. artifact_not_found: it is gone, or not the caller's to read. not_allowed: these issues are not, or no longer, the caller's to read. workflow_not_found and workflow_run_not_found: it is gone, or not the caller's. turn_not_found: the session has no such turn. events_unsupported: this gateway keeps no events of the session. event_history_pruned: the first events are gone, so from: first can't be told. event_history_gap: a part of the history can't be read. event_too_large: the next event is larger than one read. */
export const FollowErrorCode = {
  FollowLimitReached: "follow_limit_reached",
  ArtifactNotFound: "artifact_not_found",
  IssueNotPermitted: "issue_not_permitted",
  WorkflowNotFound: "workflow_not_found",
  WorkflowRunNotFound: "workflow_run_not_found",
  TurnNotFound: "turn_not_found",
  EventsUnsupported: "events_unsupported",
  EventHistoryPruned: "event_history_pruned",
  EventHistoryGap: "event_history_gap",
  EventTooLarge: "event_too_large",
} as const
export type FollowErrorCode = (typeof FollowErrorCode)[keyof typeof FollowErrorCode]
/** Exact receiver authority and physical stream identity. */
export interface RecordScope {
  /** Validated sync-engine Id, at most 128 UTF-8 bytes. */
  receiver: string
  /** Validated sync-engine Id, at most 128 UTF-8 bytes. */
  origin: string
  /** Validated sync-engine Id, at most 128 UTF-8 bytes. */
  stream: string
  /** Validated sync-engine Id, at most 128 UTF-8 bytes. */
  incarnation: string
  /** Validated sync-engine Id, at most 128 UTF-8 bytes. */
  schema: string
  /** Validated sync-engine Id, at most 128 UTF-8 bytes. */
  accessEpoch: string
}
/** Where in the committed history a view was read. Compare positions only within one incarnation. */
export interface SessionViewCursor {
  /** The stored history's incarnation. A different one means the history was replaced, and the frame is a replacement for everything held. */
  incarnation: string
  /** Decimal committed position the view was folded through, within this incarnation. */
  position: string
}
/** Why the gateway refused a project method. invalid_request: a name, notes, path or model that is not one a project holds (a relative path, or resources past x-channelRules.maxResourceBytes, among them), or an agent this gateway has no runtime for. not_allowed: the access policy does not let the caller make or list projects; a paired device never may. not_supported: this gateway runs no sessions. project_folder_not_found: the chosen folder does not exist. project_folder_not_a_directory: the chosen folder is a file. project_folder_refused: the chosen folder is one agents must not work in: the root of a drive, a system folder or one that holds a system folder, the home folder or one that holds it, or the gateway's own data folder, one that holds it, or anything inside it other than a folder under its projects folder. project_resource_not_found: a file or folder to attach does not exist. project_limit_reached: the caller keeps the most projects a person may (x-channelRules.maxChannels). request_reused: the requestId already made another project; nothing was made. unavailable: the project or its folder could not be saved or made; nothing was kept, except that owners.set may have moved a part: ask again to finish it. busy: the gateway is busy or stopping; ask again. project_issues_source_not_found / _not_connected / _unauthorized / _unreachable: the GitHub repository named in issues could not be resolved (no such repository for this sign-in, no GitHub sign-in, GitHub refused it, or did not answer); nothing was made. revision_moved: projects.setHome named an ifRevision that is not the project's place version now; nothing changed, read the project again. box_not_found: projects.setHome named a box this gateway's Cloud Box store does not hold, or holds refused or deleted; nothing changed. project_folder_too_large: projects.packFolder packed the folder past x-channelRules.maxCopyBytes, even without its .git, or projects.writeFolderPack found the copy would unpack past sixteen times that; nothing was kept or written. folder_pack_gone: projects.readFolderPack named a digest that is not the project's last pack; pack it again. folder_pack_mismatch: the bytes projects.writeFolderPack staged do not have the digest named; they were let go, send the copy again from offset 0. project_holds_issues: owners.set named a project whose project still has issues or an issue source under its owner; issues do not move with a project yet, so nothing moved. owner_required: on a hosted organization gateway work cannot be owned by a person; projects.create and owners.set must name a team or the organization. profile_not_usable: owners.set would move a session bound to a profile the new owner may not use, or names a profileId the new owner may not use. */
export const ProjectErrorCode = {
  InvalidRequest: "invalid_request",
  NotAllowed: "not_allowed",
  NotSupported: "not_supported",
  ProjectFolderNotFound: "project_folder_not_found",
  ProjectFolderNotADirectory: "project_folder_not_a_directory",
  ProjectFolderRefused: "project_folder_refused",
  ProjectResourceNotFound: "project_resource_not_found",
  ProjectLimitReached: "project_limit_reached",
  RequestReused: "request_reused",
  Unavailable: "unavailable",
  Busy: "busy",
  ProjectIssuesSourceNotFound: "project_issues_source_not_found",
  ProjectIssuesSourceNotConnected: "project_issues_source_not_connected",
  ProjectIssuesSourceUnauthorized: "project_issues_source_unauthorized",
  ProjectIssuesSourceUnreachable: "project_issues_source_unreachable",
  RevisionMoved: "revision_moved",
  BoxNotFound: "box_not_found",
  ProjectFolderTooLarge: "project_folder_too_large",
  FolderPackGone: "folder_pack_gone",
  FolderPackMismatch: "folder_pack_mismatch",
  ProjectHoldsIssues: "project_holds_issues",
  OwnerRequired: "owner_required",
  ProfileNotUsable: "profile_not_usable",
} as const
export type ProjectErrorCode = (typeof ProjectErrorCode)[keyof typeof ProjectErrorCode]
/** Who owns a piece of work: a person (their principal id) or a group (its id), in the caller's organization. */
export interface WorkOwner {
  kind: "person" | "group"
  id: string
}
/** Where a project takes its issues from. */
export interface IssueSource {
  /** nessa: the project keeps its own issues. github: it takes them from a GitHub repository, read only. provider: a configured read-only registration without automatic sync. */
  kind: "nessa" | "github" | "provider"
  /** Required only for provider selection. Names the configured registration on this personal project. */
  providerId?: string
  /** For github: owner/repository. */
  repository?: string
}
/** Where a project takes its issues from, as stored. */
export interface IssueSourceView {
  /** nessa: the project keeps its own issues. github: it takes them from a GitHub repository, read only. provider: a configured read-only registration without automatic sync. */
  kind: "nessa" | "github" | "provider"
  /** For github: owner/repository as GitHub last named it. A rename shows here; the source follows the repository's id. */
  repository?: string
  /** For github: GitHub's numeric repository id. */
  repositoryId?: number
  /** pending: stored with a project that is still being made; nothing syncs it yet. armed: in force. */
  state: "pending" | "armed"
}
/** An answer that carries nothing: the call was done. The terminal view and input methods answer with it. */
export interface EmptyResult {}
/** Wire request for connection.refresh on a hosted organization gateway: renew the signed-in connection with a new identity token before the current one expires, without reconnecting. The answer is ConnectionReady with the new expiresAtSeconds. A refused token closes the connection as credential_expired or authorization_lost. */
export interface ConnectionRefreshParams {
  /** A fresh OpenID Connect ID token from the identity provider named by IdentityProviderDiscovery, issued for this gateway's audience. Send it only to the host it was issued for; do not log it. */
  identityToken: string
}
/** A UTC calendar day or month, by the ledger store's clock. */
export const BudgetPeriod = { Day: "day", Month: "month" } as const
export type BudgetPeriod = (typeof BudgetPeriod)[keyof typeof BudgetPeriod]
/** Where the next page of a list starts. Opaque: pass back exactly what the previous page answered. One the owner cannot read any more is refused invalid_request, and the reader starts again from the first page. A page also ends, with next present, before its rows pass its answer's x-pageBytes. */
export type ListCursor = string
/** One folder of artifacts: 128 random bits as 32 lowercase hexadecimal digits. Never reused. */
export type ArtifactFolderId = string
/** Where an artifact or folder is: in a folder, or at the top of a project, or, with neither, at the top of the Library outside any project. Naming both is refused invalid_request, since a folder is already in one place. */
export interface ArtifactPlace {
  /** The folder it is directly in. */
  folderId?: ArtifactFolderId
  /** The project whose top it is at. */
  projectId?: string
}
/** One page on Nessa pages, as Nessa pages names it. It stays through every release, take-down and change of address. */
export type CloudPageId = string
/** public: anyone with the address can open it, and there is no key. link: anyone with its link can open it, and nobody finds it any other way; it is encrypted, and its key is only in the link. private: only the people on its list, encrypted end to end unless its owner lets Nessa's servers unlock it. */
export const PageAccess = { Public: "public", Link: "link", Private: "private" } as const
export type PageAccess = (typeof PageAccess)[keyof typeof PageAccess]
/** app: HTML, served as a website at its own address. doc: a Markdown document. */
export const PageKind = { App: "app", Doc: "doc" } as const
export type PageKind = (typeof PageKind)[keyof typeof PageKind]
/** Why the gateway ended a live feed, as the reason of its closing message on /live. ended: what it shows ended. not_allowed: its opener may no longer make the call that gave the ticket. not_found: the ticket is unknown, used or late. too_slow: the reader took no packet for 30 seconds. closing: the gateway closes. */
export const LiveFeedEnd = {
  Ended: "ended",
  NotAllowed: "not_allowed",
  NotFound: "not_found",
  TooSlow: "too_slow",
  Closing: "closing",
} as const
export type LiveFeedEnd = (typeof LiveFeedEnd)[keyof typeof LiveFeedEnd]
/** A spot in the picture of the screen, from its top left corner. */
export interface ScreenSpot {
  /** Thousandths of its width. */
  x: number
  /** Thousandths of its height. */
  y: number
}
/** What is drawn over the screen. */
export const ScreenMarkKind = {
  Circle: "circle",
  Box: "box",
  Underline: "underline",
  Arrow: "arrow",
  Bracket: "bracket",
} as const
export type ScreenMarkKind = (typeof ScreenMarkKind)[keyof typeof ScreenMarkKind]
/** One mark over the app the ask was about. */
export interface ScreenMark {
  /** Which. */
  kind: ScreenMarkKind
  /** One corner, or where an arrow starts. */
  from: ScreenSpot
  /** The other corner, or where an arrow points. */
  to: ScreenSpot
  /** A word or two beside it. */
  label?: string
}
export const nessaRelay = "relay.nessalabs.ai:443" as const
export const maxConnectionFollows = 64 as const
export const liveFeedWire = { feedsOfOne: 8, closeCode: 4000, took: "took" } as const
export const maxViewCursorIncarnationLength = 128 as const
/** Passive source and delivery deadlines. The minimum request deadline is their sum and the travel time of every method; clients raise shorter configured timeouts to this floor. */
export const passiveReadTiming = {
  readTimeoutMs: 10000,
  deliveryTimeoutMs: 30000,
  minRequestTimeoutMs: 45000,
} as const
/** How long an MCP App's calls can take the gateway: a destructive tool's review waits up to reviewDeadlineMs for the person, then the call itself up to callTimeoutMs; a resource read up to readTimeoutMs; clientAllowanceMs covers audit writes, the response and scheduling. callDeadlineMs is reviewDeadlineMs + callTimeoutMs + clientAllowanceMs. callDeadlineMs is the time limit of the methods, and a client waits the travel time longer, for mcpApps.callTool and mcpApps.sendMessage, each of which can wait on a review, and for mcpApps.getResource and mcpApps.setModelContext too, whose own steps fit within it; giving up sooner would drop an answer the gateway may still send. These bound a request to an open conversation. A closed one is opened first, the agent's launch and startup, and only then does the request's own budget, a review's among them, begin. No published deadline covers that opening, so a client that gives up then may still drop an answer the gateway sends later. */
export const mcpAppCallTiming = {
  reviewDeadlineMs: 300000,
  callTimeoutMs: 60000,
  readTimeoutMs: 10000,
  clientAllowanceMs: 10000,
  callDeadlineMs: 370000,
} as const
/** How mcpServers.check is bounded: one inspection runs at most deadlineMs, reads at most maxToolPages pages of tools and maxUiReads UI resources, and at most maxConcurrent run at once. The method's time limit is requestDeadlineMs, the deadline plus clientAllowanceMs for stopping the server, the audit records and the response; a client waits the travel time longer. */
export const mcpServerInspect = {
  deadlineMs: 30000,
  maxToolPages: 8,
  maxUiReads: 32,
  maxConcurrent: 2,
  clientAllowanceMs: 10000,
  requestDeadlineMs: 40000,
} as const
/** The SDK's rules for a stored MCP server, as x-mcpServerRules publishes them: at most maxServers servers, the managed one included; a name of 1 to nameMaxBytes bytes; at most maxArgs arguments of at most argMaxBytes bytes each; a variable name of 1 to environmentNameMaxBytes bytes. The gateway refuses past them (mcp_server_invalid); a client may refuse early by reading these. */
export const mcpServerRules = {
  maxServers: 16,
  nameMaxBytes: 64,
  maxArgs: 64,
  argMaxBytes: 8192,
  environmentNameMaxBytes: 256,
} as const
/** Bounds the product schema puts on attachments and conversations, generated from it so no copy of a number can drift. */
export const bounds = {
  maxOrdinaryResponseBytes: 65536,
  maxPrincipalIdBytes: 256,
  maxAppTransferBytes: 3145728,
  maxAppTransferPartBytes: 32768,
  maxPlanSteps: 256,
  maxArtifactVersions: 200,
  maxRequestFrameBytes: 65536,
  maxReadyMethods: 1024,
  maxAuthCredentialCharacters: 16384,
  maxProductClientIdCharacters: 256,
  maxProductSurfaceInstanceCharacters: 256,
  maxPhysicalRecordPayloadBytes: 65546,
  maxRecordPageRecords: 16,
  maxRecordPagePayloadBytes: 65546,
  maxRecordResponseBytes: 131072,
  maxRuntimeRequestIdBytes: 256,
  maxCloudRequestIdBytes: 256,
  maxExecutablePathBytes: 4096,
  minNativeHooksRequestIdCharacters: 1,
  maxNativeHooksRequestIdBytes: 256,
  minLaunchSourceRequestIdCharacters: 1,
  maxLaunchSourceRequestIdBytes: 256,
  maxSavedTerminalPrograms: 64,
  maxBrowserPages: 200,
  maxBrowserPageIdCharacters: 256,
  maxBrowserPageTitleCharacters: 256,
  maxBrowserPageAddressCharacters: 2048,
  maxBookmarkSteps: 100,
  maxBookmarkFoldersDeep: 8,
  maxBookmarkIdCharacters: 64,
  maxBookmarkNameCharacters: 200,
  maxBookmarkAddressCharacters: 2048,
  maxReminders: 500,
  maxListedCredentials: 1000,
  maxListedDirectoryGrants: 1000,
  maxConfiguredAgents: 64,
  maxRuntimeNotes: 4,
  maxRuntimeNoteNames: 8,
  maxRuntimeNoteNameBytes: 64,
  maxToolPolicyPatterns: 16,
  maxToolPatternBytes: 48,
  maxShareGrants: 64,
  maxOfferTitleBytes: 200,
  maxOfferRelayBytes: 255,
  maxOrgNameCharacters: 120,
  maxSharePage: 8,
  maxImageBytes: 5242880,
  imageMimeTypes: ["image/png", "image/jpeg", "image/gif", "image/webp"],
  maxMessageTextBytes: 49152,
  maxMessageJsonBytes: 55296,
  maxNoteTextBytes: 8192,
  maxMessageImages: 10,
  maxMessageImageBytes: 10485760,
  maxUploadBytes: 67108864,
  maxUploadedFileNameBytes: 255,
  uploadedFileNamePattern: "^[^/\\\\\\u0000-\\u001f\\u007f-\\u009f]+$",
  maxMessageFiles: 10,
  maxFilePathBytes: 4096,
  filePathPattern:
    "^(?:/(?!\\.{1,2}(?:/|$))[^/\\u0000-\\u001f\\u007f\\u0080-\\u009f]+)+$",
  maxBackgroundTaskIdBytes: 128,
  backgroundTaskIdPattern: "^[A-Za-z0-9_-]+$",
  conversationIdPattern: "^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$",
  maxConversationTitleBytes: 256,
  maxConversationRenameCharacters: 48,
  maxConversationPreviewBytes: 512,
  maxSyncIdBytes: 128,
  decimalU64Pattern: "^(0|[1-9][0-9]{0,19})$",
  maxDecimalU64Characters: 20,
  positiveEpochPattern: "^[1-9][0-9]{0,19}$",
  maxPositiveEpochCharacters: 20,
  recordPayloadPattern:
    "^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$",
  minRecordPayloadEncodedCharacters: 4,
  maxRecordPayloadEncodedCharacters: 87396,
  maxListedConversations: 500,
  maxCataloguePageEntries: 256,
  maxToolStructuredContentBytes: 16384,
  maxToolSteps: 32,
  maxMcpNameBytes: 128,
  maxUiResourceUriBytes: 2048,
  mcpAppInstanceIdPattern:
    "^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$",
  maxMcpArgumentsBytes: 32768,
  maxOpenReviews: 128,
  maxListedReviews: 144,
  maxReviewEntryToolNameBytes: 64,
  maxQuestionEntryMessageBytes: 48,
  maxOpenQuestions: 8,
  maxIssueTitleBytes: 256,
  maxIssueTextBytes: 16384,
  maxArtifactNameBytes: 255,
  maxArtifactQuoteBytes: 2048,
  artifactCommentTextPattern: "^[^\\u0000]*[^\\s\\u0000][^\\u0000]*$",
  maxArtifactCommentTextBytes: 4096,
  maxArtifactAnchorContextCharacters: 32,
  maxReviewInputBytes: 33554432,
  maxReviewOptions: 64,
  maxReviewOptionLabelBytes: 2048,
  maxReviewToolNameBytes: 256,
  maxReviewBytes: 268435456,
  maxReviewRangeBytes: 32768,
  maxMcpResultBytes: 57344,
  maxMcpMessageBytes: 49152,
  minMcpMessageCharacters: 1,
  maxExecutionIdBytes: 256,
  maxMcpContextBytes: 8192,
  maxMcpResourceUriBytes: 2048,
  maxVoiceReadPathCharacters: 1024,
  maxVoiceReadQueryCharacters: 200,
  maxVoiceReadOffset: 9007199254740991,
  mcpAppMimeType: "text/html;profile=mcp-app",
  maxMcpResourceBytes: 4194304,
  mcpResourceDigestPattern: "^[0-9a-f]{64}$",
  mcpResourceTicketPattern: "^[A-Za-z0-9_-]{43}$",
  mcpResourceTicketMs: 60000,
  maxMcpCspDomains: 64,
  maxMcpCspDomainBytes: 512,
  maxMcpDomainBytes: 512,
  maxMcpRemoteMessageCharacters: 512,
} as const
/** What a person's own work asks for, one permission for each thing and what is done to it. */
export const workPermissions = [
  "agents.change",
  "artifacts.change",
  "docs.change",
  "issues.change",
  "issues.read",
  "organization.change",
  "organization.read",
  "organization.visit",
  "plugins.change",
  "projects.change",
  "projects.read",
  "records.change",
  "sessions.change",
  "sessions.read",
  "sharing.change",
  "sharing.read",
  "voice.change",
  "window.change",
  "window.read",
  "workflows.change",
  "workflows.read",
] as const
/** What reading the gateway and what it keeps asks for. */
export const readPermissions = [
  "agents.read",
  "artifacts.read",
  "docs.read",
  "machines.read",
  "plugins.read",
  "records.read",
  "sessions.history",
  "voice.read",
] as const
/** What administering the gateway asks for. */
export const managePermissions = [
  "account.manage",
  "agents.manage",
  "cloud.manage",
  "cloudDevices.change",
  "cloudDevices.read",
  "compute.manage",
  "copies.change",
  "copies.read",
  "issues.manage",
  "machines.manage",
  "messages.manage",
  "organization.manage",
  "pages.publish",
  "pages.read",
  "pages.share",
  "plugins.manage",
  "sessions.manage",
  "sharing.manage",
  "simulators.manage",
  "terminals.manage",
  "usage.manage",
  "voice.manage",
  "window.manage",
] as const
/** What seeing whether the gateway and its agents are well asks for. */
export const gatewayReaderPermissions = ["machines.read", "agents.read"] as const
/** What an owner's phone is given, in the order the gateway issues it: every permission its owner holds. */
export const ownerPhonePermissions = [
  "sessions.history",
  "agents.change",
  "artifacts.change",
  "docs.change",
  "issues.change",
  "issues.read",
  "organization.change",
  "organization.read",
  "organization.visit",
  "plugins.change",
  "projects.change",
  "projects.read",
  "records.change",
  "sessions.change",
  "sessions.read",
  "sharing.change",
  "sharing.read",
  "voice.change",
  "window.change",
  "window.read",
  "workflows.change",
  "workflows.read",
  "agents.read",
  "artifacts.read",
  "docs.read",
  "machines.read",
  "plugins.read",
  "records.read",
  "voice.read",
  "account.manage",
  "agents.manage",
  "cloud.manage",
  "cloudDevices.change",
  "cloudDevices.read",
  "compute.manage",
  "copies.change",
  "copies.read",
  "issues.manage",
  "machines.manage",
  "messages.manage",
  "organization.manage",
  "pages.publish",
  "pages.read",
  "pages.share",
  "plugins.manage",
  "sessions.manage",
  "sharing.manage",
  "simulators.manage",
  "terminals.manage",
  "usage.manage",
  "voice.manage",
  "window.manage",
] as const
/** What a paired device or gateway that reads is given, in the order the gateway issues it. */
export const pairedReaderPermissions = ["sessions.history", "artifacts.read"] as const
export const ProductHandshakeMethod = "connection.authenticate" as const
