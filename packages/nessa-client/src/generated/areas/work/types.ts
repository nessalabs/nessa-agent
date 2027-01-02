/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
import type {
  ArtifactActorKind,
  ArtifactAnchor,
  ArtifactComment,
  ArtifactCommentCursor,
  ArtifactCommentId,
  ArtifactCommentReply,
  ArtifactFolderId,
  ArtifactId,
  ArtifactKind,
  ArtifactPlace,
  ArtifactVersion,
  FollowId,
  FollowPlace,
  IssueSource,
  IssueSourceView,
  ListCursor,
  ReferenceKind,
  SessionArtifact,
  WorkOwner,
} from "../shared/types.js"
/** Read one range of a file a session holds (an artifact it shows, or an image uploaded into it) or of a version of an artifact, whichever chats show it. Name the file exactly as the session's view does. A surface reads the whole file range by range and checks its size and digest itself. */
export interface ArtifactsReadParams {
  /** The session that holds the file. Absent when artifactId is given. */
  sessionId?: string
  /** The artifact one of whose versions is this file, when no session is named. Exactly one of sessionId and artifactId is given; anything else is refused invalid_request. */
  artifactId?: ArtifactId
  /** SHA-256 of the held file, as the view names it. */
  digest: string
  /** Media type the file is held as, as the view names it. The same bytes held as another type are another file. */
  mediaType: string
  /** Exact length of the held file in bytes. */
  size: number
  /** First byte of the range; less than size. */
  offset: number
  /** Most bytes to answer with. The answer carries fewer only at the end of the file. */
  maxBytes: number
}
/** Read the newest version of one artifact by its id, for an artifact the session's view no longer lists among its newest. */
export interface ArtifactsGetParams {
  /** The chat it is read through. Absent, the gateway uses any way the caller may reach the artifact, with or without a chat: as its owner, or through a chat that links to it. Only a connection signed in as a person on their own gateway may leave it out. */
  sessionId?: string
  /** The artifact. */
  artifactId: ArtifactId
}
/** The artifact's newest version. A removed artifact is refused artifact_not_found. */
export interface ArtifactsGetResult {
  /** Its newest version. */
  artifact: SessionArtifact
  /** The artifact's change number when this was read: the gateway counts every version, comment, name, place and link change, and the removal, of one artifact. A client applies an answer or event only when its change number is higher than the one it shows; a removal is final. */
  revision: number
}
/** How the caller reaches the chat an artifact is in: own, a chat the caller owns; group, a chat a team the caller is in owns; share, a chat someone shared with the caller or a team of theirs, or that is in a project shared so. */
export const ArtifactReach = { Own: "own", Group: "group", Share: "share" } as const
export type ArtifactReach = (typeof ArtifactReach)[keyof typeof ArtifactReach]
/** newest: the most recently published or changed artifacts first, by the listing's sequence. recent: the artifacts the caller opened or that were published most recently first, by the later of the caller's opened mark and the row's own time, the listing's sequence breaking ties. */
export const ArtifactLibrarySort = { Newest: "newest", Recent: "recent" } as const
export type ArtifactLibrarySort =
  (typeof ArtifactLibrarySort)[keyof typeof ArtifactLibrarySort]
/** Where the next page starts: the artifact store the walk began in, the sequence of the last row given and, for sort recent, its place in that order. A restore from a backup makes the store another one; a cursor from another store is refused with invalid_request, and the reader starts again from the first page. A cursor with at for sort newest, or without it for sort recent, is refused with invalid_request. */
export interface ArtifactLibraryCursor {
  /** The artifact store's identity. */
  incarnation: string
  /** The last row's sequence; the next page gives rows below it. */
  seq: number
  /** Sort recent only: the last row's place in the order, in milliseconds since the Unix epoch; the next page gives rows below it and seq. */
  atMs?: number
}
/** One page of the artifacts in every chat the caller may read, across chats and projects, in the order sort names. Each chat is admitted as the walk meets it, by the access policy's artifacts.read; nothing about a chat the caller may not read is counted or paged. A page can hold fewer than limit rows while next is present: page on next, never on the row count. */
export interface ArtifactsListParams {
  /** The order of the rows. */
  sort: ArtifactLibrarySort
  /** The previous page's next; absent for the first page. */
  after?: ArtifactLibraryCursor
  /** The most rows this page holds; 50 when absent. A page also stops before its rows pass 48 KiB. */
  limit?: number
  /** Only artifacts in this project, in a folder or not; default is outside any project. An artifact another person shared counts where its chat is. */
  projectId?: string
  /** Only artifacts directly in this folder. */
  folderId?: ArtifactFolderId
  /** Only artifacts of chats the caller reaches this way. */
  reach?: ArtifactReach
  /** Only artifacts of this kind. */
  kind?: ArtifactKind
  /** Only artifacts whose newest version the installed app with this id saved (source app). */
  plugin?: string
  /** Only artifacts whose name holds this text, case folded; at most 128 characters. */
  query?: string
}
/** One artifact as the Library lists it: its newest version. */
export interface ArtifactLibraryRow {
  /** A chat of the caller's that shows the artifact: the one it was made in while it still does. Absent when no chat they can read shows it, as after its chat was deleted. */
  sessionId?: string
  /** The artifact. */
  artifactId: ArtifactId
  /** The file name its newest version was published under. */
  name: string
  /** The title its text's first line with words gives it, as plain text. Absent when its title is its name: its text has no such line, or someone gave it the name. */
  title?: string
  /** Its newest version's media type. */
  mediaType: string
  /** Its kind, from mediaType. */
  kind: ArtifactKind
  /** Its newest version's length in bytes. */
  size: number
  /** Its newest version. */
  version: ArtifactVersion
  /** SHA-256 of its newest version's bytes. */
  digest: string
  /** When its newest version was recorded, in milliseconds since the Unix epoch. */
  recordedAtMs: number
  /** Who recorded its newest version. */
  publisher: ArtifactActorKind
  /** The installed app that saved its newest version for the person, by app id (its source app); publisher is then person. Absent for any other source. */
  plugin?: string
  /** How the caller reaches its chat. */
  reach: ArtifactReach
  /** The project it is in, or, for one another person shared, the project its chat is in. Absent outside any project. */
  projectId?: string
  /** Where it is. Absent for one another person shared, which the caller can't move. */
  place?: ArtifactPlace
  /** The artifact's change number. An answer with a lower one is older. */
  revision: number
  /** Its chat's title. Absent when none is on record. */
  sessionTitle?: string
  /** When the caller last opened it, as artifacts.markOpened recorded it on the gateway's clock, in milliseconds since the Unix epoch. Absent when the caller has not opened it. */
  openedAtMs?: number
  /** Sort recent only: the row's place in the order, in milliseconds since the Unix epoch, the key the page is ordered by. A client that merges recent pages from several gateways merges by it. Absent for sort newest. */
  recentAtMs?: number
}
/** One page of the Library, in the order the params asked for. */
export interface ArtifactsListResult {
  /** This page's artifacts, in order, at most limit of them. */
  items: ArtifactLibraryRow[]
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ArtifactLibraryCursor
  /** False when the gateway could not decide whether the caller may read a chat this page met, so its artifacts are left out; true otherwise. Rows already given stay right either way. */
  whole: boolean
  /** The kinds of artifact that pass every filter of this ask but kind, in ArtifactKind order: what a kind filter can usefully offer. Only on a first page (no cursor), counted per chat over every chat the caller may read, and only when the gateway lists at most 65536 artifacts in all and has at most 4096 chats holding a listed artifact that matches the query and 65536 distinct owners, chats, media types and apps among them, readable or not, and the policy decided each of them; absent otherwise, and then nothing is known about which kinds exist. */
  kinds?: ArtifactKind[]
  /** The ids of the installed apps that saved an artifact passing every filter of this ask but app, in id order: what an app filter can usefully offer. Counted as kinds is and named when kinds is, unless more than 64 apps would be named; absent means nothing is known about which apps saved artifacts. */
  plugins?: string[]
}
/** Say that the caller opened one artifact, so the Library's recent order puts it first. Admitted by the access policy's artifacts.read for the caller. The gateway records the time on its own clock, only when the caller has no mark of it yet or the mark moves forward by at least the limit artifact.opened_mark_forward, and only while the artifact is listed. */
export interface ArtifactsMarkOpenedParams {
  /** The chat it is read through. Absent, the gateway uses any way the caller may reach the artifact, with or without a chat: as its owner, or through a chat that links to it. Only a connection signed in as a person on their own gateway may leave it out. */
  sessionId?: string
  /** The artifact opened. */
  artifactId: ArtifactId
}
/** Whether a mark was written. */
export interface ArtifactsMarkOpenedResult {
  /** True when the mark was written; false when it would not move the caller's mark forward by artifact.opened_mark_forward, or the artifact is not listed (yet, or any more). */
  marked: boolean
}
/** List the versions of one artifact, a page at a time. */
export interface ArtifactsListVersionsParams {
  /** The chat it is read through. Absent, the gateway uses any way the caller may reach the artifact, with or without a chat: as its owner, or through a chat that links to it. Only a connection signed in as a person on their own gateway may leave it out. */
  sessionId?: string
  /** The artifact. */
  artifactId: ArtifactId
  /** Start after this version: the last one of the page before. Absent, start at the first. */
  after?: ArtifactVersion
}
/** One page of the versions of the artifact, oldest first. */
export interface ArtifactsListVersionsResult {
  /** The artifact. */
  artifactId: ArtifactId
  /** This page's versions, oldest first; versions are dense (1, 2, 3...). Empty only when no version is later than after. */
  items: SessionArtifact[]
  /** Whether later versions remain: ask again with after set to the last version here. A page has the name and title of its own moment, so after a rename only the last page's are current. */
  more: boolean
  /** Whether someone gave the artifact its name. Its title is then its name, whatever its text says; otherwise a window that edits the text shows the text's first line. */
  named: boolean
  /** The artifact's change number when this was read: the gateway counts every version, comment, name, place and link change, and the removal, of one artifact. A client applies an answer or event only when its change number is higher than the one it shows; a removal is final. */
  revision: number
}
/** Bytes already sent through attachments.beginUpload and attachments.writeUpload, held for this request until it is decided and let go of when it is refused. */
export interface ArtifactUpload {
  /** SHA-256 of the uploaded bytes. */
  digest: string
  /** Exact length of the uploaded bytes. */
  size: number
}
/** Record a new version of a markdown or HTML artifact, by a person or by an installed app with artifacts.change for its person. ifVersion must be the newest version (revision_moved otherwise). replace is true only when the person chose to keep their own text over blocks someone else changed since their base; the gateway records such a version as an audited replacement listing the blocks it overrides. Bytes equal to the newest add no version. */
export interface ArtifactsAddVersionParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** The version the person's text was built on. */
  ifVersion: ArtifactVersion
  /** The new version's bytes. */
  upload: ArtifactUpload
  /** Whether the person chose to override someone else's changes. */
  replace: boolean
}
/** The version a write made, or found already made for the same request. */
export interface ArtifactsAddVersionResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** Its newest version after the write. */
  version: ArtifactVersion
  /** The artifact's change number when this was read: the gateway counts every version, comment, name, place and link change, and the removal, of one artifact. A client applies an answer or event only when its change number is higher than the one it shows; a removal is final. */
  revision: number
}
/** Save a small text file as a new artifact, from an installed app's own connection only: the gateway starts a chat in the named project for it, owned by the person who set the app up, and records the file there as version 1, written by the app for that person. Admitted by the app_call.right policy while the person leaves artifacts.change on. In a project that is not the app's own it needs artifacts.change.everywhere, and sessions.change.everywhere for the chat it starts (app_call.shape). A person's connection is refused not_allowed. */
export interface ArtifactsCreateParams {
  /** The project it is saved in: the app's own, as nessa/app-context names it, or another of the person's. */
  projectId: string
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The file name it is saved under, for people only. Which names are valid is the SDK's rule (ArtifactName: no `/` and no control character). */
  name: string
  /** What the content is. */
  mediaType: "text/markdown" | "text/plain"
  /** The file's text, at most 8 KiB of UTF-8, so the whole request fits one 64 KiB frame however its JSON is escaped. */
  content: string
}
/** The chat the app's file was saved in, and the artifact it is. */
export interface ArtifactsCreateResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The chat in the app's own project the file was saved in. */
  sessionId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** Its version: 1. */
  version: ArtifactVersion
}
/** List the comment threads on one artifact, a page at a time, each page filled up to 48 KiB. */
export interface ArtifactsListCommentsParams {
  /** The chat it is read through. Absent, the gateway uses any way the caller may reach the artifact, with or without a chat: as its owner, or through a chat that links to it. Only a connection signed in as a person on their own gateway may leave it out. */
  sessionId?: string
  /** The artifact. */
  artifactId: ArtifactId
  /** The previous page's next; absent for the first page. */
  after?: ArtifactCommentCursor
}
/** List a comment thread's replies older than a cursor, a page at a time, each page filled up to 48 KiB. */
export interface ArtifactsListRepliesParams {
  /** The chat it is read through. Absent, the gateway uses any way the caller may reach the artifact, with or without a chat: as its owner, or through a chat that links to it. Only a connection signed in as a person on their own gateway may leave it out. */
  sessionId?: string
  /** The artifact. */
  artifactId: ArtifactId
  /** The thread. */
  commentId: ArtifactCommentId
  /** The thread's or the previous page's earlier. */
  after: ArtifactCommentCursor
}
/** One page of a thread's replies, oldest first. */
export interface ArtifactsListRepliesResult {
  /** The artifact. */
  artifactId: ArtifactId
  /** The thread. */
  commentId: ArtifactCommentId
  /** The newest replies before the cursor that fit the page, oldest first. */
  items: ArtifactCommentReply[]
  /** Present when older replies remain: pass it as before for the next page. */
  next?: ArtifactCommentCursor
  /** The artifact's change number when this was read: the gateway counts every version, comment, name, place and link change, and the removal, of one artifact. A client applies an answer or event only when its change number is higher than the one it shows; a removal is final. A replies page at the number the view shows, or higher, adds its replies to the thread it names; a higher number also means the reader lists the threads again. */
  revision: number
}
/** Start a comment thread on one version of an artifact. At most 20 comment writes per author per 60 seconds (rate_limited) and 500 threads per artifact (quota). */
export interface ArtifactsAddCommentParams {
  /** The chat it is read through. Absent, the gateway uses any way the caller may reach the artifact, with or without a chat: as its owner, or through a chat that links to it. Only a connection signed in as a person on their own gateway may leave it out. */
  sessionId?: string
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** The version the comment is written on. */
  version: ArtifactVersion
  /** What it points at, against that version's stored bytes; absent for the whole artifact. */
  anchor?: ArtifactAnchor
  /** What it says. */
  text: string
}
/** Reply in a comment thread, at most 50 replies per thread (quota). */
export interface ArtifactsAddReplyParams {
  /** The chat it is read through. Absent, the gateway uses any way the caller may reach the artifact, with or without a chat: as its owner, or through a chat that links to it. Only a connection signed in as a person on their own gateway may leave it out. */
  sessionId?: string
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** The thread. */
  commentId: ArtifactCommentId
  /** What it says. */
  text: string
}
/** Resolve a comment thread, or open it again. */
export interface ArtifactsResolveCommentParams {
  /** The chat it is read through. Absent, the gateway uses any way the caller may reach the artifact, with or without a chat: as its owner, or through a chat that links to it. Only a connection signed in as a person on their own gateway may leave it out. */
  sessionId?: string
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** The thread. */
  commentId: ArtifactCommentId
  /** Resolved after the request. */
  resolved: boolean
}
/** The thread as the write left it. */
export interface ArtifactCommentResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The thread after the write. */
  comment: ArtifactComment
  /** The artifact's change number when this was read: the gateway counts every version, comment, name, place and link change, and the removal, of one artifact. A client applies an answer or event only when its change number is higher than the one it shows; a removal is final. A write's answer acknowledges the write, the retry of one included; it is not merged into a view. A reader whose shown number is lower lists the threads again. */
  revision: number
}
/** One range of the held file. Nothing in it is verified: assemble the ranges, then check the whole against the file's size and digest before showing or keeping it. */
export interface ArtifactsReadResult {
  /** First byte of this range, as asked. */
  offset: number
  /** The range's bytes, standard base64 with padding: at most maxBytes, and fewer only when the file ends first. */
  data: string
}
/** An MCP App, by the tool call whose UI it is, in its session. The gateway checks it is an MCP call of the server the request names, and that its result carried a resourceUri. It is not authenticated beyond the caller's credential: the call is recorded as the app's, on the person's behalf. instanceId names which mount of it is asking. */
export interface McpAppReference {
  /** The execution the app's tool call belongs to. */
  turnId: string
  /** The app's tool call. */
  toolId: string
  /** The host's own UUID for this mount of the app. One tool call can be mounted more than once (inline, in a pane) and again after it was torn down; reviews and tickets are kept per mount, and mcpApps.release releases only that one. Policy and audit name the app by turnId and toolId. */
  instanceId: string
}
/** The host tore an app's mount down (mcpApps.release): every review that mount has open is withdrawn and its waiting call answered mcp_cancelled, and every resource ticket issued to it is released. Releasing a mount with nothing open succeeds too. Answered with SessionMutationResult. It travels on the control lane, never the app lane, so held calls can never stop an app being released. */
export interface McpAppsReleaseParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The mount torn down. */
  mountId: McpAppReference
}
/** An MCP App sends a message into its session (mcpApps.sendMessage, MCP Apps ui/message): the person's turn, written by the app on their behalf and shown in the transcript as the app's (SessionMessage.mcpApp). Every message waits for the person's approval in the session's permissions, origin {kind: app}, answered with reviews.answer or reviews.cancel whatever the approval mode. Refused turn_running while a turn runs or input waits, so it is never queued behind the person's own; any other refusal of the message is its own session code. The same requestId again, from the same mount, is the same turn: one the agent has already is not asked again, and the agent settles it, the same text answering the first delivery and other text request_reused; one sent again while the first is still in review or being sent is refused busy. It travels on the app lane. */
export interface McpAppsSendMessageParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app sending it. */
  mountId: McpAppReference
  /** The MCP server's configured name: the app's own server. Any other is refused mcp_server_mismatch. */
  server: string
  /** The message, as text: at most 49152 UTF-8 bytes, what sessions.send takes (invalid_request past it, refused before anything is recorded), and not empty (invalid_request, refused before anything is recorded). Blank text, whitespace only, is invalid_request too, refused on record by the session. Past the session's own input bound, which is never larger, it is refused mcp_request_too_large. It is shown whole in its review, which must fit the 16 000 bytes an app's review may take of the view, encoded; so where an app's message is reviewed, text past about 16 000 bytes, or less when heavy in quotes or control characters, is mcp_request_too_large and no review is opened. */
  text: string
}
/** The session's agent took the message. */
export interface McpAppsSendMessageResult {
  /** The turn the message became, as the transcript names it. */
  turnId: string
}
/** An MCP App gives the model context (mcpApps.setModelContext, MCP Apps ui/update-model-context), in place of what this mount gave before; an update with neither text nor structuredContentJson, or with only an empty text, clears it. It is held for the mount until the next message admitted into the session while nothing runs and no input waits, the person's or an app's, carries it ahead of what the message says; it is not shown in the transcript. That message takes it as it is read, and it is held no longer. If the message is then refused, it is lost, recorded as dropped not_sent; if its turn fails, it is lost; either way the app may give it again. A message queued behind a running turn, or steered into one, carries none and leaves it held. A release of the mount (mcpApps.release) or the end of the session's opening drops it unsent while it is still held. A session's updates are taken one at a time, each recorded before it is held. Each part takes at most 8192 UTF-8 bytes (invalid_request past it, refused before anything is recorded), and text and structured content together at most 8192 (mcp_request_too_large past it); at most 4 mounts of a session hold a context at once (busy for another). Answered with SessionMutationResult. It travels on the app lane. */
export interface McpAppsSetModelContextParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app giving it. */
  mountId: McpAppReference
  /** The MCP server's configured name: the app's own server. Any other is refused mcp_server_mismatch. */
  server: string
  /** The context as text: at most 8192 UTF-8 bytes (invalid_request past it). Empty is none. */
  text?: string
  /** The context's structured content: one JSON object, encoded (invalid_request if it is not one, or past 8192 UTF-8 bytes), held exactly as given. Absent is none. */
  structuredContentJson?: string
}
/** An MCP App calls a tool of its own server (mcpApps.callTool). Allowed only for a tool its session's own agent session last listed with visibility including app. A tool that is destructive — readOnlyHint is not true and destructiveHint is not false, so a tool with no annotations is — first waits for the person's approval in the session's permissions, whatever the approval mode; the call is answered when they answer, when the review expires (x-mcpAppCallTiming.reviewDeadlineMs), or when it is withdrawn. App calls travel on a lane of their own, 4 at once per socket, at most 3 of them from one mount, so one app's waiting reviews cannot take the lane; past either they are refused busy. */
export interface McpAppsCallToolParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app asking. */
  mountId: McpAppReference
  /** The MCP server's configured name: the app's own server. A call naming any other is refused mcp_server_mismatch. */
  server: string
  /** The tool to call on that server. */
  tool: string
  /** The tool's arguments: one JSON object, encoded, at most 32 KiB (mcp_request_too_large past it, invalid_request if it is not an object), sent as parsed — re-encoded, a duplicate key's last value kept — and shown so in a destructive tool's review, which may take at most 16 000 bytes of the view (mcp_request_too_large past it). Absent is none. */
  argumentsJson?: string
}
/** The tool's answer. */
export interface McpAppsCallToolResult {
  /** The MCP CallToolResult the server answered — content, structuredContent, isError, _meta — re-encoded as one JSON object, at most 56 KiB measured as the JSON string this field is (past it, the call is refused mcp_result_too_large instead). isError true is a result for the app, not a refusal. */
  resultJson: string
}
/** An MCP App reads a resource of its own server (mcpApps.getResource). The gateway reads it once, holds those bytes, and answers what they are and a ticket that serves exactly them over HTTP (GET /mcp-resources, the ticket in the x-nessa-resource-ticket header): the bytes never travel on the socket. App calls share their own lane, as mcpApps.callTool's. */
export interface McpAppsGetResourceParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app asking. */
  mountId: McpAppReference
  /** The MCP server's configured name: the app's own server. A call naming any other is refused mcp_server_mismatch. */
  server: string
  /** The resource's URI on that server. */
  uri: string
}
/** The CSP the app asked for (_meta.ui.csp): origins only, each list at most 64 of at most 512 bytes. No network when empty. */
export interface McpUiCsp {
  /** connect-src origins. */
  connectDomains: string[]
  /** Origins for scripts, styles, images, fonts and media. */
  resourceDomains: string[]
  /** frame-src origins. */
  frameDomains: string[]
  /** base-uri origins. */
  baseUriDomains: string[]
}
/** What the app asked of the host (_meta.ui.permissions). Each is true only when asked for as {} or true; nothing else is ever granted. */
export interface McpUiPermissions {
  /** Asked for camera. */
  camera: boolean
  /** Asked for microphone. */
  microphone: boolean
  /** Asked for geolocation. */
  geolocation: boolean
  /** Asked for clipboardWrite. */
  clipboardWrite: boolean
}
/** What the gateway read, and the ticket for its bytes. The host fetches GET /mcp-resources with the ticket in the x-nessa-resource-ticket header — never in a URL — checks the bytes' SHA-256 against sha256 before rendering, and treats a mismatch as a failure to load. */
export interface McpAppsGetResourceResult {
  /** The resource read. */
  uri: string
  /** An MCP App's HTML; any other resource is refused mcp_app_unknown. */
  mediaType: "text/html;profile=mcp-app"
  /** The bytes' length: at most 4 MiB. */
  size: number
  /** Lowercase hex SHA-256 of exactly the bytes the ticket serves. */
  sha256: string
  /** Single use, 256 random bits (base64url), valid for expiresInMs, bound to the session and the app. It is the whole authority to fetch the bytes, as an upload ticket is: keep it out of URLs and logs. */
  ticket: string
  /** How long the ticket can be redeemed. */
  expiresInMs: 60000
  /** The CSP the app asked for. */
  csp: McpUiCsp
  /** What the app asked of the host. */
  permissions: McpUiPermissions
  /** The dedicated origin the app asked for, when it did. */
  domain?: string
  /** Whether the app asked for a border, when it said. */
  prefersBorder?: boolean
}
/** How a configured MCP server is reached. stdio: the gateway starts it as a local process and speaks MCP over its standard input and output. remote: the gateway connects to an HTTP endpoint. A remote entry has id and url, and no command, args, or env. */
export const McpServerKind = { Stdio: "stdio", Remote: "remote" } as const
export type McpServerKind = (typeof McpServerKind)[keyof typeof McpServerKind]
/** One server as config.json stores it now, which mcpServers.list reads: the stored file, not the live set. A hand edit to the file is listed at once and reaches the live set, and new sessions, at the next save or remove or the next start. Variable values never leave the gateway; only their names are listed. A stdio entry includes command, args and envNames. A remote entry includes id and url, and none of those three. */
export interface McpServerListEntry {
  /** How the server is reached. */
  kind: McpServerKind
  /** The server's name, unique among the configured servers. */
  name: string
  /** The absolute path of the executable the gateway starts. */
  command?: string
  /** The arguments it is started with, in order. */
  args?: string[]
  /** The names of the variables it is given over the gateway's own, sorted by name. Never their values. */
  envNames?: string[]
  /** Whether it is stored turned on. A server saved on is given to new sessions from that save; one turned on by hand in the file, from the next save or remove or the next start. A server turned off stays stored, and can be inspected. */
  enabled: boolean
  /** Nessa's own server: listed, never saved or removed through these methods. */
  managed: boolean
  /** The remote server's durable id. Present exactly when kind is remote. A rename does not change it. A save cannot choose it. */
  mcpServerId?: string
  /** The remote endpoint. Present exactly when kind is remote. */
  url?: string
  /** Redacted authorization facts for a remote server. Absent for stdio, and for a remote with no record yet. Never a token. */
  authorization?: McpServerAuthorization
}
/** Where a remote server's authorization stands. unauthenticated: the endpoint accepted a probe with no credentials. consent_needed: a person must authorize, or discovery has not finished. pending_consent: a consent URL is outstanding. ready: a usable token is stored. scope_required: the last call was refused for scope and was not retried. authorization_incomplete: an exchange or refresh was not settled. revoking: revoke is in progress. revocation_incomplete: local cleanup or its evidence did not finish. */
export const McpAuthorizationPhase = {
  Unauthenticated: "unauthenticated",
  ConsentNeeded: "consent_needed",
  PendingConsent: "pending_consent",
  Ready: "ready",
  ScopeRequired: "scope_required",
  AuthorizationIncomplete: "authorization_incomplete",
  Revoking: "revoking",
  RevocationIncomplete: "revocation_incomplete",
} as const
export type McpAuthorizationPhase =
  (typeof McpAuthorizationPhase)[keyof typeof McpAuthorizationPhase]
/** What the authorization server did with a revocation. acknowledged: its revocation endpoint answered success. unsupported: it advertised no revocation endpoint. unconfirmed: the call was sent and the answer was not retained, or it failed. */
export const McpRemoteObservation = {
  Acknowledged: "acknowledged",
  Unsupported: "unsupported",
  Unconfirmed: "unconfirmed",
} as const
export type McpRemoteObservation =
  (typeof McpRemoteObservation)[keyof typeof McpRemoteObservation]
/** Redacted authorization facts mcpServers.list may attach to a remote server. No token, refresh secret, or authorization code is included. */
export interface McpServerAuthorization {
  /** Where authorization stands. */
  phase: McpAuthorizationPhase
  /** The token generation. A refresh that published a replacement increments it. */
  generation: number
  /** Whether the stored access token is past its expiry or was marked unavailable. */
  tokenExpired: boolean
  /** Whether a refresh is in flight, or the last refresh was not settled. */
  refreshFailing: boolean
  /** Whether the last call was refused for scope. The call was not retried. */
  scopeRequired: boolean
  /** The last revocation's remote observation, when a revoke has been asked. */
  remoteObservation?: McpRemoteObservation
  /** The domain-set digest a person acknowledged for this server, when one has been. */
  domainsDigest?: string
}
/** Wire input for mcpServers.authorize: begin consent for the remote server id at the listed revision. A stdio server cannot be authorized. Status and list reads do not open a browser; this method returns a consent URL when one is required. */
export interface McpServersAuthorizeParams {
  /** The revision the caller last listed. */
  ifRevision: string
  /** The remote server's durable id. */
  mcpServerId: string
}
/** Result of mcpServers.authorize. No token is included. pending_consent carries the URL the host opens and the deadline of that attempt. ready means a token is already usable. not_required means the endpoint accepted a probe with no credentials. */
export interface McpServersAuthorizeResult {
  /** What authorize settled to. */
  status: "not_required" | "pending_consent" | "ready"
  /** The consent attempt, present for pending_consent. */
  attemptId?: string
  /** The authorization URL, present for pending_consent. It carries no code verifier. */
  consentUrl?: string
  /** When the consent attempt expires, as milliseconds since the Unix epoch. Present for pending_consent. */
  deadlineMs?: number
  /** The token generation, present for ready. */
  generation?: number
}
/** The apps the person always allows (plugins.listTrusted): every MCP server whose app was answered "Always allow this app", in name order. An app listed here sends messages as the person without a review. */
export interface PluginsListTrustedResult {
  items: string[]
}
/** Stop always allowing one app (plugins.revokeTrust): its next message is reviewed again. */
export interface PluginsRevokeTrustParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The MCP server whose app it is, by its configured name. */
  server: string
}
/** What plugins.revokeTrust did. applied is false when the app was not always allowed. */
export interface PluginsRevokeTrustResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  applied: boolean
}
/** One file of a static app package, as the manifest declares it. */
export interface PluginPackageAsset {
  /** The file's path inside the package, exactly as the manifest declares it. */
  path: string
  /** The file's bytes, standard base64 with padding. */
  bytes: string
}
/** An app package: its manifest and every file it declares. Up to 2 MiB of decoded bytes and 8 files. Up to 44 KiB it travels inline; a larger one travels as an PluginTransfer holding this object's JSON. Holding a package grants nothing. */
export interface PluginPackage {
  /** The manifest's exact JSON bytes, standard base64 with padding. */
  manifest: string
  /** Every file the manifest declares, each once. */
  assets: PluginPackageAsset[]
}
/** A place inside Nessa a view can be shown: the sidebar's top row, a pane beside chats and terminals, a new tab in the app's own place, instead of Nessa's, or large, with the session it stands beside at its side (sessions.setCompanion). */
export const PluginViewPlace = {
  Sidebar: "sidebar",
  Pane: "pane",
  NewTab: "newTab",
  Focus: "focus",
} as const
export type PluginViewPlace = (typeof PluginViewPlace)[keyof typeof PluginViewPlace]
/** Where a view asks to open among the panes: in the focused pane's place, or beside it where there is room. */
export const PluginViewOpens = { Here: "here", Beside: "beside" } as const
export type PluginViewOpens = (typeof PluginViewOpens)[keyof typeof PluginViewOpens]
/** One page an app shows inside Nessa. A place is a request: the person decides where it goes. */
export interface PluginView {
  /** The view's name within its app, which the page is told. main for an app that declares no views. */
  id: string
  /** What Nessa calls the view. Absent for an app that declares no views, which goes by the app's name. */
  title?: string
  /** Where the view can be shown, the preferred place first. */
  places: PluginViewPlace[]
  /** Where the view asks to open among the panes. */
  opens: PluginViewOpens
}
/** Something a person can do to a thing in Nessa that an app adds. Nessa draws it. Picking it opens the view, whose page is told which thing. It allows the app nothing. */
export interface PluginCommand {
  /** The command's name within its app, which the page is told. */
  id: string
  /** What Nessa calls the command, under the app's name. */
  title: string
  /** The kinds of thing the command is for, as the reference the page is told names it. */
  on: ReferenceKind[]
  /** The app's view that opens, one a pane can show. */
  view: string
}
/** Something an app lends to agents. */
export interface PluginTool {
  /** The tool's name within its app, by which the agent uses it. */
  name: string
  /** What the tool does, as the app says it to the person and the agent. */
  description: string
  /** Whether it is lent to every chat of the person, or only to a chat the app's view stands beside. */
  everywhere: boolean
}
/** What the gateway's package verifier found in a package: the facts a person reviews before installing it. Not evidence of who made it. */
export interface PluginReview {
  /** The app's identity: lowercase letters, digits, underscores and hyphens, starting with a letter or digit, never nessa. */
  pluginId: string
  /** The version label the package declares. */
  packageVersion: string
  /** The HTML file the app opens on. */
  entrypoint: string
  /** How many files the package holds. */
  assetCount: number
  /** Lowercase hex SHA-256 of the package's exact manifest bytes. The manifest declares every asset's size and digest, so this names the whole package. */
  digest: string
  /** What the app asks to do in Nessa, in a fixed order. Empty for an app that asks for nothing. Installing the app approves exactly these: plugins.issueCredential issues a credential that holds them and nothing else. */
  requestedCapabilities: PluginRight[]
  /** The program a dynamic app runs on this computer while it is open. Absent for a static app, which runs no program. */
  server?: PluginServer
  /** What the app asks for on this computer, in a fixed order: running its own program (a dynamic app always asks), notifications, a tray item. Asking grants nothing; the setup sheet asks the person once. */
  desktop: PluginDesktopRequest[]
  /** Who vouches for this version, as the gateway decides it. A blocked version can't be set up. */
  trust: PluginTrust
  /** The domain the package says it comes from. Absent for a package that names none, which is a local app. */
  source?: PluginSource
  /** The pages the app shows inside Nessa and where it asks for each. At most one asks for the sidebar; the setup sheet shows that and accepting pins the app. Empty for a dynamic app, which opens in a window of its own. */
  views: PluginView[]
  /** What agents can use, each a call the app makes with its own rights. Empty for an app that lends none. */
  tools: PluginTool[]
}
/** A dynamic app's own program. The app runs it with the runtime it names, as the person, while the app is open, and it reaches Nessa only with the app's own credential. */
export interface PluginServer {
  /** The package's script the runtime starts. */
  entry: string
  /** The runtime that starts it. */
  runtime: PluginServerRuntime
}
/** Who vouches for an app version: made by Nessa, approved by the person's team, a local app nobody checked, or blocked by the team. */
export const PluginTrust = {
  Nessa: "nessa",
  Team: "team",
  Local: "local",
  Blocked: "blocked",
} as const
export type PluginTrust = (typeof PluginTrust)[keyof typeof PluginTrust]
/** Something an app asks for on this computer: running its own program, notifications, or a tray item. */
export const PluginDesktopRequest = {
  LocalCode: "localCode",
  Notifications: "notifications",
  Tray: "tray",
} as const
export type PluginDesktopRequest =
  (typeof PluginDesktopRequest)[keyof typeof PluginDesktopRequest]
/** What runs a dynamic app's program: Node.js or Bun, as installed on this computer. */
export const PluginServerRuntime = { Node: "node", Bun: "bun" } as const
export type PluginServerRuntime =
  (typeof PluginServerRuntime)[keyof typeof PluginServerRuntime]
/** One right an app may hold: a group of methods, whether it may read or change there, and how far it reaches. Which methods a group holds is the right each method names in manifest.json. A right to change includes reading. Without everywhere a right covers the app's own work: the chats it started and those in its project, its project's issues, and its own records. With everywhere it covers all of that kind its person has. A group with nothing that is the app's own, such as usage, reaches only everywhere. Such a right is critical: off until the person turns it on. sessions.change.everywhere includes chats whose agent has full access to this computer, and starting one so. */
export const PluginRight = {
  SessionsRead: "sessions.read",
  SessionsChange: "sessions.change",
  SessionsReadEverywhere: "sessions.read.everywhere",
  SessionsChangeEverywhere: "sessions.change.everywhere",
  IssuesRead: "issues.read",
  IssuesChange: "issues.change",
  IssuesReadEverywhere: "issues.read.everywhere",
  IssuesChangeEverywhere: "issues.change.everywhere",
  ArtifactsRead: "artifacts.read",
  ArtifactsChange: "artifacts.change",
  ArtifactsReadEverywhere: "artifacts.read.everywhere",
  ArtifactsChangeEverywhere: "artifacts.change.everywhere",
  RecordsRead: "records.read",
  RecordsChange: "records.change",
  WindowChange: "window.change",
  WindowReadEverywhere: "window.read.everywhere",
  WindowChangeEverywhere: "window.change.everywhere",
  MachinesReadEverywhere: "machines.read.everywhere",
  MachinesChangeEverywhere: "machines.change.everywhere",
  TerminalsReadEverywhere: "terminals.read.everywhere",
  TerminalsChangeEverywhere: "terminals.change.everywhere",
  SharingRead: "sharing.read",
  SharingChange: "sharing.change",
  SharingReadEverywhere: "sharing.read.everywhere",
  SharingChangeEverywhere: "sharing.change.everywhere",
  VoiceReadEverywhere: "voice.read.everywhere",
  VoiceChangeEverywhere: "voice.change.everywhere",
  UsageReadEverywhere: "usage.read.everywhere",
  UsageChangeEverywhere: "usage.change.everywhere",
  AgentsRead: "agents.read",
  AgentsChangeEverywhere: "agents.change.everywhere",
  ProjectsRead: "projects.read",
  ProjectsChange: "projects.change",
  ProjectsReadEverywhere: "projects.read.everywhere",
  ProjectsChangeEverywhere: "projects.change.everywhere",
  ComputeReadEverywhere: "compute.read.everywhere",
  ComputeChangeEverywhere: "compute.change.everywhere",
  SimulatorsReadEverywhere: "simulators.read.everywhere",
  SimulatorsChangeEverywhere: "simulators.change.everywhere",
  WorkflowsReadEverywhere: "workflows.read.everywhere",
  WorkflowsChangeEverywhere: "workflows.change.everywhere",
  MessagesReadEverywhere: "messages.read.everywhere",
  Everything: "everything",
} as const
export type PluginRight = (typeof PluginRight)[keyof typeof PluginRight]
/** Where a list of an app's records stopped. Give it back as it was answered. */
export interface PluginRecordCursor {
  /** The revision reached. */
  revision: number
  /** How many records the app had deleted. */
  deletions: number
}
/** One record an installed app keeps on this gateway. */
export interface PluginRecord {
  /** The record's key: one to 16 segments joined by `/`, unique in the app. */
  key: string
  /** The record's value, as JSON text. */
  json: string
  /** The app's revision at this write. Each write takes the next one, and none is used twice. */
  revision: number
  /** The chat whose agent wrote this revision. Absent when the app's own page wrote it. */
  sessionId?: string
}
/** Follow the app's records: each one there now, in the order they were last written, then each one as it is written. A deletion begins afresh. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. From an installed app's own connection only, as records.list. */
export interface RecordsFollowParams {
  followId: FollowId
  /** Only records whose key begins with this, whole segments ending in `/`. Absent or empty follows every record. */
  prefix?: string
  /** The place of the last change taken. Without it, or when it no longer counts, the follow begins with a fresh start. */
  after?: FollowPlace
}
/** List the app's records in the order they were last written, so that listing again after the answered cursor answers only what changed since. From an installed app's own connection only, admitted by the app_call.right policy while the person leaves records.read on; a person's connection is refused not_allowed. */
export interface RecordsListParams {
  /** Only records whose key begins with this, whole segments ending in `/`. Absent or empty lists every record. */
  prefix?: string
  /** Go on after this cursor. Absent starts at the first record. */
  after?: PluginRecordCursor
}
/** One page of an app's records. */
export interface RecordsListResult {
  /** The records, oldest write first. */
  items: PluginRecord[]
  /** Go on from here, for the next page now or for what changes later. */
  place: PluginRecordCursor
  /** Whether more records are held after this page now. */
  more: boolean
  /** The cursor given was from before a record was deleted, so this page starts from the first record: forget what earlier pages answered. */
  restarted: boolean
}
/** Read one of the app's records. From an installed app's own connection only, admitted by the app_call.right policy while the person leaves records.read on; a person's connection is refused not_allowed. */
export interface RecordsGetParams {
  /** The record's key: one to 16 segments joined by `/`, unique in the app. */
  key: string
}
/** The record held at the key. */
export interface RecordsGetResult {
  /** The record. Absent when the key holds none. */
  record?: PluginRecord
}
/** Keep a value at a key, in place of what is there. When the answer is lost, read the record to learn whether it landed. From an installed app's own connection only, admitted by the app_call.right policy while the person leaves records.change on; a person's connection is refused not_allowed. */
export interface RecordsSetParams {
  /** The record's key: one to 16 segments joined by `/`, unique in the app. */
  key: string
  /** The value, as JSON text of at most 24 KiB, so that the request fits one 64 KiB frame when each character is escaped. Refused invalid_request when it is not JSON. */
  json: string
  /** Refuse revision_moved unless the key holds this revision now; 0 means that it holds no record. Absent, nothing is expected. */
  ifRevision?: number
}
/** The record was kept. */
export interface RecordsSetResult {
  /** The app's revision at this write. Each write takes the next one, and none is used twice. */
  revision: number
}
/** Delete one of the app's records. It is in the apps audit before it happens and with its outcome. From an installed app's own connection only, admitted by the app_call.right policy while the person leaves records.change on; a person's connection is refused not_allowed. */
export interface RecordsDeleteParams {
  /** The record's key: one to 16 segments joined by `/`, unique in the app. */
  key: string
  /** Refuse revision_moved unless the key holds this revision now; 0 means that it holds no record. Absent, nothing is expected. */
  ifRevision?: number
}
/** The key holds no record now. */
export interface RecordsDeleteResult {
  /** Whether this call deleted a record. False when the key held none. */
  deleted: boolean
}
/** Why the gateway refused a record write or delete. revision_moved: the key does not hold the revision the caller expected, and nothing changed; the error's details name the revision held now (PluginRecordConflict). record_limit_reached: the app keeps 2,000 records or 16 MiB, as much as it may; delete some first. */
export const PluginRecordErrorCode = {
  RevisionMoved: "revision_moved",
  RecordLimitReached: "record_limit_reached",
} as const
export type PluginRecordErrorCode =
  (typeof PluginRecordErrorCode)[keyof typeof PluginRecordErrorCode]
/** Make the starter app package for a new app (plugins.createStarter): static, or dynamic with a server. Nothing is installed or kept. */
export interface PluginsCreateStarterParams {
  /** The app's identity: lowercase letters, digits, underscores and hyphens, starting with a letter or digit, never nessa. */
  pluginId: string
  /** The version label the package declares. */
  packageVersion: string
  /** Make a dynamic app whose program this runtime runs: a page, and a server that starts chats through @nessa/client and asks for list, read, create and send. Absent: a static app. */
  server?: PluginServerRuntime
  /** The HTML page the static app opens on, standard base64 with padding, in place of the starter's own: one HTML file made into an app. The whole package, icon and manifest included, must fit the profile, or it is refused plugin_package_too_large. Not with server or pageTransfer; a page too large for one socket frame goes as pageTransfer. */
  page?: string
  /** A complete transfer holding the page's bytes, in place of page. Not with server or page. */
  pageTransfer?: string
}
/** A verified package and its review (plugins.createStarter, plugins.getPackage, plugins.getCatalogPackage). Exactly one of package and transfer: the package inline when it fits one socket frame, otherwise a transfer holding its JSON, read with plugins.readTransfer. */
export interface PluginPackageResult {
  package?: PluginPackage
  transfer?: PluginTransfer
  review: PluginReview
}
/** Verify a package and say what it holds (plugins.review). Exactly one of package, inline, and transfer, a complete transfer holding its JSON. Nothing is installed or kept. */
export interface PluginsReviewParams {
  package?: PluginPackage
  /** A complete transfer holding the package's JSON, in place of package. */
  transfer?: string
}
/** Install a package the owner reviewed and approved (plugins.install): exactly one of package, inline, and transfer, a complete transfer holding its JSON. The gateway verifies the bytes again and installs only if their digest is the one reviewed. The app's own project starts on the gateway's default agent and a model that agent lists; when the gateway has no agent and model to give it, the install is refused unavailable before anything is kept. Setup then runs to live: the project, the app's own session, then live, each step recorded. A step that fails (for example the project limit) is answered with its refusal while the install stays at the step it reached: until setup is live the app gets no credential and no sidebar place, a retry of this request resumes it, and plugins.uninstall removes it. A gateway that runs no sessions installs the app with no project, and the app is usable there without setup. */
export interface PluginsInstallParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  package?: PluginPackage
  /** A complete transfer holding the package's JSON, in place of package. */
  transfer?: string
  /** The digest the owner was shown and approved. A package whose digest differs is refused plugin_review_stale. */
  reviewedDigest: string
  /** What the person turned off on the setup sheet, kept with the installed row in the same write. Only what the package requests counts, and what is not listed is on. Absent leaves off everything it requests that reaches everywhere. */
  turnedOff?: PluginRight[]
  /** The person left the sheet's Show in the sidebar on: the app is pinned in the same write as the installed row. Counts only for a package with a view that asks for the sidebar. Absent pins nothing. */
  mountedSidebar?: boolean
}
/** Where an installed app's setup stands. */
export interface PluginSetupView {
  /** How far setup got: row (installed), project (its project made), live (set up and ready to use). A gateway that runs no sessions has nothing more to set up, so it answers live once the app is installed. */
  step: "row" | "project" | "live"
  /** The app's own project, once made. */
  projectId?: string
  /** Who vouches for the installed version. */
  trust: PluginTrust
}
/** One installed app, with its source, version and digest. */
export interface InstalledPlugin {
  /** The app's identity: lowercase letters, digits, underscores and hyphens, starting with a letter or digit, never nessa. */
  pluginId: string
  /** The version label the package declares. */
  packageVersion: string
  /** The digest of the installed version's bytes. */
  digest: PluginDigest
  /** The domain the installed package says it comes from. Absent for a local app. */
  source?: PluginSource
  /** The pages the app shows inside Nessa, as its package declares them. Empty for a dynamic app, which opens in a window of its own. */
  views: PluginView[]
  /** What the app adds to things in Nessa, as its package declares them. Empty until its setup has finished. */
  commands: PluginCommand[]
  /** How many sessions the app keeps, archived ones included: only ones it started, never the owner's. Absent when they could not be counted. */
  sessions?: number
  /** How many of the app's sessions are running a turn now. Absent when they could not be counted. */
  running?: number
  /** Whether the app's package asks to start or change chats, so the app keeps chats of its own in its project. Absent when it does not. */
  keepsSessions?: boolean
  /** Whether this app is pinned into the desktop sidebar. */
  mountedSidebar?: boolean
  /** Where its setup stands. Absent when it could not be read. */
  setup?: PluginSetupView
}
/** Pin or unpin an installed app in the desktop sidebar (plugins.setPinned). */
export interface PluginsSetPinnedParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app's identity. */
  pluginId: string
  /** True to pin the app in the sidebar; false to unpin it. */
  sidebar: boolean
}
/** Read what one installed app asked for in Nessa and what the person turned off (plugins.getPermissions). */
export interface PluginsGetPermissionsParams {
  /** The installed app. */
  pluginId: string
}
/** An installed app's permissions in Nessa, as they stand. */
export interface PluginsGetPermissionsResult {
  /** What the installed package asks for, in a fixed order. Empty for an app that asks for nothing. */
  requested: PluginRight[]
  /** Which of those the person turned off. */
  turnedOff: PluginRight[]
}
/** Turn one of an installed app's permissions off, or back on, from its settings (plugins.setPermission). The app's live credentials are revoked, so the next one issued holds only what is on; nothing is asked again. */
export interface PluginsSetPermissionParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The installed app. */
  pluginId: string
  /** The permission to turn off or on. */
  permission: PluginRight
  /** true turns it back on; false turns it off. */
  on: boolean
}
/** Where the app's setup stands after plugins.setPermission. */
export interface PluginsSetPermissionResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Every permission now turned off. */
  turnedOff: PluginRight[]
}
/** The updated installed app after plugins.setPinned. */
export interface PluginsSetPinnedResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  plugin: InstalledPlugin
}
/** The app plugins.install installed. */
export interface PluginsInstallResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  plugin: InstalledPlugin
}
/** Update an installed app to another version of it (plugins.update): exactly one of package and transfer, a complete transfer holding its JSON; the package names the app. Without reviewedDigest the gateway decides from Cedar's app_version.installOnCheck and what the version asks for: a version made by Nessa or approved by the team, of an app installed as one, that asks for nothing the installed version did not ask for, installs on its check alone; any other version, and every local app's, is not installed and the answer carries its review to show on the setup sheet again. With reviewedDigest the person approved that sheet: the version installs only if its digest is the one reviewed, with turnedOff as what the person left off. Either way an installed update revokes the app's credentials and stops its running chats first, keeps the app's project, its setup and its install, bumps the generation, and is recorded. A blocked version is refused plugin_blocked before anything is recorded. An app whose setup is not live is refused plugin_not_installed. */
export interface PluginsUpdateParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  package?: PluginPackage
  /** A complete transfer holding the package's JSON, in place of package. */
  transfer?: string
  /** The digest the person was shown on the setup sheet and approved. Absent asks the gateway whether the version installs on its check alone. A package whose digest differs is refused plugin_review_stale. */
  reviewedDigest?: string
  /** With reviewedDigest, what the person left off on the setup sheet. Only what the version requests counts, and what is not listed is on. Absent keeps what was off, and leaves off what the version newly requests that reaches everywhere, unless a right that stays on already gives it. Without reviewedDigest it is refused as invalid_request: what was off stays off. */
  turnedOff?: PluginRight[]
}
/** What plugins.update did: app when the version was installed; otherwise the version asks again, and turnedOff names what is off unless the person says otherwise, so the setup sheet opens with them off, and added names what it asks for the first time. */
export interface PluginsUpdateResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  review: PluginReview
  plugin?: InstalledPlugin
  /** When the version asks again, what is off unless the person says otherwise: what they turned off that it still requests, and what it newly requests that reaches everywhere, unless a right that stays on already gives it. */
  turnedOff?: PluginRight[]
  /** When the version asks again, what it requests that the installed version did not. */
  added?: PluginRight[]
}
/** Every installed app, in identity order (plugins.list). An empty list means none is installed. */
export interface PluginsListResult {
  /** The installed apps. */
  items: InstalledPlugin[]
}
/** Read one installed app's verified package, to render it (plugins.getPackage). */
export interface PluginsGetPackageParams {
  /** The app's identity: lowercase letters, digits, underscores and hyphens, starting with a letter or digit, never nessa. */
  pluginId: string
}
/** One version the person could add, or update an installed app to (plugins.listCatalog): made by Nessa, or approved by this gateway's admins. */
export interface PluginCatalogueEntry {
  /** The app's identity: lowercase letters, digits, underscores and hyphens, starting with a letter or digit, never nessa. */
  pluginId: string
  /** What the app is called: the shipped name for a version made by Nessa, its app id for a team's version. */
  name: string
  /** The version label the package declares. */
  packageVersion: string
  /** The digest of the version's bytes. plugins.getCatalogPackage and plugins.install name the version by it. */
  digest: PluginDigest
  /** What the app does, for a version made by Nessa. Absent for a team's version, whose manifest has no such field. */
  description?: string
  /** Who vouches for the version, as Cedar answers it now. A version Cedar answers blocked is not listed. */
  trust: PluginCatalogueTrust
  /** What the version asks to do in Nessa, in a fixed order. */
  requestedCapabilities: PluginRight[]
  /** What the version asks for on this computer, in a fixed order. */
  desktop: PluginDesktopRequest[]
  /** The digest of the installed version this one updates (plugins.update). Absent for an app that is not installed, which this version would add (plugins.install). */
  replaces?: PluginDigest
}
/** Why a version is on offer: made by Nessa, or approved by your team. */
export const PluginCatalogueTrust = { Nessa: "nessa", Team: "team" } as const
export type PluginCatalogueTrust =
  (typeof PluginCatalogueTrust)[keyof typeof PluginCatalogueTrust]
/** The versions the person could add or update to (plugins.listCatalog): those compiled into Nessa and those this gateway's admins approved, sorted by name then version, each version once (one both shipped and approved is Nessa's), none Cedar answers blocked, and none of an installed app but the shipped version it updates to, which names what it replaces. Empty means nothing to add or update. */
export interface PluginsListCatalogResult {
  /** The versions on offer. */
  items: PluginCatalogueEntry[]
}
/** Read one version plugins.listCatalog lists, to review it on the setup sheet (plugins.getCatalogPackage). A version not listed now is refused plugin_not_installed. Installing it is plugins.install with these bytes and the reviewed digest. */
export interface PluginsGetCatalogPackageParams {
  /** The app's identity: lowercase letters, digits, underscores and hyphens, starting with a letter or digit, never nessa. */
  pluginId: string
  /** The listed version's digest. */
  digest: PluginDigest
}
/** The lowercase hex SHA-256 of a package's exact manifest bytes, which declare every file's size and digest: it names the version's bytes. */
export type PluginDigest = string
/** The domain a package says it comes from (its manifest's source): two or more lowercase labels of letters, digits and inner hyphens, joined by dots, at most 253 bytes. */
export type PluginSource = string
/** An organization admin approves one version of an app, named by its app and the digest of its bytes, or withdraws that approval (plugins.setVersionApproved). Approving uploads the version: exactly one of package, inline, and transfer, a complete transfer holding its JSON, verified as plugins.review verifies; bytes whose app or digest are not pluginId and digest are refused plugin_review_stale and nothing is kept. The gateway keeps the verified bytes with the approval, and plugins.listCatalog offers them under From your team. Withdrawing names neither and removes the approval and its bytes. A package whose manifest names no source is refused plugin_source_missing: the team vouches only for versions it could also block. An approval plugins.listCatalog could not answer in one frame is refused plugin_rule_limit_reached. Cedar decides who may, and Cedar decides from the approvals which versions the team vouches for: an approved version reviews as team unless its source is blocked. An installed app keeps the trust it was installed under. */
export interface PluginsSetVersionApprovedParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app's identity: lowercase letters, digits, underscores and hyphens, starting with a letter or digit, never nessa. */
  pluginId: string
  /** The digest of the version's bytes, as plugins.review answers it. */
  digest: PluginDigest
  /** true approves the version, false withdraws its approval. */
  approved: boolean
  /** The version's bytes, inline, when approving. Not with transfer, and never when withdrawing. */
  package?: PluginPackage
  /** A complete transfer holding the version's JSON, in place of package, when approving. */
  transfer?: string
}
/** What plugins.setVersionApproved did. changed is false when the version already stood as asked. */
export interface PluginsSetVersionApprovedResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Whether the approval changed. */
  changed: boolean
}
/** An organization admin blocks every app whose source is this domain or lies under it, or lifts that block (plugins.setSourceBlocked). Cedar decides who may, and Cedar decides from the blocks which versions may be installed. A block ends each installed app it now refuses through the same teardown as plugins.uninstall, recorded with the block as its cause; an app whose teardown failed is ended by a retry. A finished request asked again is answered as it was and changes nothing, even after the rule changed. */
export interface PluginsSetSourceBlockedParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The domain to block or unblock; every source under it is covered. */
  source: PluginSource
  /** true blocks the domain, false lifts the block. */
  blocked: boolean
}
/** What plugins.setSourceBlocked did: the apps it ended, in identity order. Empty when it lifted a block or no installed app came from the domain. */
export interface PluginsSetSourceBlockedResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The apps the request ended, over all its tries, in identity order. */
  ended: string[]
}
/** Remove one installed app and every file it holds (plugins.uninstall). Other apps are untouched. */
export interface PluginsUninstallParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app's identity: lowercase letters, digits, underscores and hyphens, starting with a letter or digit, never nessa. */
  pluginId: string
}
/** The app plugins.uninstall removed. */
export interface PluginsUninstallResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app's identity: lowercase letters, digits, underscores and hyphens, starting with a letter or digit, never nessa. */
  pluginId: string
}
/** Issue the credential an installed app signs in with (plugins.issueCredential). It holds exactly the capabilities the installed package requests, and it ends any credential issued to that app before, in the same step. With a digest it is issued only for that version, so a program is never handed the sign-in of the version after it. */
export interface PluginsIssueCredentialParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app's identity: lowercase letters, digits, underscores and hyphens, starting with a letter or digit, never nessa. */
  pluginId: string
  /** The version the sign-in is for. Another version installed is refused plugin_review_stale, and nothing is issued or revoked. Absent means the installed version. */
  digest?: string
}
/** The credential plugins.issueCredential issued. The secret is answered only here, once: a retry of the same request is refused plugin_credential_conflict. */
export interface PluginsIssueCredentialResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app's identity. */
  pluginId: string
  /** The issued credential's id. */
  credentialId: string
  /** The bearer credential the app passes to connection.authenticate. Keep it secret. */
  credential: string
  /** When the credential stops working, in Unix seconds. */
  expiresAtSeconds: number
  /** What the credential lets the app do, in a fixed order. */
  capabilities: PluginRight[]
}
/** Revoke every credential issued to one app (plugins.revokeCredentials). A connection signed in with one is ended at its next request. plugins.uninstall does this too. */
export interface PluginsRevokeCredentialsParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app's identity. */
  pluginId: string
}
/** How many live credentials plugins.revokeCredentials revoked. Zero when the app held none. */
export interface PluginsRevokeCredentialsResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app's identity. */
  pluginId: string
  /** Live credentials revoked. */
  revoked: number
}
/** Stop every running session one installed app started (plugins.stopSessions). Each ends stopped, as when Stop is pressed in it. The app keeps its credential and may start more; plugins.revokeCredentials and plugins.uninstall stop them too. */
export interface PluginsStopSessionsParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app's identity. */
  pluginId: string
}
/** How many of the app's sessions plugins.stopSessions stopped. Zero when none was running. */
export interface PluginsStopSessionsResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The app's identity. */
  pluginId: string
  /** Sessions stopped. */
  stopped: number
}
/** Bytes the gateway holds for one socket connection in place of a package or page too large for one frame: an upload made with plugins.beginTransfer and plugins.writeTransfer, or an answer of plugins.createStarter or plugins.getPackage. Only the connection that made it can name it. It is used once: the method that names it, or the read of its last range, ends it. One never used ends 10 minutes after it was last touched, when its connection closes, or when the gateway restarts; send the bytes again then. */
export interface PluginTransfer {
  /** The transfer's id. */
  transferId: string
  /** Exact length of the held bytes. */
  size: number
  /** Lowercase hex SHA-256 of the held bytes. It proves only that they arrived whole; the package's own review digest is what an install checks. */
  digest: string
}
/** Begin sending bytes too large for one socket frame (plugins.beginTransfer): the JSON of an PluginPackage for plugins.review or plugins.install, or an HTML page for plugins.createStarter. At most 8 transfers are held across the gateway at once, so a begin past that is refused plugin_transfer_limit_reached. Bytes larger than any package the profile allows are refused plugin_package_too_large. */
export interface PluginsBeginTransferParams {
  /** Exact length of the bytes to send. */
  size: number
  /** Lowercase hex SHA-256 of the bytes to send. The last part is checked against it. */
  digest: string
}
/** The transfer plugins.beginTransfer opened. */
export interface PluginsBeginTransferResult {
  /** The transfer's id, for plugins.writeTransfer and then the method that uses the bytes. */
  transferId: string
}
/** Send one part of a transfer (plugins.writeTransfer). Parts go in order, each starting where the last ended; the one marked last checks the whole against the begin's size and digest. A part at any other offset, more bytes than declared, or a last part whose size or digest differs is refused plugin_transfer_mismatch and ends the transfer: begin again. A part after the last is refused plugin_transfer_mismatch and changes nothing. */
export interface PluginsWriteTransferParams {
  /** The transfer plugins.beginTransfer opened. */
  transferId: string
  /** First byte of this part: 0 for the first, then the bytes of every part before it. */
  offset: number
  /** This part's bytes, standard base64 with padding: at most 32768 bytes. Only a last part may be empty. */
  data: string
  /** Whether this part ends the transfer. */
  last: boolean
}
/** How much of the transfer the gateway has taken. */
export interface PluginsWriteTransferResult {
  /** Bytes taken so far: where the next part starts. After the last part, the whole size. */
  received: number
  /** Whether the last part was taken and the whole matched its size and digest, so the transfer can be used. */
  complete: boolean
}
/** Read one range of a complete transfer (plugins.readTransfer), as an plugins.createStarter or plugins.getPackage answer names it. Read the whole range by range and check its size and digest. The range that reaches its end ends the transfer. */
export interface PluginsReadTransferParams {
  /** The transfer to read. */
  transferId: string
  /** First byte to read. */
  offset: number
  /** The most bytes to answer. */
  maxBytes: number
}
/** One range of a transfer's bytes. Empty at or past the end. */
export interface PluginsReadTransferResult {
  /** First byte of data. */
  offset: number
  /** The bytes, standard base64 with padding. */
  data: string
}
/** Why the gateway refused an apps method. not_supported: this gateway keeps no installed apps. plugin_package_invalid: the package's manifest or files do not verify. plugin_package_too_large: the package is larger than the 2 MiB, 8-file profile. plugin_review_stale: the package's digest is not the one reviewed, so nothing was installed, or the bytes plugins.setVersionApproved was given are not the app and digest it names, so nothing was kept. plugin_exists: an app with that identity is installed, or was only half removed; uninstall it first. plugin_limit_reached: 256 apps are installed, as many as plugins.list lists, or one more would make plugins.list's answer larger than one frame; uninstall one first. plugin_not_installed: no app with that identity is installed, or its removal began and has not finished (uninstall it again), or plugins.getCatalogPackage names a version plugins.listCatalog does not list. unavailable: the installed-app store could not be read or changed; what was kept still is. audit_unavailable: a record of the change could not be written. A change whose first record failed was not made; one whose later record failed may stand (an approval plugins.setVersionApproved stored; a block plugins.setSourceBlocked stored and the apps it ended; an app plugins.uninstall removed), so read what is kept before asking again. plugin_requests_nothing: the installed package requests no capability, or the person turned off every one it requests, so it has nothing to sign in for and runs without a credential. plugin_credential_conflict: this request already issued a credential, whose secret is not answered twice; issue again with a new request id. unavailable: the credential store could not issue or revoke; nothing was issued. unavailable: the app's sessions could not be counted, stopped or deleted; a revoke still stands, and an uninstall left the app installed, so ask again. plugin_transfer_not_found: no transfer with that id is held for this connection: it never existed, ended, expired, or another connection made it. plugin_transfer_mismatch: a part was out of order or the bytes were not the size and digest begun; the transfer ended, so begin again. plugin_transfer_limit_reached: as many transfers are held as the gateway, or this connection, keeps; try again when one ends. plugin_blocked: the team blocked the domain this version comes from, so it can't be installed, set up or issued a credential. plugin_rule_limit_reached: 256 versions are approved or 256 domains blocked, as many as the gateway keeps, or one more approval would make plugins.listCatalog's answer larger than one frame; remove one first. plugin_source_missing: plugins.setVersionApproved was given a package whose manifest names no source, a local app the team can't vouch for; nothing was kept. request_reused: plugins.setSourceBlocked was given a request id already used for another domain or answer, or one that never finished and whose rule another change has replaced since; nothing was changed, so ask again with a new request id. plugin_permission_not_requested: plugins.setPermission named a permission the installed package does not ask for; nothing was changed. */
export const PluginErrorCode = {
  NotSupported: "not_supported",
  PluginPackageInvalid: "plugin_package_invalid",
  PluginPackageTooLarge: "plugin_package_too_large",
  PluginReviewStale: "plugin_review_stale",
  PluginExists: "plugin_exists",
  PluginLimitReached: "plugin_limit_reached",
  PluginNotInstalled: "plugin_not_installed",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
  PluginRequestsNothing: "plugin_requests_nothing",
  PluginCredentialConflict: "plugin_credential_conflict",
  PluginTransferNotFound: "plugin_transfer_not_found",
  PluginTransferMismatch: "plugin_transfer_mismatch",
  PluginTransferLimitReached: "plugin_transfer_limit_reached",
  PluginBlocked: "plugin_blocked",
  PluginRuleLimitReached: "plugin_rule_limit_reached",
  PluginSourceMissing: "plugin_source_missing",
  RequestReused: "request_reused",
  PluginPermissionNotRequested: "plugin_permission_not_requested",
} as const
export type PluginErrorCode = (typeof PluginErrorCode)[keyof typeof PluginErrorCode]
/** Wire input for mcpServers.revoke: fence the remote server id at the listed revision. Local sessions of that server are closed. The result keeps drain, secret deletion, remote observation and evidence apart; an incomplete revoke is not reported as settled. */
export interface McpServersRevokeParams {
  /** The revision the caller last listed. */
  ifRevision: string
  /** The remote server's durable id. */
  mcpServerId: string
}
/** Result of mcpServers.revoke. settled is true only after the local drain, secret deletion, remote observation and required evidence all finished. An incomplete result stays incomplete. */
export interface McpServersRevokeResult {
  /** Whether revoke finished. */
  settled: boolean
  /** Whether local sessions of this server were closed. */
  localDrained: boolean
  /** Whether the private token is gone. */
  secretDeleted: boolean
  /** What the authorization server did, when that was observed. */
  remoteObservation?: McpRemoteObservation
  /** Whether the outcome record was acknowledged. */
  evidenceAcknowledged: boolean
}
/** Attached to a refusal coded mcp_server_authorization_held. The configuration file was written. The live set was not replaced, because the previous token binding could not be fenced. */
export interface McpServersAuthorizationHeldDetails {
  /** Whether the configuration file was written. True: it was, and the live set still has the previous URL. */
  applied: boolean
}
/** Result of mcpServers.list: the stored servers and the revision a save or remove must name. */
export interface McpServersListResult {
  /** Includes the complete server configuration at this revision. A configuration that cannot fit produces an error. */
  complete: true
  /** A digest of the stored server list, keyed with a secret this gateway process mints at start: compare for equality only, and list again after a restart, since the same list has another revision then. A save or remove naming any other revision is refused mcp_config_moved. */
  revision: string
  /** The stored servers in stored order, then the managed one. */
  items: McpServerListEntry[]
}
/** One variable a saved server is given. */
export interface McpServerEnvEntry {
  /** The variable's name: ASCII letters, digits and _, 1 to x-mcpServerRules.environmentNameMaxBytes bytes, not starting with a digit. NESSA_MCP_SESSION is reserved. */
  name: string
  /** Its value, or null to keep the value stored for this name on the server being saved, only when the save launches that server as stored apart from the kept values: the same command and args, and the same variable names, each other one null or given its stored value. A save that changes anything else (the command, an argument, a variable added, left out or given another value) must give every value again. Required: an entry without value is refused invalid_request, so leaving it out never keeps a value by accident. A null for a name with no stored value is refused mcp_server_invalid (environment_value_missing). */
  value: string | null
}
/** A server as mcpServers.save stores it. kind stdio requires command, args and env, and refuses url. kind remote requires url, and refuses command, args and env. A remote save cannot choose the stored id. */
export interface McpServerInput {
  /** How the server is reached. */
  kind: McpServerKind
  /** Its name: ASCII letters, digits, - and _, 1 to x-mcpServerRules.nameMaxBytes bytes, without __ and not starting or ending with _. nessa is reserved. */
  name: string
  /** The absolute path of its executable. */
  command?: string
  /** Its arguments, in order: at most x-mcpServerRules.maxArgs, each at most x-mcpServerRules.argMaxBytes bytes. Never put credentials here; use env. */
  args?: string[]
  /** Every variable it is given over the gateway's own, each name once; they are stored, and listed, sorted by name whatever order they are given in. A stored variable left out is removed. */
  env?: McpServerEnvEntry[]
  /** Whether new sessions are given it. */
  enabled: boolean
  /** The remote endpoint. Required when kind is remote, and refused when kind is stdio. The gateway checks it; this field does not restate that rule. */
  url?: string
}
/** Wire input for mcpServers.save: store a server, adding it or replacing the one under its name, or renaming the one under previousName, in one write. */
export interface McpServersSaveParams {
  /** The revision the caller last listed. */
  ifRevision: string
  /** The name the server is stored under now, when it is being renamed. Unknown: mcp_server_not_found. */
  previousName?: string
  /** The server as it should be stored. */
  server: McpServerInput
}
/** Wire input for mcpServers.delete: take a stored server out of the configuration. */
export interface McpServersDeleteParams {
  /** The revision the caller last listed. */
  ifRevision: string
  /** The stored server's name. Unknown: mcp_server_not_found. */
  name: string
}
/** Result of mcpServers.save and mcpServers.delete: the published configuration's revision. New sessions get the new server set; running ones keep theirs. */
export interface McpServersWriteResult {
  /** The stored server list's revision now, for this gateway process. */
  revision: string
  /** Whether new sessions get the stored list as now written. False when the gateway is stopping (the next start reads the file), or when a remove left a list edited by hand still past a bound (more servers than x-mcpServerRules.maxServers, or one that breaks a rule): the removed server is out of the live set all the same, and the rest stay as they were until a change brings the list within its bounds. */
  live: boolean
}
/** Why a saved server, or a stored one inspected, is invalid. The numbers are x-mcpServerRules, which the gateway's own rules publish. too_many: more than maxServers servers, the managed one included. duplicate_name: another server has the name. name: not 1 to nameMaxBytes bytes of ASCII letters, digits, - and _, holds __, or starts or ends with _. command: not an absolute UTF-8 path. arguments: more than maxArgs, or one over argMaxBytes bytes or holding NUL. environment_name: a variable name that is not ASCII letters, digits and _ (1 to environmentNameMaxBytes bytes, not starting with a digit). reserved_environment_name: NESSA_MCP_SESSION. environment_value: a value holding NUL. environment_value_missing: a null value for a name with no stored value, or in a save that changes anything else the server is launched with. environment_name_repeated: a variable given twice, which is said before a value missing. url: a remote endpoint that is not https, and not http on an explicit loopback host, or that carries userinfo or a fragment. duplicate_server_id: two remote servers are stored with one id. */
export const McpServerProblemCode = {
  TooMany: "too_many",
  DuplicateName: "duplicate_name",
  Name: "name",
  Command: "command",
  Arguments: "arguments",
  EnvironmentName: "environment_name",
  ReservedEnvironmentName: "reserved_environment_name",
  EnvironmentValue: "environment_value",
  EnvironmentValueMissing: "environment_value_missing",
  EnvironmentNameRepeated: "environment_name_repeated",
  Url: "url",
  DuplicateServerId: "duplicate_server_id",
} as const
export type McpServerProblemCode =
  (typeof McpServerProblemCode)[keyof typeof McpServerProblemCode]
/** Attached to a refusal coded mcp_server_invalid. */
export interface McpServersInvalidDetails {
  /** What is wrong. */
  problem: McpServerProblemCode
  /** The server the problem is about, as it is stored or was asked to be saved: present for every problem but too_many, so an entry added to config.json by hand is named. */
  server?: string
  /** The variable the problem is about, for environment_name, reserved_environment_name, environment_value, environment_value_missing and environment_name_repeated; for environment_name, any byte of it that is not UTF-8 replaced. Never a value. */
  name?: string
}
/** Attached to a refusal coded mcp_config_moved. */
export interface McpServersRevisionConflictDetails {
  /** The stored revision now; list again before retrying. */
  revision: string
}
/** Attached to a refusal coded audit_unavailable from an mcpServers method. Nothing is rolled back; mcpServers.list shows where things stand. */
export interface McpServersAuditUnavailableDetails {
  /** For mcpServers.save and mcpServers.delete: whether the change was published all the same; the live set may not have been replaced if the gateway is stopping. For mcpServers.check: whether the server was started — or its launch had begun, when the work failed unexpectedly after that. For mcpServers.authorize: always false, because no consent began; the sign-in there was may have been given up. */
  applied: boolean
  /** What the request would have been answered had its record been written: the refusal or failure that stopped it, or mcp_config_unavailable for a change published but not made durable. Absent when nothing stopped it, or when the first record could not be written and nothing was done. Never audit_unavailable. */
  code?: McpServersErrorCode
}
/** Attached to a refusal coded mcp_config_too_large that answers mcpServers.list: the stored list would not fit one frame (an entry added to config.json by hand). mcpServers.delete by name, naming this revision, still works, and is how the list is made to fit again. */
export interface McpServersConfigTooLargeDetails {
  /** The stored revision, as mcpServers.list would have answered it. */
  revision: string
}
/** Attached to a refusal coded mcp_config_unavailable. mcpServers.list shows where things stand. */
export interface McpServersStorageUnavailableDetails {
  /** true: the change was published — config.json replaced, and the live set followed as far as it could (replaced, withdrawn, or kept during shutdown or when the list is past a bound); list again to see the current state — but its directory could not be synced, so a crash could still lose it; its outcome record says durable false. false: nothing was written, applied or started. */
  applied: boolean
}
/** Wire input for mcpServers.check: start the stored server under name once, outside any session, list what it offers, then stop it. A server turned off can be inspected; a server not yet saved cannot. At most x-mcpServerInspect.maxConcurrent run at once, each within x-mcpServerInspect.deadlineMs. */
export interface McpServersCheckParams {
  /** The stored server's name. Unknown: mcp_server_not_found; nessa: mcp_server_reserved_name. */
  name: string
}
/** Which bound left an inspection incomplete. tools: the server listed more than x-mcpServerInspect.maxToolPages pages, or more tools than the gateway reads from one server; the rest are not listed. ui: more distinct UI resources than x-mcpServerInspect.maxUiReads; tools past it are listed without ui. bytes: the answer would pass 64 KiB; tools were dropped from the end until it fits. stopping: the gateway began to stop after the server was started; the reading was dropped and the server's process group killed, and tools is empty. */
export const McpServersInspectCut = {
  Tools: "tools",
  Ui: "ui",
  Bytes: "bytes",
  Stopping: "stopping",
} as const
export type McpServersInspectCut =
  (typeof McpServersInspectCut)[keyof typeof McpServersInspectCut]
/** A tool's MCP App as the server declares it: the resource, and the CSP and permissions it asks for, read as mcpApps.getResource reads them. */
export interface McpInspectedUi {
  /** The ui:// resource the tool declares. */
  uri: string
  /** The CSP the app asks for. */
  csp: McpUiCsp
  /** What the app asks of the host. */
  permissions: McpUiPermissions
}
/** One tool a server lists, as mcpServers.check reports it. */
export interface McpInspectedTool {
  /** The tool's name on the server. */
  name: string
  /** annotations.readOnlyHint, when the server gives it as a boolean. */
  readOnlyHint?: boolean
  /** annotations.destructiveHint, when the server gives it as a boolean. */
  destructiveHint?: boolean
  /** Its MCP App, when it declares one and it was read. */
  ui?: McpInspectedUi
}
/** Result of mcpServers.check: the tools the server listed, with each MCP App's CSP and permissions. The server has been stopped and its process group killed before this is answered. */
export interface McpServersCheckResult {
  /** Whether every tool and UI the server offered is here. */
  complete: boolean
  /** Which bound left it incomplete; present exactly when complete is false. */
  cut?: McpServersInspectCut
  /** The tools, in the server's order. */
  tools: McpInspectedTool[]
}
/** Why the gateway refused an mcpServers method it dispatched. not_supported: this gateway holds no live MCP server set to manage (not Unix, no agents configured, or MCP off this run because its relay socket could not be bound, a path was not UTF-8, or no key for its configuration digests could be drawn). mcp_server_invalid: the saved server or the resulting set breaks a rule; or, for mcpServers.check, the stored server does (an entry added to config.json by hand), and it was not started (details: McpServersInvalidDetails). mcp_server_reserved_name: the request names nessa, Nessa's own server. mcp_server_not_found: no server is stored under the name. mcp_config_moved: the stored list changed since the caller's revision (details: McpServersRevisionConflictDetails). busy: another change held config.json's lock too long, and nothing was written; or, for mcpServers.check, x-mcpServerInspect.maxConcurrent inspections are running already, and nothing was started. mcp_config_invalid: config.json does not parse, as it is or as it would be written (a stored server name past x-mcpServerRules.nameMaxBytes among it, so every request naming a stored server fits one frame). It is never repaired. mcp_config_too_large: the result would pass 64 KiB as written, which is pretty-printed or, when only that fits, compact; or, for mcpServers.save, the resulting mcpServers.list answer would not fit one frame for the longest request id, and nothing was written (a remove is never refused for that); or, for mcpServers.list, the stored list would not fit one frame (details: McpServersConfigTooLargeDetails), or config.json itself passes 64 KiB (no details). mcp_config_unavailable (details: McpServersStorageUnavailableDetails): config.json could not be read, locked or published, or the work failed unexpectedly before it published or before the inspected server's launch began — its outcome recorded failed, panicked — and the stored file and the live set are unchanged (applied false); or the change was published, and the live set followed as far as it could (replaced, withdrawn, or kept during shutdown or when the list is past a bound), but config.json's directory could not be synced, so the change may not survive a crash (applied true); list again to see the current state. mcp_server_stopping: the gateway is stopping, and nothing was started or written: the request came after shutdown began, and nothing was recorded; or, for mcpServers.check, shutdown began before the server was started, or the MCP client refused to start it, as the inspection's outcome record says (stopping, started false). Changes admitted before shutdown finish, and are recorded, before the gateway stops its MCP servers; an inspection already started is cut instead (McpServersInspectCut stopping). audit_unavailable: a record of the change or inspection could not be made durable, or the work failed unexpectedly after the change was published or the server's launch began, so no outcome was recorded (details: McpServersAuditUnavailableDetails). The mcp_server_ codes answer mcpServers.check, whose server was stopped on each: mcp_server_start_failed, its process could not be launched (a missing command among them); mcp_server_timed_out, it did not finish within x-mcpServerInspect.deadlineMs, or did not answer a request in time; mcp_server_gone, it ended before it answered; mcp_server_malformed, it answered something that is not MCP, or a UI resource that is not an MCP App within its bounds; mcp_server_remote_error, it answered a request with a JSON-RPC error (details: McpRemoteErrorDetails). mcp_server_unreachable, a remote endpoint could not be reached and nothing was retained. mcp_server_unauthorized, the endpoint refused the caller; the answer carries no token. mcp_server_insufficient_scope, the caller's scope was not enough and the call was not retried. mcp_server_connection_collision, another opening already holds that upstream session id, and this inspection did not delete it. mcp_server_authorization_held (details: McpServersAuthorizationHeldDetails): a save or remove wrote config.json, and the live set was not replaced because the previous remote token could not be fenced; applied is true. unavailable: this platform has no private token writer, so authorize did not start. mcp_server_registration_unsupported: the authorization server does not offer dynamic client registration. mcp_server_discovery_failed: discovery, the callback, or the token exchange was refused, and no token was stored. mcp_server_authorization_incomplete: an exchange or refresh was sent and its result was not retained, so the token is fenced until authorize is repeated. */
export const McpServersErrorCode = {
  NotSupported: "not_supported",
  McpServerInvalid: "mcp_server_invalid",
  McpServerReservedName: "mcp_server_reserved_name",
  McpServerNotFound: "mcp_server_not_found",
  McpConfigMoved: "mcp_config_moved",
  Busy: "busy",
  McpConfigInvalid: "mcp_config_invalid",
  McpConfigTooLarge: "mcp_config_too_large",
  McpConfigUnavailable: "mcp_config_unavailable",
  AuditUnavailable: "audit_unavailable",
  McpServerStopping: "mcp_server_stopping",
  McpServerStartFailed: "mcp_server_start_failed",
  McpServerTimedOut: "mcp_server_timed_out",
  McpServerGone: "mcp_server_gone",
  McpServerMalformed: "mcp_server_malformed",
  McpServerRemoteError: "mcp_server_remote_error",
  McpServerUnreachable: "mcp_server_unreachable",
  McpServerUnauthorized: "mcp_server_unauthorized",
  McpServerInsufficientScope: "mcp_server_insufficient_scope",
  McpServerConnectionCollision: "mcp_server_connection_collision",
  McpServerAuthorizationHeld: "mcp_server_authorization_held",
  Unavailable: "unavailable",
  McpServerRegistrationUnsupported: "mcp_server_registration_unsupported",
  McpServerDiscoveryFailed: "mcp_server_discovery_failed",
  McpServerAuthorizationIncomplete: "mcp_server_authorization_incomplete",
} as const
export type McpServersErrorCode =
  (typeof McpServersErrorCode)[keyof typeof McpServersErrorCode]
/** Select the configured project binding for a supervised handshake. */
export interface ProviderProjectBinding {
  /** The project on the caller's personal board. */
  projectId: string
  /** Public registration identifier configured on this gateway. It cannot select a program or scope. */
  providerId: string
}
/** Request done for a version of a provider issue. A repeat checks the receipt. */
export interface IssueProvidersCloseIssueParams {
  projectId: string
  ifSourceRevision: number
  issueId: string
  closeToken: string
}
export const ProviderCloseOutcome = {
  Applied: "applied",
  Conflict: "conflict",
  Unknown: "unknown",
  Unapplied: "unapplied",
} as const
export type ProviderCloseOutcome =
  (typeof ProviderCloseOutcome)[keyof typeof ProviderCloseOutcome]
/** Reconcile unknown outcomes upstream. Sync to refresh the board. */
export interface IssueProvidersCloseIssueResult {
  outcome: ProviderCloseOutcome
}
/** Check one registration without changing the board source. */
export interface IssueProvidersCheckParams {
  /** Required for a project-bound registration. Omit for an unbound registration. */
  binding?: ProviderProjectBinding
}
/** The result of a single supervised issue provider handshake. This conveys no authorization to read or sync. */
export interface IssueProvidersCheckResult {
  /** The configured provider reported read support for a shareable scope. */
  readable: boolean
}
/** The GitHub account a sign-in belongs to. */
export interface GithubAccount {
  /** GitHub's numeric id for the account, which never changes. */
  id: number
  /** The account's login, which can change. */
  login: string
}
/** Where the gateway's GitHub sign-in stands. signed_out: no token is held, and agents are given none. connecting: a code is waiting for the person to enter it on GitHub. connected: a token is held and every agent opened from now on is given it. */
export const GithubConnectState = {
  SignedOut: "signed_out",
  Connecting: "connecting",
  Connected: "connected",
} as const
export type GithubConnectState =
  (typeof GithubConnectState)[keyof typeof GithubConnectState]
/** Why the latest sign-in ended without signing in. expired: the code ran out before it was entered. denied: the person refused it on GitHub. cancelled: it was cancelled here. rejected: GitHub refused the Nessa app itself. unreachable: GitHub could not be reached. store_unavailable: the token could not be kept, or a kept one could not be read at startup. audit_unavailable: its record could not be kept, so the token was dropped. */
export const GithubConnectEnd = {
  Expired: "expired",
  Denied: "denied",
  Cancelled: "cancelled",
  Rejected: "rejected",
  Unreachable: "unreachable",
  StoreUnavailable: "store_unavailable",
  AuditUnavailable: "audit_unavailable",
} as const
export type GithubConnectEnd = (typeof GithubConnectEnd)[keyof typeof GithubConnectEnd]
/** The code a sign-in waits for. */
export interface GithubCode {
  /** What the person enters on GitHub. */
  userCode: string
  /** Where they enter it. */
  verificationUri: string
  /** Whole seconds left before the code expires, when this was answered. */
  expiresInSeconds: number
}
/** Live delivery is opted in for this gateway's signed-in GitHub account. Gaps report expired catch-up history; they are not acknowledged automatically. */
export interface GithubLiveEvents {
  enabled: boolean
  repositories: number
  gaps: number
}
export interface GithubSetLiveEventsParams {
  enabled: boolean
  /** Explicit acknowledgement of missing history, continue within retained events. */
  acceptGaps?: boolean
}
/** Result of github.getStatus, github.connect, github.cancelConnect and github.disconnect: where the gateway's GitHub sign-in stands now. The gateway signs in through the Nessa GitHub App with the device flow, keeps the token in its passphrase-protected local vault, and gives it to each agent it opens from then on as GH_TOKEN and a git credential helper for https://github.com. */
export interface GithubConnection {
  /** Where the sign-in stands. */
  state: GithubConnectState
  /** Present when this build stage has a live relay configured. */
  liveEvents?: GithubLiveEvents
  /** Present exactly when connected. */
  account?: GithubAccount
  /** Present exactly when connecting. */
  code?: GithubCode
  /** When signed out: why the latest sign-in ended, until another starts. Absent when there was none, or after a disconnect. */
  last?: GithubConnectEnd
  /** The gateway could not keep the last change in its audit, and that change still stands. With last: how the attempt ended. Connected: a sign-out that failed. Signed out with no last: the sign-out. Absent when it is on record, and with last audit_unavailable, which already says so. */
  unrecorded?: true
  /** Where the person chooses the repositories the Nessa app may use. A token reaches only those. */
  installUrl: string
}
/** Why the gateway refused a github method. not_supported: this gateway signs in to nothing (no agents run here). github_unreachable: github.connect could not reach GitHub for a code; nothing started. github_rejected: GitHub refused the Nessa app and nothing started, or refused what this person asked of a repository and nothing changed. unavailable: the encrypted local vault could not complete the requested sign-in operation; a sign-in that was held is still held. audit_unavailable: a record could not be kept; before a change nothing changed, and after github.disconnect deleted the token or github.cancelConnect stopped the code, that stands (read github.getStatus); after github.mergePull or github.createIssue reached GitHub, the change may have happened. github_not_connected: no GitHub sign-in to read with (github.listRepositories). github_not_found: no such repository, issue or pull request for this sign-in. github_head_moved: the branch ends at another commit than the one named; nothing was merged, read the pull request again. github_not_mergeable: GitHub does not merge the pull request as it stands; nothing was merged. */
export const GithubErrorCode = {
  NotSupported: "not_supported",
  GithubUnreachable: "github_unreachable",
  GithubRejected: "github_rejected",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
  GithubLiveUnavailable: "github_live_unavailable",
  GithubLiveLimitReached: "github_live_limit_reached",
  VaultLocked: "vault_locked",
  GithubNotConnected: "github_not_connected",
  GithubNotFound: "github_not_found",
  GithubHeadMoved: "github_head_moved",
  GithubNotMergeable: "github_not_mergeable",
} as const
export type GithubErrorCode = (typeof GithubErrorCode)[keyof typeof GithubErrorCode]
/** A repository the Nessa GitHub app can read for this sign-in. */
export interface GithubRepository {
  /** GitHub's numeric repository id. */
  id: number
  /** owner/repository. */
  fullName: string
  /** Whether only people GitHub lets in can see it. */
  private: boolean
  /** Whether GitHub has it archived, read-only there. */
  archived: boolean
}
/** The repositories a project can take its issues from (github.listRepositories). Only reads GitHub. */
export interface GithubListRepositoriesResult {
  /** The repositories the app is installed on for this sign-in, by name. */
  items: GithubRepository[]
  /** False when there were more than this list holds. */
  complete: boolean
  /** Where the person adds repositories to the app. */
  installUrl: string
}
/** Parameters for github.getFeed. */
export interface GithubGetFeedParams {
  /** Optional owner/repository filter; when omitted, reads the most recently active repositories accessible to the GitHub sign-in. */
  repositories?: string[]
}
/** One CI check run on a pull request head commit. */
export interface GithubFeedCheckRun {
  /** Check run or status context name. */
  name: string
  /** Normalized check outcome. */
  status: "pass" | "fail" | "pending"
  /** Short summary or failure detail. */
  detail: string
  /** Elapsed runtime in seconds when completed. */
  durationSeconds?: number
  /** Link to the check run on GitHub. */
  url?: string
}
/** A GitHub issue shown in the unified Issues & Pull requests view. */
export interface GithubFeedIssue {
  /** Issue number within its repository. */
  number: number
  /** Repository full name in owner/repo form. */
  repository: string
  /** Issue title. */
  title: string
  /** Current GitHub issue state. */
  state: "open" | "closed"
  /** Label names attached to the issue. */
  labels: string[]
  /** Primary assignee login when assigned. */
  assignee?: string
  /** GitHub login of the issue author. */
  author: string
  /** Number of comments on the issue. */
  comments: number
  /** Linked pull request reference when known. */
  linkedPr?: string
  /** Issue creation timestamp in Unix milliseconds. */
  createdAtMs: number
  /** Last issue update timestamp in Unix milliseconds. */
  updatedAtMs: number
  /** Web URL of the issue on GitHub. */
  url: string
}
/** A GitHub pull request shown in the unified Issues & Pull requests view. */
export interface GithubFeedPull {
  /** Pull request number within its repository. */
  number: number
  /** Repository full name in owner/repo form. */
  repository: string
  /** Pull request title. */
  title: string
  /** Current pull request lifecycle state. */
  state: "open" | "draft" | "merged" | "closed"
  /** Aggregated review decision state. */
  review: "required" | "changes" | "approved"
  /** Requested or participating reviewer logins. */
  reviewers: string[]
  /** Rollup CI check status on the head commit. */
  checks: "pass" | "fail" | "pending"
  /** CI check runs on the head commit. Runs that do not fit the answer are left out, failing ones last; checks tells the outcome of all of them. */
  checkRuns: GithubFeedCheckRun[]
  /** GitHub login of the pull request author. */
  author: string
  /** Head branch name of the pull request. */
  branch: string
  /** Base target branch name of the pull request. */
  base: string
  /** Total added lines across the pull request diff. */
  additions: number
  /** Total deleted lines across the pull request diff. */
  deletions: number
  /** Linked issue number when referenced. */
  linkedIssue?: number
  /** True when GitHub reports merge conflicts against the base branch. */
  hasConflicts: boolean
  /** Number of comments on the pull request. */
  comments: number
  /** Label names attached to the pull request. */
  labels: string[]
  /** Pull request creation timestamp in Unix milliseconds. */
  createdAtMs: number
  /** Last pull request update timestamp in Unix milliseconds. */
  updatedAtMs: number
  /** Web URL of the pull request on GitHub. */
  url: string
}
/** Issues and pull requests read from the signed-in GitHub account (github.getFeed). */
export interface GithubGetFeedResult {
  /** Signed-in GitHub account login. */
  viewerLogin: string
  /** Repositories included in this feed. */
  repositories: string[]
  /** Issues returned in this feed snapshot. */
  issues: GithubFeedIssue[]
  /** Pull requests returned in this feed snapshot. */
  pullRequests: GithubFeedPull[]
  /** Repositories with open issues this feed leaves out; github.listIssues reads them. */
  moreIssuesIn: string[]
  /** Repositories with open pull requests this feed leaves out. */
  morePullRequestsIn: string[]
  /** True when the feed was trimmed to fit the frame or repository cap. */
  truncated: boolean
  /** Timestamp in Unix milliseconds when the feed was fetched. */
  fetchedAtMs: number
}
/** Parameters for github.listIssues. */
export interface GithubListIssuesParams {
  /** Repository full name in owner/repo form. */
  repository: string
  /** Which of the repository's issues to list. */
  state: "open" | "closed"
  /** Where the last answer stopped; from the first issue when left out. */
  after?: number
}
/** One part of a repository's issues (github.listIssues). */
export interface GithubListIssuesResult {
  /** The repository's issues, without its pull requests. Open ones newest first, closed ones last changed first. It can be empty while there is more. */
  items: GithubFeedIssue[]
  /** Send it back as after to read on; left out when there is nothing more. It counts entries, so an issue closed between two parts can move another out of what is read; a fresh listing has it. */
  next?: number
}
/** Parameters for github.getDescription. */
export interface GithubGetDescriptionParams {
  /** Repository full name in owner/repo form. */
  repository: string
  /** Issue or pull request number to read the description of. */
  number: number
}
/** What an issue or pull request says (github.getDescription). */
export interface GithubGetDescriptionResult {
  /** The Markdown its author wrote; empty when there is none. */
  body: string
  /** True when the end was left out to fit the answer. */
  truncated: boolean
}
/** Find the pull request a branch is in (github.findPull). */
export interface GithubFindPullParams {
  /** Repository full name in owner/repo form. */
  repository: string
  /** The branch, in that same repository, the pull request would merge. */
  branch: string
}
/** A branch's pull request, as github.getPull would tell it without its text and reviews. */
export interface GithubFoundPull {
  /** The pull request as the feed shows it. */
  pull: GithubFeedPull
  /** False when pull.checks and pull.checkRuns do not tell every check, or the pull request is no longer open. */
  checksComplete: boolean
  /** ready: GitHub would merge it now. blocked: a rule of the repository, a draft, or a pull request that is no longer open. conflicts: the branches do not fit together. checking: GitHub is still finding out; read again. */
  mergeable: "ready" | "blocked" | "conflicts" | "checking"
}
/** The open pull request of the branch, else the one touched last. found is absent when the branch is in none. */
export interface GithubFindPullResult {
  /** The pull request. */
  found?: GithubFoundPull
}
/** Parameters for github.getPull. */
export interface GithubGetPullParams {
  /** Repository full name in owner/repo form. */
  repository: string
  /** Pull request number within its repository. */
  number: number
}
/** One submitted review of a pull request. */
export interface GithubPullReview {
  /** GitHub's identifier of the review. */
  id: string
  /** GitHub login of the reviewer. */
  author: string
  /** What the review decided. commented decides nothing, and stands for a dismissed review too. */
  verdict: "approved" | "changes" | "commented"
  /** The review's own Markdown; empty when there is none. */
  body: string
  /** True when the end of the body was left out. */
  bodyTruncated: boolean
  /** How many notes the review left on lines. A lower bound when notesComplete is false. */
  notes: number
  /** When the review was submitted, in Unix milliseconds. */
  submittedAtMs: number
}
/** One pull request as a reader needs it to decide on it (github.getPull). Its files are read with github.listPullFiles. */
export interface GithubGetPullResult {
  /** The pull request as the feed shows it. */
  pull: GithubFeedPull
  /** False when pull.checks and pull.checkRuns do not tell every check: some could not be read, did not fit, or the pull request is no longer open. checks is then never pass on an open pull request whose checks could not all be read. */
  checksComplete: boolean
  /** The commit that was read. github.mergePull names it. */
  head: string
  /** The Markdown its author wrote; empty when there is none. */
  body: string
  /** True when the end of the body was left out to fit the answer. */
  bodyTruncated: boolean
  /** Submitted reviews, oldest first. */
  reviews: GithubPullReview[]
  /** True when reviews were left out: older ones to fit the answer, or any past the thousandth. With more than a thousand, pull.review is required, since a later one may have changed it. */
  reviewsTruncated: boolean
  /** False when the pull request has more than 1000 notes on lines. Each review's notes then counts only those among the first 1000, and may be too low. */
  notesComplete: boolean
  /** ready: GitHub would merge it now. blocked: a rule of the repository, a draft, or a pull request that is no longer open. conflicts: the branches do not fit together. checking: GitHub is still finding out; read again. */
  mergeable: "ready" | "blocked" | "conflicts" | "checking"
  /** How the repository lets this person merge; empty when they may not. */
  methods: ("squash" | "merge" | "rebase")[]
}
/** Parameters for github.listPullFiles. */
export interface GithubListPullFilesParams {
  /** Repository full name in owner/repo form. */
  repository: string
  /** Pull request number within its repository. */
  number: number
  /** Where the last answer stopped; from the first file when left out. */
  after?: number
}
/** One file a pull request changes. */
export interface GithubPullFile {
  /** The file's path in the repository. */
  path: string
  /** The path before a rename. */
  previousPath?: string
  /** What happened to the file. */
  status: "added" | "modified" | "deleted" | "renamed"
  /** Added lines. */
  additions: number
  /** Deleted lines. */
  deletions: number
  /** The file's unified diff, without its header. Left out for a binary file, a file without changed lines and one GitHub finds too large. */
  patch?: string
  /** True when the end of the patch was left out to fit the answer. */
  patchTruncated: boolean
}
/** One part of the files a pull request changes (github.listPullFiles). */
export interface GithubListPullFilesResult {
  /** The files in GitHub's order. */
  items: GithubPullFile[]
  /** The commit this part was read at. When it is not the head github.getPull told, the branch moved on and both are to be read again. Left out when this part has no file but deleted ones. */
  head?: string
  /** Send it back as after to read on; left out when there is nothing more. GitHub lists at most 3000 files. */
  next?: number
}
/** Parameters for github.mergePull. Asking again for the same head after an answer was lost is safe: a pull request already merged at that head is answered as merged. */
export interface GithubMergePullParams {
  /** Names this request in the audit record. */
  requestId: string
  /** Repository full name in owner/repo form. */
  repository: string
  /** Pull request number within its repository. */
  number: number
  /** The commit the person saw. GitHub merges only while the branch still ends there. */
  head: string
  /** How to merge. */
  method: "squash" | "merge" | "rebase"
}
/** The merged pull request (github.mergePull). */
export interface GithubMergePullResult {
  /** Always true; anything else is a refusal. */
  merged: true
  /** The commit the merge made on the base branch. */
  commit: string
}
/** Parameters for github.createIssue. */
export interface GithubCreateIssueParams {
  /** Names this request in the audit record. */
  requestId: string
  /** Repository full name in owner/repo form. */
  repository: string
  /** The new issue's title. */
  title: string
  /** Markdown body text of the new issue; empty for none. */
  body: string
}
/** Created issue returned by github.createIssue. */
export interface GithubCreateIssueResult {
  /** The new issue as the feed shows it. */
  issue: GithubFeedIssue
}
/** Parameters for github.listComments. */
export interface GithubListCommentsParams {
  /** Repository full name in owner/repo form. */
  repository: string
  /** Issue or pull request number to read comments for. */
  number: number
}
/** A comment on a GitHub issue or pull request. */
export interface GithubFeedComment {
  /** GitHub numeric identifier of the comment. */
  id: number
  /** GitHub login of the comment author. */
  author: string
  /** Avatar image URL for the comment author when available. */
  authorAvatarUrl?: string
  /** Markdown body text of the comment. */
  body: string
  /** Comment creation timestamp in Unix milliseconds. */
  createdAtMs: number
  /** Last comment update timestamp in Unix milliseconds. */
  updatedAtMs: number
  /** Web URL of the comment on GitHub. */
  url: string
  /** Number of +1 reactions on the comment when reported. */
  likesCount?: number
}
/** Comments for a GitHub issue or pull request (github.listComments). */
export interface GithubListCommentsResult {
  /** Comments on the requested issue or pull request. */
  items: GithubFeedComment[]
  /** True when additional comments were omitted to fit the cap. */
  truncated: boolean
}
/** Parameters for github.addComment. */
export interface GithubAddCommentParams {
  /** Repository full name in owner/repo form. */
  repository: string
  /** Issue or pull request number to comment on. */
  number: number
  /** Markdown body text of the new comment. */
  body: string
}
/** Created comment returned by github.addComment. */
export interface GithubAddCommentResult {
  /** The newly created GitHub comment. */
  comment: GithubFeedComment
}
/** Parameters for github.addReaction. */
export interface GithubAddReactionParams {
  /** Repository full name in owner/repo form. */
  repository: string
  /** GitHub numeric identifier of the comment to react to. */
  commentId: number
  /** GitHub reaction content token to add. */
  content: "+1" | "-1" | "laugh" | "confused" | "heart" | "hooray" | "rocket" | "eyes"
}
/** Created reaction returned by github.addReaction. */
export interface GithubAddReactionResult {
  /** GitHub numeric identifier of the reaction. */
  id: number
  /** Reaction content token recorded by GitHub. */
  content: string
  /** True when a new reaction was created rather than already present. */
  created: boolean
}
/** Parameters for github.removeReaction. */
export interface GithubRemoveReactionParams {
  /** Repository full name in owner/repo form. */
  repository: string
  /** GitHub numeric identifier of the comment holding the reaction. */
  commentId: number
  /** GitHub numeric identifier of the reaction to remove. */
  reactionId: number
}
/** Result returned by github.removeReaction. */
export interface GithubRemoveReactionResult {
  /** True when the reaction was removed. */
  removed: boolean
}
/** Where an issue stands. Handing the lead to a thread from todo or backlog starts the work; only the lead moves working, review and done; closing (done, canceled) ends every assignment. */
export const IssueStatus = {
  Backlog: "backlog",
  Todo: "todo",
  Working: "working",
  Review: "review",
  Done: "done",
  Canceled: "canceled",
} as const
export type IssueStatus = (typeof IssueStatus)[keyof typeof IssueStatus]
/** How soon an issue matters. */
export const IssuePriority = {
  None: "none",
  Urgent: "urgent",
  High: "high",
  Medium: "medium",
  Low: "low",
} as const
export type IssuePriority = (typeof IssuePriority)[keyof typeof IssuePriority]
/** What a comment is for. */
export const IssueIntent = {
  Note: "note",
  Plan: "plan",
  Update: "update",
  Question: "question",
  Review: "review",
  Done: "done",
} as const
export type IssueIntent = (typeof IssueIntent)[keyof typeof IssueIntent]
/** Who did something to an issue. */
export interface IssueActor {
  /** person: someone in the issue's owner, or someone it is shared with to comment. plugin: an installed app acting for the person named in person. session: a session working on it. tracker: the outside tracker the project takes its issues from, named by its source (github). */
  kind: "person" | "plugin" | "session" | "tracker"
  /** The principal id, the app id, the session id, or the tracker's source. */
  id: string
  /** For an app, and only then: the principal id of the person it acted for, the one who set it up. */
  person?: string
}
/** An issue in another tracker, linked to this one. Nessa keeps only the link. */
export interface IssueExternal {
  /** The tracker the outside issue is in. provider: the project's MCP issue provider, whose sync alone makes such a link; a person cannot link to one. */
  source: "github" | "provider"
  /** The tracker's own reference: owner/repository#number for GitHub; for a provider, the item's address, cut to 256 bytes. */
  reference: string
}
/** A thread on the issue now. Whether it is running or waiting is the thread's own fact, read from the session. */
export interface IssueAssignment {
  /** A session working on the issue, by its session id. */
  sessionId: string
  /** When the thread was put on the issue, in Unix milliseconds. */
  startedAtMs: number
}
/** One issue: a durable piece of work in a project, and the threads on it. */
export interface Issue {
  /** An issue's identity, minted when it was opened. */
  issueId: string
  /** Counted per owner from 1, shown as #n. */
  number: number
  /** The project (project) the issue is in: default for no project. */
  projectId: string
  /** What the issue is called. */
  title: string
  /** What should be true when it is done, in Markdown. */
  description: string
  /** Present on a mirror whose tracker text was longer than a description holds: description is its start. The whole text is on the tracker. */
  descriptionCut?: true
  /** With descriptionCut: the tracker text's size in bytes. */
  descriptionSourceBytes?: number
  /** Where it stands. */
  status: IssueStatus
  /** How soon it matters. */
  priority: IssuePriority
  /** Its labels, each once. */
  labels: string[]
  /** The issue this is part of; absent for a top-level issue. */
  parentId?: string
  /** Outside issues linked to it. */
  external: IssueExternal[]
  /** Present on a mirror: the outside issue it stands for, which is also in external. Its tracker keeps it; it is not linked work of its own. */
  mirrorOf?: IssueExternal
  /** Who opened it. */
  createdBy: IssueActor
  /** When it was opened, in Unix milliseconds. */
  createdAtMs: number
  /** When it last changed, in Unix milliseconds. */
  updatedAtMs: number
  /** Moves on by one with every accepted change. A write names the version it read. */
  revision: number
  /** The number of the issue's last reader-visible change: every field, status, assignment, comment and timeline entry moves it. Numbers come from one counter per owner, in the order writes land, so a reader that holds an issue at changeSeq n has every change up to n. */
  changeSeq: number
  /** The thread that leads it; absent when nobody does. */
  lead?: IssueAssignment
  /** Threads helping, in the order they joined; at most 16. */
  helpers: IssueAssignment[]
  /** How many issues are directly under this one. */
  childCount: number
  /** How many of the issues directly under this one are done. Canceled ones are not counted. */
  doneChildren: number
  /** How many timeline entries the issue has. */
  entryCount: number
  /** When its newest timeline entry was written, in Unix milliseconds. */
  lastEntryAtMs: number
}
/** A change to the issue, as its timeline records it. Fields a type has no use for are absent. Replayed from opened, each event's to gives the fields as stored, and each from is the value before. */
export interface IssueEvent {
  /** What happened. */
  change:
    | "opened"
    | "statusChanged"
    | "priorityChanged"
    | "titleChanged"
    | "descriptionChanged"
    | "labelsChanged"
    | "parentChanged"
    | "handedTo"
    | "leadRemoved"
    | "helperAdded"
    | "helperRemoved"
    | "linked"
    | "unlinked"
    | "subIssueOpened"
  /** The value before: a status, a priority, a title, the description (empty when there was none), or a parent issue id; for handedTo the thread that led before. In a page a long description is cut to its first 512 bytes with fromCut and fromBytes; issues.getText has it whole. */
  from?: string
  /** The value after, as from. */
  to?: string
  /** With fromCut: the whole value's size in bytes. */
  fromBytes?: number
  /** With toCut: the whole value's size in bytes. */
  toBytes?: number
  /** from is the start of a longer value. */
  fromCut?: true
  /** to is the start of a longer value. */
  toCut?: true
  /** For labelsChanged: the labels before. */
  fromLabels?: string[]
  /** For labelsChanged: the labels after. */
  toLabels?: string[]
  /** A session working on the issue, by its session id. */
  sessionId?: string
  /** For linked and unlinked: the tracker. */
  source?: "github" | "provider"
  /** For linked and unlinked: the tracker's reference. */
  reference?: string
  /** For subIssueOpened: the issue opened under this one. */
  childId?: string
  /** For subIssueOpened: its number. */
  childNumber?: number
  /** For opened: what the issue opened with. */
  opened?: IssueOpenedValues
}
/** A question the thread asked the owner on this issue. */
export interface IssueDecision {
  /** A session working on the issue, by its session id. */
  sessionId: string
  /** The decision in that session (sessions.listDecisions), which owns the question and its answer. */
  decisionId: string
}
/** One timeline entry, appended and never edited. */
export interface IssueEntry {
  /** The entry's identity. */
  entryId: string
  /** When it was written, in Unix milliseconds. */
  atMs: number
  /** Who wrote it. */
  author: IssueActor
  /** A comment, or a change to the issue. */
  kind: "comment" | "event"
  /** For a comment: what it says, in Markdown. In a page a body that does not fit is cut to its first 512 bytes with bodyCut and bodyBytes; issues.getText has it whole. */
  body?: string
  /** With bodyCut: the whole body's size in bytes. */
  bodyBytes?: number
  /** body is the start of a longer comment. */
  bodyCut?: true
  /** For a comment: what it is for. */
  intent?: IssueIntent
  /** For a question a thread asked: the decision that holds it. */
  decision?: IssueDecision
  /** For an event: what changed. */
  event?: IssueEvent
}
/** Why the gateway refused an issue method. invalid_request: a value an issue cannot hold. issue_not_found: no such issue for this caller (or none this thread is on). revision_moved: the issue moved on since the version named; read it again. issue_closed: a closed issue takes no work until reopened. issue_status_move: that move does not exist from where the issue stands. already_linked / not_linked: the thread already holds, or does not hold, that place. issue_unchanged: the write would change nothing. issue_own_parent: an issue cannot be its own parent. issue_link_limit_reached: at most 16 outside issues. session_not_found: no session by that id that this caller can see. project_issues_external: the project takes its issues from an outside tracker, where they are opened. project_issues_not_external: the project takes its issues from Nessa, so there is nothing to read. issue_source_not_connected: no sign-in to that tracker. issue_source_not_found: the tracker has no such project for this sign-in. issue_source_unauthorized: the tracker refused the sign-in. issue_source_unreachable: the tracker did not answer. not_allowed: policy refused this thread's write, or the caller may not use this project. unavailable: the issue store could not answer; nothing was written. issue_parent_cycle: the issue would end up under itself. issue_parent_too_deep: the issue, with everything under it, would sit deeper than 8 levels. issue_parent_other_project: a parent is in the same project. issue_helper_limit_reached: at most 16 helpers. issue_mirror_field: a mirror's title and description are its tracker's. revision_moved: the ifSourceRevision named is no longer the project's; read the source again. issue_source_pending: the project is still being made with this source; nothing syncs it yet. issue_source_rate_limited: GitHub's rate limit holds reads back and nothing is held; try again in a minute. session_not_started: a new lead thread could not be started (an agent this gateway does not run, or a refused creation); nothing changed. issue_slot_closed: the slot page instance named is not open on this connection (ended, its source moved, its grant ended), or the issue has no page in that slot now; read the slot again. issue_slot_limit_reached: this connection already holds 16 open slot pages; end one with issues.closeSlot. request_reused: the requestId already asked for something else; nothing was made. */
export const IssueErrorCode = {
  InvalidRequest: "invalid_request",
  IssueNotFound: "issue_not_found",
  RevisionMoved: "revision_moved",
  IssueClosed: "issue_closed",
  IssueStatusMove: "issue_status_move",
  AlreadyLinked: "already_linked",
  NotLinked: "not_linked",
  IssueUnchanged: "issue_unchanged",
  IssueOwnParent: "issue_own_parent",
  IssueLinkLimitReached: "issue_link_limit_reached",
  SessionNotFound: "session_not_found",
  ProjectIssuesExternal: "project_issues_external",
  ProjectIssuesNotExternal: "project_issues_not_external",
  IssueSourceNotConnected: "issue_source_not_connected",
  IssueSourceNotFound: "issue_source_not_found",
  IssueSourceUnauthorized: "issue_source_unauthorized",
  IssueSourceUnreachable: "issue_source_unreachable",
  NotAllowed: "not_allowed",
  Unavailable: "unavailable",
  IssueParentCycle: "issue_parent_cycle",
  IssueParentTooDeep: "issue_parent_too_deep",
  IssueParentOtherProject: "issue_parent_other_project",
  IssueHelperLimitReached: "issue_helper_limit_reached",
  IssueMirrorField: "issue_mirror_field",
  IssueSourcePending: "issue_source_pending",
  IssueSourceRateLimited: "issue_source_rate_limited",
  SessionNotStarted: "session_not_started",
  IssueSlotClosed: "issue_slot_closed",
  IssueSlotLimitReached: "issue_slot_limit_reached",
  RequestReused: "request_reused",
} as const
export type IssueErrorCode = (typeof IssueErrorCode)[keyof typeof IssueErrorCode]
/** Open an issue (issues.create). The same requestId with the same params, from the same person or app, is answered with the issue it opened before, however long after, and starts no second lead; other params under it are refused request_reused. */
export interface IssuesCreateParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The project (project) the issue is in: default for no project. */
  projectId: string
  /** What the issue is called. Trimmed; may not be empty. */
  title: string
  /** What should be true when it is done, in Markdown. */
  description?: string
  /** How soon it matters; none when absent. */
  priority?: IssuePriority
  /** Its labels. */
  labels?: string[]
  /** The issue this is part of. */
  parentIssueId?: string
  /** Outside issues to link. */
  external?: IssueExternal[]
  /** Hand the lead to this existing session as the issue opens; it is sent the issue and the issue starts in working. Not with startLead. */
  leadSessionId?: string
  /** Start a new lead thread for the issue as it opens. Not with leadSessionId. */
  startLead?: IssueStartLead
}
/** The issue opened. */
export interface IssuesCreateResult {
  /** The issue as it now stands. */
  issue: Issue
}
/** Which of the caller's issues to list (issues.list), most recently changed first, a page at a time. */
export interface IssuesListParams {
  /** With ifSourceRevision only, request a fresh projection of linked review metadata for one board issue ID. Absent and inaccessible links are indistinguishable. */
  providerReviewsFor?: string
  /** With ifSourceRevision only and never with providerReviewsFor, request the description and comments of one board issue ID at its committed version. */
  providerDiscussionFor?: string
  /** Opt into the configured provider on the personal project at exactly this source version. Sync takes one page. List returns a separate current read-only projection on the unfiltered first page. */
  ifSourceRevision?: number
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** Only this project's issues. */
  projectId?: string
  /** Only issues in this status. */
  status?: IssueStatus
  /** Also list done and canceled issues. Implied by status. */
  includeClosed?: boolean
  /** Continue below this cursor: the before of the page before. One from another incarnation starts again from the newest. */
  after?: IssueCursor
}
export const ProviderReviewLifecycle = {
  Draft: "draft",
  Open: "open",
  Closed: "closed",
  Merged: "merged",
  Unavailable: "unavailable",
} as const
export type ProviderReviewLifecycle =
  (typeof ProviderReviewLifecycle)[keyof typeof ProviderReviewLifecycle]
export const ProviderReviewSide = { Before: "before", After: "after" } as const
export type ProviderReviewSide =
  (typeof ProviderReviewSide)[keyof typeof ProviderReviewSide]
export type ProviderReviewLine = number
/** The complete discussion of one issue version. Never partial. */
export interface ProviderIssueDiscussion {
  /** Issue description as Markdown. */
  body: string
  /** Every current comment in provider order, oldest first. */
  comments: ProviderIssueComment[]
}
export interface ProviderIssueComment {
  /** Provider display key of the author. */
  author: string
  /** Comment as Markdown. */
  body: string
}
export interface ProviderReviewDiscussion {
  side: ProviderReviewSide
  line: ProviderReviewLine
  resolved: boolean
  comments: string[]
}
export interface ProviderReviewFile {
  /** One-based source number within this review snapshot. */
  originNumber: number
  /** True for a snapshot, false for a repository. */
  uploaded: boolean
  path: string
  /** Literal provider patch. Absent for checkout-only files. */
  patch?: string
  discussions: ProviderReviewDiscussion[]
}
export interface ProviderReviewRevision {
  files: ProviderReviewFile[]
}
export interface ProviderReviewSummary {
  title: string
  lifecycle: ProviderReviewLifecycle
  revisionCount: number
  /** Host identity for this linked review at this board checkpoint. Compare only within the original issue, project and source version. */
  snapshotId?: string
  /** Provider order within this authorized snapshot. File and discussion positions have no meaning outside their parent. */
  revisions?: ProviderReviewRevision[]
}
/** Read-only provider projection with a host identity. No local issue mutation or issues.get is defined for this identity. */
export interface ProviderBoardCard {
  /** Opaque version precondition. Grants no permission. */
  closeToken?: string
  /** Linked reviews returned only when providerReviewsFor selects this issue and access is current. */
  reviews?: ProviderReviewSummary[]
  /** Returned only when providerDiscussionFor selects this issue and access is current. */
  discussion?: ProviderIssueDiscussion
  /** Host-assigned issue ID that follows the same provider item across address changes. */
  issueId: string
  /** Current title supplied by the provider. */
  title: string
  /** Board state mapped from the provider workflow. */
  status: IssueStatus
  /** Provider-specific workflow state preserved alongside the board state. */
  native: string
  /** Labels on this issue in the provider workflow. */
  labels: string[]
}
/** All currently staged issue descriptors, hydrated and checked at delivery. Independent of the local issue feed. */
export interface ProviderBoard {
  /** Project source version used for this read. Discard the board when the source changes. */
  sourceRevision: number
  /** The last sync reported another page. Request another sync. */
  more: boolean
  /** Issues from the committed pages that the gateway verified for this read. */
  issues: ProviderBoardCard[]
}
/** A page of the caller's issues. */
export interface IssuesListResult {
  providerBoard?: ProviderBoard
  /** Up to 256 issues that fit one answer, most recently changed first. */
  items: IssueCard[]
  /** The oldest change on this page: pass it as before for the next. Absent when the page is empty. */
  next?: IssueCursor
  /** The store's newest change number, read with the page: where a feed of later changes starts. */
  head: IssueCursor
  /** Issues with older changes exist below before. */
  more: boolean
  /** The before sent was from another incarnation, or past the head: this is the newest page. Drop what earlier pages gave. */
  restarted?: true
}
/** Read one issue and a page of its timeline (issues.get). */
export interface IssuesGetParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The issue: its identity, or its number as digits (12 for #12). */
  issueId: string
  /** Read the entries older than this one: the oldest entry of the page before. */
  before?: string
}
/** One issue and its timeline. */
export interface IssuesGetResult {
  /** The issue as it now stands. */
  issue: Issue
  /** The newest entries older than `before` (the newest of all without it) that fit one answer, oldest first. An entry that does not fit whole comes with its texts cut to their first 512 bytes, so a page always holds one. */
  entries: IssueEntry[]
  /** Older entries exist: read them with `before` set to the first entry here. */
  moreEntries: boolean
}
/** Edit an issue's fields (issues.update). Fields left out stay as they are. */
export interface IssuesUpdateParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The issue: its identity, or its number as digits (12 for #12). */
  issueId: string
  /** The issue's version this write is based on, as last read. Refused revision_moved when the issue has moved on since. */
  ifRevision: number
  /** A new title. */
  title?: string
  /** A new description. */
  description?: string
  /** A new priority. */
  priority?: IssuePriority
  /** The labels, replacing the old ones. */
  labels?: string[]
  /** The new parent issue, or null for none. */
  parentIssueId?: string | null
}
/** The issue as edited. */
export interface IssuesUpdateResult {
  /** The issue as it now stands. */
  issue: Issue
}
/** Move an issue's status as its owner (issues.setStatus). */
export interface IssuesSetStatusParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The issue: its identity, or its number as digits (12 for #12). */
  issueId: string
  /** The issue's version this write is based on, as last read. Refused revision_moved when the issue has moved on since. */
  ifRevision: number
  /** close: to done. cancel: to canceled. reopen: a closed issue back to todo. park: todo to backlog. unpark: backlog to todo. Closing ends every assignment. */
  action: "close" | "cancel" | "reopen" | "park" | "unpark"
}
/** The issue as moved. */
export interface IssuesSetStatusResult {
  /** The issue as it now stands. */
  issue: Issue
}
/** Hand an issue's lead to a thread, or take it back (issues.setLead). */
export interface IssuesSetLeadParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The issue: its identity, or its number as digits (12 for #12). */
  issueId: string
  /** The issue's version this write is based on, as last read. Refused revision_moved when the issue has moved on since. */
  ifRevision: number
  /** The existing session to lead the issue (it is sent the issue), or null to take the lead back (work in progress then waits in todo). Exactly one of sessionId and startLead. */
  sessionId?: string | null
  /** Start a new thread to lead the issue. Exactly one of sessionId and startLead. */
  startLead?: IssueStartLead
}
/** The issue as handed. */
export interface IssuesSetLeadResult {
  /** The issue as it now stands. */
  issue: Issue
}
/** Add or remove a helper thread (issues.setHelper). */
export interface IssuesSetHelperParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The issue: its identity, or its number as digits (12 for #12). */
  issueId: string
  /** The issue's version this write is based on, as last read. Refused revision_moved when the issue has moved on since. */
  ifRevision: number
  /** A session working on the issue, by its session id. */
  sessionId: string
  /** true adds the thread as a helper; false removes it. */
  helping: boolean
}
/** The issue as changed. */
export interface IssuesSetHelperResult {
  /** The issue as it now stands. */
  issue: Issue
}
/** A named place a provider fills with its own page. issue.details: the extras under an opened issue. */
export const IssueSlotName = { IssueDetails: "issue.details" } as const
export type IssueSlotName = (typeof IssueSlotName)[keyof typeof IssueSlotName]
/** Read an opened provider issue's slot page (issues.openSlot): the ui:// page its provider lists for the slot, and the one input it may see. Only the board's owner reads it, under the issue policy as issues.get: a slot page writes to the provider as its owner, so a share does not reach it. */
export interface IssuesOpenSlotParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The issue: its identity, or its number as digits (12 for #12). */
  issueId: string
  /** Which slot. */
  slot: IssueSlotName
}
/** An issue's slot page, inline or as a transfer. With neither, the provider offers no page for the slot (or the issue is no provider's), and the plain issue is shown. */
export interface IssuesOpenSlotResult {
  /** The issue's version this answer was read at, as its card names it. A window paints it only while it was told of no newer one. */
  issueRevision: number
  /** The project's source version this answer was read under. A window that was told of another drops the answer. */
  sourceRevision: number
  /** This page's instance, opened on this connection by this read, with the page or its transfer: name it in issues.callSlot, and end it with issues.closeSlot once the page is no longer shown. It also ends with the connection, and when a call finds the project's source moved, the provider's grant ended or the board out of reach. A connection holds at most 16 open; issues.openSlot past them is refused issue_slot_limit_reached. */
  pageId?: string
  /** The page, when it fits one frame. */
  page?: IssueSlotPage
  /** The page's JSON (an IssueSlotPage), held for this connection when it is too large for one frame: read it with plugins.readTransfer. */
  transfer?: PluginTransfer
}
/** A provider's slot page and its input. */
export interface IssueSlotPage {
  /** The ui:// resource the provider listed for the slot. */
  uri: string
  /** The page's HTML (text/html;profile=mcp-app). The host renders it in the sandboxed MCP Apps host with no network access, whatever CSP the provider declared. */
  html: string
  /** The one input the page sees, as one JSON object: the provider contract's slotInput for this issue (scope, handle, version, shared fields, native), checked by the gateway against its own copy of that contract. */
  inputJson: string
  /** Whether the page asked for a border, when it said. */
  prefersBorder?: boolean
}
/** A slot page's call (issues.callSlot): only a comment or a reaction, on its own issue, from a page instance still open on this connection. The gateway names the issue's scope, handle and version and mints the intent; the page names none of them. Only the board's owner may, under the issue policy asked again now; a share does not reach it. */
export interface IssuesCallSlotParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The page instance asking, as issues.openSlot named it. The gateway calls the provider about that page's issue only while the instance is open on this connection; otherwise issue_slot_closed. */
  page: string
  /** What the page asks. */
  call: IssueSlotCall
}
/** End a slot page instance on this connection (issues.closeSlot): the window no longer shows it, and no call names it any more. */
export interface IssuesCloseSlotParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The page instance to end, as issues.openSlot named it. Ending one already ended, or never opened here, changes nothing. */
  page: string
}
/** A slot page's call: provider_comment or provider_react with only what the page may name. */
export interface IssueSlotCall {
  /** provider_comment: post a comment, with body and nothing else. provider_react: set a reaction on or off, with target, reaction and on and nothing else. Anything else is refused invalid_request. */
  tool: "provider_comment" | "provider_react"
  /** For provider_comment: what the comment says. */
  body?: string
  /** For provider_react: the issue, or one of its comments. */
  target?: IssueSlotReactionTarget
  /** For provider_react: the reaction's name. */
  reaction?: string
  /** For provider_react: set it on, or off. */
  on?: boolean
}
/** What a reaction is on. */
export interface IssueSlotReactionTarget {
  /** issue: the issue itself. comment: one of its comments. */
  kind: "issue" | "comment"
  /** For comment: the provider's key for it. */
  comment?: string
}
/** What came of a slot page's call. */
export interface IssuesCallSlotResult {
  /** applied: the provider took it. pending: a reaction waits behind another write to the same target and is sent after it. unknown: the reply was lost; a comment is never sent again, so look for it before writing it again. */
  outcome: "applied" | "pending" | "unknown"
  /** For an applied comment: the provider's key for it. */
  comment?: string
}
/** Comment on an issue as its owner (issues.addComment). A comment does not move the version. The same requestId with the same params, from the same person or app, is answered with the comment it wrote before; other params under it are refused request_reused. */
export interface IssuesAddCommentParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The issue: its identity, or its number as digits (12 for #12). */
  issueId: string
  /** What the comment says, in Markdown. */
  body: string
  /** What it is for; note when absent. */
  intent?: IssueIntent
}
/** The comment written: the same shape as IssueEntryAck. */
export interface IssuesAddCommentResult {
  /** The entry written. */
  entryId: string
  /** The issue it is on. */
  issueId: string
  /** When it was written, in Unix milliseconds. */
  atMs: number
}
/** Link or unlink an outside issue (issues.setExternalLink). */
export interface IssuesSetExternalLinkParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The issue: its identity, or its number as digits (12 for #12). */
  issueId: string
  /** The issue's version this write is based on, as last read. Refused revision_moved when the issue has moved on since. */
  ifRevision: number
  /** The outside issue. */
  external: IssueExternal
  /** true links it; false unlinks it. */
  linked: boolean
}
/** The issue as linked. */
export interface IssuesSetExternalLinkResult {
  /** The issue as it now stands. */
  issue: Issue
}
/** How a project's syncs with its source stand. */
export interface IssueSyncStatus {
  /** off: the project keeps its own issues, its source is pending or provider sync requires an explicit request. idle: no sync is running. syncing: one is. */
  state: "off" | "idle" | "syncing"
  /** Moves on with every change of source, back to an earlier one too; 0 when the project never had one. Name it in issue.setSource to refuse a change decided on an older one. */
  sourceRevision: number
  /** When a sync of this source version last finished reading everything, in Unix milliseconds. A failed sync leaves it as it was. */
  lastSyncedAtMs?: number
  /** How the last sync of this source version ended. complete: read everything. paging: a sync is still reading a large repository through the built-in GitHub provider. too_many_changes: more changed than one read lists, as after a bulk import; it starts over next time. not_connected: no GitHub sign-in. unauthorized / not_found: GitHub refused this sign-in, or has no such repository for it. unreachable / rate_limited: GitHub did not answer, or asked to wait; it is tried again. */
  lastOutcome?:
    | "complete"
    | "paging"
    | "not_connected"
    | "unauthorized"
    | "not_found"
    | "unreachable"
    | "rate_limited"
    | "too_many_changes"
  /** When the last sync of this source version ended, in Unix milliseconds. */
  lastAttemptAtMs?: number
}
/** Where a project takes its issues from (issues.getSource). */
export interface IssuesGetSourceParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The project (project): default for no project. */
  projectId: string
}
/** Choose where a project takes its issues from (issues.setSource). */
export interface IssuesSetSourceParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The project (project): default for no project. */
  projectId: string
  /** The new source. A repository is resolved to GitHub's numeric id first. A new setting starts unread; issues already in the project stay, and mirrors of an earlier repository are no longer followed. */
  source: IssueSource
  /** Use the current version from issues.getSource, or 0 if the project has never had a source. Required when either the current or requested source is a provider. To switch between GitHub and a provider, select Nessa first and use the returned version for the next change. Other changes may omit the version. A stale version is refused with revision_moved. */
  ifSourceRevision?: number
}
/** A project's issue source and its syncs. */
export interface IssueSourceResult {
  /** Public identifier of the configured provider offered for this personal project by issues.getSource. It grants no access. */
  availableProvider?: string
  /** The project (project): default for no project. */
  projectId: string
  /** Where the project takes its issues from. */
  source: IssueSourceView
  /** How the project's syncs stand: the runner, the source version and how the last read ended. */
  sync: IssueSyncStatus
}
/** Ask for a sync of a project's GitHub source now (issues.syncSource). It answers at once; whoever follows the project's issues is told when it ends. With ifSourceRevision, poll one shareable provider page and return its committed outcome. */
export interface IssuesSyncSourceParams {
  /** Opt into the configured provider on the personal project at exactly this source version. Sync takes one page. List returns a separate current read-only projection on the unfiltered first page. */
  ifSourceRevision?: number
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The project (project): default for no project. */
  projectId: string
}
/** A sync was asked for. */
export interface IssuesSyncSourceResult {
  /** How the project's syncs stand as the sync is asked for. */
  status: IssueSyncStatus
}
/** A place in an owner's issue changes. A cursor from another incarnation, or past the store's newest number, is answered as a restart, never refused. */
export interface IssueCursor {
  /** The issue store's incarnation. A new store, a restore, or a migration that starts the numbers again mints a new one. */
  incarnation: string
  /** A change number in that incarnation. */
  changeSeq: number
}
/** One issue as a list or the change feed shows it: everything but its description. issues.get has the description and the timeline. */
export interface IssueCard {
  /** An issue's identity, minted when it was opened. */
  issueId: string
  /** Counted per owner from 1, shown as #n. */
  number: number
  /** The project (project) the issue is in: default for no project. */
  projectId: string
  /** What the issue is called. */
  title: string
  /** The description's size in bytes; issues.get has the text. */
  descriptionBytes: number
  /** Where it stands. */
  status: IssueStatus
  /** How soon it matters. */
  priority: IssuePriority
  /** Its labels, each once. */
  labels: string[]
  /** The issue this is part of; absent for a top-level issue. */
  parentId?: string
  /** Outside issues linked to it. */
  external: IssueExternal[]
  /** Present on a mirror: the outside issue it stands for, which is also in external. Its tracker keeps it; it is not linked work of its own. */
  mirrorOf?: IssueExternal
  /** Who opened it. */
  createdBy: IssueActor
  /** When it was opened, in Unix milliseconds. */
  createdAtMs: number
  /** When it last changed, in Unix milliseconds. */
  updatedAtMs: number
  /** Moves on by one with every accepted change. A write names the version it read. */
  revision: number
  /** The number of the issue's last reader-visible change: every field, status, assignment, comment and timeline entry moves it. Numbers come from one counter per owner, in the order writes land, so a reader that holds an issue at changeSeq n has every change up to n. */
  changeSeq: number
  /** The thread that leads it; absent when nobody does. */
  lead?: IssueAssignment
  /** Threads helping, in the order they joined; at most 16. */
  helpers: IssueAssignment[]
  /** How many issues are directly under this one. */
  childCount: number
  /** How many of the issues directly under this one are done. Canceled ones are not counted. */
  doneChildren: number
  /** How many threads help: helpers holds all of them. */
  helperCount: number
  /** How many timeline entries the issue has. */
  entryCount: number
  /** When its newest timeline entry was written, in Unix milliseconds. */
  lastEntryAtMs: number
}
/** The values an issue opened with, so its timeline replays from the start. */
export interface IssueOpenedValues {
  /** What the issue is called. */
  title: string
  /** The description it opened with; in a page cut to its first 512 bytes with descriptionCut. */
  description: string
  /** The whole description's size in bytes. */
  descriptionBytes: number
  /** description is the start of a longer text; issues.getText has it whole. */
  descriptionCut?: true
  /** working when it opened with a lead, else todo. */
  status: IssueStatus
  priority: IssuePriority
  /** Its labels, each once. */
  labels: string[]
  /** The issue it opened under. */
  parentId?: string
  /** Outside issues linked to it. */
  external: IssueExternal[]
  /** The thread it opened led by. */
  leadSessionId?: string
}
/** A timeline entry written. issues.get has it as stored. */
export interface IssueEntryAck {
  /** The entry written. */
  entryId: string
  /** The issue it is on. */
  issueId: string
  /** When it was written, in Unix milliseconds. */
  atMs: number
}
/** One whole text of an issue that a page cut (issues.getText). */
export interface IssuesGetTextParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The issue: its identity, or its number as digits (12 for #12). */
  issueId: string
  /** One of the issue's entries; without it, the issue's description. */
  entryId?: string
  /** Which text: description (the default without entryId), body (a comment's, the default with entryId), from or to (a description edit's, or an opened entry's description as to). */
  field?: "description" | "body" | "from" | "to"
}
/** One whole text. */
export interface IssuesGetTextResult {
  /** The whole text. */
  text: string
  /** Its size in bytes. */
  bytes: number
}
/** Follow the issues of one project, or of every project. A fresh start has each issue as it stands; then each issue that changed. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. */
export interface IssuesFollowParams {
  followId: FollowId
  /** The place of the last change taken. Without it, or when it no longer counts, the follow begins with a fresh start. */
  after?: FollowPlace
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only a project shared with them, named with projectId. */
  owner?: WorkOwner
  /** The project (project): default for no project. Without it, every project the person may read is followed, with their open counts. */
  projectId?: string
  /** A fresh start also has the done and canceled issues changed at or after this time, in Unix milliseconds. Without it, only open ones. An issue that changes later is told whatever its status. */
  closedSince?: number
}
/** One thing a follow of issues tells. Exactly one field is there. An issue comes with its place. The others are facts: each is told whole, and replaces the last one of its kind. */
export interface IssuesFollowed {
  /** One issue as it stands now, lowest changeSeq first. */
  issue?: IssueCard
  /** Where the followed project takes its issues from, and how its syncs stand. Told only to its owner. */
  source?: IssueSourceState
  /** There instead of source when it can't be read now. What was told of it before no longer counts, and the gateway looks again within a minute. */
  sourceUnreadable?: true
  /** The open count of every project, when every project is followed. */
  counts?: IssueCounts
  /** Which issues had their linked GitHub work read again. Told only to the project's owner. */
  github?: IssueGithubReads
}
/** Where a project takes its issues from, as it stands now. */
export interface IssueSourceState {
  /** Public identifier of the configured provider offered for this personal project, as issues.getSource answers it. It grants no access. */
  availableProvider?: string
  /** The project (project): default for no project. */
  projectId: string
  /** The project's issue source as it stands now. */
  source: IssueSourceView
  /** How the project's syncs stand now. */
  sync: IssueSyncStatus
  /** Which reading of the provider's board stands now. It differs after each complete reading, so a caller that shows the board reads it again. Absent for a source without one. */
  boardRevision?: number
}
/** A sheet that shows one of these with another mark asks issues.getGithub again with cached. Nothing reads GitHub because of it. */
export interface IssueGithubReads {
  /** Every issue of this project whose held GitHub read changed, newest first. */
  reads: IssueGithubMark[]
}
/** One issue whose linked GitHub work was read again and changed. */
export interface IssueGithubMark {
  /** The issue. */
  issueId: string
  /** Another number each time the read changed. It says nothing across gateway restarts. */
  mark: number
}
/** Where the next issues.listChildren continues: above this number. */
export interface IssueChildrenCursor {
  /** The highest issue number the page before held. */
  number: number
}
/** Read the issues directly under one issue, closed ones included, by number (issues.listChildren). It takes the whole project: someone an issue alone is shared with is refused. */
export interface IssuesListChildrenParams {
  /** The issue: its identity, or its number as digits (12 for #12). */
  parentIssueId: string
  /** Whose issue. Omitted is the caller; a guest from another gateway must name it. */
  owner?: WorkOwner
  /** The cursor of the page before; without it, the first page. */
  after?: IssueChildrenCursor
}
/** One page of the issues under an issue. */
export interface IssuesListChildrenResult {
  /** Up to 256 issues that fit one answer, by number. */
  items: IssueCard[]
  /** No issue above cursor is left. */
  complete: boolean
  /** Pass it to read the next page. Absent when complete. */
  next?: IssueChildrenCursor
}
/** One project the person may read that has issues. */
export interface IssueProjectCount {
  /** The project (project): default for no project. */
  projectId: string
  /** Its issues not done or canceled. */
  open: number
}
/** The open count of every project the person may read, as a whole list that replaces the last one. */
export interface IssueCounts {
  /** Every project the person may read that has issues, by projectId (an owner has at most x-channelRules.maxChannels projects). A project not named is not shown. */
  projects: IssueProjectCount[]
}
/** cached: the gateway's read while it is fresh (30 seconds while a check runs, else 5 minutes), read again past that. now: read again unless the held read is under 10 seconds old. */
export const IssueGithubRefresh = { Cached: "cached", Now: "now" } as const
export type IssueGithubRefresh =
  (typeof IssueGithubRefresh)[keyof typeof IssueGithubRefresh]
/** Read an issue's linked GitHub work: its pull requests, their checks and reviews, and its linked GitHub issues (issues.getGithub). Only the person who holds the gateway's GitHub sign-in may; agents may not. The gateway keeps what it read in memory only. */
export interface IssuesGetGithubParams {
  /** Whose issues: the caller or a group they are in, asked of the access policy on the caller's closure now. Omitted is the caller; a guest from another gateway must name it and is never its owner. Someone outside the owner reaches only what is shared with them: an issue (read, readText, comment) or a project (list and follow with its projectId, and the issues under one), each asked of the policy with the shares that reach it now. */
  owner?: WorkOwner
  /** The issue: its identity, or its number as digits (12 for #12). */
  issueId: string
  /** How old a held read may be. */
  refresh: IssueGithubRefresh
}
/** One check run on a pull request's head commit. */
export interface IssueGithubCheck {
  /** The check's name. */
  name: string
  /** Where the check stands. */
  state: "passed" | "failed" | "running" | "queued" | "skipped"
  /** How long a finished check took. */
  seconds?: number
}
/** A pull request linked to the issue, or one that cross-references a linked GitHub issue. */
export interface IssueGithubPull {
  /** owner/repository#number on GitHub. */
  reference: string
  /** The pull request's title. */
  title: string
  /** Where the pull request stands. */
  state: "open" | "draft" | "merged" | "closed"
  /** Merged; else failed when any check failed; else passed when every check passed or was skipped; else running. noChecks when it has none. */
  roll: "merged" | "failed" | "passed" | "running" | "noChecks"
  /** Its commits. */
  commits: number
  /** The branch it merges into. */
  base: string
  /** Who merged it. */
  mergedBy?: string
  /** Whether it conflicts with its base. Missing while GitHub has not worked it out. */
  conflicts?: boolean
  /** Who reviewed it, first review first. */
  reviewers: string[]
  /** Changes requested when any reviewer's latest review asks for them; else approved when any approved; else commented; else none. Unknown when the pull has more reviews than are read, so no decision is claimed. */
  review: "none" | "commented" | "approved" | "changesRequested" | "unknown"
  /** Its head commit's check runs, at most 50. */
  checks: IssueGithubCheck[]
  /** It has more checks than shown. */
  checksTruncated: boolean
  /** Not merged, and a check on its head commit is still running or queued, or it has more check runs than are read. Worked out from every run read, not only the ones shown. */
  checking: boolean
}
/** A GitHub issue linked to the issue. */
export interface IssueGithubIssue {
  /** owner/repository#number on GitHub. */
  reference: string
  /** The GitHub issue's title. */
  title: string
  /** It is closed on GitHub. */
  closed: boolean
}
/** What GitHub says about an issue's links, as the gateway last read it. */
export interface IssuesGetGithubResult {
  /** The issue read. */
  issueId: string
  /** When the gateway read GitHub for this, in Unix milliseconds. */
  readAtMs: number
  /** The read is inside its freshness window. False when GitHub could not be read again and this is the read held from before. */
  fresh: boolean
  /** GitHub's rate limit holds reads back until then, in Unix milliseconds. */
  retryAtMs?: number
  /** At most 10, open ones first. */
  pullRequests: IssueGithubPull[]
  /** The linked GitHub issues. */
  issues: IssueGithubIssue[]
  /** More pull requests are linked than shown. */
  truncated: boolean
}
/** Start a new thread in the issue's project, named after the issue, and hand it the lead. The thread is sent the issue as its first message and starts work. */
export interface IssueStartLead {
  /** Coding agent the new thread runs on. Omitted takes the gateway's configured default. */
  agent?: string
  /** Initial catalog model identifier for the new thread. Omitted takes the agent's default. */
  model?: string
}
/** Why the gateway refused to read what an artifact holds, or to comment on it or record a new version. artifact_not_found and session_not_found also answer for one the caller may not reach, and session_not_found for a chat that was deleted. capabilities_refused: the chat is one another gateway shares, and it can't be changed from here. comment_target_gone: the artifact, or the comment that was answered, is no longer there. quota: the artifact holds as many comments, or the gateway as many bytes, as it keeps. rate_limited: the person wrote too many comments in a minute. request_reused: the request id was already used for something else. revision_moved: a newer version came after ifVersion. replace_required: someone else changed the same text since ifVersion. not_a_document: only a markdown or HTML artifact can be revised. version_limit_reached: the artifact has as many versions as the gateway keeps. attachment_not_found: the uploaded bytes are not held. */
export const ArtifactErrorCode = {
  ArtifactNotFound: "artifact_not_found",
  SessionNotFound: "session_not_found",
  CapabilitiesRefused: "capabilities_refused",
  CommentTargetGone: "comment_target_gone",
  Quota: "quota",
  RateLimited: "rate_limited",
  RequestReused: "request_reused",
  RevisionMoved: "revision_moved",
  ReplaceRequired: "replace_required",
  NotADocument: "not_a_document",
  VersionLimitReached: "version_limit_reached",
  AttachmentNotFound: "attachment_not_found",
} as const
export type ArtifactErrorCode = (typeof ArtifactErrorCode)[keyof typeof ArtifactErrorCode]
/** Why the gateway refused to change or list artifacts and folders. artifact_not_found, folder_not_found, project_not_found and session_not_found also answer for one the caller may not reach. revision_moved: it changed since the caller read it. folder_cycle: a folder can't go inside itself or a folder it holds. different_owner: a folder holds only what its own owner, a person or a team, has. type_changed: a new name keeps the artifact's type, which its extension says. library_limit_reached: the owner has as many folders, or folders inside each other, as the gateway keeps. artifact_storage_full: the artifacts hold as many bytes as the gateway keeps. link_limit_reached: the chat links as many artifacts as it may. kept_page_limit_reached: the person keeps as many pages in the panel as they may. request_reused: the request id was already used for something else. unavailable: the store did not answer, so a change may have been made; the same request again answers what became of it. */
export const LibraryErrorCode = {
  InvalidRequest: "invalid_request",
  ArtifactNotFound: "artifact_not_found",
  FolderNotFound: "folder_not_found",
  ProjectNotFound: "project_not_found",
  SessionNotFound: "session_not_found",
  RevisionMoved: "revision_moved",
  FolderCycle: "folder_cycle",
  DifferentOwner: "different_owner",
  TypeChanged: "type_changed",
  LibraryLimitReached: "library_limit_reached",
  ArtifactStorageFull: "artifact_storage_full",
  LinkLimitReached: "link_limit_reached",
  KeptPageLimitReached: "kept_page_limit_reached",
  RequestReused: "request_reused",
  Unavailable: "unavailable",
} as const
export type LibraryErrorCode = (typeof LibraryErrorCode)[keyof typeof LibraryErrorCode]
/** Keep one version of a page an agent made in the caller's own panel. It goes after the pages kept before it; a page that is kept already stays in its place and shows this version and title from now on. The artifact must be an HTML page a view could show, and one the caller may read. Only a connection signed in as a person on their own gateway may ask. */
export interface KeptPagesAddParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact the page is. */
  artifactId: ArtifactId
  /** The version to keep. */
  version: ArtifactVersion
  /** What the page is called where it is kept. */
  title: string
}
/** Take a page out of the caller's own panel. The artifact stays. A page that is not kept changes nothing. Only a connection signed in as a person on their own gateway may ask. */
export interface KeptPagesRemoveParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact the page is. */
  artifactId: ArtifactId
}
/** Follow the pages the caller keeps in their panel: all of them at once, and again after each change. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. Only a connection signed in as a person on their own gateway may ask. */
export interface KeptPagesFollowParams {
  followId: FollowId
}
/** A page the person keeps in their panel. */
export interface KeptPage {
  /** The artifact the page is. */
  artifactId: ArtifactId
  /** The version that is kept. */
  version: ArtifactVersion
  /** What it is called here. */
  title: string
  /** What that version is read by. */
  digest: string
  /** Its bytes. */
  size: number
}
/** Every page the caller keeps now, in the order they were kept. */
export interface KeptPagesFollowed {
  /** The pages. */
  pages: KeptPage[]
}
/** An artifact's name and place after a change. */
export interface ArtifactPlacement {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** Its name. */
  name: string
  /** Where it is. */
  place: ArtifactPlace
  /** The artifact's change number: the owner counts every change to it. Apply an answer only when its number is higher than the one shown. */
  revision: number
}
/** Make an artifact without a chat. It is a document that holds one empty line, so only a Markdown name is allowed (invalid_request otherwise). It belongs to the owner of the folder or project it is made in, and to the caller elsewhere. The same request again answers the same artifact, as it is then. */
export interface ArtifactsCreateBlankParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** Its file name. */
  name: string
  /** Where to put it. */
  place: ArtifactPlace
}
/** Rename an artifact. Its id, versions, comments and links stay. */
export interface ArtifactsRenameParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** The artifact's name when the caller began to type the new one. Another name since then refuses the call revision_moved and changes nothing. */
  ifName: string
  /** The new name. */
  name: string
}
/** Put an artifact somewhere else. Two moves are ordered by the gateway, and the later one stands. */
export interface ArtifactsMoveParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** Where to put it. */
  place: ArtifactPlace
}
/** Delete an artifact with all its versions and comments, whichever chats link to it. A published page of it stays until pages.unpublish. */
export interface ArtifactsDeleteParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
}
/** Acknowledgement for a change that leaves nothing to show. */
export interface LibraryChangeResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** True when this request made the change, or made it earlier; false when it was already so. */
  applied: boolean
}
/** List the chats that link to an artifact and that the caller may read, the one that made it first. */
export interface ArtifactsListSessionsParams {
  /** The artifact. */
  artifactId: ArtifactId
  /** The previous page's next; absent for the first page. */
  after?: ListCursor
}
/** One chat that links to an artifact. */
export interface ArtifactSession {
  /** The chat. */
  sessionId: string
  /** Its title. Absent when none is on record. */
  title?: string
  /** Whether the artifact was made in it. */
  made: boolean
  /** When it was linked, in milliseconds since the Unix epoch. */
  linkedAtMs: number
}
/** One page of the chats that link to an artifact. Empty when every one was deleted. */
export interface ArtifactsListSessionsResult {
  /** The artifact. */
  artifactId: ArtifactId
  /** This page's chats. */
  items: ArtifactSession[]
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ListCursor
}
/** Link a chat to an artifact, so the chat's agent can read and edit it and Show chat opens that chat (artifacts.linkSession), or end that link (artifacts.unlinkSession). The artifact and the chat both stay. Linking is for the artifact's owner, into a chat they may act in; the chat's owner may also end a link. */
export interface ArtifactLinkParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** The chat to link or unlink. */
  sessionId: string
}
/** Follow one artifact, without following a chat's messages. Where it stands is told at once and each time it changed. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. */
export interface ArtifactsFollowParams {
  followId: FollowId
  /** The chat it is followed through, by whoever may read that chat. Absent, the gateway uses any way the caller may reach the artifact. Only a connection signed in as a person on their own gateway may leave it out. */
  sessionId?: string
  /** The artifact. */
  artifactId: ArtifactId
}
/** Where a followed artifact stands. Several changes made close together come as one. */
export interface ArtifactsFollowed {
  /** Its newest version. */
  version: ArtifactVersion
  /** The artifact's change number: the owner counts every change to it. Apply an answer only when its number is higher than the one shown. */
  revision: number
}
/** One folder. */
export interface ArtifactFolder {
  /** The folder. */
  folderId: ArtifactFolderId
  /** Its name. */
  name: string
  /** Where it is. */
  place: ArtifactPlace
  /** The project it is in, however deep inside other folders. Absent outside every project. */
  projectId?: string
  /** Whose it is: own, or group for one a team of the caller has. It holds only what the same owner has. */
  reach: ArtifactReach
  /** The folder's change number: the owner counts every change to it. Apply an answer only when its number is higher than the one shown. */
  revision: number
}
/** A folder's name and place after a change. */
export interface FolderPlacement {
  /** The folder. */
  folderId: ArtifactFolderId
  /** Its name. */
  name: string
  /** Where it is. */
  place: ArtifactPlace
  /** The folder's change number: the owner counts every change to it. Apply an answer only when its number is higher than the one shown. */
  revision: number
}
/** List the folders the caller may read, at any depth, everywhere or in one project. Each names where it is. A page can hold fewer folders while next is present: page on next, never on the count. */
export interface FoldersListParams {
  /** Only folders in this project. */
  projectId?: string
  /** The previous page's next; absent for the first page. */
  after?: ListCursor
}
/** One page of folders, in the order they were made. */
export interface FoldersListResult {
  /** This page's folders. */
  items: ArtifactFolder[]
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ListCursor
}
/** Make a folder. */
export interface FoldersCreateParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** Its name. */
  name: string
  /** Where to put it. */
  place: ArtifactPlace
}
/** Rename a folder. */
export interface FoldersRenameParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The folder. */
  folderId: ArtifactFolderId
  /** The folder's name when the caller began to type the new one. Another name since then refuses the call revision_moved and changes nothing. */
  ifName: string
  /** The new name. */
  name: string
}
/** Put a folder, with everything in it, somewhere else. Two moves are ordered by the gateway, and the later one stands unless it would put a folder inside itself (folder_cycle). */
export interface FoldersMoveParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The folder. */
  folderId: ArtifactFolderId
  /** Where to put it. */
  place: ArtifactPlace
}
/** Delete a folder. What it held moves to where the folder was; no artifact is deleted. */
export interface FoldersDeleteParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The folder. */
  folderId: ArtifactFolderId
}
/** The folder after a change. */
export interface FolderChangeResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The folder. */
  folder: FolderPlacement
}
/** Why a provider check was refused. audit_unavailable: the check could not be recorded, so its result is not told. */
export const ProviderProbeErrorCode = { AuditUnavailable: "audit_unavailable" } as const
export type ProviderProbeErrorCode =
  (typeof ProviderProbeErrorCode)[keyof typeof ProviderProbeErrorCode]
/** What a step does. start: where a run begins, once in each workflow. script: computes a value. agent: gives work to an agent, in a session of its own or in one that is there. if: chooses the yes or the no by a script that gives true or false. ask: asks the person yes or no, and waits. stop: a deliberate end. */
export const WorkflowStepKind = {
  Start: "start",
  Script: "script",
  Agent: "agent",
  If: "if",
  Ask: "ask",
  Stop: "stop",
} as const
export type WorkflowStepKind = (typeof WorkflowStepKind)[keyof typeof WorkflowStepKind]
/** Which way a link is taken, after an if or an ask. */
export const WorkflowWay = { Yes: "yes", No: "no" } as const
export type WorkflowWay = (typeof WorkflowWay)[keyof typeof WorkflowWay]
/** One step of a workflow. */
export interface WorkflowStep {
  /** The step, unique in its workflow. */
  stepId: string
  /** What a person reads on the map. */
  name: string
  /** What it does. */
  kind: WorkflowStepKind
  /** Plain words: what an agent is asked, what an if stands for, or the question of an ask. Left out for the other kinds. */
  text?: string
  /** The JavaScript function of a script or an if. It is given { start, steps, now } and gives a JSON value; for an if, true or false. Left out for the other kinds. */
  code?: string
  /** For an agent only: the session that is asked, as its next turn. Left out, the agent works in a session of its own. */
  sessionId?: string
  /** Where a person put it on the map. Left out where the map finds a place itself. */
  place?: WorkflowPlace
}
/** A step's middle on the map, in points from the start. */
export interface WorkflowPlace {
  /** To the right. */
  x: number
  /** Down. */
  y: number
}
/** One step comes after another. */
export interface WorkflowLink {
  /** The step before. */
  from: string
  /** The step after. */
  to: string
  /** Which way, when the step before is an if or an ask. Left out otherwise. */
  when?: WorkflowWay
}
/** When a workflow starts by itself: once, with atMs, or again and again, with cron and timeZone. */
export interface WorkflowStarts {
  /** Once, at this Unix time in milliseconds. A time that has passed starts nothing. */
  atMs?: number
  /** A cron expression of five fields: minute, hour, day of the month, month, day of the week. At least five minutes between two starts. */
  cron?: string
  /** The time zone the cron expression is read in, such as Europe/Paris. */
  timeZone?: string
}
/** Why a workflow no longer starts by itself, until it is saved again. not_allowed: who saved it last may no longer start it. unfinished: it misses something. failing: three runs in a row that it started failed. daily_limit: 500 starts of this person's in 24 hours. */
export const WorkflowScheduleOff = {
  NotAllowed: "not_allowed",
  Unfinished: "unfinished",
  Failing: "failing",
  DailyLimit: "daily_limit",
} as const
export type WorkflowScheduleOff =
  (typeof WorkflowScheduleOff)[keyof typeof WorkflowScheduleOff]
/** A workflow as it is saved: its steps and what comes after what. At most 48 KiB as JSON. */
export interface WorkflowForm {
  /** What a person calls it. */
  name: string
  /** Its steps, in the order they are listed. */
  steps: WorkflowStep[]
  /** What comes after what. No link leads back to an earlier step. */
  links: WorkflowLink[]
  /** When it starts by itself. Left out, it runs only when it is started. */
  starts?: WorkflowStarts
}
/** What a step still misses before the workflow can run. nothing_after_start: no step comes after the start. nothing_leads_here: no way from the start leads to it. no_script: its script is empty. no_words: what it asks is empty. yes_leads_nowhere, no_leads_nowhere: nothing comes after that way. */
export const WorkflowMissing = {
  NothingAfterStart: "nothing_after_start",
  NothingLeadsHere: "nothing_leads_here",
  NoScript: "no_script",
  NoWords: "no_words",
  YesLeadsNowhere: "yes_leads_nowhere",
  NoLeadsNowhere: "no_leads_nowhere",
} as const
export type WorkflowMissing = (typeof WorkflowMissing)[keyof typeof WorkflowMissing]
/** One thing a workflow misses. */
export interface WorkflowGap {
  /** The step, unique in its workflow. */
  stepId: string
  /** What is missing. */
  missing: WorkflowMissing
}
/** One saved workflow, without its steps. */
export interface WorkflowSummary {
  /** The workflow: up to 64 letters, digits, dashes and underscores, chosen by who made it. */
  workflowId: string
  /** What a person calls it. */
  name: string
  /** How often it was saved. */
  revision: number
  /** When it was last saved, in Unix milliseconds. */
  changedAtMs: number
  /** When it starts by itself. Absent when it runs only when it is started. */
  starts?: WorkflowStarts
  /** When it starts by itself next, in Unix milliseconds. Absent when nothing is ahead. */
  nextAtMs?: number
  /** Why it no longer starts by itself. Absent while it does. */
  off?: WorkflowScheduleOff
}
/** The person's workflows (workflows.list). */
export interface WorkflowsListResult {
  /** The last changed first. */
  items: WorkflowSummary[]
  /** False when some were left out because the answer would not fit one frame. */
  complete: boolean
}
/** Read one workflow (workflows.get). */
export interface WorkflowsGetParams {
  /** The workflow: up to 64 letters, digits, dashes and underscores, chosen by who made it. */
  workflowId: string
  /** Read it as this run has it, which later saves don't change. Left out, as it is saved now. */
  runId?: string
}
/** One workflow. */
export interface WorkflowsGetResult {
  /** The workflow: up to 64 letters, digits, dashes and underscores, chosen by who made it. */
  workflowId: string
  /** The revision read. */
  revision: number
  /** Its steps and links. */
  form: WorkflowForm
  /** What it misses. It runs only when this is empty. */
  gaps: WorkflowGap[]
  /** When it starts by itself next, in Unix milliseconds. Absent when nothing is ahead. */
  nextAtMs?: number
  /** Why it no longer starts by itself. Absent while it does. */
  off?: WorkflowScheduleOff
}
/** Create a workflow, or replace the one that is there (workflows.save). A run that began keeps the workflow it began with. */
export interface WorkflowsSaveParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The workflow: up to 64 letters, digits, dashes and underscores, chosen by who made it. */
  workflowId: string
  /** Its steps and links. */
  form: WorkflowForm
  /** The revision it replaces, or 0 for a new one. Refused revision_moved when another is there. */
  ifRevision: number
}
/** What was saved. */
export interface WorkflowsSaveResult {
  /** The revision now. */
  revision: number
  /** What it misses. It is saved all the same, and runs only when this is empty. */
  gaps: WorkflowGap[]
}
/** Delete a workflow and its runs for good (workflows.delete). */
export interface WorkflowsDeleteParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The workflow: up to 64 letters, digits, dashes and underscores, chosen by who made it. */
  workflowId: string
}
/** Where a run is. stopping: it was asked to stop and has not ended. */
export const WorkflowRunStanding = {
  Running: "running",
  Stopping: "stopping",
  Done: "done",
  Failed: "failed",
  Stopped: "stopped",
} as const
export type WorkflowRunStanding =
  (typeof WorkflowRunStanding)[keyof typeof WorkflowRunStanding]
/** One run of a workflow, without its steps. */
export interface WorkflowRunSummary {
  /** The run: up to 64 letters, digits, dashes and underscores, chosen by who started it. */
  runId: string
  /** Where it is. */
  standing: WorkflowRunStanding
  /** How often it was tried. */
  tries: number
  /** When it began, in Unix milliseconds. */
  startedAtMs: number
  /** The time it was due, in Unix milliseconds. Absent when somebody started it. */
  dueAtMs?: number
  /** When it ended, in Unix milliseconds. Absent while it goes on. */
  endedAtMs?: number
}
/** Read a workflow's last runs (workflowRuns.list). */
export interface WorkflowRunsListParams {
  /** The workflow: up to 64 letters, digits, dashes and underscores, chosen by who made it. */
  workflowId: string
}
/** The last runs of a workflow. */
export interface WorkflowRunsListResult {
  /** The newest first. */
  items: WorkflowRunSummary[]
  /** False when there are earlier runs. */
  complete: boolean
}
/** Where a step is. next: it has not begun. now: it is being done. asking: it waits for the person's yes or no. done: it gave its value. passed_by: the run went another way. failed: it ended the run. cut_off: it was being done when the run ended. */
export const WorkflowStepStanding = {
  Next: "next",
  Now: "now",
  Asking: "asking",
  Done: "done",
  PassedBy: "passed_by",
  Failed: "failed",
  CutOff: "cut_off",
} as const
export type WorkflowStepStanding =
  (typeof WorkflowStepStanding)[keyof typeof WorkflowStepStanding]
/** Why a step failed. script_threw: its script threw. script_too_slow, script_too_big: past the time or the memory a script has. not_json: it gave something that is not JSON. not_yes_or_no: the script of an if gave neither true nor false. gave_too_much: it gave more than 16 KiB. scripts_unavailable: scripts can't run here. agent_unavailable: no agent took the work. agent_failed: the agent ended without a reply. broken: Nessa's own fault. */
export const WorkflowStepFailure = {
  ScriptThrew: "script_threw",
  ScriptTooSlow: "script_too_slow",
  ScriptTooBig: "script_too_big",
  NotJson: "not_json",
  NotYesOrNo: "not_yes_or_no",
  GaveTooMuch: "gave_too_much",
  ScriptsUnavailable: "scripts_unavailable",
  AgentUnavailable: "agent_unavailable",
  AgentFailed: "agent_failed",
  Broken: "broken",
} as const
export type WorkflowStepFailure =
  (typeof WorkflowStepFailure)[keyof typeof WorkflowStepFailure]
/** Where one step of a run is. */
export interface WorkflowRunStep {
  /** The step, unique in its workflow. */
  stepId: string
  /** Where it is. */
  standing: WorkflowStepStanding
  /** The way an if or an ask took. */
  way?: WorkflowWay
  /** The start of what it gave, as JSON text of at most 240 characters. workflowRuns.getStep answers all of it. */
  gave?: string
  /** The session its agent works in. */
  sessionId?: string
  /** Why it failed. */
  failure?: WorkflowStepFailure
  /** What the script or the agent said about the failure. */
  reason?: string
}
/** Follow the person's workflows: what workflows.list answers, told whole at once and each time it differs. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. */
export interface WorkflowsFollowListParams {
  followId: FollowId
}
/** Follow a workflow's last runs: what workflowRuns.list answers, told whole at once and each time it differs. Ends when the workflow is deleted. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. */
export interface WorkflowRunsFollowListParams {
  followId: FollowId
  /** The workflow: up to 64 letters, digits, dashes and underscores, chosen by who made it. */
  workflowId: string
}
/** Follow one run: what workflowRuns.get answers, told whole at once and each time it differs. Goes on after the run has ended, because trying again changes it. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. */
export interface WorkflowRunsFollowViewParams {
  followId: FollowId
  /** The run: up to 64 letters, digits, dashes and underscores, chosen by who started it. */
  runId: string
}
/** Name one run. */
export interface WorkflowRunParams {
  /** The run: up to 64 letters, digits, dashes and underscores, chosen by who started it. */
  runId: string
}
/** Name one run and the request to change it (workflowRuns.stop, workflowRuns.retry). */
export interface WorkflowRunChangeParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The run: up to 64 letters, digits, dashes and underscores, chosen by who started it. */
  runId: string
}
/** One run and where each of its steps is (workflowRuns.get). */
export interface WorkflowRun {
  /** The run: up to 64 letters, digits, dashes and underscores, chosen by who started it. */
  runId: string
  /** The workflow: up to 64 letters, digits, dashes and underscores, chosen by who made it. */
  workflowId: string
  /** The revision of the workflow it runs. */
  revision: number
  /** Where it is. */
  standing: WorkflowRunStanding
  /** How often it was tried. */
  tries: number
  /** When it began, in Unix milliseconds. */
  startedAtMs: number
  /** The time it was due, in Unix milliseconds. Absent when somebody started it. */
  dueAtMs?: number
  /** When it ended, in Unix milliseconds. Absent while it goes on. */
  endedAtMs?: number
  /** Its steps, in the workflow's order. */
  steps: WorkflowRunStep[]
}
/** Run one script on given values as a step would, and keep nothing (workflows.runScript). */
export interface WorkflowsRunScriptParams {
  /** The script: one JavaScript function of { start, steps, now }. */
  code: string
  /** What the run would have started with, as JSON text. Null when left out. */
  startJson?: string
  /** What the steps before it would have given, as JSON text: an object by step id. Empty when left out. */
  stepsJson?: string
  /** Whether it is the script of an if, which must give true or false. */
  decides?: boolean
}
/** What a tried script gave, or why it failed. One of json and failure is there. */
export interface WorkflowsRunScriptResult {
  /** What it gave, as JSON text. */
  json?: string
  /** Why it failed. */
  failure?: WorkflowStepFailure
  /** What the script said about the failure. */
  reason?: string
}
/** Read what one step of a run gave (workflowRuns.getStep). */
export interface WorkflowRunsGetStepParams {
  /** The run: up to 64 letters, digits, dashes and underscores, chosen by who started it. */
  runId: string
  /** The step, unique in its workflow. */
  stepId: string
}
/** What one step gave. */
export interface WorkflowRunsGetStepResult {
  /** All of it, as JSON text. Absent when it gave nothing yet. */
  json?: string
}
/** Start a run (workflowRuns.start). The same runId again, with the same params, answers the run that began. */
export interface WorkflowRunsStartParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The run: up to 64 letters, digits, dashes and underscores, chosen by who started it. */
  runId: string
  /** The workflow: up to 64 letters, digits, dashes and underscores, chosen by who made it. */
  workflowId: string
  /** The revision to run. Refused revision_moved when it was saved since. */
  ifRevision: number
  /** What the run starts with, as JSON text. Left out, null. */
  inputJson?: string
}
/** Answer a waiting question of a run (workflowRuns.answer). */
export interface WorkflowRunsAnswerParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The run: up to 64 letters, digits, dashes and underscores, chosen by who started it. */
  runId: string
  /** The step, unique in its workflow. */
  stepId: string
  /** The answer. */
  yes: boolean
}
/** Why a workflow can't be saved. The limits: 64 steps, 192 links, 80 characters in a name, 48 KiB in all. not_a_time: when it starts is no time, no cron expression or no time zone, or never comes. too_often: less than five minutes between two starts. */
export const WorkflowProblem = {
  TooLarge: "too_large",
  NameLength: "name_length",
  TooManySteps: "too_many_steps",
  TooManyLinks: "too_many_links",
  StepId: "step_id",
  StepParts: "step_parts",
  StepNameLength: "step_name_length",
  WordsTooLong: "words_too_long",
  ScriptTooLong: "script_too_long",
  RepeatedStep: "repeated_step",
  NotOneStart: "not_one_start",
  LinkToNowhere: "link_to_nowhere",
  RepeatedLink: "repeated_link",
  WrongWay: "wrong_way",
  LeadsToStart: "leads_to_start",
  GoesOnAfterStop: "goes_on_after_stop",
  Circle: "circle",
  NotATime: "not_a_time",
  TooOften: "too_often",
} as const
export type WorkflowProblem = (typeof WorkflowProblem)[keyof typeof WorkflowProblem]
/** Attached to a refusal coded workflow_invalid. */
export interface WorkflowInvalidDetails {
  /** What is wrong. */
  problem: WorkflowProblem
  /** The step it is about. */
  stepId?: string
}
/** Why the gateway refused a workflow method. workflow_not_found, workflow_run_not_found: no such one of this person's. workflow_invalid: its steps and links can't be drawn; details say why. workflow_unfinished: it misses something, so it doesn't run; workflows.get says what. workflow_running: a run of it has not ended, so it can't be deleted. workflow_limit_reached: 200 workflows. workflow_run_limit_reached: 20 runs that have not ended. workflow_run_ended: the run had already ended. workflow_run_not_failed: only a failed run is tried again. workflow_not_asked: that step asks nothing now. workflow_answered: it was already answered the other way. workflow_session_refused: a step asks in a chat that is gone, or that the caller may not write in. */
export const WorkflowErrorCode = {
  WorkflowNotFound: "workflow_not_found",
  WorkflowRunNotFound: "workflow_run_not_found",
  WorkflowInvalid: "workflow_invalid",
  WorkflowUnfinished: "workflow_unfinished",
  WorkflowRunning: "workflow_running",
  WorkflowLimitReached: "workflow_limit_reached",
  WorkflowRunLimitReached: "workflow_run_limit_reached",
  WorkflowRunEnded: "workflow_run_ended",
  WorkflowRunNotFailed: "workflow_run_not_failed",
  WorkflowNotAsked: "workflow_not_asked",
  WorkflowAnswered: "workflow_answered",
  WorkflowSessionRefused: "workflow_session_refused",
} as const
export type WorkflowErrorCode = (typeof WorkflowErrorCode)[keyof typeof WorkflowErrorCode]
/** What a definition is. */
export const DefinitionKind = { Agent: "agent", Skill: "skill" } as const
export type DefinitionKind = (typeof DefinitionKind)[keyof typeof DefinitionKind]
/** Whose agent file it is. nessa: an AGENT.md. claude: a file of .claude/agents. codex: a file of .codex/agents. */
export const DefinitionFormat = {
  Nessa: "nessa",
  Claude: "claude",
  Codex: "codex",
} as const
export type DefinitionFormat = (typeof DefinitionFormat)[keyof typeof DefinitionFormat]
/** A skill an agent has. */
export interface DefinitionSkill {
  /** The skill's name. */
  name: string
  /** Always this version. Left out, the one in use when a chat starts. */
  version?: number
}
/** What an agent runs with. It is part of its AGENT.md. */
export interface DefinitionRuns {
  /** The coding agent, such as claude. Left out, the one the chat has. */
  agent?: string
  /** The model. Left out, the one the chat has. */
  model?: string
  /** How much it thinks. Left out, what the chat has. */
  effort?: string
  /** All its skills. */
  skills: DefinitionSkill[]
}
/** How an agent or a skill is drawn. The app knows the words; the gateway only keeps them. */
export interface DefinitionLook {
  /** Its color. */
  color: string
  /** The shape of an agent, or the icon of a skill. */
  picture: string
}
/** A saved agent or skill. */
export interface DefinitionSummary {
  /** Its name, which never changes. An agent and a skill may have the same one. */
  name: string
  /** What the version in use says it is for. */
  description: string
  /** Its newest version. Versions go 1, 2, 3 and none is left out. */
  latest: number
  /** The version a chat gets when it names none. */
  inUse: number
  /** Put away: it is kept, takes no change, and no new chat starts with it. */
  archived: boolean
  /** When it last changed. */
  changedAtMs: number
  /** How it is drawn. Left out until somebody chose. */
  look?: DefinitionLook
  /** How many turns ran on any of its versions. */
  turns: number
  /** What the version in use of an agent runs with. A skill has none. */
  runs?: DefinitionRuns
}
/** One version. It never changes. */
export interface DefinitionVersion {
  /** Its number. */
  version: number
  /** The SHA-256 of its files. The same files have the same digest. */
  digest: string
  /** What its maker said about it. */
  note: string
  /** Who saved it. */
  savedBy: string
  /** When it was saved. */
  savedAtMs: number
}
/** List the caller's saved agents or skills by name (definitions.list), a page at a time. Archived ones are listed too. */
export interface DefinitionsListParams {
  /** Whether it is an agent or a skill. */
  kind: DefinitionKind
  /** Start after this name: the last one of the page before. */
  after?: string
}
/** A page of saved agents or skills. */
export interface DefinitionsListResult {
  /** In the order of their names. */
  items: DefinitionSummary[]
  /** Whether there are more after the last one here. */
  more: boolean
}
/** Read one version of a saved agent or skill with its files (definitions.get). */
export interface DefinitionsGetParams {
  /** Whether it is an agent or a skill. */
  kind: DefinitionKind
  /** Its name, which never changes. An agent and a skill may have the same one. */
  name: string
  /** Which version. Left out, the one in use. */
  version?: number
}
/** One file of a version, without its text. */
export interface DefinitionFileAbout {
  /** Where it is inside the agent or skill, with forward slashes. */
  path: string
  /** How long it is. */
  bytes: number
  /** The SHA-256 of its text. */
  digest: string
}
/** One version and what its files are. definitions.readFile reads what they say. */
export interface DefinitionsGetResult {
  /** The newest version. */
  latest: number
  /** The version in use. */
  inUse: number
  /** Whether it is put away. */
  archived: boolean
  /** The version that was read. */
  version: DefinitionVersion
  /** All its files, in the order of their paths. */
  files: DefinitionFileAbout[]
  /** What this version says it is for. */
  description: string
  /** What this version of an agent runs with. A skill has none. */
  runs?: DefinitionRuns
  /** The byte of the SKILL.md or AGENT.md where the text below its header begins. */
  bodyStart: number
}
/** Read a file of a saved agent or skill (definitions.readFile), a part at a time. */
export interface DefinitionsReadFileParams {
  /** Whether it is an agent or a skill. */
  kind: DefinitionKind
  /** Its name, which never changes. An agent and a skill may have the same one. */
  name: string
  /** Which version. */
  version: number
  /** Where it is inside the agent or skill, with forward slashes. */
  path: string
  /** The byte to read on from: next of the part before. Left out, the beginning. */
  from?: number
}
/** A part of a file. */
export interface DefinitionsReadFileResult {
  /** What this part says. */
  text: string
  /** How long the whole file is. */
  bytes: number
  /** Where the next part begins. Left out at the end of the file. */
  next?: number
}
/** List the versions of a saved agent or skill, the newest first (definitions.listVersions), a page at a time. */
export interface DefinitionsListVersionsParams {
  /** Whether it is an agent or a skill. */
  kind: DefinitionKind
  /** Its name, which never changes. An agent and a skill may have the same one. */
  name: string
  /** Only versions older than this one: the last one of the page before. */
  before?: number
}
/** A page of versions, without their files. */
export interface DefinitionsListVersionsResult {
  /** The newest first. */
  items: DefinitionVersion[]
  /** Whether there are older ones than the last one here. */
  more: boolean
}
/** One file of the version to save. With a text alone, that is the file. With nothing, the file is the one of baseVersion. With a text and keepStart or keepEnd, the text stands between the kept beginning and the kept end of that file, so a long file can be changed without sending all of it. */
export interface DefinitionFileChange {
  /** Where it is inside the agent or skill, with forward slashes. */
  path: string
  /** What it says, or what stands between the kept parts. */
  text?: string
  /** How many bytes stay from the beginning of the file in baseVersion. */
  keepStart?: number
  /** How many bytes stay at its end. */
  keepEnd?: number
}
/** Save a new version of an agent or a skill, or its first (definitions.save). The first version is in use at once. A later one is used once definitions.setInUse says so. Files that are the same as the newest version's make no new version. */
export interface DefinitionsSaveParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** Whether it is an agent or a skill. */
  kind: DefinitionKind
  /** Its name, which never changes. An agent and a skill may have the same one. */
  name: string
  /** All its files: a skill has a SKILL.md and may have more, an agent has only an AGENT.md. A file that is not named here is not in the new version. A file holds at most 256 KiB, all of them 1 MiB. The name in the file is the name given here. */
  files: DefinitionFileChange[]
  /** What changed and why, for people. */
  note?: string
  /** The newest version the caller knows, 0 for a new one. Refused definition_changed when there is a newer one. */
  ifLatest: number
  /** The version that files without a whole text are taken from. */
  baseVersion?: number
  /** Written into the header of the SKILL.md or AGENT.md in place of what it says there. */
  description?: string
  /** Written into the header of the AGENT.md in place of what it says there. Not for a skill. */
  runs?: DefinitionRuns
}
/** Say which version of an agent or a skill is in use (definitions.setInUse). Older ones can be used again. Chats that started with another version keep it. */
export interface DefinitionsSetInUseParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** Whether it is an agent or a skill. */
  kind: DefinitionKind
  /** Its name, which never changes. An agent and a skill may have the same one. */
  name: string
  /** The version to use from now on. */
  version: number
  /** The version in use the caller knows. Refused definition_changed when it is another by now. */
  ifInUse: number
}
/** Put an agent or a skill away, or take it back (definitions.setArchived). Nothing of it is deleted. */
export interface DefinitionsSetArchivedParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** Whether it is an agent or a skill. */
  kind: DefinitionKind
  /** Its name, which never changes. An agent and a skill may have the same one. */
  name: string
  /** True to put it away, false to take it back. */
  archived: boolean
}
/** The agent or skill as the change left it. */
export interface DefinitionChanged {
  /** The version the change was about. For definitions.setArchived, the one in use. */
  version: number
  /** The newest version. */
  latest: number
  /** The version in use. */
  inUse: number
  /** Whether it is put away. */
  archived: boolean
}
/** What became of a field. same: it says the same. changed: it had to say it another way. kept_aside: Nessa has no such field, and keeps it to give it back to the tool it came from. dropped: the other tool has no place for it. */
export const DefinitionFieldFate = {
  Same: "same",
  Changed: "changed",
  KeptAside: "kept_aside",
  Dropped: "dropped",
} as const
export type DefinitionFieldFate =
  (typeof DefinitionFieldFate)[keyof typeof DefinitionFieldFate]
/** What became of one field. */
export interface DefinitionFieldReport {
  /** The field's name in the file that was sent. The text below the header, and Codex's developer_instructions, are called instructions; Codex's model_reasoning_effort is called effort. */
  field: string
  /** What became of it. */
  fate: DefinitionFieldFate
}
/** Turn an agent's file into another tool's (definitions.convert). Nothing is saved: send the text to definitions.save to keep it. Skills need no turning, because every tool reads the same SKILL.md. */
export interface DefinitionsConvertParams {
  /** Whose file it is. */
  from: DefinitionFormat
  /** Whose file to make of it. */
  to: DefinitionFormat
  /** The file. */
  text: string
}
/** The file, turned. */
export interface DefinitionsConvertResult {
  /** The other tool's file. */
  text: string
  /** What became of every field. Comments are not fields: they may be gone without a word. */
  fields: DefinitionFieldReport[]
}
/** What is wrong with a file. missing: it, or the field, is not there. unreadable: it can't be read as what it should be. unknown_field: an AGENT.md has no such field, or an agent no such file. path: the path leaves the folder, or can't be a path everywhere. twice: it is there two times. too_many: more files, fields or skills than fit. too_large: too long. other_name: the file says another name than the one it is saved under. */
export const DefinitionProblem = {
  Missing: "missing",
  Unreadable: "unreadable",
  UnknownField: "unknown_field",
  Path: "path",
  Twice: "twice",
  TooMany: "too_many",
  TooLarge: "too_large",
  OtherName: "other_name",
} as const
export type DefinitionProblem = (typeof DefinitionProblem)[keyof typeof DefinitionProblem]
/** Attached to a refusal coded definition_invalid. */
export interface DefinitionInvalidDetails {
  /** What is wrong. */
  problem: DefinitionProblem
  /** The file it is about. */
  file: string
  /** The field it is about. */
  field?: string
}
/** Why the gateway refused a definitions method. definition_not_found: no agent or skill of the caller has that name. definition_version_not_found: it has no such version. definition_file_not_found: the version has no such file. definition_skill_not_found: the agent names a skill, or a version of one, that is not saved. definition_invalid: a file can't be used; details say why. definition_changed: there is a newer version, or another one is in use; read it again. definition_archived: it is put away; take it back first. definitions_full: 500 agents and skills. definition_versions_full: 1,000 versions. */
export const DefinitionErrorCode = {
  DefinitionNotFound: "definition_not_found",
  DefinitionVersionNotFound: "definition_version_not_found",
  DefinitionSkillNotFound: "definition_skill_not_found",
  DefinitionInvalid: "definition_invalid",
  DefinitionChanged: "definition_changed",
  DefinitionArchived: "definition_archived",
  DefinitionsFull: "definitions_full",
  DefinitionVersionsFull: "definition_versions_full",
  DefinitionFileNotFound: "definition_file_not_found",
} as const
export type DefinitionErrorCode =
  (typeof DefinitionErrorCode)[keyof typeof DefinitionErrorCode]
/** Count how each version of a saved agent or skill has done (definitions.listNumbers), the newest version first, a page at a time. Versions no turn ran on are left out. */
export interface DefinitionsListNumbersParams {
  /** Whether it is an agent or a skill. */
  kind: DefinitionKind
  /** Its name, which never changes. An agent and a skill may have the same one. */
  name: string
  /** Only versions older than this one: the last one of the page before. */
  before?: number
}
/** The turns of all chats started with one version, added up. A turn counts once it has ended. Turns that ran while Nessa stopped are not in it. A turn that finished says the agent came to its end by itself, not that its answer was right. */
export interface DefinitionNumbers {
  /** The version. */
  version: number
  /** Turns that ended. The next three add up to it. */
  turns: number
  /** Turns that came to their end by themselves. */
  finished: number
  /** Turns that were stopped before their end. */
  stopped: number
  /** Turns that ended in an error. definitions.listTurns says which. */
  failed: number
  /** For a skill: turns in which the agent read it. Always 0 for an agent. */
  turnsLoaded: number
  /** How long the turns took together, in milliseconds. */
  durationMs: number
  /** Turns whose agent said how many tokens it used. The next two are only of these. */
  turnsWithTokens: number
  /** Tokens read. */
  inputTokens: number
  /** Tokens written. */
  outputTokens: number
  /** Tools called. */
  toolCalls: number
  /** Tool calls that were allowed and failed. */
  toolFailures: number
  /** Tool calls that were not allowed. */
  toolDenials: number
  /** When the last of these turns ended, in Unix milliseconds. */
  lastAtMs: number
}
/** A page of versions with their numbers. */
export interface DefinitionsListNumbersResult {
  /** The newest version first. */
  items: DefinitionNumbers[]
  /** Whether there are older ones than the last one here. */
  more: boolean
}
/** List the turns that ran on a saved agent or skill (definitions.listTurns), the last one first, a page at a time. */
export interface DefinitionsListTurnsParams {
  /** Whether it is an agent or a skill. */
  kind: DefinitionKind
  /** Its name, which never changes. An agent and a skill may have the same one. */
  name: string
  /** Only the turns of this version. */
  version?: number
  /** Only turns before this one: the number of the last one of the page before. */
  before?: number
}
/** How a turn ended. finished: it came to its end by itself. stopped: it was stopped before that. failed: it ended in an error. */
export const DefinitionTurnOutcome = {
  Finished: "finished",
  Stopped: "stopped",
  Failed: "failed",
} as const
export type DefinitionTurnOutcome =
  (typeof DefinitionTurnOutcome)[keyof typeof DefinitionTurnOutcome]
/** One turn that ended. */
export interface DefinitionTurn {
  /** Its place among all turns kept. Later turns have higher ones. */
  number: number
  /** The version it ran on. */
  version: number
  /** The chat. It may be deleted by now. */
  sessionId: string
  /** The turn in that chat. */
  turnId: string
  /** How it ended. */
  outcome: DefinitionTurnOutcome
  /** What kind of error ended it, such as output_limit, request_limit or refused. */
  error?: string
  /** The model it ran on. */
  model?: string
  /** When it ended, in Unix milliseconds. */
  endedAtMs: number
  /** How long it took, in milliseconds. */
  durationMs: number
  /** Tokens read, when the agent said. */
  inputTokens?: number
  /** Tokens written, when the agent said. */
  outputTokens?: number
  /** Tools called. */
  toolCalls: number
  /** Tool calls that were allowed and failed. */
  toolFailures: number
  /** Tool calls that were not allowed. */
  toolDenials: number
  /** For a skill: how often the agent read it in this turn. Always 0 for an agent. */
  loads: number
}
/** A page of turns. */
export interface DefinitionsListTurnsResult {
  /** The last turn first. */
  items: DefinitionTurn[]
  /** Whether there are older ones than the last one here. */
  more: boolean
}
/** Say how an agent or a skill is drawn (definitions.setLook). It makes no new version. */
export interface DefinitionsSetLookParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** Whether it is an agent or a skill. */
  kind: DefinitionKind
  /** Its name, which never changes. An agent and a skill may have the same one. */
  name: string
  /** How it is drawn from now on. */
  look: DefinitionLook
}
/** Whose folder. The name of an agent, such as claude: that agent's own, such as ~/.claude. shared: ~/.agents, which several tools read. */
export type DefinitionSource = string
/** Whether it is saved. new: nothing of that name is. changed: it is, but no version says the same. same: one of its versions says the same. */
export const DefinitionStanding = {
  New: "new",
  Changed: "changed",
  Same: "same",
} as const
export type DefinitionStanding =
  (typeof DefinitionStanding)[keyof typeof DefinitionStanding]
/** What a found agent or skill would be once it is saved. */
export interface DefinitionFoundReady {
  /** The name it would have. */
  name: string
  /** What it says it is for. */
  description: string
  /** Whether it is saved already. */
  standing: DefinitionStanding
  /** The newest version saved under that name, 0 for none. */
  latest: number
  /** The saved one is put away. It takes no new version until it is taken back. */
  archived: boolean
  /** What would become of each field of an agent. For a skill only what would change. */
  fields: DefinitionFieldReport[]
  /** Skills it names that are not saved yet. It can be brought in once they are. */
  needs: DefinitionSkill[]
  /** How many of its files would stay behind, because they are hidden, not text or lead out of its folder. */
  leftOut: number
}
/** An agent or a skill in a folder of another tool. It has ready or problem, never both. */
export interface DefinitionFound {
  /** Which one it is among those found. It stays the same as long as the file stays where it is. */
  id: string
  /** Whether it is an agent or a skill. */
  kind: DefinitionKind
  /** Whose folder it lies in. */
  source: DefinitionSource
  /** Where it was installed from, such as cloudflare/skills, when the program that installed it wrote that down. */
  origin?: string
  /** There when it can be saved. */
  ready?: DefinitionFoundReady
  /** There when it can't, with why. */
  problem?: DefinitionInvalidDetails
}
/** List the agents and skills in the folders of Claude and Codex on the gateway's computer (definitions.listFound), a page at a time. Nothing is saved. */
export interface DefinitionsListFoundParams {
  /** Start after this one: the id of the last one of the page before. */
  after?: string
}
/** A page of what was found. */
export interface DefinitionsListFoundResult {
  /** Claude's first, then Codex's, then the shared ones. */
  items: DefinitionFound[]
  /** Whether there are more after the last one here. */
  more: boolean
  /** Folders that could not be read in full, so something that lies there may be missing from the list. */
  unread: DefinitionSource[]
}
/** Save an agent or a skill that was found (definitions.addFound). The gateway reads it again and turns it, so its text is never sent. The first version is in use at once; for a name that is saved already it makes the next version, which is not. */
export interface DefinitionsAddFoundParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** Which one: its id from definitions.listFound. */
  id: string
  /** The name it was listed with. */
  name: string
  /** What changed and why, for people. */
  note?: string
  /** The newest version the caller knows, 0 for a new one. Refused definition_changed when there is a newer one. */
  ifLatest: number
}
/** Every right each right gives, itself among them. */
export const appRightsIncluded: Readonly<Record<PluginRight, readonly PluginRight[]>> = {
  "sessions.read": ["sessions.read"],
  "sessions.change": ["sessions.read", "sessions.change"],
  "sessions.read.everywhere": ["sessions.read", "sessions.read.everywhere"],
  "sessions.change.everywhere": [
    "sessions.read",
    "sessions.change",
    "sessions.read.everywhere",
    "sessions.change.everywhere",
  ],
  "issues.read": ["issues.read"],
  "issues.change": ["issues.read", "issues.change"],
  "issues.read.everywhere": ["issues.read", "issues.read.everywhere"],
  "issues.change.everywhere": [
    "issues.read",
    "issues.change",
    "issues.read.everywhere",
    "issues.change.everywhere",
  ],
  "artifacts.read": ["artifacts.read"],
  "artifacts.change": ["artifacts.read", "artifacts.change"],
  "artifacts.read.everywhere": ["artifacts.read", "artifacts.read.everywhere"],
  "artifacts.change.everywhere": [
    "artifacts.read",
    "artifacts.change",
    "artifacts.read.everywhere",
    "artifacts.change.everywhere",
  ],
  "records.read": ["records.read"],
  "records.change": ["records.read", "records.change"],
  "window.change": ["window.change"],
  "window.read.everywhere": ["window.read.everywhere"],
  "window.change.everywhere": [
    "window.change",
    "window.read.everywhere",
    "window.change.everywhere",
  ],
  "machines.read.everywhere": ["machines.read.everywhere"],
  "machines.change.everywhere": [
    "machines.read.everywhere",
    "machines.change.everywhere",
  ],
  "terminals.read.everywhere": ["terminals.read.everywhere"],
  "terminals.change.everywhere": [
    "terminals.read.everywhere",
    "terminals.change.everywhere",
  ],
  "sharing.read": ["sharing.read"],
  "sharing.change": ["sharing.read", "sharing.change"],
  "sharing.read.everywhere": ["sharing.read", "sharing.read.everywhere"],
  "sharing.change.everywhere": [
    "sharing.read",
    "sharing.change",
    "sharing.read.everywhere",
    "sharing.change.everywhere",
  ],
  "voice.read.everywhere": ["voice.read.everywhere"],
  "voice.change.everywhere": ["voice.read.everywhere", "voice.change.everywhere"],
  "usage.read.everywhere": ["usage.read.everywhere"],
  "usage.change.everywhere": ["usage.read.everywhere", "usage.change.everywhere"],
  "agents.read": ["agents.read"],
  "agents.change.everywhere": ["agents.read", "agents.change.everywhere"],
  "projects.read": ["projects.read"],
  "projects.change": ["projects.read", "projects.change"],
  "projects.read.everywhere": ["projects.read", "projects.read.everywhere"],
  "projects.change.everywhere": [
    "projects.read",
    "projects.change",
    "projects.read.everywhere",
    "projects.change.everywhere",
  ],
  "compute.read.everywhere": ["compute.read.everywhere"],
  "compute.change.everywhere": ["compute.read.everywhere", "compute.change.everywhere"],
  "simulators.read.everywhere": ["simulators.read.everywhere"],
  "simulators.change.everywhere": [
    "simulators.read.everywhere",
    "simulators.change.everywhere",
  ],
  "workflows.read.everywhere": ["workflows.read.everywhere"],
  "workflows.change.everywhere": [
    "workflows.read.everywhere",
    "workflows.change.everywhere",
  ],
  "messages.read.everywhere": ["messages.read.everywhere"],
  everything: [
    "sessions.read",
    "sessions.change",
    "sessions.read.everywhere",
    "sessions.change.everywhere",
    "issues.read",
    "issues.change",
    "issues.read.everywhere",
    "issues.change.everywhere",
    "artifacts.read",
    "artifacts.change",
    "artifacts.read.everywhere",
    "artifacts.change.everywhere",
    "records.read",
    "records.change",
    "window.change",
    "window.read.everywhere",
    "window.change.everywhere",
    "machines.read.everywhere",
    "machines.change.everywhere",
    "terminals.read.everywhere",
    "terminals.change.everywhere",
    "sharing.read",
    "sharing.change",
    "sharing.read.everywhere",
    "sharing.change.everywhere",
    "voice.read.everywhere",
    "voice.change.everywhere",
    "usage.read.everywhere",
    "usage.change.everywhere",
    "agents.read",
    "agents.change.everywhere",
    "projects.read",
    "projects.change",
    "projects.read.everywhere",
    "projects.change.everywhere",
    "compute.read.everywhere",
    "compute.change.everywhere",
    "simulators.read.everywhere",
    "simulators.change.everywhere",
    "workflows.read.everywhere",
    "workflows.change.everywhere",
    "messages.read.everywhere",
    "everything",
  ],
}
/** The rights that are off until the person turns them on. */
export const appRightsStartOff: readonly PluginRight[] = [
  "sessions.read.everywhere",
  "sessions.change.everywhere",
  "issues.read.everywhere",
  "issues.change.everywhere",
  "artifacts.read.everywhere",
  "artifacts.change.everywhere",
  "window.read.everywhere",
  "window.change.everywhere",
  "machines.read.everywhere",
  "machines.change.everywhere",
  "terminals.read.everywhere",
  "terminals.change.everywhere",
  "sharing.read.everywhere",
  "sharing.change.everywhere",
  "voice.read.everywhere",
  "voice.change.everywhere",
  "usage.read.everywhere",
  "usage.change.everywhere",
  "agents.change.everywhere",
  "projects.read.everywhere",
  "projects.change.everywhere",
  "compute.read.everywhere",
  "compute.change.everywhere",
  "simulators.read.everywhere",
  "simulators.change.everywhere",
  "workflows.read.everywhere",
  "workflows.change.everywhere",
  "messages.read.everywhere",
  "everything",
]
export const maxIssueCountsProjects = 1024 as const
export const maxLibraryPage = 200 as const
export const maxLibraryQueryCharacters = 128 as const
export const definitionLimits = { nameCharacters: 64, noteCharacters: 500 } as const
