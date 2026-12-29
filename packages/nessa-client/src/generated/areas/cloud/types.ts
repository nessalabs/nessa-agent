/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
import type {
  ArtifactId,
  ArtifactKind,
  ArtifactPlace,
  ArtifactVersion,
  CloudPageId,
  ListCursor,
  PageAccess,
  PageKind,
} from "../shared/types.js"
/** The plan of a Nessa Cloud account. */
export const NessaCloudTier = {
  Free: "free",
  Pro: "pro",
  Max: "max",
  Custom: "custom",
} as const
export type NessaCloudTier = (typeof NessaCloudTier)[keyof typeof NessaCloudTier]
/** Typed Nessa Cloud account management refusals. No code or diagnostic contains credential values. */
export const NessaCloudErrorCode = {
  VaultLocked: "vault_locked",
  CloudNotSetUp: "cloud_not_set_up",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
  CloudSignInUnavailable: "cloud_sign_in_unavailable",
} as const
export type NessaCloudErrorCode =
  (typeof NessaCloudErrorCode)[keyof typeof NessaCloudErrorCode]
/** Whose Nessa Cloud account this gateway is signed in to. Holds no secret. */
export interface NessaCloudAccount {
  /** The account's id at Nessa Cloud. */
  account: string
  /** The person's name, when they gave one. */
  name?: string
  /** The person's email address, when Nessa Cloud knows it. */
  email?: string
}
/** Why the last Nessa Cloud sign-in attempt ended without saving a connection, or signed_out_by_nessa_cloud when the account removed this gateway. */
export const NessaCloudSignInCause = {
  Denied: "denied",
  Expired: "expired",
  Rejected: "rejected",
  VaultLocked: "vault_locked",
  NessaCloudUnreachable: "nessa_cloud_unreachable",
  SignedOutByNessaCloud: "signed_out_by_nessa_cloud",
  NessaCloudStorageUnavailable: "nessa_cloud_storage_unavailable",
  NessaCloudAuditUnavailable: "nessa_cloud_audit_unavailable",
} as const
export type NessaCloudSignInCause =
  (typeof NessaCloudSignInCause)[keyof typeof NessaCloudSignInCause]
/** State of the gateway's active or last-failed Nessa Cloud sign-in attempt. */
export interface NessaCloudSignInState {
  /** Waiting for the browser to return to the local callback, or failed on the last attempt. */
  state: "waiting" | "failed"
  /** While waiting, and only for the person who started it: the Nessa Cloud sign-in page to open in the external browser. */
  url?: string
  /** When failed: why the attempt ended without saving a connection. */
  cause?: NessaCloudSignInCause
  /** When failed because this computer could not save the connection or its record: the id of the sign-in's run, shown to the person as the error code. */
  runId?: string
}
/** Secret-free Nessa Cloud account status. */
export interface NessaCloudStatus {
  /** Locked when the vault is locked, disconnected when no Nessa Cloud account is saved, or connected. */
  state: "locked" | "disconnected" | "connected"
  /** Present when state is connected. */
  account?: NessaCloudAccount
  /** Present when a sign-in is waiting for the browser or last ended in failure. */
  signIn?: NessaCloudSignInState
  /** Present when state is connected: whether this gateway is on the account's device list, so a phone signed in to the same account can find it. */
  directory?: NessaCloudDirectoryState
}
/** This gateway's place on the Nessa Cloud account device list. */
export interface NessaCloudDirectoryState {
  /** Listed when the account's device list holds this gateway's current record. */
  state: "listed" | "notListed"
  /** When the current record was last listed, Unix milliseconds. Present when state is listed. */
  listedAtMs?: number
  /** Why it is not listed. Present when state is notListed: native linking is off, no relay is served, the last attempt failed (it is tried again), or it has not been listed yet. */
  reason?: "linkingOff" | "noRelay" | "failed" | "pending"
}
/** Webhook sender preset determining which signature header and payload extractor the gateway applies locally. */
export const NessaCloudHookProvider = {
  Github: "github",
  GithubApp: "github_app",
  Linear: "linear",
  Stripe: "stripe",
  Sentry: "sentry",
  Custom: "custom",
} as const
export type NessaCloudHookProvider =
  (typeof NessaCloudHookProvider)[keyof typeof NessaCloudHookProvider]
/** Whether the gateway follows its webhook inbox at Nessa Cloud over a live connection. */
export const NessaCloudHooksStreamState = {
  Idle: "idle",
  Connecting: "connecting",
  Live: "live",
  Reconnecting: "reconnecting",
} as const
export type NessaCloudHooksStreamState =
  (typeof NessaCloudHooksStreamState)[keyof typeof NessaCloudHooksStreamState]
/** Why a webhook was set aside. given_up: Nessa Cloud no longer had it, so nobody read it. no_signing_secret: it came before the sending service's signing secret was given. turn_unconfirmed: a turn may have started, so look in the chat before sending it again. */
export const NessaCloudDeadLetterReason = {
  GivenUp: "given_up",
  UnknownHook: "unknown_hook",
  CannotBeOpened: "cannot_be_opened",
  Unreadable: "unreadable",
  NoSigningSecret: "no_signing_secret",
  MissingSignature: "missing_signature",
  DuplicateSignature: "duplicate_signature",
  InvalidSignature: "invalid_signature",
  StaleTimestamp: "stale_timestamp",
  BudgetExceeded: "budget_exceeded",
  UnauthorizedCreator: "unauthorized_creator",
  SessionUnavailable: "session_unavailable",
  TurnRefused: "turn_refused",
  TurnUnconfirmed: "turn_unconfirmed",
  EventIdReused: "event_id_reused",
} as const
export type NessaCloudDeadLetterReason =
  (typeof NessaCloudDeadLetterReason)[keyof typeof NessaCloudDeadLetterReason]
/** Typed Nessa Cloud encrypted webhook management refusals. No code or diagnostic contains secret values. */
export const NessaCloudHooksErrorCode = {
  VaultLocked: "vault_locked",
  CloudNotSetUp: "cloud_not_set_up",
  CloudNotConnected: "cloud_not_connected",
  HookLimitReached: "hook_limit_reached",
  HookNotFound: "hook_not_found",
  DeadLetterNotFound: "dead_letter_not_found",
  SessionNotFound: "session_not_found",
  NotAllowed: "not_allowed",
  WebhooksPaused: "webhooks_paused",
  CloudUnreachable: "cloud_unreachable",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
} as const
export type NessaCloudHooksErrorCode =
  (typeof NessaCloudHooksErrorCode)[keyof typeof NessaCloudHooksErrorCode]
/** Secret-free summary of a registered encrypted incoming webhook. */
export interface NessaCloudHookSummary {
  /** Nessa Cloud's identifier of the webhook address (hook_...). */
  hookId: string
  /** Human-readable webhook label shown in Settings. */
  label: string
  /** Provider signature verifier and payload extractor preset bound to this hook. */
  provider: NessaCloudHookProvider
  /** Target Nessa session receiving verified turns from this webhook. */
  sessionId: string
  /** Address at Nessa Cloud that another service sends to. Whoever knows it can send, so it is a secret. */
  url: string
  /** Unix timestamp in seconds when this webhook was registered. */
  createdAtSeconds: number
  /** Unix timestamp in seconds when this webhook last admitted a verified session turn. */
  lastDeliveredAtSeconds?: number
  /** Total count of verified turns admitted into the target session by this webhook. */
  deliveredCount: number
  /** True until the signing secret that the sending service made is given with webhooks.setSigningSecret. Webhooks that arrive before that are set aside. */
  needsSigningSecret: boolean
}
/** Current Nessa Cloud webhook connection, stream state, and registered hooks. */
export interface NessaCloudHooksListResult {
  /** Locked when the vault is locked, disconnected when Nessa Cloud is not signed in, or connected. */
  state: "locked" | "disconnected" | "connected"
  /** Lifecycle state of the gateway's outbound encrypted webhook inbox stream. */
  streamState: NessaCloudHooksStreamState
  /** All encrypted incoming webhooks stored on this gateway. */
  items: NessaCloudHookSummary[]
}
/** Make a webhook address at Nessa Cloud bound to a target session. */
export interface WebhooksCreateParams {
  /** Human-readable name for the new webhook. */
  label: string
  /** Provider signature verification and payload formatting preset. */
  provider: NessaCloudHookProvider
  /** Existing writable session that will receive verified webhook turns. */
  sessionId: string
}
/** New webhook address, and its signing secret when the gateway made it. */
export interface WebhooksCreateResult {
  /** Secret-free summary of the newly created webhook. */
  hook: NessaCloudHookSummary
  /** The signing secret the gateway made, to paste into the sending service. Never returned again. Left out for services that make their own (stripe, linear, sentry) and for github_app, which Nessa Cloud signs. */
  signingSecret?: string
  /** HTTP header that carries the sender's signature, checked on this gateway. */
  signatureHeader: string
}
/** Remove a webhook address. */
export interface WebhooksRevokeParams {
  /** Webhook address to remove. It leaves the list at once. */
  hookId: string
}
/** Give the signing secret that the sending service made. Refused for github_app, which Nessa Cloud signs. */
export interface WebhooksSetSigningSecretParams {
  /** Webhook address whose signing secret this is. */
  hookId: string
  /** The signing secret as the sending service shows it. Never returned by any method. */
  signingSecret: string
}
/** One webhook that was set aside, or a number of them that Nessa Cloud gave up on. */
export interface NessaCloudDeadLetter {
  /** Identifier of this entry on this gateway. */
  deadLetterId: string
  /** Webhook address it came to. Absent for given_up, and for an entry about several addresses. */
  hookId?: string
  /** Label of that address, when this gateway still has it. */
  hookLabel?: string
  /** Sending service of that address, when this gateway still has it. */
  provider?: NessaCloudHookProvider
  /** Chat it was sent to, where a turn may have started. */
  sessionId?: string
  /** How many webhooks this entry is about, at most. Webhooks set aside for the same reason share one entry when the same address sent them or when room is short. */
  count: number
  /** Unix timestamp in seconds when the newest of them arrived, or for given_up when this gateway found out. */
  atSeconds: number
  /** Why it was set aside. */
  reason: NessaCloudDeadLetterReason
}
/** Webhooks that were set aside, newest last. */
export interface NessaCloudDeadLettersResult {
  /** The newest webhooks that were set aside. */
  items: NessaCloudDeadLetter[]
}
/** Dismiss one local webhook dead-letter entry. */
export interface WebhooksRemoveDeadLetterParams {
  /** Dead-letter entry identifier to remove from the local ring. */
  deadLetterId: string
}
/** One doc joined on one connection. It ends with docs.leave, with docs.followEnded, or when the connection closes. */
export type DocLiveId = string
/** Why the gateway refused a live doc method. not_supported: this gateway knows the method and its part of the work is not built yet; nothing was read or changed, and asking again answers the same until the gateway is updated. artifact_not_found also answers for one the caller may not open. not_a_document: only Markdown documents can be edited live. read_only: the caller may read this doc and not change it. missing_changes: the change builds on others the gateway does not have; join again with what you have. invalid_change: the bytes are not a Yjs update of this doc. doc_too_large: the doc would be larger than a document may be. live_limit_reached: as many docs, or people in one doc, are joined as the gateway keeps. live_ended: this connection holds no such joined doc; join again. version_limit_reached: the artifact holds as many versions as it may, or there is no storage left for another; what was typed stays in the doc. */
export const DocErrorCode = {
  NotSupported: "not_supported",
  ArtifactNotFound: "artifact_not_found",
  NotADocument: "not_a_document",
  ReadOnly: "read_only",
  MissingChanges: "missing_changes",
  InvalidChange: "invalid_change",
  DocTooLarge: "doc_too_large",
  LiveLimitReached: "live_limit_reached",
  LiveEnded: "live_ended",
  VersionLimitReached: "version_limit_reached",
} as const
export type DocErrorCode = (typeof DocErrorCode)[keyof typeof DocErrorCode]
/** Join a doc on this connection, to see it change and to change it. */
export interface DocsJoinParams {
  /** The artifact. */
  artifactId: ArtifactId
  /** The Yjs state vector of what the caller already holds, when it joins again; the state then carries only what is missing. */
  have?: string
}
/** The joined doc. Read every part of its state with docs.getPart, then apply it whole. What changes meanwhile follows as docs.changed events. */
export interface DocsJoinResult {
  /** The joined doc. */
  liveId: DocLiveId
  /** The number the caller writes as, minted for this join. The window uses it as its Yjs client id. */
  writerId: number
  /** Whether the caller may change the doc now. Cedar is asked again on every change. */
  canWrite: boolean
  /** How many changes the state holds. The next change, by anyone, has seq head + 1. */
  head: number
  /** How many parts the state has. */
  parts: number
}
/** Ask whether the caller may keep a copy of one live doc on their computer, and for writer numbers to type with while there is no connection. */
export interface DocsKeepParams {
  /** The artifact. */
  artifactId: ArtifactId
  /** How many writer numbers the caller wants. None are given to someone who may only read. */
  numbers: number
}
/** The caller may read the doc. Someone who may not is refused with artifact_not_found. */
export interface DocsKeepResult {
  /** Whether the caller may change the doc. */
  canWrite: boolean
  /** Yjs client ids that were never given out before, for this caller only. */
  writers: number[]
}
/** The key that locks what the caller's computers keep of live docs. It is the same every time for one person, and nobody else gets it. It says nothing about which artifacts exist or may be opened. */
export interface DocsGetPersonKeyResult {
  /** 32 bytes, standard base64 with padding. */
  key: string
}
/** Read one part of the state docs.join answered, as it was at head. */
export interface DocsGetPartParams {
  /** The joined doc. */
  liveId: DocLiveId
  /** Which part, from 0. */
  part: number
}
/** One part of the state. */
export interface DocsGetPartResult {
  /** The part, at most 32 KiB, standard base64 with padding. */
  data: string
}
/** Send a Yjs update, or the next piece of one. Wait for each piece's answer before the next. A refusal of any piece discards the pieces kept, so the update starts again from piece 0. The whole update is answered once saved, and sending a whole update twice is harmless. */
export interface DocsChangeParams {
  /** The joined doc. */
  liveId: DocLiveId
  /** At most 32 KiB of the update, standard base64 with padding. */
  data: string
  /** Which piece this is, from 0. 0 discards any unfinished update before it; any other number than the next is refused invalid_change. */
  piece: number
  /** True when the next one goes on with the same Yjs update. Absent when this ends it. */
  more?: boolean
}
/** The change was saved, or the piece was kept. */
export interface DocsChangeResult {
  /** The saved change's place in the doc. The sender gets no docs.changed for it and counts this as that place. Absent when a piece was kept and more follow, or when the doc already held the whole change. */
  seq?: number
}
/** person: someone of this organization. agent: an agent working for one. invited: a Nessa user from elsewhere whom the owner added. guest: someone without an account. */
export const DocPersonKind = {
  Person: "person",
  Agent: "agent",
  Invited: "invited",
  Guest: "guest",
} as const
export type DocPersonKind = (typeof DocPersonKind)[keyof typeof DocPersonKind]
/** Who is in a doc. */
export interface DocPerson {
  /** What they are. */
  kind: DocPersonKind
  /** The name to show. */
  name: string
  /** The person, or whom the agent works for, by principal id. Absent for someone from elsewhere. */
  person?: string
}
/** Say where the caller's cursor or selection is. The others see it now, and it is never stored. */
export interface DocsSetPresenceParams {
  /** The joined doc. */
  liveId: DocLiveId
  /** At most 1 KiB, standard base64 with padding. */
  data: string
}
/** Make a version of the doc as it is now, unless nothing changed since the newest one. */
export interface DocsSaveVersionParams {
  /** The joined doc. */
  liveId: DocLiveId
}
/** The doc's newest version. */
export interface DocsSaveVersionResult {
  /** Its newest version. */
  version: ArtifactVersion
}
/** Leave the doc on this connection. Changes already answered stay. */
export interface DocsLeaveParams {
  /** The joined doc. */
  liveId: DocLiveId
}
/** One change to a joined doc, or the next piece of one. The sender of a change gets its seq in the answer instead, and that answer may arrive after later changes. A seq still missing once every change sent was answered means joining again with what you have. */
export interface DocChanged {
  /** The joined doc. */
  liveId: DocLiveId
  /** The change's place in the doc, the same for every piece of it. */
  seq: number
  /** At most 32 KiB of the Yjs update, standard base64 with padding. */
  data: string
  /** True when the next one goes on with the same Yjs update. Absent when this ends it. */
  more?: boolean
  /** Who made it. */
  by: DocPerson
}
/** Someone else in the doc: that they are here, where they are, or that they left. After a join one arrives for each person already here, then one for each who comes, moves or leaves. The caller is never told of itself. */
export interface DocPresence {
  /** The joined doc. */
  liveId: DocLiveId
  /** The number they write as. */
  writerId: number
  /** Who they are. */
  by: DocPerson
  /** False when they left. It is the last one for that writerId. */
  here: boolean
  /** Their cursor or selection, standard base64 with padding. Absent while they have none, or when they left. */
  data?: string
}
/** Why a joined doc ended. access_ended: the caller may not open it any more. removed: the artifact was deleted. behind: this connection fell too far behind. reload: the gateway read the doc again from its store. After behind and reload, join again. */
export const DocEndReason = {
  AccessEnded: "access_ended",
  Removed: "removed",
  Behind: "behind",
  Reload: "reload",
} as const
export type DocEndReason = (typeof DocEndReason)[keyof typeof DocEndReason]
/** The joined doc's last event. Nothing of it follows. */
export interface DocEnded {
  /** The joined doc. */
  liveId: DocLiveId
  /** Why. */
  reason: DocEndReason
}
/** One whole version of a page, as Nessa pages names it. */
export type CloudReleaseId = string
/** Why a page was not published, read or changed. not_supported: this gateway knows the method and its part of the work is not built yet; nothing was read or changed, and asking again answers the same until the gateway is updated. vault_locked: unlock the vault first. cloud_not_set_up: this gateway runs without Nessa Cloud. cloud_not_connected: no Nessa Cloud account is signed in here. cloud_unreachable: Nessa Cloud could not be reached, and nothing people see was changed. account_key_missing: this computer has not been approved for the account's key, which private pages need. username_needed: the account has no username yet, so it has no addresses. folder_not_found, project_not_found and library_limit_reached: the Library here can't take the artifact a page would make. version_limit_reached: the artifact here holds as many versions as it may. unpublished_versions: the artifact here has versions that were never published, and checking out would hide them. page_not_found also answers for a page the account may not see. release_not_found and save_not_found: that release or earlier copy is gone. page_changed: what the request names changed since the caller read it, such as another builder publishing first; details is a PageChangedDetails when it was the page. access_changed: another computer made the page public or private, or a move to private from here was never confirmed, and nothing is sent until pages.setAccess says here which it should be. shared_content_stays: the page is an app with shared content, and this gateway can't move that between public and private; nothing was changed, and Page says so in accessFixed. address_taken: another page holds that address, or once did. not_publishable: this kind of artifact can't be a page. copies_off: the page's owner does not let people copy it. page_too_large: the version is bigger than one page may be. page_limit_reached: one of the account's limits does not allow it; details is a CloudLimitDetails when Nessa Cloud said which, and cloud.getUsage says how much is left. publishing_paused: Nessa paused publishing, and details is a PublishingPausedDetails that says for whom; what is published stays. page_stopped: Nessa stopped this page, and nothing can be published to it. not_live: the page is not up, so it can't be taken down. page_role_too_low: the account's role on this page does not allow it. already_published: the artifact has a page; name it with pageId. already_invited: that email is on the page's list; change that person instead. publish_unconfirmed: Nessa pages did not answer, so it is not known whether the change was made; the same request again finds out and never makes it twice. When others changed the page since, it may stay unknown: read the page. request_reused: the request id was already used for something else. unavailable: this gateway could not read or keep its own record; applied says whether anything changed. audit_unavailable: the change's record could not be written, so it was not made. */
export const PageErrorCode = {
  NotSupported: "not_supported",
  VaultLocked: "vault_locked",
  CloudNotSetUp: "cloud_not_set_up",
  CloudNotConnected: "cloud_not_connected",
  CloudUnreachable: "cloud_unreachable",
  AccountKeyMissing: "account_key_missing",
  UsernameNeeded: "username_needed",
  ArtifactNotFound: "artifact_not_found",
  FolderNotFound: "folder_not_found",
  ProjectNotFound: "project_not_found",
  LibraryLimitReached: "library_limit_reached",
  VersionLimitReached: "version_limit_reached",
  UnpublishedVersions: "unpublished_versions",
  PageNotFound: "page_not_found",
  ReleaseNotFound: "release_not_found",
  SaveNotFound: "save_not_found",
  PersonNotFound: "person_not_found",
  DraftNotFound: "draft_not_found",
  PageChanged: "page_changed",
  AccessChanged: "access_changed",
  SharedContentStays: "shared_content_stays",
  AddressTaken: "address_taken",
  NotPublishable: "not_publishable",
  CopiesOff: "copies_off",
  PageTooLarge: "page_too_large",
  PageLimitReached: "page_limit_reached",
  PublishingPaused: "publishing_paused",
  PageStopped: "page_stopped",
  NotLive: "not_live",
  PageRoleTooLow: "page_role_too_low",
  AlreadyPublished: "already_published",
  AlreadyInvited: "already_invited",
  PublishUnconfirmed: "publish_unconfirmed",
  RequestReused: "request_reused",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
} as const
export type PageErrorCode = (typeof PageErrorCode)[keyof typeof PageErrorCode]
/** What someone may do on a page, each including those after it. build: publish new releases. */
export const PageRole = {
  Owner: "owner",
  Build: "build",
  Edit: "edit",
  Comment: "comment",
  View: "view",
} as const
export type PageRole = (typeof PageRole)[keyof typeof PageRole]
/** unpublished: it holds its address and nothing went live yet. live: the address opens it. down: it was taken down, and the address says so. stopped: Nessa stopped it. */
export const PageState = {
  Unpublished: "unpublished",
  Live: "live",
  Down: "down",
  Stopped: "stopped",
} as const
export type PageState = (typeof PageState)[keyof typeof PageState]
/** One page the account owns or builds. */
export interface PageSummary {
  /** The page. */
  pageId: CloudPageId
  /** The artifact here it was published from. Absent when this gateway holds none, such as a page published from another computer. */
  artifactId?: ArtifactId
  /** What it is. */
  kind: PageKind
  /** Its title: the artifact's name here, or its address when this gateway holds none. */
  title: string
  /** Its address. For a public or private page it is the whole link to copy: a private page's has a random address and its title after #, which this gateway adds and Nessa pages is never told; the link opens the page whatever follows #. For a page that opens by its link it lets in only the people on its list; link is the one to copy. */
  url: string
  /** The whole link to copy, with the key that opens the page after #. Whoever has it can open the page. Present while access is link and this gateway could read it. */
  link?: string
  /** Whether it opens. */
  state: PageState
  /** Who can open it. */
  access: PageAccess
  /** The account's own role. */
  role: PageRole
  /** The release people see. Present while state is live. */
  release?: CloudReleaseId
  /** The version of artifactId that release holds. Absent when it was not published from here, such as by another builder. */
  artifactVersion?: ArtifactVersion
  /** When that release went live. Present with release, in milliseconds since the Unix epoch. */
  publishedAtMs?: number
  /** Counts changes to the page's release, access and options, and not to people, live settings, its draft or its keys at Nessa pages. Send it back as what was last read; to tell which of two answers is newer, compare seen. */
  revision: number
  /** This gateway's own count of what it learned about the page, whatever changed. It never goes down, also over a restart. Of two answers about one page, show the one with the higher number. */
  seen: number
}
/** What the owner allows on a page. */
export interface PageOptions {
  /** Whether people may make their own copy of it. */
  copies: boolean
  /** Whether search engines may list it. True is refused invalid_request unless the page is public, and any other access turns it off. */
  searchable: boolean
}
/** What people who are not on the list may do on a public page, or on one they opened by its link. On such a doc they can only view. */
export const PageAnyoneRole = { Edit: "edit", Comment: "comment", View: "view" } as const
export type PageAnyoneRole = (typeof PageAnyoneRole)[keyof typeof PageAnyoneRole]
/** Why a page can't be switched between public and private. */
export const PageAccessFixed = { SharedContent: "shared_content" } as const
export type PageAccessFixed = (typeof PageAccessFixed)[keyof typeof PageAccessFixed]
/** How a page is used together. */
export interface PageLive {
  /** Whether people use it together, live. Off: only the owner is live on it. */
  together: boolean
  /** What people who are not on the list may do. Absent when nothing, and always while private. A page has one address, which is also its invite link. */
  anyone?: PageAnyoneRole
  /** Counts changes to these settings alone at Nessa pages. Send it back as what was last read; to tell which of two answers is newer, compare seen. */
  revision: number
}
/** One page as its owner and builders see it. */
export interface Page {
  /** What a list shows of it. */
  summary: PageSummary
  /** What the owner allows. */
  options: PageOptions
  /** How it is used together. */
  live: PageLive
  /** Whether Nessa pages shows Made with Nessa on it, by the owner's plan. */
  badge: boolean
  /** Whether Nessa's servers can unlock it. Absent while public, when there is nothing to unlock. */
  serverUnlock?: boolean
  /** Why pages.setAccess would refuse to switch it between public and private. shared_content: it is an app with shared content, and this gateway can't move that. Absent when it can be switched. */
  accessFixed?: PageAccessFixed
  /** The draft open for testing. Absent when there is none. */
  draft?: PageDraft
}
/** One draft of a page, with test content of its own. */
export interface PageDraft {
  /** The release it shows. */
  release: CloudReleaseId
  /** Where builders and testers open it. */
  url: string
  /** The artifact here it was published from. Absent when it was not published from here. */
  artifactId?: ArtifactId
  /** The version it holds. Present with artifactId. */
  artifactVersion?: ArtifactVersion
  /** Who published it. Absent when they are not on the page's list any more, or the list could not be read. */
  by?: string
  /** When it was published, in milliseconds since the Unix epoch. */
  atMs: number
  /** Whether it holds the release that is live now. One that does not is refused by pages.restoreRelease (page_changed) until the live release is taken in. */
  hasLive: boolean
}
/** List the pages the signed-in Nessa Cloud account owns or builds. */
export interface PagesListParams {
  /** The previous page's next; absent for the first page. */
  after?: ListCursor
}
/** One page of the list, the newest page first. */
export interface PagesListResult {
  /** These pages. */
  items: PageSummary[]
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ListCursor
}
/** Find the page an artifact here was published as. */
export interface PagesFindByArtifactParams {
  /** The artifact. */
  artifactId: ArtifactId
}
/** The artifact's page. Absent when it was never published, or its page was deleted. */
export interface PagesFindByArtifactResult {
  /** The artifact. */
  artifactId: ArtifactId
  /** The page. */
  page?: Page
}
/** Read one page. */
export interface PagesGetParams {
  /** The page. */
  pageId: CloudPageId
}
/** The page. */
export interface PagesGetResult {
  /** The page as it is now. */
  page: Page
}
/** The page after a change. */
export interface PageChangeResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page as the change left it. */
  page: Page
}
/** A limit of the Nessa Cloud account. stored_bytes: everything it keeps, so pages, live content and synced copies together. pages: pages that are not deleted. live_bytes: the live content of one page. people_at_once: in one page. publishes_per_day and page_opens_per_day: in one UTC day. live_seconds_per_month: in one UTC month. devices: signed in at once. webhook_addresses: of one computer. */
export const CloudLimitName = {
  StoredBytes: "stored_bytes",
  Pages: "pages",
  LiveBytes: "live_bytes",
  PeopleAtOnce: "people_at_once",
  PublishesPerDay: "publishes_per_day",
  PageOpensPerDay: "page_opens_per_day",
  LiveSecondsPerMonth: "live_seconds_per_month",
  Devices: "devices",
  WebhookAddresses: "webhook_addresses",
} as const
export type CloudLimitName = (typeof CloudLimitName)[keyof typeof CloudLimitName]
/** The limit that one more would pass, as Nessa Cloud said it. Nothing already kept is removed. */
export interface CloudLimitDetails {
  /** Which limit. */
  limit: CloudLimitName
  /** How much is allowed. */
  allowed: number
  /** How much was used. */
  used: number
  /** Whether a paid tier would allow more of it for this account. */
  tierHelps: boolean
  /** Whether it is this low only because the account is new. */
  whileNew: boolean
  /** When used starts again at 0, in milliseconds since the Unix epoch. Present for limits per day or month. */
  resetsAtMs?: number
}
/** Whose publishing is paused. */
export interface PublishingPausedDetails {
  /** true: for everyone, for a while. false: for this account. */
  forEveryone: boolean
}
/** The page as it is after someone else changed it. */
export interface PageChangedDetails {
  /** This gateway's own count of what it learned about the page, whatever changed. It never goes down, also over a restart. Of two answers about one page, show the one with the higher number. */
  seen: number
  /** Counts changes to the page's release, access and options, and not to people, live settings, its draft or its keys at Nessa pages. Send it back as what was last read; to tell which of two answers is newer, compare seen. */
  revision: number
  /** The release people see now. Absent when none is live. */
  release?: CloudReleaseId
  /** That person on the page's list. Absent when they are not on it any more. */
  personId?: PagePersonId
  /** Who published that release. */
  by?: string
  /** When it went live, in milliseconds since the Unix epoch. */
  atMs?: number
}
/** What a first release needs besides the artifact. */
export interface PageFirst {
  /** The person's own part of its address; Nessa pages adds a dash and their username. Required when public. Refused invalid_request otherwise: any other page gets a random one, so its address gives no name away. */
  name?: string
  /** Who can open it. */
  access: PageAccess
  /** What the owner allows. */
  options: PageOptions
  /** Whether people use it together, live. */
  together: boolean
  /** What people who are not on the list may do. Refused invalid_request when private. */
  anyone?: PageAnyoneRole
}
/** Publish one version of an artifact as a whole release that replaces the live one at once. Exactly one of first, for an artifact with no page, and pageId with ifRevision, for a page that exists; anything else is refused invalid_request. Only the named version goes out: earlier versions and comments stay here. */
export interface PagesPublishParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** The version to publish. */
  version: ArtifactVersion
  /** What changed, shown in the page's releases here. */
  note?: string
  /** For the first release. */
  first?: PageFirst
  /** The page to update. */
  pageId?: CloudPageId
  /** The page's change number the caller last read. Another change since then refuses the call page_changed and changes nothing. */
  ifRevision?: number
}
/** List a page's releases, the newest first. Nessa pages removes old ones in time. */
export interface PagesListReleasesParams {
  /** The page. */
  pageId: CloudPageId
  /** The previous page's next; absent for the first page. */
  after?: ListCursor
}
/** One release of a page. */
export interface PageRelease {
  /** The release. */
  release: CloudReleaseId
  /** The version it holds. Absent when it was not published from here. */
  artifactVersion?: ArtifactVersion
  /** What changed. Absent when nothing was said, or it was not published from here. */
  note?: string
  /** Who made it. Absent when they are not on the page's list any more, or the list could not be read. */
  by?: string
  /** When it was made, in milliseconds since the Unix epoch. */
  atMs: number
  /** When it last went live. Absent for one that never did, in milliseconds since the Unix epoch. */
  lastLiveAtMs?: number
  /** Whether it is the one people see. */
  live: boolean
}
/** One page of releases. */
export interface PagesListReleasesResult {
  /** These releases. */
  items: PageRelease[]
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ListCursor
}
/** Make an earlier release the one people see, or bring a page that was taken down back with it. What people saved in the page stays. */
export interface PagesRestoreReleaseParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** The page's change number the caller last read. Another change since then refuses the call page_changed and changes nothing. */
  ifRevision: number
  /** The release to show. */
  release: CloudReleaseId
  /** The release goes live because it is the page's draft. When someone closed or replaced that draft, the call is refused page_changed and changes nothing. */
  fromDraft?: boolean
}
/** Choose who can open a page and publish its live release again for the new access. Its list of people stays and earlier releases go. Its address changes: a public page gets the name given, and any other a new random one. Private closes it at once for everyone who is not on the list. Remove anyone who should not keep it before calling this. Until it is up again only the owner can open it. */
export interface PagesSetAccessParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** The page's change number the caller last read. Another change since then refuses the call page_changed and changes nothing. */
  ifRevision: number
  /** Who can open it. */
  access: PageAccess
  /** As PageFirst.name: required when public, and may be refused address_taken; refused invalid_request otherwise. */
  name?: string
}
/** Give a page that opens by its link a new link. The earlier one stops at once, also for people who have the page open and are not on its list. The page stays up and its key stays the same. Refused invalid_request when the page doesn't open by a link. The owner only. */
export interface PagesReplaceLinkParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** The page's change number the caller last read. Another change since then refuses the call page_changed and changes nothing. */
  ifRevision: number
}
/** Change what the owner allows on a page. */
export interface PagesSetOptionsParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** The page's change number the caller last read. Another change since then refuses the call page_changed and changes nothing. */
  ifRevision: number
  /** All of them, as they should be. */
  options: PageOptions
}
/** Change how a page is used together. It holds for everyone who has it open before this is answered. */
export interface PagesSetLiveParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** PageLive.revision as the caller last read it. Another change since then refuses the call page_changed and changes nothing. */
  ifLiveRevision: number
  /** Whether people use it together, live. */
  together: boolean
  /** What people who are not on the list may do. Absent for nothing. Refused invalid_request when private. */
  anyone?: PageAnyoneRole
}
/** Let Nessa's servers unlock one private page, or stop it. The latest answer stands. Refused invalid_request while public. */
export interface PagesSetServerUnlockParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** Whether they may. */
  on: boolean
  /** True only when the person said yes to the question that names what this allows. Turning it on without it is refused not_confirmed. */
  confirmed: boolean
}
/** Take a page down. Its address stops opening it for everyone at once. The artifact here stays, and publishing again brings the page back at the same address. The owner only. */
export interface PagesUnpublishParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** The page's change number the caller last read. Another change since then refuses the call page_changed and changes nothing. */
  ifRevision: number
}
/** Delete a page for good, with everything people saved in it and all its releases. Its address is never used again. The artifact here stays. The owner only. */
export interface PagesDeleteParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** The page's change number the caller last read. Another change since then refuses the call page_changed and changes nothing. */
  ifRevision: number
}
/** The page is gone. */
export interface PagesDeleteResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
}
/** One person on one page's list, from their invite until they are removed. Inviting them again makes a new one. */
export type PagePersonId = string
/** joined: they can open it. invited: nobody has opened the page with this email yet. waiting_for_key: they have an account, and one of the owner's devices has yet to pass them the key. */
export const PagePersonState = {
  Joined: "joined",
  Invited: "invited",
  WaitingForKey: "waiting_for_key",
} as const
export type PagePersonState = (typeof PagePersonState)[keyof typeof PagePersonState]
/** Someone on a page's list. People who open a public page without an invite are not on it. */
export interface PagePerson {
  /** Their place on it. */
  personId: PagePersonId
  /** Their name, or their email while there is none. */
  name: string
  /** The address they were invited by. Only the owner and builders see it. */
  email?: string
  /** What they may do. */
  role: PageRole
  /** Whether they can open it. */
  state: PagePersonState
  /** Whether they have it open now. */
  here: boolean
  /** The number both people can compare to know the key went to the right person. Absent for a public page. */
  checkCode?: string
  /** This person's own change number: only changes to their role or state count. Of two answers about them, the higher number is newer; whether they are here comes from the list read last. */
  revision: number
}
/** List who is on a page's list, the oldest invite first. */
export interface PagesListPeopleParams {
  /** The page. */
  pageId: CloudPageId
  /** The previous page's next; absent for the first page. */
  after?: ListCursor
}
/** One page of people. */
export interface PagesListPeopleResult {
  /** These people. */
  items: PagePerson[]
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ListCursor
}
/** What an invited person may do; there is one owner, and it is never given away here. */
export const PageInviteRole = {
  Build: "build",
  Edit: "edit",
  Comment: "comment",
  View: "view",
} as const
export type PageInviteRole = (typeof PageInviteRole)[keyof typeof PageInviteRole]
/** Invite someone by email. A Nessa user can open a private page once a device of the owner's has passed the key; anyone else is sent an invite to sign up first. The invitation never names a private page. The owner only. */
export interface PagesInviteParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** Their email address. */
  email: string
  /** What they may do. */
  role: PageInviteRole
}
/** Change what someone may do on a page. The owner only, and never the owner's own role. */
export interface PagesSetRoleParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** Whose role. */
  personId: PagePersonId
  /** PagePerson.revision as the caller last read it. Another change since then refuses the call page_changed and changes nothing. */
  ifPersonRevision: number
  /** What they may do. */
  role: PageInviteRole
}
/** Remove someone from a page's list. It is answered once it is closed for them. The owner only. */
export interface PagesRemovePersonParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** Who to remove. */
  personId: PagePersonId
  /** PagePerson.revision as the caller last read it. Another change since then refuses the call page_changed and changes nothing. */
  ifPersonRevision: number
}
/** The person after the change. */
export interface PagePersonResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The person. */
  person: PagePerson
}
/** They are no longer on the page. */
export interface PagesRemovePersonResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** Who was removed. */
  personId: PagePersonId
}
/** Make an artifact here from a page whose owner allows copies. It is a separate app with no saved content, and publishing it makes a new page. */
export interface PagesCopyParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page's link. Whatever follows # is dropped before the link is sent, recorded or logged. */
  url: string
  /** Where to put it. */
  place: ArtifactPlace
}
/** Get a page's live release as an artifact here, to build on and publish back to the same page. An artifact already checked out here gets the release as a new version, unless it has versions that were never published (unpublished_versions). */
export interface PagesCreateArtifactParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** Whether the person was shown this page as public or private. Versions they publish leave this computer unlocked only while they saw it public and it is. Its owner's own choice (pages.setAccess) is not changed. */
  access: PageAccess
  /** Lay the live release over this version, the newest one here, though it was never published. The newer versions stay as earlier versions. A newer version than this one is refused (page_changed). Absent, versions that were never published are refused (unpublished_versions). */
  over?: ArtifactVersion
}
/** The artifact made or updated from a page. */
export interface PageArtifactResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** Its version that holds the page's release. */
  version: ArtifactVersion
  /** The release it came from. */
  release: CloudReleaseId
}
/** Read how the artifact here stands to what is live on its page: before publishing, and to show that someone else published in between. */
export interface PagesGetStandingParams {
  /** The page. */
  pageId: CloudPageId
}
/** The release that is live on a page, or that was last live when the page is taken down, and who made it. */
export interface PageLiveRelease {
  /** The release. */
  release: CloudReleaseId
  /** That person on the page's list. Absent when they are not on it any more. */
  personId?: PagePersonId
  /** Their name. Absent when it is not known. */
  by?: string
  /** When it went live, in milliseconds since the Unix epoch. Absent when the page is taken down. */
  atMs?: number
}
/** How the artifact here stands to its page. */
export interface PagesGetStandingResult {
  /** The page. */
  pageId: CloudPageId
  /** This gateway's own count of what it learned about the page, whatever changed. It never goes down, also over a restart. Of two answers about one page, show the one with the higher number. */
  seen: number
  /** The artifact here this page is built from. Absent when this gateway holds none. */
  artifactId?: ArtifactId
  /** Its newest version here. Present with artifactId. */
  newest?: ArtifactVersion
  /** Whether the artifact here has the live release in it. Publishing is refused (page_changed) while it does not. True when nothing was ever live. */
  hasLive: boolean
  /** Whether the newest version here has been live on the page. */
  published: boolean
  /** The version the live release was laid over, while the result is still the newest version: what that version changed is not in it yet. Absent once a newer version is saved. */
  merging?: ArtifactVersion
  /** What is live and who made it. Absent when nothing was ever live. */
  live?: PageLiveRelease
  /** The connected account on the page's list. Absent when the list could not be read. */
  you?: PagePersonId
}
/** Publish a version for builders and testers only, replacing the draft before it. The live page and what people saved in it are untouched. */
export interface PagesPublishDraftParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** The artifact. */
  artifactId: ArtifactId
  /** The version to try. */
  version: ArtifactVersion
  /** The draft it replaces, as the caller last read it; absent when none was open. Another draft opened since is refused page_changed. */
  ifDraft?: CloudReleaseId
}
/** Close the draft and delete its test content. */
export interface PagesCloseDraftParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** The draft to close. Another one opened since is left alone (draft_not_found). */
  release: CloudReleaseId
}
/** One earlier copy of what people saved in a page. */
export type PageSaveId = string
/** List the earlier copies of what people saved in a page, the newest first. Releases are separate: they hold the app, not its content. */
export interface PagesListSavesParams {
  /** The page. */
  pageId: CloudPageId
  /** The previous page's next; absent for the first page. */
  after?: ListCursor
}
/** One earlier copy of a page's saved content. */
export interface PageSave {
  /** The copy. */
  saveId: PageSaveId
  /** When it was made, in milliseconds since the Unix epoch. */
  atMs: number
  /** Who put another copy back, which made this one. Absent for one Nessa pages made by itself. */
  by?: string
}
/** One page of earlier copies. */
export interface PagesListSavesResult {
  /** These copies. */
  items: PageSave[]
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ListCursor
}
/** Put an earlier copy of a page's saved content back, for everyone. The content as it is now is saved as a new copy first. The release people see stays. The owner only. */
export interface PagesRestoreSaveParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The page. */
  pageId: CloudPageId
  /** The copy to put back. */
  saveId: PageSaveId
  /** PageLive.revision as the caller last read it. Another change since then refuses the call page_changed and changes nothing. */
  ifLiveRevision: number
}
/** The copy is back. */
export interface PagesRestoreSaveResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The copy made of the content it replaced, to put back in turn. Absent when the page held nothing. */
  replaced?: PageSave
  /** The page as the change left it, its live settings with their new change number. */
  page: Page
}
/** Count a page's visits by day. It says nothing about who visited. */
export interface PagesListVisitsParams {
  /** The page. */
  pageId: CloudPageId
  /** The previous page's next; absent for the first page. */
  after?: ListCursor
}
/** One day's visits. */
export interface PageVisitDay {
  /** The day, in UTC. */
  day: string
  /** How many times the page was opened. */
  visits: number
}
/** One page of days, the newest first. A day nobody visited is absent. */
export interface PagesListVisitsResult {
  /** These days. */
  items: PageVisitDay[]
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ListCursor
}
/** Why copies in Nessa Cloud were not read or changed. vault_locked: unlock the vault first. cloud_not_set_up: this gateway runs without Nessa Cloud. cloud_not_connected: no Nessa Cloud account is signed in here. cloud_unreachable: Nessa Cloud did not answer. A change may have been made; the same request again finds out and never makes it twice. account_key_missing: this computer has not been approved for the account's key. computer_not_found: the account has no such computer. copy_not_found: there is no copy of that artifact or version. not_copyable: only artifacts the account's own person owns are copied. request_reused: the request id was already used for something else. copy_unreadable: the copy does not open with this account's key or was changed. unavailable: this gateway could not read or keep its own record; applied says whether anything changed. */
export const CopiesErrorCode = {
  VaultLocked: "vault_locked",
  CloudNotSetUp: "cloud_not_set_up",
  CloudNotConnected: "cloud_not_connected",
  CloudUnreachable: "cloud_unreachable",
  AccountKeyMissing: "account_key_missing",
  ArtifactNotFound: "artifact_not_found",
  ComputerNotFound: "computer_not_found",
  CopyNotFound: "copy_not_found",
  NotCopyable: "not_copyable",
  RequestReused: "request_reused",
  CopyUnreadable: "copy_unreadable",
  Unavailable: "unavailable",
} as const
export type CopiesErrorCode = (typeof CopiesErrorCode)[keyof typeof CopiesErrorCode]
/** off: nothing is copied. starting: turned on, and nothing sent yet. copying: some artifacts are still to send. up_to_date: every one is copied but those counted in failed. waiting: Nessa Cloud can't be reached, the vault is locked, this computer has no account key yet, or storage failed; it goes on by itself once that ends. full: the plan's space is used up. stopping: turned off, and the copies are being deleted. */
export const CopiesState = {
  Off: "off",
  Starting: "starting",
  Copying: "copying",
  UpToDate: "up_to_date",
  Waiting: "waiting",
  Full: "full",
  Stopping: "stopping",
} as const
export type CopiesState = (typeof CopiesState)[keyof typeof CopiesState]
/** This computer's copies in Nessa Cloud. */
export interface CopiesStatus {
  /** Where copying stands. */
  state: CopiesState
  /** How many artifacts are still to send. */
  waiting: number
  /** How many artifacts have an up-to-date copy. */
  copied: number
  /** How many artifacts the person keeps only on this computer. */
  onlyHere: number
  /** How many artifacts can't be copied, such as one that is too large. */
  failed: number
  /** When a copy was last sent. Absent before the first, in milliseconds since the Unix epoch. */
  lastCopiedAtMs?: number
}
/** Turn copies on or off for this computer. Off deletes this computer's copies from Nessa Cloud. */
export interface CopiesSetParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** Whether to keep copies. */
  on: boolean
}
/** Keep one artifact only on this computer, or copy it again. Keeping it here deletes its copy. */
export interface CopiesSetArtifactParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The artifact. */
  artifactId: ArtifactId
  /** Whether to keep a copy of it. */
  copy: boolean
}
/** Copying after the change. */
export interface CopiesChangeResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** Where copying stands. */
  status: CopiesStatus
}
/** One of the account's computers, servers or phones, as Nessa Cloud names it. */
export type CloudDeviceId = string
/** One computer whose copies this account can read. */
export interface CopyComputer {
  /** The computer. */
  computerId: CloudDeviceId
  /** Its name. */
  name: string
  /** How many artifacts it has copied. */
  copies: number
  /** When it last sent a copy. Absent before the first, or when Nessa Cloud does not say, in milliseconds since the Unix epoch. */
  lastCopiedAtMs?: number
}
/** List the account's other computers that keep copies. */
export interface CopiesListComputersParams {
  /** The previous page's next; absent for the first page. */
  after?: ListCursor
}
/** One page of computers. */
export interface CopiesListComputersResult {
  /** These computers. */
  items: CopyComputer[]
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ListCursor
}
/** One copied artifact. */
export interface CopyRow {
  /** The artifact. */
  artifactId: ArtifactId
  /** Its file name. */
  name: string
  /** Its media type. */
  mediaType: string
  /** Its kind. */
  kind: ArtifactKind
  /** Its length in bytes. */
  size: number
  /** The version copied, the newest one sent. */
  version: ArtifactVersion
  /** When that version was recorded, in milliseconds since the Unix epoch. */
  recordedAtMs: number
  /** When it was copied, in milliseconds since the Unix epoch. */
  copiedAtMs: number
}
/** List what one computer has copied, in a fixed order. It answers from Nessa Cloud, whether or not that computer is on. */
export interface CopiesListParams {
  /** The computer. */
  computerId: CloudDeviceId
  /** The previous page's next; absent for the first page. */
  after?: ListCursor
}
/** One page of copies. */
export interface CopiesListResult {
  /** These copies. */
  items: CopyRow[]
  /** How many copies in this part of the list could not be opened on this computer. They are left out of copies. */
  unreadable: number
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ListCursor
}
/** off: copies are off on this computer. only_here: the person keeps this artifact here. waiting: its newest version is still to send. copied: its newest version is in Nessa Cloud. failed: it can't be copied, such as one that is too large. not_copyable: somebody else turned copies on here, so only theirs are copied. */
export const ArtifactCopyState = {
  Off: "off",
  OnlyHere: "only_here",
  Waiting: "waiting",
  Copied: "copied",
  Failed: "failed",
  NotCopyable: "not_copyable",
} as const
export type ArtifactCopyState = (typeof ArtifactCopyState)[keyof typeof ArtifactCopyState]
/** Whether one artifact has a copy. */
export interface ArtifactCopy {
  /** The artifact. */
  artifactId: ArtifactId
  /** Where its copy stands. */
  state: ArtifactCopyState
}
/** Ask which of these artifacts have a copy, for the rows a list shows. */
export interface CopiesFindParams {
  /** The artifacts. */
  artifactIds: ArtifactId[]
}
/** The artifacts asked about, in the order asked. An id that is missing is not one of the caller's own artifacts. */
export interface CopiesFindResult {
  /** Their copies. */
  copies: ArtifactCopy[]
}
/** One range of a copy, opened and checked by the gateway. */
export interface CopiesReadResult {
  /** The bytes from offset, at most 32 KiB, standard base64 with padding. Fewer than that means the copy's end. */
  data: string
}
/** Read one range of a copy. The gateway opens each part with the account key and checks it, and answers copy_unreadable for one that was changed; the caller reads range by range up to the size. */
export interface CopiesReadParams {
  /** The computer. */
  computerId: CloudDeviceId
  /** The artifact. */
  artifactId: ArtifactId
  /** The version copied. */
  version: ArtifactVersion
  /** First byte wanted. */
  offset: number
}
/** Why the account key was not read, passed on or changed. No code or detail holds a key or a recovery code. not_supported: this gateway knows the method and its part of the work is not built yet; nothing was read or changed, and asking again answers the same until the gateway is updated. vault_locked: unlock the vault first. cloud_not_set_up: this gateway runs without Nessa Cloud. cloud_not_connected: no Nessa Cloud account is signed in here. cloud_unreachable: Nessa Cloud did not answer. A change may have been made; the same request again finds out and never makes it twice. account_key_exists: the account already has a key; ask another device to approve this one, or use the recovery code. account_key_missing: this device does not hold the key. account_key_replaced: somebody made a new key without the recovery code, and the person has to decide first. approval_not_found: the request ended, expired or was answered. approval_number_wrong: the number is not the request's own, and nothing was approved. recovery_code_missing: the vault has no recovery code yet; make and save one there first, then make the key. recovery_code_needed: only the recovery code can do this; ask for it and send it along. recovery_code_wrong: it does not open the key. device_not_found: the account has no such device. last_device: removing it would leave no device with the key. nessa_cannot_help: Nessa does not offer to open the key, or the person did not let it; nothing changed. not_confirmed: what was asked needs confirmed. request_reused: the request id was already used for something else. unavailable: this device could not read or keep the key; applied says whether anything changed. audit_unavailable: the change's record could not be written, so it was not made. */
export const AccountKeyErrorCode = {
  NotSupported: "not_supported",
  VaultLocked: "vault_locked",
  CloudNotSetUp: "cloud_not_set_up",
  CloudNotConnected: "cloud_not_connected",
  CloudUnreachable: "cloud_unreachable",
  AccountKeyExists: "account_key_exists",
  AccountKeyMissing: "account_key_missing",
  AccountKeyReplaced: "account_key_replaced",
  ApprovalNotFound: "approval_not_found",
  ApprovalNumberWrong: "approval_number_wrong",
  RecoveryCodeMissing: "recovery_code_missing",
  RecoveryCodeNeeded: "recovery_code_needed",
  RecoveryCodeWrong: "recovery_code_wrong",
  DeviceNotFound: "device_not_found",
  LastDevice: "last_device",
  NessaCannotHelp: "nessa_cannot_help",
  NotConfirmed: "not_confirmed",
  RequestReused: "request_reused",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
} as const
export type AccountKeyErrorCode =
  (typeof AccountKeyErrorCode)[keyof typeof AccountKeyErrorCode]
/** none: the account has no key yet. missing: it has one, and this device does not hold it. waiting: this device asked for approval. ready: this device holds the key. changing: the keys of the account's things are being locked again. replaced: somebody made a new account key without the recovery code. This device keeps the one it has and uses neither until the person says it was them (accountKey.acceptReplaced) or takes the key back with the code (accountKey.recover). */
export const AccountKeyState = {
  None: "none",
  Missing: "missing",
  Waiting: "waiting",
  Ready: "ready",
  Changing: "changing",
  Replaced: "replaced",
} as const
export type AccountKeyState = (typeof AccountKeyState)[keyof typeof AccountKeyState]
/** One device's request for the account key. */
export type AccountApprovalId = string
/** This device's own request for the key. */
export interface AccountKeyRequest {
  /** The request. */
  approvalId: AccountApprovalId
  /** The number both devices show. Absent until another device answered; then the person is asked here whether they match, and says so with accountKey.confirmRequest. */
  number?: string
  /** Whether the person said here that the numbers match. */
  confirmed: boolean
  /** When the request ends, in milliseconds since the Unix epoch. */
  expiresAtMs: number
}
/** The account key, seen from this device. It never holds the key. */
export interface AccountKeyStatus {
  /** Where this device stands. */
  state: AccountKeyState
  /** Whether the account lets Nessa's servers unlock its things. False while state is none or replaced. */
  serverAccess: boolean
  /** Whether Nessa may open the account key for a device that signs in. Absent where Nessa does not offer it. */
  nessaHelps?: boolean
  /** Present while state is waiting. */
  request?: AccountKeyRequest
  /** Present while state is missing, waiting or replaced: the newest key the account has, which this device does not use. */
  version?: number
  /** Present and true while the vault has a new recovery code that the account key does not know yet. accountKey.replaceCode puts it in place. */
  newCodeWaiting?: boolean
}
/** One change to the account key that names nothing else. */
export interface AccountKeyRequestParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
}
/** Make the account key. */
export interface AccountKeyCreateParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** True only when the person chose that Nessa may open the key, so that signing in is enough to get back in. Absent or false: only the person can. True is refused nessa_cannot_help, and no key is made, where AccountKeyStatus has no nessaHelps. */
  nessaHelps?: boolean
}
/** The account key after the change. */
export interface AccountKeyChangeResult {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** Where this device stands. */
  status: AccountKeyStatus
}
/** Get the account key on this device with the vault's recovery code, one code per person. The code alone opens it, so a computer whose vault was only just set up can call this. */
export interface AccountKeyRecoverParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The code. Case, spaces and dashes do not matter. */
  recoveryCode: string
}
/** computer: a computer or server that runs Nessa. phone: a phone. browser: a browser that signed in on Nessa's website. */
export const AccountDeviceKind = {
  Computer: "computer",
  Phone: "phone",
  Browser: "browser",
} as const
export type AccountDeviceKind = (typeof AccountDeviceKind)[keyof typeof AccountDeviceKind]
/** A device asking for the account key. */
export interface AccountApproval {
  /** The request. */
  approvalId: AccountApprovalId
  /** The device's name, as it gave it. */
  deviceName: string
  /** What it is. */
  kind: AccountDeviceKind
  /** The number that device shows too. The person checks that they match. */
  number: string
  /** When it asked, in milliseconds since the Unix epoch. */
  askedAtMs: number
  /** When the request ends, in milliseconds since the Unix epoch. */
  expiresAtMs: number
}
/** List the devices asking for the account key. */
export interface AccountKeyListApprovalsParams {
  /** The previous page's next; absent for the first page. */
  after?: ListCursor
}
/** One page of requests, the oldest first. A request is listed once its number can be shown. */
export interface AccountKeyListApprovalsResult {
  /** These requests. */
  items: AccountApproval[]
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ListCursor
  /** Present and true while a device asks and its number can't be shown yet. Ask again soon: the request is listed once the number is known. */
  numberPending?: boolean
}
/** Pass the account key to a device. It names the number this window showed, so a request that changed meanwhile is not approved. */
export interface AccountKeyApproveParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The request. */
  approvalId: AccountApprovalId
  /** The number the person saw match. */
  number: string
}
/** Say on the device asking for the key that its number matches the approving device's. The key is taken only after both devices said so, so a dishonest server can't pass one of its own. */
export interface AccountKeyConfirmRequestParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** This device's request. */
  approvalId: AccountApprovalId
  /** The number the person saw match. */
  number: string
}
/** Refuse a device's request for the account key. */
export interface AccountKeyDenyParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The request. */
  approvalId: AccountApprovalId
}
/** One device that is signed in to the account, or that may hold its key. */
export interface AccountDevice {
  /** The device. */
  deviceId: CloudDeviceId
  /** Its name. */
  name: string
  /** What it is. */
  kind: AccountDeviceKind
  /** Whether it is this one. */
  thisDevice: boolean
  /** Whether it holds the account key, or may get it soon from a yes that is still under way. Removing it takes accountKey.removeDevice. Absent while this device does not hold the key: then it cannot tell. */
  opens?: boolean
  /** Present when Nessa opened the key in use now for this device: when it last did, in milliseconds since the Unix epoch. */
  letInByNessaAtMs?: number
  /** Whether it is signed in now. A device that opens and is not signed in gets nothing new until it signs in again. */
  signedIn: boolean
}
/** List the account's devices: the ones that may hold its key first, then the others that are signed in. */
export interface AccountKeyListDevicesParams {
  /** The previous page's next; absent for the first page. */
  after?: ListCursor
}
/** One page of devices: the ones that may hold the account key, the oldest first, and then the others, the newest sign-in first. */
export interface AccountKeyListDevicesResult {
  /** These devices. */
  items: AccountDevice[]
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ListCursor
}
/** Sign another device out for good. It keeps an account key it already holds: accountKey.removeDevice takes that away. A device that is not signed in is answered like one that was. */
export interface AccountKeySignOutDeviceParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The device. This one is refused with invalid_request: cloud.disconnect signs it out. */
  deviceId: CloudDeviceId
}
/** Stop a device from getting the account key again. What it already read can't be taken back. */
export interface AccountKeyRemoveDeviceParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The device. */
  deviceId: CloudDeviceId
  /** The vault's recovery code. Without it the answer is recovery_code_needed. Case, spaces and dashes do not matter. */
  code?: string
}
/** Put the vault's new recovery code in place of the account key's old one. With the old code, every other device goes on by itself. Without it, for someone who lost it, each other device says that the key was replaced and asks. */
export interface AccountKeyReplaceCodeParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The old recovery code, unless it is lost. Case, spaces and dashes do not matter. */
  code?: string
}
/** Say on this device that the person made the new account key themselves. It counts only for the version named. A device the new key leaves out lets go of the one it has. */
export interface AccountKeyAcceptReplacedParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The version that AccountKeyStatus showed. */
  version: number
}
/** Make a new account key when nothing opens the old one any more. Deletes every synced copy, and every page that isn't public (pages only people with a link can open are deleted too), from Nessa Cloud. What is on the person's computers stays. Needs the recovery code already made in the vault. */
export interface AccountKeyStartOverParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The version nothing opens any more, as AccountKeyStatus showed it. When a newer one is there, nothing is deleted. */
  version: number
  /** The person saw what is deleted and said yes. */
  confirmed: boolean
}
/** Let Nessa's servers unlock the account's things, or stop it. Stopping makes new keys and deletes the servers' copies. */
export interface AccountKeySetServerAccessParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** Whether they may. */
  on: boolean
  /** True only when the person said yes to the question that names what this allows. Turning it on without it is refused not_confirmed. */
  confirmed: boolean
}
/** Let Nessa open the account key for a device that signs in, or stop it. */
export interface AccountKeySetNessaHelpParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** Whether it may. */
  on: boolean
  /** True only when the person said yes to the question that names what this allows. Turning it on without it is refused not_confirmed. */
  confirmed: boolean
}
/** One time Nessa's servers unlocked something, or tried to. */
export interface AccountKeyUnlock {
  /** When, in milliseconds since the Unix epoch. */
  atMs: number
  /** What it was, by its name when this device can read it. */
  what: string
  /** The task it was for. */
  task: string
  /** False when it was refused. */
  allowed: boolean
}
/** List when Nessa's servers unlocked the account's things. */
export interface AccountKeyListUnlocksParams {
  /** The previous page's next; absent for the first page. */
  after?: ListCursor
}
/** One page of unlocks, the newest first. */
export interface AccountKeyListUnlocksResult {
  /** These unlocks. */
  items: AccountKeyUnlock[]
  /** Present when later rows may remain: pass it as cursor for the next page. */
  next?: ListCursor
}
/** Why the account's usage could not be read. vault_locked: unlock the vault first. cloud_not_set_up: this gateway runs without Nessa Cloud. cloud_not_connected: no Nessa Cloud account is signed in here, or Nessa Cloud no longer takes its sign-in; sign in again. cloud_unreachable: Nessa Cloud did not answer, its answer could not be read, or the account changed while it was asked. Show no numbers rather than old ones as new. */
export const CloudUsageErrorCode = {
  VaultLocked: "vault_locked",
  CloudNotSetUp: "cloud_not_set_up",
  CloudNotConnected: "cloud_not_connected",
  CloudUnreachable: "cloud_unreachable",
} as const
export type CloudUsageErrorCode =
  (typeof CloudUsageErrorCode)[keyof typeof CloudUsageErrorCode]
/** How much of one limit is used. */
export interface CloudUsageAmount {
  /** How much is used. */
  used: number
  /** The most the account may use now. Absent when there is no limit. Used can be above it after a limit was lowered; nothing is deleted. */
  limit?: number
}
/** What the account uses and may use, as Nessa Cloud says it now. The app keeps no limit of its own. */
export interface CloudUsage {
  /** The Nessa Cloud account these numbers belong to, as cloud.getStatus names it. */
  account: string
  /** The name in the account's public addresses. Absent when it has none, or when it could not be read; needsUsername says which. */
  username?: string
  /** true only when the account surely has no username, which a public page needs. */
  needsUsername: boolean
  /** The account's plan. */
  tier: NessaCloudTier
  /** paused: Nessa stopped new publishes for this account. */
  publishing: "allowed" | "paused"
  /** Published apps and docs. */
  pages: CloudUsageAmount
  /** Seconds people used the account's apps together this month. */
  liveSeconds: CloudUsageAmount
  /** Bytes kept, in pages and copies together. */
  storedBytes: CloudUsageAmount
  /** Releases and drafts published today, in UTC. */
  publishesToday: CloudUsageAmount
  /** The most people may save in one page, in bytes. */
  liveBytes: number
  /** The largest one page may be, in bytes. */
  pageBytes: number
  /** When Nessa Cloud was asked, in milliseconds since the Unix epoch. */
  readAtMs: number
}
