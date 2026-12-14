/**
 * The `WorkspaceSource` over the gateway (#248): the window's sessions are
 * the caller's gateway conversations, followed through `@nessa/client`'s
 * replay-to-live subscriptions (#702, `docs/design/record-subscriptions.md`).
 *
 * The orderings are tables on #248 and in that design; each row has a test in
 * `gateway-source.test.ts`. In short:
 *
 * - **Subscriptions, not polling.** While anyone listens, one list
 *   subscription follows the caller's conversations, and a view subscription
 *   follows each conversation the window opened (`transcript`), sent to
 *   (`send`), or an app called in (`appCall`, #436) — at most the gateway's
 *   published `subscriptionLimits.conversationTargets`, the least recently
 *   opened let go first (D7). Every frame is the gateway's own bounded
 *   replacement; nothing here asks again on a timer. The client folds the
 *   list's change feed, so each list it hands over is every row (D6).
 * - **One subscription per conversation** (`follow`): an open on its way is
 *   joined, never repeated (D14), and the frames and end of any open but the
 *   current one are let go (D13).
 * - **How a subscription ends decides what follows** (`ended`): `lagging`
 *   opens again at once from the last cursor applied (D3); a refusal saying
 *   the conversation is gone takes the session out (D4); one refused for good
 *   is let go until asked again (D10); anything else is a gap, opened again
 *   on the retry clock, never at once; a lost connection waits for the
 *   connection (D5).
 * - **The retry clock** runs only while someone listens and something is not
 *   subscribed: no client, or a subscription that ended for a reason asking
 *   again may change (D17). It asks the gateway for nothing but the
 *   subscription itself.
 * - **Revisions are minted here.** The gateway's view revision is opaque and
 *   its list rows carry none, so this adapter counts: one counter per
 *   session's summary, one per conversation, each from 1, moved on when what
 *   it maps changes. A removal is the summary's next count. A view frame
 *   behind the cursor already applied in the same history is not applied
 *   (D8).
 * - **Every call settles on its own timer** (`timing.callMs`, from `clock`;
 *   `timing.workspaceCallMs` for a send that may wake or make a workspace),
 *   connection included, rejecting `unavailable` when it runs out; and a
 *   call that has settled sends nothing consequential afterwards (`dispatch`).
 * - **Only a first message sends `create`.** The gateway resolves the
 *   conversation itself for each subscription and message — starting its
 *   agent if it is not running — so this source keeps nothing per connection
 *   but its subscriptions.
 * - **Refusals are typed.** The gateway's codes become `WorkspaceSourceError`
 *   reasons (`refusalOf`); a fault that is no answer at all is passed on as
 *   it is, for `failureReason` to log. A connection that could not be made
 *   is `signed-out`, `not-started`, `not-ready`, `still-starting`, `not-listening`,
 *   `wrong-stage`, or `unavailable` by why (`connectFailure`, #419). A
 *   subscription that is refused is also traced (`noteReadAsked`,
 *   `noteReadRefused`).
 * - **Resync.** `{ kind: "resync" }` goes out when a connection comes back
 *   (the client reconnected, or a new one was made after the last closed —
 *   the close itself does not resync, C3), and on the first list frame after
 *   a gap: a subscription that ended or could not open, or an index that
 *   failed (S9′).
 * - **A failed connect is waited out.** For `timing.retryMs` after it,
 *   neither the subscriptions nor an MCP App connects again; a person's call
 *   connects at once (#419).
 * - **A client already closed is not kept** (S19). `connect` can resolve
 *   after the close, and `onConnectionStateChange` reports only a later
 *   transition — `connectionState` is the snapshot. That client is closed
 *   and dropped. The attempt fails as `connectFailure` would have failed
 *   `connect`, so a revoked credential stays `signed-out`. The background
 *   retry wait starts as for any failed connect; a person's next call
 *   connects again.
 * - **What the gateway does not keep**: pins are refused as `not-supported`.
 *   A message asking a conversation
 *   for another model than the one the gateway says it runs (before a frame
 *   says, it cannot be told, and the message goes); there is no unread
 *   mark, so `markRead` has nothing to do. Nor does it take an initiator: it
 *   records each answer and archive as this window's authenticated caller,
 *   and cannot tell the person from an agent dispatching the same command —
 *   a gap in the record the in-memory source keeps, said here until the
 *   protocol carries it.
 * - **What it cannot see without following**: a list row says whether a
 *   conversation runs, not whether it waits on the person, so a summary says
 *   `needs-you` only for a conversation the window follows, and only when
 *   that conversation asks for an approval or holds a question. A review the
 *   gateway withholds is the view's `interactionViewError`, shown as that
 *   notice and not as an approval.
 * - **For MCP Apps (#384)**: a widget part is named in its conversation
 *   (`gatewayToolWidget`, from `transcriptFrom`); each view applied is handed
 *   to `apps.observe`, in the order applied, and a subscription the gateway
 *   refuses as `conversation_deleted` to `apps.forget`. Not a removal: a
 *   conversation missing from a complete list is archived or deleted, which
 *   a list cannot tell apart, and a closed one reopens under its id. An app's
 *   call follows its conversation (`appCall`), so the review it may wait on
 *   is shown even after the turn ended: a review an app opens changes nothing
 *   in the list row.
 *
 * It owns the client it connects (`connect`), and `dispose` closes it; an
 * app's calls go on that client too (`connected`).
 */
import {
  executionTargets,
  prepareSubmission,
  permissionTargets,
  questionDetails,
  questionTargets,
  reviewDetails,
  ConversationErrorCode,
  conversationErrorCode,
  isRetryableConnectionError,
  NessaConnectionClosedError,
  RetryableConnectError,
  NessaAttachmentError,
  NessaConversationControlError,
  NessaConversationMutationError,
  NessaRpcError,
  NessaSessionUnavailableError,
  subscriptionLimits,
  type AgentsApi,
  type AttachmentApi,
  type ChannelApi,
  type ConnectionState,
  type ConversationApi,
  conversationTitle,
  conversationWorkspaceTimeoutMs,
  type AgentsListResult,
  type ConversationListResult,
  type ConversationQuestionEntry,
  type ConversationSummary,
  type ConversationEarlier,
  type ConversationPoint,
  type ConversationView,
  type ConversationViewCursor,
  type ImageAttachment,
  type UploadedFileAttachment,
  type ArtifactChanged,
  type PermissionReviewWaiting,
  type PreparedSubmission,
  type QuestionDetail,
  type QuestionDetails,
  type ReviewDetail,
  type ReviewDetails,
  type Subscription,
  type SubscriptionApi,
  type StopThreadResult,
  type SubscriptionEnd,
  type TeamApi,
  type ViewFrame,
} from "@nessa/client"
import type { ChatProfiles } from "../../model/team-chat-profile"
import { HostRefusalError } from "../../../../host/startup-refusals"
import { isSignedOut } from "../../../../session"
import { agentForProvider } from "../../../model/composer-options"
import type { ModelCatalog } from "../../../model/model-catalog"
import {
  subscribeAgents,
  supersedes,
  type DescribedStamp,
} from "../../../../onboarding/model/onboarding"
import { modelCatalog } from "../listed-catalog"
import { LOCAL_GATEWAY_ID } from "../../model/gateway-id"
import {
  WorkspaceSourceError,
  WorkspaceModelError,
  type WorkspaceSource,
  type WorkspaceUpdate,
} from "../../application/ports"
import type { WorkspaceFailureReason } from "../../model/failure"
import type { Transcript } from "../../model/transcript"
import type { DraftImage } from "../../model/draft-images"
import {
  AttachmentStagingError,
  stageFile,
  stageImage,
  uploadFailureSummary,
  worthRetrying,
} from "../../../../conversation"
import type { Channel, SessionSummary, WorkspaceIndex } from "../../model/workspace-index"
import type { Viewer } from "../../model/viewer"
import {
  channelFrom,
  gatewayChannel,
  gatewayDefaultModel,
  runningAgents,
  startingOn,
  gatewayChannelId,
  gatewaySection,
  heldModel,
  modelFor,
  remembersAllow,
  reviewOf,
  runningModel,
  sameStarts,
  sameSummary,
  summaryFrom,
  transcriptFrom,
} from "./gateway-views"
import { waitingAsk, waitingReviews, type WaitingReview } from "./review-notices"
import {
  absorbed,
  sameEarlier,
  nextRead,
  noTurns,
  nothingUnread,
  readAdvanced,
  withEarlier,
  withPage,
  type EarlierTurns,
  type ViewWithEarlier,
} from "./earlier-turns"

/** What the adapter asks of a gateway client: its conversations, its subscriptions, and how its connection stands. */
export interface GatewayClient {
  readonly conversation: Pick<
    ConversationApi,
    | "create"
    | "submit"
    | "answer"
    | "permissionReview"
    | "questionReview"
    | "answerQuestion"
    | "stop"
    | "setApprovalMode"
    | "setUsageLimitAutoContinue"
    | "setModel"
    | "switchAgent"
    | "fork"
    | "read"
    | "readEarlier"
    | "archive"
    | "rename"
    | "delete"
    | "unpublish"
  > &
    Partial<Pick<ConversationApi, "message" | "startFresh">>
  /** Where a message's images are put before it names them. */
  readonly attachments: Pick<AttachmentApi, "begin" | "upload">
  readonly team?: TeamApi
  readonly subscriptions: Pick<SubscriptionApi, "view" | "list" | "agents">
  /** The person's channels, which the index lists and a new session names. */
  readonly channels: Pick<ChannelApi, "list" | "create">
  /** The gateway's agents, whose default its default channel starts new sessions on. */
  readonly agents: Pick<AgentsApi, "list">
  /** Stops the active execution, which the gateway names from its own peek. */
  stopThread(threadId: string): Promise<StopThreadResult>
  readonly connectionState: ConnectionState
  onConnectionStateChange(handler: (state: ConnectionState) => void): () => void
  /**
   * The gateway's push of the reviews waiting on a person: `NessaClient.on`.
   * Required, so a client without it fails the type check instead of
   * leaving every waiting-review notice silently unshown.
   */
  on(
    event: "permission.reviewWaiting",
    handler: (payload: PermissionReviewWaiting) => void,
  ): () => void
  on(event: "artifact.changed", handler: (payload: ArtifactChanged) => void): () => void
  close(): void
}

/** The adapter's clock: the time, and a timer it can cancel. */
export interface GatewayClock {
  now(): number
  /** Runs `run` after `ms`; the returned function cancels it. */
  after(ms: number, run: () => void): () => void
}

/**
 * Who asks for the gateway's client, which decides whether it may connect
 * when none is held (`client`): a person, the subscriptions the source keeps
 * (`stream`), an MCP App, or work that uses only what is held — the
 * subscription a message begins.
 */
type Caller = "person" | "stream" | "app" | "held"

/**
 * What each caller may do when no client is held and none is connecting:
 * connect `always`, `unless-waiting` out a failed connect, or `never`. Total,
 * so a caller added later does not compile until its rule is chosen (gate 11).
 */
const callerRules: Record<
  Caller,
  { readonly connects: "always" | "unless-waiting" | "never" }
> = {
  person: { connects: "always" },
  stream: { connects: "unless-waiting" },
  app: { connects: "unless-waiting" },
  held: { connects: "never" },
}

export interface GatewayTiming {
  /** How long any call may take before it settles as `unavailable`. */
  readonly callMs: number
  /**
   * `callMs` for a send that may first have to wake or make the workspace its
   * conversation runs in: a first message in a channel, or one into a
   * conversation that runs away from this machine. It outlasts the client's
   * own deadline for such a send, so the gateway's answer, not this timer,
   * says how it went.
   */
  readonly workspaceCallMs: number
  /**
   * How long, after a connect failed, the subscriptions and an MCP App wait
   * before connecting again (#419); and how long a subscription that ended
   * for a reason asking again may change waits before it is opened again.
   */
  readonly retryMs: number
}

/**
 * The adapter's own budget for each call, whatever the client is doing: a
 * call of several requests (a send is `create` then `send`) shares it, and
 * one still waiting on the client when it runs out settles `unavailable`.
 */
export const defaultGatewayTiming: GatewayTiming = {
  callMs: 35_000,
  // The same 5 s past the client's own deadline that `callMs` gives its 30 s.
  workspaceCallMs: conversationWorkspaceTimeoutMs + 5_000,
  retryMs: 5_000,
}

export interface GatewaySource<
  C extends GatewayClient = GatewayClient,
> extends WorkspaceSource {
  /**
   * The client this source holds, or one connecting, within the call budget:
   * rejects `unavailable` once disposed, when none connects in time, or
   * while the source waits out a failed connect; and `signed-out` when the
   * connect it made or joined is refused that way.
   */
  connected(): Promise<C>
  /** The gateway's `agents.list` as last read, read now when none has been. */
  agents(): Promise<AgentsListResult>
  /** Reports each adopted client, including the one already held. */
  followClient(listener: (client: C) => void): () => void
  followListings(listener: (stamp: DescribedStamp) => void): () => void
  /**
   * Makes one of an app's calls in conversation `conversationId`, following
   * that conversation (a conversation taken out is not followed, P9). The
   * call may wait on a review the gateway opens for it, which changes nothing
   * a list row says: without the conversation's own subscription its review
   * is not drawn (#436). The call settles as `call` does.
   */
  appCall<T>(conversationId: string, call: () => Promise<T>): Promise<T>
  /**
   * The chats shared with the person, each a session carrying its `access`,
   * opened and followed as the person's own are and never listed with them.
   * A chat this window lists is its own and stays so; one left out of
   * `chats` is taken out; one whose share ended is let go and not opened.
   */
  guests(chats: readonly GuestChat[]): void
  /** A note in a guest chat shared to comment: kept beside it, never handed to its agent. */
  comment(sessionId: string, text: string): Promise<void>
  /** Hears each refusal of a guest chat: its read or subscription, a note or a message. */
  onGuestRefused(listener: (conversationId: string, refusal: unknown) => void): () => void
  /** Closes every subscription, refuses every later call, and closes the client it connected. */
  dispose(): void
}

/** A chat shared with the person, as the newest read of what is shared with them says. */
export interface GuestChat {
  readonly conversationId: string
  readonly title?: string
  readonly access: Viewer | "ended"
  readonly ownerName?: string
  /** The project it leads, when a project's share names it as the lead. */
  readonly channelId?: string
  /** Its summary, when a shared project's chat list named it. */
  readonly row?: ConversationSummary
  /** The name of the personal gateway it is on, while that gateway is away. */
  readonly away?: string
}

/** Who is told each conversation view as it is applied, and each conversation deleted (#384). */
export interface GatewayViewObserver {
  /** A view, in the order its conversation's frames were applied. */
  observe(view: ConversationView): void
  /** The gateway said the conversation was deleted; its id is never used again. */
  forget(conversationId: string): void
}

/** What one conversation's latest frame left: its view, its count, and where it was read. */
interface Read {
  /** The view as the gateway sent it. */
  readonly sent: ConversationView
  /** `sent`, the view this read stands on. */
  readonly view: ViewWithEarlier
  /** When `sent` arrived, on the window's clock. */
  readonly receivedAtMs: number
  /** What a person could see of `view` ([`viewKey`]). */
  readonly key: string
  readonly transcript: Transcript
  readonly cursor: ConversationViewCursor
}

/**
 * What a person could see of a view: all of it but its revision and the
 * gateway's time it was stamped with. The gateway's revision numbers the
 * fold's committed content; a title, a permission ask, an app's review or the
 * agent's lifecycle change without it, and a fresh fold numbers the same
 * content anew. `serverNowMs` moves on every read. The gateway sends a frame
 * when this changes (`view_key`, row S9), so it is what decides here.
 */
function viewKey(
  view: ConversationView,
  details: readonly ReviewDetail[],
  questions: readonly QuestionDetail[],
): string {
  return JSON.stringify({
    ...view,
    revision: undefined,
    serverNowMs: undefined,
    // A review's or question's content, once read, never changes under its key.
    reviews: details.map((detail) => [detail.entry.review, detail.state]),
    asked: questions.map((detail) => [detail.entry.question, detail.state]),
  })
}

/** An approval or a question is the person being asked. A withheld-review notice is not. */
function waitsOnPerson(transcript: Transcript | undefined): boolean {
  return (
    (transcript?.approvals.length ?? 0) > 0 || (transcript?.questions?.length ?? 0) > 0
  )
}

/** A caller waiting for a subscription's first frame. */
interface Waiter<T> {
  resolve(value: T): void
  reject(error: unknown): void
}

/**
 * One subscription the source keeps: the open on its way or the handle it
 * gave, and who waits for its first frame. `token` names the current open:
 * frames and the end of any other are let go (D13).
 */
interface Followed<T> {
  handle: Subscription | undefined
  /** The ACK of a live open's close, retained across superseding opens. */
  closing: Promise<void> | undefined
  /**
   * Gives the current open up: closed now, or once answered. The client sends
   * the next subscribe to this target only after that close (D23).
   */
  giveUp: AbortController | undefined
  /** Whether a frame of the current open has been applied. */
  applied: boolean
  opening: Promise<void> | undefined
  /**
   * The current open's subscribe, settled once the client has answered it
   * and, when given up, closed it: what an open past the limit waits for
   * (D25). Never rejects.
   */
  subscribing: Promise<void> | undefined
  token: object
  readonly waiters: Set<Waiter<T>>
}

const followed = <T>(): Followed<T> => ({
  handle: undefined,
  closing: undefined,
  giveUp: undefined,
  applied: false,
  opening: undefined,
  subscribing: undefined,
  token: {},
  waiters: new Set(),
})

/**
 * Lets the current open of `follow` go, list or conversation alike: no frame
 * or end of it applies after, nothing is on its way, and its subscription is
 * closed — now, or once answered, and before this target is subscribed again
 * (D23, D24). Who waits for a frame keeps waiting for the next open's.
 */
const letGo = <T>(follow: Followed<T>) => {
  follow.token = {}
  // Closing explicitly removes the live handle's abort listener. Its ACK
  // must arrive before the next subscribe, as for an aborted pending open.
  if (follow.handle) {
    const closing = follow.handle.close()
    follow.closing = Promise.all([follow.closing, closing]).then(noop)
    // Disposal need not wait, but a replacement open must observe a failed
    // close rather than treating it as permission to subscribe again.
    void follow.closing.catch(noop)
  }
  follow.giveUp?.abort()
  follow.giveUp = undefined
  follow.handle = undefined
  follow.opening = undefined
  follow.subscribing = undefined
  follow.applied = false
}

const settle = <T>(follow: Followed<T>, outcome: { value: T } | { error: unknown }) => {
  const waiters = [...follow.waiters]
  follow.waiters.clear()
  for (const waiter of waiters)
    if ("value" in outcome) waiter.resolve(outcome.value)
    else waiter.reject(outcome.error)
}

/**
 * How the source reads a message's images, supplied by composition: the
 * bytes behind an image's URL, and the digest an upload is named by.
 */
export interface ImageBytes {
  readonly bytes: (url: string) => Promise<Blob>
  readonly digest: (bytes: Blob) => Promise<string>
}

export function gatewaySource<C extends GatewayClient = GatewayClient>(options: {
  /** Connects a client: called again after a failed attempt, or once the last one closed. */
  readonly connect: () => Promise<C>
  readonly clock: GatewayClock
  readonly timing?: GatewayTiming
  /** Told each view applied and each conversation deleted: the window's MCP Apps. */
  readonly apps?: GatewayViewObserver
  /** The reviews still waiting, each time the gateway says so. An empty list means none. */
  readonly onReviewWaiting?: (reviews: readonly WaitingReview[]) => void
  /**
   * The decisions agents asked the owner (`ask_owner`) that the list says
   * are still waiting, each time that set changes. An empty list means none.
   */
  readonly onAsksWaiting?: (asks: readonly WaitingReview[]) => void
  readonly onArtifactChanged?: (change: ArtifactChanged) => void
  /** Reads a message's images back to upload them; without it, a message with images is refused. */
  readonly imageBytes?: ImageBytes
  /**
   * `false` for a source of guest chats only, on a gateway the person reaches
   * as a guest: it opens no list, and its index is empty.
   */
  readonly listed?: false
}): GatewaySource<C> {
  const { clock } = options
  const timing = options.timing ?? defaultGatewayTiming
  const listeners = new Set<(update: WorkspaceUpdate) => void>()
  const clientListeners = new Set<(client: C) => void>()
  const listingListeners = new Set<(stamp: DescribedStamp) => void>()
  let disposed = false

  // Each session's summary counter, kept after a removal so a later listing outranks it.
  const summaryCounts = new Map<string, number>()
  const summaries = new Map<string, SessionSummary>()
  // Sessions this source has taken out — archived here or elsewhere, or
  // missing from a complete list — until a list names them again: the one
  // fact `takenOut` reads (R8).
  const removedIds = new Set<string>()
  const takenOut = (sessionId: string) => removedIds.has(sessionId)
  const rows = new Map<string, ConversationSummary>()
  // This window's clock less the gateway's, as the newest list frame paired them.
  let gatewayOffsetMs = 0
  // The channels the gateway last listed, the default one first. Kept when a
  // listing fails, so a session in one of them is not left out of the index
  // for a read that did not answer.
  let channels: readonly Channel[] = [gatewayChannel]
  let gatewayAgents: AgentsListResult | undefined
  let agentsWrites = 0
  const agentsFollow = followed<AgentsListResult>()
  let indexOwed = false
  // Each conversation's counter, and its latest frame.
  const transcriptCounts = new Map<string, number>()
  const reads = new Map<string, Read>()
  // When each message was first seen, per session: the gateway's view has no times.
  const firstSeen = new Map<string, Map<string, number>>()
  // What each conversation's listed reviews show, read from their live owner.
  const reviews = new Map<string, ReviewDetails>()
  const earlier = new Map<string, EarlierTurns>()
  const readingEarlier = new Map<string, Promise<unknown>>()
  const generations = new Map<string, number>()
  // Conversations whose earlier turns the gateway refused to read: the
  // history the view came from is not the one it now holds.
  const unpageable = new Set<string>()
  // What each question a conversation waits on asks, read once however many
  // places list it: the window's view of the chat and the list row, which
  // names it for the Decisions queue whether or not the window follows the
  // chat. Each place keeps its own list; one read serves both, so neither
  // can show a question the other cannot answer.
  type QuestionReads = {
    readonly loader: QuestionDetails
    lists: Record<"view" | "row", readonly ConversationQuestionEntry[]>
  }
  const questionReads = new Map<string, QuestionReads>()
  const followQuestions = (one: QuestionReads) => {
    const seen = new Set<string>()
    one.loader.follow(
      [...one.lists.view, ...one.lists.row].filter((entry) => {
        if (seen.has(entry.question)) return false
        seen.add(entry.question)
        return true
      }),
    )
  }
  const askedQuestions = (
    sessionId: string,
    place: "view" | "row",
    entries: readonly ConversationQuestionEntry[],
  ): readonly QuestionDetail[] => {
    let one = questionReads.get(sessionId)
    if (!one) {
      if (entries.length === 0) return []
      one = {
        loader: questionDetails({
          read: (question, signal) =>
            client("person").then((connected) =>
              connected.conversation.questionReview(sessionId, question, { signal }),
            ),
          changed: () => {
            reapply(sessionId)
            publish(sessionId)
          },
        }),
        lists: { view: [], row: [] },
      }
      questionReads.set(sessionId, one)
    }
    one.lists[place] = entries
    followQuestions(one)
    return entries.flatMap((entry) => one.loader.get(entry.question) ?? [])
  }
  const letQuestionsGo = (sessionId: string, place: "view" | "row" | "all") => {
    const one = questionReads.get(sessionId)
    if (!one) return
    if (place !== "all") one.lists[place] = []
    if (place === "all" || (one.lists.view.length === 0 && one.lists.row.length === 0)) {
      one.loader.dispose()
      questionReads.delete(sessionId)
      return
    }
    followQuestions(one)
  }
  const rowQuestionDetails = (sessionId: string, row: ConversationSummary) =>
    askedQuestions(sessionId, "row", row.questions ?? [])
  // The keys of what a conversation's window had read whole when it let the
  // conversation go: an answer to one of them answers what the person saw.
  const readBefore = new Map<string, ReadonlySet<string>>()
  const dropReviews = (sessionId: string, remember = false) => {
    if (remember)
      readBefore.set(
        sessionId,
        new Set([
          ...(reviews.get(sessionId)?.details() ?? []).flatMap((detail) =>
            detail.state === "loaded" ? [detail.entry.review] : [],
          ),
          ...(reads.get(sessionId)?.sent.questions ?? []).flatMap((entry) =>
            questionReads.get(sessionId)?.loader.get(entry.question)?.state === "loaded"
              ? [entry.question]
              : [],
          ),
        ]),
      )
    else readBefore.delete(sessionId)
    reviews.get(sessionId)?.dispose()
    reviews.delete(sessionId)
    letQuestionsGo(sessionId, "view")
  }

  // Nothing is said after `dispose`, which lets every listener go and admits no new one.
  const emit = (update: WorkspaceUpdate) => {
    // A listener's fault is its own: it neither stops the others nor the source.
    for (const listener of [...listeners]) {
      try {
        listener(update)
      } catch (error) {
        console.error("A workspace listener failed", error)
      }
    }
  }

  // The apps' fault is theirs: it neither stops the frame nor the source.
  const tellApps = (tell: () => void) => {
    try {
      tell()
    } catch (error) {
      console.error("The window's MCP Apps failed to take a conversation view", error)
    }
  }

  // A subscription that ended or could not open, or an index that failed,
  // since the last resync: the next list frame says resync.
  let gap = false
  let indexAnswered = false
  let listWhole = false
  let heldWhole = false
  const resync = () => {
    gap = false
    indexOwed = false
    emit({ kind: "resync" })
  }

  /** A read trace, unless the source was disposed: that answer says nothing (S13). */
  const noteTraced = (
    trace: ReadTrace | undefined,
    refused: unknown,
    cause?: unknown,
  ) => {
    if (!trace || disposed) return
    noteReadRefused(trace.subject, trace.sessionId, refused, cause ?? refused)
  }

  /**
   * Settles `work` within the call budget (`budgetMs`, `timing.callMs`
   * unless the call says otherwise), rejecting `unavailable` when it runs
   * out. The work may go on after its caller was answered; it is told
   * whether its call is still open (`live`), and sends nothing consequential
   * once it is not (`dispatch`, C6). A `trace` records the ask and, when the
   * call is refused, the reason — on this same turn, not a later one.
   */
  // Each open call's end, aborted when it settles or the source is disposed.
  const callEnds = new Set<AbortController>()
  const within = <T>(
    work: (live: () => boolean, ended: AbortSignal) => Promise<T>,
    trace?: ReadTrace,
    budgetMs: number = timing.callMs,
  ): Promise<T> =>
    new Promise<T>((resolve, reject) => {
      if (disposed) return reject(new WorkspaceSourceError("unavailable"))
      let settled = false
      // Work that can be stopped part way — an upload — stops with the call.
      const ended = new AbortController()
      callEnds.add(ended)
      const end = () => {
        callEnds.delete(ended)
        ended.abort()
      }
      const cancel = clock.after(budgetMs, () => {
        const already = settled
        settled = true
        end()
        // The budget ran out: the same refusal the caller is about to get.
        if (!already) noteTraced(trace, new WorkspaceSourceError("unavailable"))
        reject(new WorkspaceSourceError("unavailable"))
      })
      const live = () => !settled && !disposed
      Promise.resolve()
        .then(() => {
          if (!disposed) noteReadAsked(trace)
          return work(live, ended.signal)
        })
        .then(
          (value) => {
            settled = true
            cancel()
            end()
            if (disposed) reject(new WorkspaceSourceError("unavailable"))
            else resolve(value)
          },
          (error: unknown) => {
            const already = settled
            settled = true
            cancel()
            end()
            const refused = refusalOf(error)
            if (!already) noteTraced(trace, refused, error)
            reject(refused)
          },
        )
    })

  // The connection: one client at a time, connected on first need.
  let current: { client: C; off: () => void } | undefined
  let connecting: Promise<C> | undefined
  let connectedBefore = false
  // A socket that is down publishes an empty set. The client hands a new
  // socket's first set to the listener even when it arrived before the
  // listener was added, so nothing here keeps or replays an older one: an
  // older set could post a review that settled while the socket was down.
  const noteReviews = (reviews: readonly WaitingReview[]) => {
    options.onReviewWaiting?.(reviews)
  }
  const clearReviews = () => {
    options.onReviewWaiting?.([])
  }
  // After a connect that failed — refused, or out of time — nothing in the
  // background connects again until `waitUntil` (#419): each connect asks
  // the host for the gateway and its credential, and the gateway to
  // authenticate, so a window that cannot connect must not ask again at once.
  // A person's call connects at once, and if it fails the wait starts again;
  // a connect that succeeds ends it. Who may connect is `client`'s alone to
  // decide.
  let waitUntil = 0
  const connectFailed = () => {
    waitUntil = clock.now() + timing.retryMs
  }
  /**
   * Takes a client that connected as the current one.
   *
   * A client already closed is refused instead: the close was published
   * before this subscription, and a later transition never comes (S19).
   * The handler ignores a close that arrives before `current` is this
   * client, so the snapshot after subscribing is what decides. Returns
   * that failure. The caller closes the client and fails the attempt.
   */
  const adopt = (connected: C): WorkspaceSourceError | undefined => {
    const offReviews = connected.on("permission.reviewWaiting", (payload) => {
      const reviews = waitingReviews(payload)
      if (reviews) noteReviews(reviews)
    })
    const offArtifacts = connected.on("artifact.changed", (change) => {
      options.onArtifactChanged?.(change)
    })
    const off = connected.onConnectionStateChange((state) => {
      if (current?.client !== connected) return
      if (state.status === "connected") {
        // Back: every subscription ended `disconnected` with the connection.
        restore()
        resync()
      } else if (state.status === "reconnecting" || state.status === "closed") {
        // A review cannot be answered while this socket is down. An empty
        // snapshot closes the notice (`a connection that is not up clears
        // waiting-review notices`). The set still waiting is put back when
        // this socket is usable again, unless a newer snapshot arrived.
        clearReviews()
        if (state.status === "closed") {
          // Gone for good: the next call connects again. That next client
          // resyncs when one had connected before (C3). The close is not a
          // gap. A list frame already applied stays.
          current.off()
          current = undefined
          scheduleRetry()
        }
      }
    })
    const state = connected.connectionState
    if (state.status === "closed") {
      off()
      offReviews()
      offArtifacts()
      return connectFailure(state.error)
    }
    current = {
      client: connected,
      off: () => {
        off()
        offReviews()
        offArtifacts()
      },
    }
    for (const listener of clientListeners) listener(connected)
    waitUntil = 0
    // A connection after another is a reconnect: what it missed is read again.
    if (connectedBefore) {
      restore()
      resync()
    }
    connectedBefore = true
    return undefined
  }
  /**
   * The current client, or one connecting for every caller at once — and,
   * when there is neither, whether to connect, by who is asking: the one
   * place that is decided (#419).
   *
   * - `person`: a foreground call — the index (Try Again, or the store's
   *   own re-read on a resync), opening a session, a message, an answer, an
   *   archive — connects at once.
   * - `stream`: the subscriptions this source keeps connect unless the
   *   source is waiting out a failed connect.
   * - `app`: an MCP App connects unless the source is waiting.
   * - `held`: the subscription a message begins uses the client held and
   *   never connects in its place.
   *
   * Any of them joins a connect already on its way. An attempt has the call
   * budget too: one that outlasts it is given up — and counts as a failed
   * connect — and a client it brings late is closed unused.
   */
  const client = (who: Caller): Promise<C> => {
    if (disposed) return Promise.reject(new WorkspaceSourceError("unavailable"))
    if (current) return Promise.resolve(current.client)
    if (connecting) return connecting
    const rule = callerRules[who]
    if (rule.connects === "never")
      return Promise.reject(new WorkspaceSourceError("unavailable"))
    if (rule.connects === "unless-waiting" && clock.now() < waitUntil)
      return Promise.reject(new WorkspaceSourceError("unavailable"))
    const attempt = new Promise<C>((resolve, reject) => {
      let over = false
      const giveUp = (
        failure: WorkspaceSourceError = new WorkspaceSourceError("unavailable"),
      ) => {
        over = true
        connectFailed()
        reject(failure)
      }
      const cancel = clock.after(timing.callMs, () => giveUp())
      options.connect().then(
        (connected) => {
          cancel()
          if (over || disposed) {
            connected.close()
            if (!over) giveUp()
            return
          }
          // Closed before this source subscribed: not held, and classified
          // the same way a refused connect is (S19).
          const failure = adopt(connected)
          if (failure) {
            connected.close()
            giveUp(failure)
            return
          }
          over = true
          resolve(connected)
        },
        (error: unknown) => {
          cancel()
          if (over) return
          // Disposed meanwhile: the source answers nothing but `unavailable`,
          // and has nothing left to say about why (S13).
          if (disposed) return giveUp()
          // Not reaching the gateway is an answer the window can show; why is logged.
          console.warn("Could not connect to the gateway", error)
          giveUp(connectFailure(error))
        },
      )
    })
    connecting = attempt
    const done = () => {
      if (connecting === attempt) connecting = undefined
    }
    attempt.then(done, done)
    return attempt
  }

  /**
   * Sends one consequential request — an answer, an archive, a create, a
   * message — on the current client, only while the call that asked for it
   * is still open: one whose caller was told `unavailable` sends nothing
   * afterwards (C6). What guards the request runs in `request`, right
   * before it, never earlier.
   */
  const dispatch = async <T>(
    live: () => boolean,
    request: (connected: C) => Promise<T>,
  ): Promise<T> => {
    const connected = await client("person")
    if (!live()) throw new WorkspaceSourceError("unavailable")
    return request(connected)
  }

  let listing: Promise<unknown> = Promise.resolve()
  const inTurn = <T>(after: Promise<unknown>, work: () => Promise<T>) => {
    const turn = after.then(work, work)
    return { turn, settled: turn.then(noop, noop) }
  }

  /** The model a session is known to run on: the gateway's own word for it, from its last frame. */
  const runsOn = (view: ConversationView | undefined) =>
    runningModel(view, gatewayAgents) ?? heldModel(view)
  const knownModel = (sessionId: string) => runsOn(reads.get(sessionId)?.view)
  /**
   * Whether a message into `sessionId` may first have to wake or make the
   * workspace it runs in. Where its agent last ran decides; before it has run
   * anywhere, a channel other than the default one may place it on a
   * workspace, the same rule the client gives a channel's create.
   */
  const mayWaitOnWorkspace = (sessionId: string): boolean => {
    const environment = reads.get(sessionId)?.view?.lease?.environment
    if (environment !== undefined) return environment !== "here"
    const summary = summaries.get(sessionId)
    return summary !== undefined && gatewayChannelId(summary.channelId) !== undefined
  }
  const modelOf = (sessionId: string) =>
    modelFor(knownModel(sessionId), gatewayAgents && gatewayDefaultModel(gatewayAgents))

  /**
   * Says a session's summary again from everything known of it, at its next
   * count when it says something new, or was taken out. Nothing without a row.
   */
  const publish = (sessionId: string): void => {
    const own = rows.get(sessionId)
    const guest = own ? undefined : guestChats.get(sessionId)
    const row = own ?? guest?.row
    if (!row) return
    const said = {
      ...summaryFrom(row, {
        model: modelOf(sessionId),
        waitingOnPerson: waitsOnPerson(reads.get(sessionId)?.transcript),
        onWindowClock: (gatewayMs) => gatewayMs + gatewayOffsetMs,
        questionDetails: rowQuestionDetails(sessionId, row),
      }),
      ...(guest ? { access: guest.access } : {}),
      ...(guest?.ownerName === undefined ? {} : { ownerName: guest.ownerName }),
      ...(guest?.away === undefined ? {} : { away: guest.away }),
    }
    const held = summaries.get(sessionId)
    if (held && !takenOut(sessionId) && sameSummary(held, said)) return
    const revision = (summaryCounts.get(sessionId) ?? 0) + 1
    summaryCounts.set(sessionId, revision)
    const summary: SessionSummary = { ...said, revision }
    summaries.set(sessionId, summary)
    removedIds.delete(sessionId)
    emit({ kind: "session", session: summary })
    // A channel made since the index was read (from another window, or an
    // agent's thread) is read with the index again, once per channel: the
    // session is placed in it then.
    if (indexAnswered && !guest) askForUnknownChannel(summary.channelId)
  }
  const askForUnknownChannel = (channelId: string): void => {
    if (
      channels.some((channel) => channel.id === channelId) ||
      unknownChannels.has(channelId)
    )
      return
    unknownChannels.add(channelId)
    resync()
  }
  // Channels a session was in before the index listed them, each read for once.
  const unknownChannels = new Set<string>()

  // The conversations followed, least recently opened first (D7).
  const views = new Map<string, Followed<Transcript>>()
  // The one the window holds off screen (`keepFollowing`): never the one let go.
  let kept: string | null = null
  /** The chats shared with the person (`guests`), each with the row it is published from. */
  const guestChats = new Map<string, GuestChat & { readonly row: ConversationSummary }>()
  /**
   * A guest chat refused: how often in a row, and the open again it waits
   * for. Its own clock, doubling to a minute, since only a newer read of
   * what is shared with the person says whether its share still reaches them.
   */
  const guestRefusals = new Map<string, number>()
  const guestRetries = new Map<string, () => void>()
  /**
   * A note whose answer was lost, by chat: sent again with its first
   * identity, so the gateway answers the first rather than keeping a second.
   */
  const notes = new Map<string, { text: string; retry: () => Promise<unknown> }>()
  const notesSending = new Map<string, { text: string; sent: Promise<void> }>()
  const guestRefusalListeners = new Set<
    (conversationId: string, refusal: unknown) => void
  >()
  const tellGuestRefused = (sessionId: string, refusal: unknown) => {
    for (const listener of [...guestRefusalListeners]) {
      try {
        listener(sessionId, refusal)
      } catch (error) {
        console.error("A guest chat refusal listener failed", error)
      }
    }
  }
  /** A step the person takes in a guest chat: a refusal is told as its subscription's is. */
  const guestStep = <T>(sessionId: string, step: () => Promise<T>): Promise<T> => {
    const guest = onlyGuest(sessionId)
    const taken = step()
    if (guest) taken.catch((error: unknown) => tellGuestRefused(sessionId, error))
    return taken
  }
  const onlyGuest = (sessionId: string) =>
    guestChats.has(sessionId) && !rows.has(sessionId) && !creating.has(sessionId)
  const guestOpen = (sessionId: string) =>
    onlyGuest(sessionId) && guestChats.get(sessionId)?.access !== "ended"
  const stopGuestRetry = (sessionId: string) => {
    guestRetries.get(sessionId)?.()
    guestRetries.delete(sessionId)
    guestRefusals.delete(sessionId)
  }
  const list: Followed<void> = followed()
  // Sessions whose archive or delete is on its way: a list frame that arrives
  // meanwhile may have been read before it, and does not list them again (W6).
  const archiving = new Set<string>()
  // Renames on their way, each with the title it asks for and whether the
  // gateway stored it. A list frame that arrives meanwhile may have been read
  // before it was stored, so once it is, that frame says the new title (W6).
  const renaming = new Map<
    string,
    { title: string; stored: boolean; before: ReadonlySet<string | null> }
  >()
  // The subscribes of conversations let go past the limit while on their
  // way: the gateway counts one against the limit until it is answered and
  // closed, so the next open waits for them (D25).
  let evicted: Promise<void> | undefined
  // How many list frames have come: only the newest queued is applied (D18).
  let listFrames = 0
  // The frame that last named each session, and the newest complete frame
  // that left it out. A writer working from an older frame cannot take out
  // a row a newer frame has named, or put back a row a newer frame omitted.
  let listClock = 0
  const namedAt = new Map<string, number>()
  const omittedAt = new Map<string, number>()

  /** Lets a conversation's subscription go: no frame or end of it applies after. */
  const unfollow = (sessionId: string, why: unknown) => {
    const follow = views.get(sessionId)
    if (!follow) return
    views.delete(sessionId)
    letGo(follow)
    settle(follow, { error: why })
  }

  /** Takes a session out, at its summary's next count; one already out stays as it is. */
  const remove = (sessionId: string): void => {
    if (takenOut(sessionId)) return
    const revision = (summaryCounts.get(sessionId) ?? 0) + 1
    summaryCounts.set(sessionId, revision)
    // Taken out whether or not a list had named it yet: an archive of a
    // session just begun here is remembered too.
    removedIds.add(sessionId)
    rows.delete(sessionId)
    unfollow(sessionId, new WorkspaceSourceError("unknown-session"))
    // Its last frame goes with it: listed again, nothing it said then speaks for it.
    reads.delete(sessionId)
    forget(sessionId)
    unpageable.delete(sessionId)
    dropReviews(sessionId)
    letQuestionsGo(sessionId, "all")
    emit({ kind: "session-removed", sessionId, revision })
  }

  const applyList = (result: ConversationListResult, clock: number): void => {
    const listed = new Set<string>()
    for (const row of result.conversations) {
      // A newer complete frame already left this row out.
      if ((omittedAt.get(row.conversationId) ?? 0) > clock) continue
      listed.add(row.conversationId)
      const named = namedAt.get(row.conversationId) ?? 0
      if (clock >= named) namedAt.set(row.conversationId, clock)
      rows.set(row.conversationId, row)
      publish(row.conversationId)
    }
    if (!result.complete) {
      noteAsks()
      return
    }
    for (const sessionId of summaries.keys()) {
      if (listed.has(sessionId) || onlyGuest(sessionId)) continue
      omittedAt.set(sessionId, Math.max(omittedAt.get(sessionId) ?? 0, clock))
      if (takenOut(sessionId)) continue
      if ((namedAt.get(sessionId) ?? 0) > clock) continue
      remove(sessionId)
    }
    noteAsks()
  }

  // The asks last told, by key, so the same set is not told twice.
  let toldAsks = ""
  /**
   * Tells the decisions the list says are asked. The list row is the one
   * place an ask is kept: a person's message removes it, and the next list
   * frame says so.
   */
  const noteAsks = (): void => {
    const asks: WaitingReview[] = []
    for (const [sessionId, row] of rows)
      if (row.ask && !takenOut(sessionId))
        asks.push(waitingAsk(sessionId, row.ask, row.title))
    const key = asks
      .map((ask) => `${ask.conversationId}\u0000${ask.executionId}`)
      .sort()
      .join("\n")
    if (key === toldAsks) return
    toldAsks = key
    options.onAsksWaiting?.(asks)
  }

  /**
   * One list frame, in the list's turn: the client hands over every row, so
   * a frame is the membership. A frame of a subscription no longer current,
   * or one a newer frame overtook in the turn, applies nothing.
   */
  const listFrame = (
    result: ConversationListResult,
    current: () => boolean,
    clock: number,
  ) => {
    const crossed = new Set(archiving)
    const crossedRenames = new Map(renaming)
    const mine = ++listFrames
    const { settled } = inTurn(listing, async () => {
      if (!current() || mine !== listFrames) return
      const apply = (applied: ConversationListResult) =>
        applyList(
          {
            ...applied,
            conversations: applied.conversations
              .filter(
                (row) =>
                  !(crossed.has(row.conversationId) && takenOut(row.conversationId)),
              )
              .map((row) => {
                const renamed = crossedRenames.get(row.conversationId)
                const newest =
                  renaming.get(row.conversationId) === renamed ||
                  (!renaming.has(row.conversationId) &&
                    rows.get(row.conversationId)?.title === renamed?.title)
                if (!renamed?.stored) return row
                // A frame cannot be ordered against the rename's answer. One
                // that says a title from before the rename was read before it
                // was stored; any other title came after it was asked, from
                // the gateway or another client, and is the gateway's.
                if (!renamed.before.has(row.title)) return row
                if (newest) return { ...row, title: renamed.title }
                // A later title is known: the newest stored here, else the row's.
                const later = renaming.get(row.conversationId)
                const title = later?.stored
                  ? later.title
                  : rows.get(row.conversationId)?.title
                return title === undefined ? row : { ...row, title }
              }),
          },
          clock,
        )
      apply(result)
      if (result.complete) {
        list.applied = true
        listWhole = true
        heldWhole = true
        if (gap) resync()
        settle(list, { value: undefined })
      } else if (!indexAnswered) {
        list.applied = true
        settle(list, { value: undefined })
      }
    })
    listing = settled
  }

  /** The source's reason for a subscription's end, as a refusal of the call that waited on it. */
  const endRefusal = (end: SubscriptionEnd): WorkspaceSourceError => {
    if (end.reason !== "refused" || end.code === undefined)
      return new WorkspaceSourceError(
        end.reason === "too_large" || end.reason === "invalid_frame"
          ? "not-supported"
          : "unavailable",
      )
    const code = conversationErrorCode(end.code)
    return new WorkspaceSourceError(
      code === undefined ? "unavailable" : reasonFor(code, false),
    )
  }

  /** Opens the list subscription, unless it is open or opening. */
  const openList = (who: Caller): Promise<void> => {
    if (options.listed === false || list.handle) return Promise.resolve()
    if (list.opening) return list.opening
    const token = {}
    list.token = token
    list.applied = false
    listWhole = false
    const { signal } = (list.giveUp = new AbortController())
    const current = () => list.token === token && !disposed
    const opening = within(
      async (live) => {
        const connected = await client(who)
        if (list.closing) await list.closing
        if (!live() || !current()) throw new WorkspaceSourceError("unavailable")
        const listed = (result: ConversationListResult) => {
          if (!current()) return
          const clock = ++listClock
          gatewayOffsetMs = options.clock.now() - result.serverNowMs
          applyList(result, clock)
          listFrame(result, current, clock)
        }
        const handle = await connected.subscriptions
          .list(
            {
              list: (result) => listed(result),
              firstRows: (result) => {
                if (!heldWhole) listed(result)
              },
              ended: (end) => {
                if (current()) listEnded(end)
              },
            },
            { signal },
          )
          .catch((error: unknown) => {
            // Given up on its way: the answer of an open let go once answered.
            if (signal.aborted) throw new WorkspaceSourceError("unavailable")
            throw error
          })
        if (!live() || !current()) {
          void handle.close()
          throw new WorkspaceSourceError("unavailable")
        }
        list.handle = handle
      },
      { subject: "index" },
    )
    list.opening = opening
    opening.then(
      () => {
        if (list.opening === opening) list.opening = undefined
      },
      (error: unknown) => {
        if (list.opening === opening) list.opening = undefined
        if (list.token !== token) return
        // Let go: anything it brings later is not this list's.
        list.token = {}
        gap = true
        settle(list, { error })
        scheduleRetry()
      },
    )
    return opening
  }

  const openAgents = (): Promise<void> => {
    if (agentsFollow.handle) return Promise.resolve()
    if (agentsFollow.opening) return agentsFollow.opening
    const token = {}
    agentsFollow.token = token
    agentsFollow.applied = false
    const { signal } = (agentsFollow.giveUp = new AbortController())
    const current = () => agentsFollow.token === token && !disposed
    const opening = within(async (live) => {
      const connected = await client("stream")
      if (agentsFollow.closing) await agentsFollow.closing
      if (!live() || !current()) throw new WorkspaceSourceError("unavailable")
      const handle = await connected.subscriptions
        .agents(
          {
            catalog: (listing) => {
              if (!current()) return
              agentsFollow.applied = true
              holdAgents(listing)
            },
            ended: (end) => {
              if (current()) agentsEnded(end)
            },
          },
          { signal },
        )
        .catch((error: unknown) => {
          if (signal.aborted) throw new WorkspaceSourceError("unavailable")
          throw error
        })
      if (!live() || !current()) {
        void handle.close()
        throw new WorkspaceSourceError("unavailable")
      }
      agentsFollow.handle = handle
    })
    agentsFollow.opening = opening
    opening.then(
      () => {
        if (agentsFollow.opening === opening) agentsFollow.opening = undefined
      },
      () => {
        if (agentsFollow.opening === opening) agentsFollow.opening = undefined
        if (agentsFollow.token !== token) return
        agentsFollow.token = {}
        scheduleRetry()
      },
    )
    return opening
  }

  const agentsEnded = (end: SubscriptionEnd) => {
    agentsFollow.handle = undefined
    agentsFollow.opening = undefined
    agentsFollow.applied = false
    agentsFollow.token = {}
    if (end.reason === "disconnected") return
    if (end.reason === "lagging") {
      void openAgents().catch(noop)
      return
    }
    scheduleRetry()
  }

  /** How the list subscription ended decides what follows (D9). */
  const listEnded = (end: SubscriptionEnd) => {
    // Ended, even before its open finished: that open is let go.
    list.handle = undefined
    list.opening = undefined
    list.applied = false
    listWhole = false
    list.token = {}
    if (end.reason === "disconnected") return
    if (end.reason === "lagging") {
      void openList("stream").catch(noop)
      return
    }
    gap = true
    settle(list, { error: endRefusal(end) })
    scheduleRetry()
  }

  let heldCatalog: ModelCatalog | undefined
  const catalogUpdate = (catalog: ModelCatalog): WorkspaceUpdate => ({
    kind: "catalog",
    gatewayId: LOCAL_GATEWAY_ID,
    catalog,
  })

  const runtimesUpdate = (listing: AgentsListResult): WorkspaceUpdate => ({
    kind: "runtimes",
    gatewayId: LOCAL_GATEWAY_ID,
    runtimes: { gatewayEpoch: listing.gatewayEpoch, statuses: listing.runtimes },
  })

  const stampOf = (listing: AgentsListResult): DescribedStamp => ({
    gatewayEpoch: listing.gatewayEpoch,
    snapshotId: listing.snapshotId,
  })

  const holdAgents = (listing: AgentsListResult) => {
    const before = gatewayAgents
    if (!supersedes(before, listing)) return
    gatewayAgents = listing
    agentsWrites += 1
    for (const listener of listingListeners) listener(stampOf(listing))
    if (
      before?.gatewayEpoch !== listing.gatewayEpoch ||
      JSON.stringify(before.runtimes) !== JSON.stringify(listing.runtimes)
    )
      emit(runtimesUpdate(listing))
    const catalog = modelCatalog(listing)
    const same =
      before !== undefined &&
      sameStarts(before, listing) &&
      JSON.stringify(heldCatalog) === JSON.stringify(catalog)
    if (same) return
    heldCatalog = catalog
    emit(catalogUpdate(catalog))
    for (const sessionId of [...rows.keys(), ...guestChats.keys()]) publish(sessionId)
    if (before && indexAnswered && !sameStarts(before, listing)) resync()
  }

  const stopDescriptions = subscribeAgents(() => {
    if (disposed || !gatewayAgents) return
    for (const sessionId of [...rows.keys(), ...guestChats.keys()]) publish(sessionId)
    if (indexAnswered) resync()
  })

  const readAgents = async (live: () => boolean): Promise<AgentsListResult> => {
    const asked = agentsWrites
    try {
      const catalog = await dispatch(live, (connected) => connected.agents.list())
      if (!live()) throw new WorkspaceSourceError("unavailable")
      if (agentsWrites === asked) holdAgents(catalog)
    } catch (error) {
      if (!live() || !gatewayAgents) throw error
      console.warn(
        "The gateway's default agent was not read; the last one is kept",
        error,
      )
    }
    if (!gatewayAgents) throw new WorkspaceSourceError("unavailable")
    return gatewayAgents
  }

  /**
   * Every channel the gateway lists, the default one first; the ones held
   * when it does not answer.
   */
  const listChannels = async (live: () => boolean): Promise<readonly Channel[]> => {
    const read = dispatch(live, (connected) => connected.channels.list())
    read.catch(noop)
    const asked = await readAgents(live)
    const latest = () => {
      const catalog = gatewayAgents ?? asked
      return { catalog, startsOn: gatewayDefaultModel(catalog) }
    }
    try {
      const listed = await read
      const { catalog, startsOn } = latest()
      const made = listed.channels.map((wire) => channelFrom(wire, catalog))
      return made.some((channel) => channel.id === gatewayChannel.id)
        ? made
        : [runningAgents(startingOn(gatewayChannel, startsOn), catalog), ...made]
    } catch (error) {
      if (!live()) throw error
      console.warn("The gateway's channels were not read; the last ones are kept", error)
      // A channel a session named is asked for again, by its next frame.
      unknownChannels.clear()
      const { catalog, startsOn } = latest()
      return channels.map((channel) =>
        runningAgents(
          channel.id === gatewayChannel.id ? startingOn(channel, startsOn) : channel,
          catalog,
        ),
      )
    }
  }

  /** The index once a list frame is applied: opening the list subscription as `who`. */
  const listReady = async (who: Caller): Promise<void> => {
    if (list.applied && (listWhole || !indexAnswered)) return
    const ready = new Promise<void>((resolve, reject) =>
      list.waiters.add({ resolve, reject }),
    )
    // An open that fails rejects both; the open's rejection is the one answered.
    ready.catch(noop)
    await openList(who)
    await ready
  }

  const seenIn = (sessionId: string) => {
    const seen = firstSeen.get(sessionId) ?? new Map<string, number>()
    firstSeen.set(sessionId, seen)
    return (messageId: string) => {
      const at = seen.get(messageId)
      if (at !== undefined) return at
      const now = clock.now()
      seen.set(messageId, now)
      return now
    }
  }

  /** Applies the latest frame of `sessionId` again: what it is drawn with changed. */
  const reapply = (sessionId: string) => {
    const latest = reads.get(sessionId)
    if (!disposed && latest)
      applyRead(sessionId, latest.sent, latest.cursor, latest.receivedAtMs)
  }

  const forget = (sessionId: string) => {
    earlier.delete(sessionId)
    generations.set(sessionId, (generations.get(sessionId) ?? 0) + 1)
  }

  /**
   * One read of turns before `before` (from `after`, when given). A gateway
   * refusal of the requested place answers with no page.
   */
  const readEarlierPage = async (
    sessionId: string,
    before: ConversationPoint | number,
    after?: number,
  ): Promise<ConversationEarlier | undefined> => {
    return within((live) =>
      dispatch(live, (connected) =>
        connected.conversation.readEarlier(sessionId, before, after),
      ).catch((error: unknown) => {
        if (error instanceof NessaRpcError && error.code === "invalid_request")
          return undefined
        throw error
      }),
    )
  }

  /** Runs `work` on `sessionId`'s earlier turns once the read before it is done. */
  const serially = <T>(sessionId: string, work: () => Promise<T>): Promise<T> => {
    const next = (readingEarlier.get(sessionId) ?? Promise.resolve()).then(work)
    readingEarlier.set(sessionId, next)
    void next.then(noop, noop).then(() => {
      if (readingEarlier.get(sessionId) === next) readingEarlier.delete(sessionId)
    })
    return next
  }

  /**
   * `view` with the turns read around it, and what is still to read. A view
   * that lists everything lets them go; the turns a view moved on from are
   * kept as the frame before drew them.
   */
  const withHeld = (
    sessionId: string,
    view: ConversationView,
    cursor: ConversationViewCursor,
  ): ViewWithEarlier => {
    const before = reads.get(sessionId)
    const sameHistory = before?.cursor.incarnation === cursor.incarnation
    if (before && !sameHistory) {
      forget(sessionId)
      unpageable.delete(sessionId)
    }
    if (!view.earlier) unpageable.delete(sessionId)
    // A view whose earlier turns the gateway would not read has left them
    // out, and says so.
    if (unpageable.has(sessionId))
      return { ...view, earlier: false, truncated: true, unread: nothingUnread }
    if (!view.earlier) {
      if (earlier.has(sessionId)) forget(sessionId)
      return { ...view, unread: nothingUnread }
    }
    const held = absorbed(
      earlier.get(sessionId) ?? noTurns,
      sameHistory ? before.sent : undefined,
      view,
    )
    earlier.set(sessionId, held)
    return withEarlier(view, held)
  }

  /**
   * Applies a frame: a view a person would see differently is the
   * conversation's next count, and is said; one that differs at most in its
   * revision is the same transcript (R6, D2).
   */
  const applyRead = (
    sessionId: string,
    view: ConversationView,
    cursor: ConversationViewCursor,
    receivedAtMs: number,
  ): Transcript => {
    const sent = view
    // The turns read before the view's first one are drawn in front of it.
    const shown = withHeld(sessionId, sent, cursor)
    // A view lists each waiting review by its key; what it shows is read
    // from its live owner, and the frame applied again as each arrives,
    // before the review offers any answer (`Approval.loading`).
    const changed = () => reapply(sessionId)
    let loader = reviews.get(sessionId)
    if (!loader) {
      loader = reviewDetails({
        read: (review, signal) =>
          client("person").then((connected) =>
            connected.conversation.permissionReview(sessionId, review, { signal }),
          ),
        changed,
      })
      reviews.set(sessionId, loader)
    }
    loader.follow(sent.permissions)
    const details = loader.details()
    const asked = askedQuestions(sessionId, "view", sent.questions)
    const held = reads.get(sessionId)
    const key = viewKey(shown, details, asked)
    if (held && held.key === key) {
      reads.set(sessionId, { ...held, sent, cursor, receivedAtMs })
      return held.transcript
    }
    const revision = (transcriptCounts.get(sessionId) ?? 0) + 1
    transcriptCounts.set(sessionId, revision)
    const transcript = transcriptFrom(
      shown,
      revision,
      seenIn(sessionId),
      receivedAtMs,
      details,
      asked,
    )
    reads.set(sessionId, { sent, view: shown, receivedAtMs, key, transcript, cursor })
    tellApps(() => options.apps?.observe(sent))
    emit({ kind: "transcript", transcript })
    guestRefusals.delete(sessionId)
    // The summary follows what the frame says: an approval waiting, the model it runs on.
    publish(sessionId)
    return transcript
  }

  /** A view frame of the current subscription: applied unless behind the cursor applied (D8). */
  const viewFrame = (
    sessionId: string,
    follow: Followed<Transcript>,
    frame: ViewFrame,
  ) => {
    // Read as the frame arrives: the moment its `serverNowMs` is paired with.
    const receivedAtMs = clock.now()
    const held = reads.get(sessionId)
    if (held && behind(frame.cursor, held.cursor)) return
    const transcript = applyRead(sessionId, frame.view, frame.cursor, receivedAtMs)
    // Read back, it was made after all (its creation's answer was lost).
    notCreated.delete(sessionId)
    follow.applied = true
    settle(follow, { value: transcript })
  }

  /**
   * The port's rule for a session this source has taken out — archived here
   * or elsewhere, or missing from a complete list: it holds no such session,
   * follows none and begins none under its id (`failure.ts`, R8).
   */
  const held = (sessionId: string) => {
    if (takenOut(sessionId)) throw new WorkspaceSourceError("unknown-session")
  }

  /**
   * A refusal of a conversation's subscription: gone takes the session out
   * (and a deletion its apps' calls with it); refused for good lets the
   * subscription go until asked again (R11, D10); anything else is a gap, and
   * the subscription is opened again on the retry clock.
   */
  const refused = (
    sessionId: string,
    follow: Followed<Transcript>,
    refusal: unknown,
    deleted: boolean,
  ) => {
    if (onlyGuest(sessionId)) {
      tellGuestRefused(sessionId, refusal)
      unfollow(sessionId, refusal)
      const count = (guestRefusals.get(sessionId) ?? 0) + 1
      guestRefusals.set(sessionId, count)
      guestRetries.get(sessionId)?.()
      const wait = Math.min(timing.retryMs * 2 ** (count - 1), 60_000)
      guestRetries.set(
        sessionId,
        clock.after(wait, () => {
          guestRetries.delete(sessionId)
          if (!disposed && guestOpen(sessionId) && !views.has(sessionId))
            followGuest(sessionId)
        }),
      )
      return
    }
    // One this window is creating is not gone for not being there yet: its
    // record is written as its machine starts being made. One whose creation
    // failed is let go, not taken out: its message stays, to send again.
    if (gone(refusal) && notCreated.has(sessionId)) {
      unfollow(sessionId, refusal)
      return
    }
    if (gone(refusal) && !creating.has(sessionId)) {
      remove(sessionId)
      if (deleted) tellApps(() => options.apps?.forget(sessionId))
      settle(follow, { error: refusal })
      return
    }
    if (refusedForGood(refusal)) {
      console.warn("[nessa] conversation subscription let go", { sessionId })
      unfollow(sessionId, refusal)
      return
    }
    gap = true
    settle(follow, { error: refusal })
    scheduleRetry()
  }

  /** How a conversation's subscription ended decides what follows (D3, D4, D5, D10). */
  const viewEnded = (
    sessionId: string,
    follow: Followed<Transcript>,
    end: SubscriptionEnd,
  ) => {
    // Ended, even before its open finished: that open is let go.
    follow.handle = undefined
    follow.opening = undefined
    follow.subscribing = undefined
    follow.applied = false
    follow.token = {}
    if (end.reason === "disconnected") return
    if (end.reason === "lagging") {
      open(sessionId, follow, "stream")
      return
    }
    refused(
      sessionId,
      follow,
      endRefusal(end),
      end.reason === "refused" && end.code === ConversationErrorCode.ConversationDeleted,
    )
  }

  /**
   * Opens `sessionId`'s subscription from the cursor last applied, unless one
   * is open or on its way: the one place it is opened (D14). A cursor ahead
   * of the history the gateway holds opens once more without it.
   */
  const open = (
    sessionId: string,
    follow: Followed<Transcript>,
    who: Caller,
    snapshot = false,
  ) => {
    if (follow.handle || follow.opening) return
    const token = {}
    follow.token = token
    follow.applied = false
    const { signal } = (follow.giveUp = new AbortController())
    const current = () =>
      follow.token === token && views.get(sessionId) === follow && !disposed
    let deleted = false
    const subscribe = async (connected: C, after: ConversationViewCursor | undefined) =>
      connected.subscriptions.view(
        sessionId,
        {
          view: (frame) => {
            if (current()) viewFrame(sessionId, follow, frame)
          },
          ended: (end) => {
            if (current()) viewEnded(sessionId, follow, end)
          },
        },
        after === undefined ? { signal } : { after, signal },
      )
    const opening = within(
      async (live) => {
        const connected = await client(who)
        if (follow.closing) await follow.closing
        if (!live() || !current()) throw new WorkspaceSourceError("unavailable")
        if (evicted) {
          await evicted
          if (!live() || !current()) throw new WorkspaceSourceError("unavailable")
        }
        let handle: Subscription
        try {
          const subscribing = subscribe(
            connected,
            snapshot ? undefined : reads.get(sessionId)?.cursor,
          ).catch((error: unknown) => {
            if (!(error instanceof NessaRpcError) || error.code !== "cursor_ahead")
              throw error
            // The client is ahead of the history the gateway holds: start over.
            reads.delete(sessionId)
            forget(sessionId)
            unpageable.delete(sessionId)
            dropReviews(sessionId, true)
            if (!live() || !current()) throw new WorkspaceSourceError("unavailable")
            return subscribe(connected, undefined)
          })
          follow.subscribing = subscribing.then(noop, noop)
          handle = await subscribing
        } catch (error) {
          // Given up on its way: the answer of an open let go once answered,
          // as for the list.
          if (signal.aborted) throw new WorkspaceSourceError("unavailable")
          deleted = deletedConversation(error)
          throw error
        }
        if (!live() || !current()) {
          void handle.close().catch(noop)
          throw new WorkspaceSourceError("unavailable")
        }
        follow.handle = handle
      },
      { subject: "conversation", sessionId },
    )
    follow.opening = opening
    opening.then(
      () => {
        if (follow.opening === opening) follow.opening = undefined
      },
      (error: unknown) => {
        if (follow.opening === opening) follow.opening = undefined
        if (follow.token !== token || views.get(sessionId) !== follow) return
        // Let go: anything it brings later is not this follow's.
        follow.token = {}
        refused(sessionId, follow, error, deleted)
      },
    )
  }

  /**
   * Follows `sessionId` as `who`: the least recently opened conversation is
   * let go past the published limit (D7), and an open already on its way is
   * joined (D14).
   */
  const follow = (sessionId: string, who: Caller): Followed<Transcript> => {
    let follow = views.get(sessionId)
    if (follow) views.delete(sessionId)
    else {
      follow = followed<Transcript>()
      while (views.size >= subscriptionLimits.conversationTargets) {
        // The least recently opened, passing over the one kept.
        const oldest = [...views.keys()].find((id) => id !== kept)
        if (oldest === undefined) break
        // Answered and closed before this one is subscribed (D25); one
        // already answered is closed at once, ahead of the next subscribe.
        const leaving = views.get(oldest)
        if (leaving?.opening && leaving.subscribing) {
          const waiting = Promise.all([evicted, leaving.subscribing]).then(noop)
          evicted = waiting
          void waiting.then(() => {
            if (evicted === waiting) evicted = undefined
          })
        }
        unfollow(oldest, new WorkspaceSourceError("unavailable"))
        // Not followed, it says only what its row says (`needs-you` is a frame's).
        reads.delete(oldest)
        forget(oldest)
        unpageable.delete(oldest)
        dropReviews(oldest, true)
        publish(oldest)
      }
    }
    views.set(sessionId, follow)
    open(sessionId, follow, who)
    return follow
  }

  const followGuest = (sessionId: string) => {
    follow(sessionId, "person")
  }

  // The conversations this window is creating now (`open` in `send`), and
  // those whose creation it asked for last failed.
  const creating = new Set<string>()
  const notCreated = new Set<string>()

  /** The conversation as its subscription last said it, waiting for the first frame when none is held (D20). */
  const transcriptOf = (sessionId: string, who: Caller): Promise<Transcript> => {
    held(sessionId)
    if (onlyGuest(sessionId) && !guestOpen(sessionId))
      return Promise.reject(new WorkspaceSourceError("unavailable"))
    const followedNow = follow(sessionId, who)
    const last = reads.get(sessionId)
    if (followedNow.applied && last) return Promise.resolve(last.transcript)
    return new Promise<Transcript>((resolve, reject) =>
      followedNow.waiters.add({ resolve, reject }),
    )
  }

  // The retry clock: one timer, only while someone listens and something is
  // not subscribed (D17).
  let cancelRetry: (() => void) | undefined
  const scheduleRetry = () => {
    if (disposed || listeners.size === 0 || cancelRetry) return
    const wait = Math.max(timing.retryMs, waitUntil - clock.now())
    cancelRetry = clock.after(wait, () => {
      cancelRetry = undefined
      if (indexOwed) resync()
      restore()
    })
  }
  const restore = () => {
    if (disposed || listeners.size === 0) return
    void openList("stream").catch(noop)
    if (options.listed !== false) void openAgents().catch(noop)
    for (const [sessionId, follow] of views) open(sessionId, follow, "stream")
  }
  /** Closes every subscription; the conversations followed are opened again from their cursors (`restore`). */
  const stopStreams = () => {
    cancelRetry?.()
    cancelRetry = undefined
    // An open on its way is let go too, so a listener back before it is
    // answered opens anew, after its close (D24).
    letGo(list)
    letGo(agentsFollow)
    for (const follow of views.values()) letGo(follow)
  }

  const waitingReview = async (sessionId: string, approvalId: string) => {
    const key = reviewOf(approvalId)
    if (!key) throw new WorkspaceSourceError("not-waiting")
    // Only a review this window holds, or read whole before it let its
    // conversation go: one first read now is one the person was never shown.
    // One let go of is read again, and its key says it is the same review.
    const held = reviews.get(sessionId)?.get(key)
    if (!held && !readBefore.get(sessionId)?.has(key))
      throw new WorkspaceSourceError("not-waiting")
    await transcriptOf(sessionId, "person")
    const listed = reads
      .get(sessionId)
      ?.sent.permissions.some((entry) => entry.review === key)
    const loader = reviews.get(sessionId)
    const detail = held ? loader?.get(key) : await loader?.settled(key)
    if (!listed || !detail) throw new WorkspaceSourceError("not-waiting")
    // No answer before the person could see the whole of what it allows.
    if (detail.state !== "loaded") throw new WorkspaceSourceError("not-supported")
    const permission = detail.shown
    const [target] = permissionTargets({
      conversationId: sessionId,
      permissions: [permission],
    })
    if (!target) throw new WorkspaceSourceError("not-waiting")
    return { permission, target }
  }

  /**
   * Answers a review with `optionId` when that option decides `effect`.
   * Another option of the same effect is a different answer. One the review
   * does not offer, or that decides the other way, is not supported. The
   * conversation after the answer follows as a frame (D12).
   */
  const answer = (
    sessionId: string,
    approvalId: string,
    optionId: string,
    effect: "allow" | "deny",
    lasting = false,
  ) =>
    within(async (live) => {
      const { permission, target } = await waitingReview(sessionId, approvalId)
      const option = permission.options.find((offered) => offered.id === optionId)
      if (
        !option ||
        option.effect !== effect ||
        (effect === "allow" && lasting !== remembersAllow(option))
      )
        throw new WorkspaceSourceError("not-supported")
      await dispatch(live, (connected) =>
        connected.conversation.answer(target, option.id),
      )
    })

  const source: GatewaySource<C> = {
    index: () =>
      within(async (live) => {
        if (options.listed === false) return { sections: [], channels: [], sessions: [] }
        const channelsRead = listChannels(live)
        channelsRead.catch(noop)
        await listReady("person").catch((error: unknown) => {
          gap = true
          throw error
        })
        gap = false
        channels = await channelsRead.catch((error: unknown) => {
          gap = true
          indexOwed = true
          scheduleRetry()
          throw error
        })
        indexOwed = false
        if (!indexAnswered) {
          indexAnswered = true
          for (const summary of summaries.values())
            if (summary.access === undefined) askForUnknownChannel(summary.channelId)
        }
        const index: WorkspaceIndex = {
          sections: [gatewaySection],
          channels,
          sessions: [...summaries.values()].filter(
            (summary) => summary.access === undefined && !takenOut(summary.id),
          ),
        }
        return index
      }),
    // A transcript sends no `create`. The session is followed from now on —
    // a subscription that fails is opened again on the retry clock — unless
    // it is gone or refused for good (R3, R8, R11).
    transcript: (sessionId) => within(() => transcriptOf(sessionId, "person")),
    subscribe(listener) {
      if (disposed) return noop
      listeners.add(listener)
      if (heldCatalog) listener(catalogUpdate(heldCatalog))
      if (gatewayAgents) listener(runtimesUpdate(gatewayAgents))
      restore()
      return () => {
        listeners.delete(listener)
        if (listeners.size === 0) stopStreams()
      }
    },
    send: (message) => {
      // Capture before connection/create: the caller may reuse its mutable
      // draft or model object while either effect is pending (PS16).
      const model = Object.freeze({ ...message.model })
      const { sessionId, messageId, text } = message
      const start = message.start !== undefined
      const access = message.start?.access
      const channelId = message.start && gatewayChannelId(message.start.channelId)
      // A first message in a channel, or one into a conversation that runs on
      // a workspace, may wait while that workspace is woken or made: the
      // client and this source both wait that out rather than calling a send
      // that is still on its way a failure.
      const waitsOnWorkspace = start ? Boolean(channelId) : mayWaitOnWorkspace(sessionId)
      const budgetMs = waitsOnWorkspace ? timing.workspaceCallMs : timing.callMs
      const drafts = (message.images ?? []).map((image) => Object.freeze({ ...image }))
      // An image goes to the model as one; any other file is placed where
      // the agent works, which may be another machine than this one.
      const images = drafts.filter((draft) => draft.kind === "image")
      const files = drafts.filter((draft) => draft.kind === "file")
      const known = reads.get(sessionId)?.view
      const mode =
        !start &&
        known !== undefined &&
        known.messages.some((turn) => turn.status === "running") &&
        !known.messages.some((turn) => turn.status === "queued") &&
        known.pending.length === 0
          ? "steering"
          : "queued"
      const submission = (
        attachments: ImageAttachment[],
        uploads: UploadedFileAttachment[],
      ) => {
        try {
          return prepareSubmission({
            conversationId: sessionId,
            // The message's id is its turn's: a message the gateway already
            // took is answered from that turn, never taken twice.
            executionId: messageId,
            // Each send is a command of its own. A command the gateway refused
            // keeps that answer, and one whose answer was lost reads as
            // unresolved for good, so sending again under it could never send.
            requestId: crypto.randomUUID(),
            text,
            attachments,
            ...(uploads.length ? { uploads } : {}),
            ...(message.spoken ? { spoken: true } : {}),
            ...(message.artifact ? { artifact: message.artifact } : {}),
            mode,
          })
        } catch (error) {
          if (error instanceof TypeError) throw new WorkspaceSourceError("not-supported")
          throw error
        }
      }
      // Every message is checked before anything is sent. One with images or
      // files is checked naming stand-ins of their encodings and sizes — its
      // text may be blank only beside them — and prepared for real once they
      // are uploaded and it can name what the gateway holds.
      let prepared: PreparedSubmission | undefined
      try {
        const checked = submission(images.map(standIn), files.map(fileStandIn))
        prepared = drafts.length ? undefined : checked
      } catch (error) {
        return Promise.reject(error)
      }
      const profileId = message.profileId
      const profileRequestId = profileId
        ? (message.profileRequestId ?? crypto.randomUUID())
        : undefined
      const open = async (live: () => boolean) => {
        await create(live)
        if (profileId) {
          const result = await dispatch(live, (connected) => {
            if (!connected.team) throw new WorkspaceSourceError("not-supported")
            return connected.team.setProfile(sessionId, profileId, {
              requestId: profileRequestId,
              ifUnbound: message.profileIfUnbound,
            })
          })
          message.onProfileBindingResult?.(result.applied)
        }
      }
      const create = async (live: () => boolean) => {
        if (!start) return
        const agent = agentForProvider(model.provider)
        // A chat on a cloud machine answers its creation only once the
        // machine is made and its agent started, a minute or more on. It is
        // followed while it waits, once a retry's wait has let its record be
        // written, so the window can say each step of that (`setup`).
        creating.add(sessionId)
        const following = waitsOnWorkspace
          ? clock.after(timing.retryMs, () => {
              if (creating.has(sessionId) && !takenOut(sessionId))
                follow(sessionId, "held")
            })
          : undefined
        try {
          await dispatch(live, (connected) => {
            held(sessionId)
            return connected.conversation.create({
              conversationId: sessionId,
              ...(agent ? { agent } : {}),
              model: model.modelId,
              // The access chosen in the home; the gateway asks when told none,
              // or starts as the channel says.
              ...(access ? { approvalMode: access } : {}),
              // The channel it is in for its whole life; none is the default one.
              ...(channelId ? { channelId } : {}),
            })
          })
          notCreated.delete(sessionId)
        } catch (error) {
          notCreated.add(sessionId)
          throw error
        } finally {
          following?.()
          creating.delete(sessionId)
        }
      }
      const submit = async (live: () => boolean, submitted: PreparedSubmission) => {
        await dispatch(live, (connected) => {
          held(submitted.conversationId)
          // The gateway keeps a conversation on the model it was created with:
          // a message asking for another than the one it says it runs is
          // refused rather than sent on the old one, checked here, at the
          // send (W8). Not said yet, it cannot be told.
          const known = knownModel(submitted.conversationId)
          if (
            known &&
            (known.provider !== model.provider || known.modelId !== model.modelId)
          )
            throw new WorkspaceSourceError("not-supported")
          try {
            return connected.conversation.submit(
              submitted,
              waitsOnWorkspace ? { waitsOnWorkspace } : undefined,
            )
          } catch (error) {
            // A client argument refusal is explicit, unlike a lost acknowledgement.
            if (error instanceof TypeError)
              throw new WorkspaceSourceError("not-supported")
            throw error
          }
        })
        // Taken out while it was on its way: sent, but not followed (R8).
        if (!takenOut(submitted.conversationId)) follow(submitted.conversationId, "held")
        publish(submitted.conversationId)
      }
      if (prepared) {
        const submitted = prepared
        // A message that waits on a workspace opens and sends on a budget
        // each, as the client gives each its own deadline: making the
        // workspace cannot use up the send's time. Any other keeps one call.
        if (!waitsOnWorkspace)
          return within(async (live) => {
            await open(live)
            await submit(live, submitted)
          })
        return (async () => {
          await within((live) => open(live), undefined, budgetMs)
          await within((live) => submit(live, submitted), undefined, budgetMs)
        })()
      }
      // With attachments, each step is a call of its own, on its own budget:
      // the conversation opened, which must exist to hold them, then each
      // image and file put into it — an upload stops when its call ends — and
      // only then the message naming what it holds. A refusal of any is the
      // message's.
      const read = options.imageBytes
      if (!read) return Promise.reject(new WorkspaceSourceError("not-supported"))
      return (async () => {
        await within((live) => open(live), undefined, budgetMs)
        const attachments: ImageAttachment[] = []
        for (const image of images)
          attachments.push(
            await within((live, ended) =>
              dispatch(live, (connected) =>
                uploadImage(connected, sessionId, image, read, clock, ended),
              ),
            ),
          )
        const uploads: UploadedFileAttachment[] = []
        for (const file of files)
          uploads.push(
            await within((live, ended) =>
              dispatch(live, (connected) =>
                uploadFile(connected, sessionId, file, read, clock, ended),
              ),
            ),
          )
        const submitted = submission(attachments, uploads)
        await within((live) => submit(live, submitted), undefined, budgetMs)
      })()
    },
    profiles: (sessionId, channelId) =>
      within(async (live) => {
        const channel = channelId === undefined ? undefined : gatewayChannelId(channelId)
        const listed = await dispatch(live, (connected) => {
          if (!connected.team) throw new WorkspaceSourceError("not-supported")
          return connected.team.profilesFor(
            channel ? { channelId: channel } : { conversationId: sessionId },
          )
        })
        return chatProfiles(listed)
      }),
    approve: (sessionId, approvalId, scope, _initiator, optionId) =>
      answer(sessionId, approvalId, optionId, "allow", scope === "always"),
    deny: (sessionId, approvalId, _initiator, optionId) =>
      answer(sessionId, approvalId, optionId, "deny"),
    loadEarlier: (sessionId, wanted) =>
      serially(sessionId, async () => {
        const latest = reads.get(sessionId)
        if (!latest?.sent.earlier || unpageable.has(sessionId)) return false
        const read = nextRead(latest.view, wanted)
        if (!read) return false
        const beforeStatus =
          read.end !== undefined
            ? latest.sent.messages.find((each) => each.turn === read.place)?.status
            : undefined
        const generation = generations.get(sessionId) ?? 0
        const page = await readEarlierPage(sessionId, read.before, read.after)
        if (disposed) return false
        const now = reads.get(sessionId)
        if ((generations.get(sessionId) ?? 0) !== generation || !now) return true
        if (!page) {
          forget(sessionId)
          unpageable.add(sessionId)
          reapply(sessionId)
          return false
        }
        const before = earlier.get(sessionId) ?? noTurns
        const held = withPage(before, page, now.sent, read.end, read.place)
        if (held && !sameEarlier(held, before)) {
          earlier.set(sessionId, held)
          reapply(sessionId)
        } else if (!held) {
          forget(sessionId)
          reapply(sessionId)
          return false
        }
        const after = reads.get(sessionId)
        if (!after || unpageable.has(sessionId)) return false
        if (
          read.end !== undefined &&
          after.sent.messages.find((each) => each.turn === read.place)?.status !==
            beforeStatus
        )
          return true
        return readAdvanced(after.view, read)
      }),
    startFresh: (sessionId) =>
      within((live) =>
        dispatch(live, (connected) => {
          const { startFresh } = connected.conversation
          if (!startFresh) throw new WorkspaceSourceError("unavailable")
          return startFresh(sessionId, { requestId: crypto.randomUUID() })
        }).then(
          (started) => started.applied,
          (error: unknown) => {
            throw refusalOf(error)
          },
        ),
      ),
    retryReview: (sessionId, approvalId) => {
      const key = reviewOf(approvalId)
      if (key) reviews.get(sessionId)?.retry(key)
      if (key) questionReads.get(sessionId)?.loader.retry(key)
    },
    answerQuestion: (sessionId, executionId, questionId, choices, _initiator, key) =>
      within(async (live) => {
        // Only the question shown under `key`, held as `waitingReview` holds
        // a review: one asked again under the same identities has another
        // key, and one first read now was never shown. Its one read serves
        // the chat and the Decisions queue alike; it still waits while the
        // chat's view or the list row names it.
        const shared = () => questionReads.get(sessionId)?.loader
        const held = key === undefined ? undefined : shared()?.get(key)
        if (key === undefined || (!held && !readBefore.get(sessionId)?.has(key)))
          throw new WorkspaceSourceError("not-waiting")
        const rowLists = () =>
          rows.get(sessionId)?.questions?.some((entry) => entry.question === key) ?? false
        if (!(held?.state === "loaded" && rowLists()))
          await transcriptOf(sessionId, "person")
        const listed =
          rowLists() ||
          (reads.get(sessionId)?.sent.questions.some((entry) => entry.question === key) ??
            false)
        const detail = held ? shared()?.get(key) : await shared()?.settled(key)
        const target =
          listed && detail?.state === "loaded"
            ? questionTargets({
                conversationId: sessionId,
                questions: [detail.shown],
              }).find(
                (asked) =>
                  asked.executionId === executionId && asked.questionId === questionId,
              )
            : undefined
        if (!target) throw new WorkspaceSourceError("not-waiting")
        await dispatch(live, (connected) => {
          try {
            return connected.conversation.answerQuestion(
              target,
              choices === null
                ? null
                : choices.map((choice) => ({
                    key: choice.key,
                    values: [...choice.values],
                    ownWords: choice.ownWords ?? null,
                  })),
            )
          } catch (error) {
            // The SDK validates the captured target and offered choices
            // before it sends anything. Its TypeError means this answer is
            // stale locally, not that an unanswered RPC has an unknown
            // outcome.
            if (error instanceof TypeError) throw new WorkspaceSourceError("not-waiting")
            throw error
          }
        })
      }),
    // Two owners, each asked for its own: the view says which turns the
    // person queued, and they are withdrawn first, so none starts once the
    // active one ends; the gateway's peek names the active execution
    // (`stopThread`), since a view's message can still say running after
    // its turn stopped.
    stop: (sessionId, _initiator) =>
      within(async (live) => {
        await transcriptOf(sessionId, "person")
        const view = reads.get(sessionId)?.view
        const queued = view
          ? executionTargets({
              conversationId: view.conversationId,
              messages: view.messages.filter((turn) => turn.status === "queued"),
              pending: view.pending,
            })
          : []
        for (const target of queued)
          await dispatch(live, (connected) => {
            held(sessionId)
            return connected.conversation.stop(target)
          })
        const result = await dispatch(live, (connected) => {
          held(sessionId)
          return connected.stopThread(sessionId)
        })
        if (result.outcome === "no_active_turn" && queued.length === 0)
          throw new WorkspaceSourceError("not-waiting")
      }),
    // Committed by the gateway, which refuses it while a turn runs. The
    // conversation saying so follows as a frame, as an answer's does (D12).
    setAccess: (sessionId, mode, _initiator) =>
      within(async (live) => {
        await dispatch(live, (connected) => {
          held(sessionId)
          return connected.conversation.setApprovalMode(sessionId, mode)
        })
      }),
    setUsageLimitAutoContinue: (enabled, _initiator) =>
      within(async (live) => {
        await dispatch(live, (connected) =>
          connected.conversation.setUsageLimitAutoContinue(enabled),
        )
        // The receipt can precede its streamed frame. Complete only after
        // the existing frame owners have published fresh snapshots, which
        // may already include a newer preference from another client.
        await Promise.all(
          [...views].map(([sessionId, following]) => {
            letGo(following)
            const applied = new Promise<Transcript>((resolve, reject) =>
              following.waiters.add({ resolve, reject }),
            )
            open(sessionId, following, "person", true)
            return applied
          }),
        )
      }),
    setModel: (sessionId, { provider, modelId }, requestId, _initiator) =>
      within(async (live) => {
        await transcriptOf(sessionId, "person")
        const shown = reads.get(sessionId)?.view
        const current = knownModel(sessionId)
        if (!current) {
          if (!shown?.model)
            throw new WorkspaceModelError("not-supported", false, {
              message: "conversation_configuration_changed",
              code: "conversation_configuration_changed",
            })
          throw new WorkspaceModelError("unavailable", true)
        }
        // Another provider is another agent: the gateway carries the
        // conversation on under it (`conversation.switchAgent`), and the
        // transcript draws the line where it did.
        const switching = current.provider !== provider
        const agent = switching ? agentForProvider(provider) : undefined
        if (switching && !agent) throw new WorkspaceModelError("not-supported", false)
        // Read reconciles a lost native receipt. Refollow uses the existing
        // bounded frame owner; the read or ACK does not fabricate a frame.
        const reconcile = async () => {
          const fresh = await dispatch(live, (connected) =>
            connected.conversation.read(sessionId),
          )
          if (fresh.modelChange || fresh.approvalModeChange)
            throw new WorkspaceModelError("unavailable", true)
          const following = views.get(sessionId)
          if (following) letGo(following)
          await transcriptOf(sessionId, "person")
          const applied = reads.get(sessionId)?.view
          if (
            !applied ||
            !runsOn(applied) ||
            applied.modelChange ||
            applied.approvalModeChange
          )
            throw new WorkspaceModelError("unavailable", true)
        }
        let sourceReconciled: boolean
        let receipt: Awaited<ReturnType<GatewayClient["conversation"]["setModel"]>>
        try {
          await reconcile()
          // Already what the conversation runs, read fresh just now (a pick
          // applied once, sent again before the summary said so): nothing
          // is asked again.
          const fresh = reads.get(sessionId)?.view
          const running = knownModel(sessionId)
          if (fresh && running?.provider === provider && running.modelId === modelId)
            receipt = {
              requestId,
              model: modelId,
              approvalMode: fresh.approvalMode,
              effect: "nextTurn",
            }
          else if (agent) {
            const switched = await dispatch(live, (connected) => {
              held(sessionId)
              return connected.conversation.switchAgent(sessionId, agent, modelId, {
                requestId,
              })
            })
            // The gateway answers once the switch was made or found not to
            // be: one not made leaves the conversation on its agent.
            if (!switched.applied)
              throw new WorkspaceModelError("not-supported", false, {
                message: "model_change_not_applied",
                code: "model_change_not_applied",
              })
            // The receipt carries the approval mode the session already
            // had: a switch keeps it. With no view to say what that is,
            // the change is not confirmed.
            const approvalMode = reads.get(sessionId)?.view?.approvalMode
            if (!approvalMode) throw new WorkspaceModelError("unavailable", true)
            receipt = {
              requestId: switched.requestId,
              model: modelId,
              approvalMode,
              effect: "nextTurn",
            }
          } else
            receipt = await dispatch(live, (connected) => {
              held(sessionId)
              return connected.conversation.setModel(sessionId, modelId, { requestId })
            })
        } catch (error) {
          if (error instanceof WorkspaceModelError) throw error
          const refused = refusalOf(error)
          throw new WorkspaceModelError(
            refused instanceof WorkspaceSourceError ? refused.reason : "unavailable",
            !(error instanceof NessaConversationControlError) || error.uncertain,
            refused instanceof WorkspaceSourceError ? refused.diagnostic : undefined,
          )
        } finally {
          sourceReconciled = await reconcile().then(
            () => true,
            () => false,
          )
        }
        return { ...receipt, sourceReconciled }
      }),
    // The gateway keeps no pin.
    setPinned: () => Promise.reject(new WorkspaceSourceError("not-supported")),
    archive: (sessionId) =>
      within(async (live) => {
        // In the list's turn, so no list frame before it can list the session
        // again; and one arriving while it is on its way does not either (W6).
        archiving.add(sessionId)
        const { turn, settled } = inTurn(listing, async () => {
          // Taken out already, by this window or a list: refused, and asked of nobody (W6b).
          held(sessionId)
          // Its own timer, so one that never answers does not hold the lists
          // behind it (C5); and sent only while the archive's call is open (C6).
          await within(() =>
            dispatch(live, (connected) => connected.conversation.archive(sessionId)),
          )
          remove(sessionId)
        })
        listing = settled
        void settled.then(() => archiving.delete(sessionId))
        await turn
      }),
    // The gateway keeps the title (`conversationTitle` is its rule) and
    // answers once it is stored. In the list's turn, as an archive (W6); a
    // list frame that arrives while it is on its way may have been read
    // before it was stored, so it says the new title too. The row is said
    // again with the new one at once, and the frames after it agree.
    rename: (sessionId, typed) =>
      within(async (live) => {
        // Nothing left to call it, or what it is called already, or will be
        // once the rename on its way is stored: nobody is asked.
        const title = conversationTitle(typed)
        const called = renaming.get(sessionId)?.title ?? rows.get(sessionId)?.title
        if (title === null || title === called) return
        const asked = {
          title,
          stored: false,
          before: new Set([rows.get(sessionId)?.title ?? null, called ?? null]),
        }
        renaming.set(sessionId, asked)
        const { turn, settled } = inTurn(listing, async () => {
          held(sessionId)
          await within(() =>
            dispatch(live, (connected) => {
              held(sessionId)
              return connected.conversation.rename(sessionId, title)
            }),
          )
          asked.stored = true
          const row = rows.get(sessionId)
          if (row && !takenOut(sessionId)) {
            rows.set(sessionId, { ...row, title })
            publish(sessionId)
          }
        })
        listing = settled
        void settled.then(() => {
          if (renaming.get(sessionId) === asked) renaming.delete(sessionId)
        })
        await turn
      }),
    // The gateway lists the fork as it lists the conversation it was made
    // from, under its title and last words, not running and not archived
    // (`ConversationSummary::after_forking`), so the row is said at once, in
    // the list's turn (W6); the list frames after it say it again with the
    // gateway's own times. The fork itself is asked outside that turn: it
    // opens an agent, and a rename or archive meanwhile does not wait on it.
    fork: (sessionId) =>
      within(async (live) => {
        const conversationId = crypto.randomUUID()
        await dispatch(live, (connected) => {
          held(sessionId)
          return connected.conversation.fork(sessionId, { conversationId })
        })
        const { turn, settled } = inTurn(listing, async () => {
          const source = rows.get(sessionId)
          if (source && !rows.has(conversationId) && !takenOut(conversationId)) {
            const at = clock.now()
            rows.set(conversationId, {
              ...source,
              conversationId,
              createdAtMs: at,
              updatedAtMs: at,
              running: false,
              archived: false,
            })
            publish(conversationId)
          }
        })
        listing = settled
        await turn
        return conversationId
      }),
    // As an archive, in the list's turn (W6), and the window's apps forget it.
    delete: (sessionId) =>
      within(async (live) => {
        archiving.add(sessionId)
        const gone = () => {
          remove(sessionId)
          tellApps(() => options.apps?.forget(sessionId))
        }
        const { turn, settled } = inTurn(listing, async () => {
          held(sessionId)
          await within(() =>
            dispatch(live, (connected) => connected.conversation.delete(sessionId)).catch(
              (error: unknown) => {
                // Deleted, with only its erasure or its record unfinished:
                // gone all the same, and the failure still says so.
                if (deletedAnyway(error)) gone()
                throw error
              },
            ),
          )
          gone()
        })
        listing = settled
        void settled.then(() => archiving.delete(sessionId))
        await turn
      }),
    // The gateway keeps no unread mark: every summary is read already.
    markRead: () => within(() => Promise.resolve()),
    keepFollowing(sessionId) {
      kept = sessionId
      // Followed again if it was let go; one followed already stays as it is.
      if (sessionId === null || disposed || views.has(sessionId)) return
      if (takenOut(sessionId)) return
      transcriptOf(sessionId, "person").catch((error: unknown) =>
        console.warn("Could not follow the held conversation", sessionId, error),
      )
    },
    // An app calls on its own schedule, not a person's: in the background.
    connected: () => within(() => client("app")),
    agents: () =>
      within((live) =>
        gatewayAgents ? Promise.resolve(gatewayAgents) : readAgents(live),
      ),
    followClient(listener) {
      if (disposed) return noop
      clientListeners.add(listener)
      if (current) listener(current.client)
      return () => clientListeners.delete(listener)
    },
    followListings(listener) {
      if (disposed) return noop
      listingListeners.add(listener)
      if (gatewayAgents) listener(stampOf(gatewayAgents))
      return () => listingListeners.delete(listener)
    },
    guests(chats) {
      if (disposed) return
      const next = new Map(chats.map((chat) => [chat.conversationId, chat]))
      for (const sessionId of [...guestChats.keys()]) {
        if (next.has(sessionId)) continue
        guestChats.delete(sessionId)
        stopGuestRetry(sessionId)
        if (!rows.has(sessionId)) remove(sessionId)
      }
      for (const chat of next.values()) {
        const sessionId = chat.conversationId
        const held = guestChats.get(sessionId)
        if (
          held &&
          held.access === chat.access &&
          held.ownerName === chat.ownerName &&
          held.title === chat.title &&
          held.channelId === chat.channelId &&
          held.away === chat.away &&
          (chat.row === undefined || sameRow(held.row, chat.row))
        )
          continue
        guestChats.set(sessionId, {
          ...chat,
          row: chat.row ?? {
            conversationId: sessionId,
            ...(chat.channelId === undefined ? {} : { channelId: chat.channelId }),
            title: chat.title ?? null,
            preview: null,
            createdAtMs: 0,
            updatedAtMs: 0,
            running: false,
            archived: false,
          },
        })
        if (rows.has(sessionId)) continue
        if (chat.access === "ended") {
          stopGuestRetry(sessionId)
          unfollow(sessionId, new WorkspaceSourceError("unavailable"))
        } else if (held?.access === "ended" && reads.has(sessionId))
          followGuest(sessionId)
        publish(sessionId)
      }
    },
    onGuestRefused(listener) {
      guestRefusalListeners.add(listener)
      return () => guestRefusalListeners.delete(listener)
    },
    comment(sessionId, text) {
      const sending = notesSending.get(sessionId)
      if (sending?.text === text) return sending.sent
      const sent = guestStep(sessionId, () =>
        within(async () => {
          const connected = await client("person")
          const { conversation } = connected
          if (!conversation.message) throw new WorkspaceSourceError("unavailable")
          const unsettled = notes.get(sessionId)
          try {
            await (unsettled?.text === text
              ? unsettled.retry()
              : conversation.message(sessionId, text, "record_only", {
                  requestId: crypto.randomUUID(),
                }))
            notes.delete(sessionId)
          } catch (error) {
            if (error instanceof NessaConversationMutationError && error.uncertain)
              notes.set(sessionId, { text, retry: () => error.retry() })
            else notes.delete(sessionId)
            throw error
          }
        }),
      ).finally(() => {
        if (notesSending.get(sessionId)?.sent === sent) notesSending.delete(sessionId)
      })
      notesSending.set(sessionId, { text, sent })
      return sent
    },
    appCall(conversationId, call) {
      // Followed, so the review the call may open is shown (#436); not one taken out (P9).
      if (!takenOut(conversationId)) follow(conversationId, "app")
      return Promise.resolve().then(call)
    },
    dispose() {
      disposed = true
      stopDescriptions()
      for (const cancel of guestRetries.values()) cancel()
      guestRetries.clear()
      for (const ended of [...callEnds]) ended.abort()
      callEnds.clear()
      stopStreams()
      for (const sessionId of [...reviews.keys()]) dropReviews(sessionId)
      for (const sessionId of [...questionReads.keys()]) letQuestionsGo(sessionId, "all")
      settle(list, { error: new WorkspaceSourceError("unavailable") })
      for (const sessionId of [...views.keys()])
        unfollow(sessionId, new WorkspaceSourceError("unavailable"))
      listeners.clear()
      clientListeners.clear()
      listingListeners.clear()
      current?.off()
      current?.client.close()
      current = undefined
    },
  }
  return {
    ...source,
    send: (message) => guestStep(message.sessionId, () => source.send(message)),
  }
}

function noop() {}

function chatProfiles(listed: Awaited<ReturnType<TeamApi["profilesFor"]>>): ChatProfiles {
  return {
    profiles: listed.profiles.map(({ profileId, name, agent, model, approvalMode }) => ({
      id: profileId,
      name,
      agent,
      model,
      access: approvalMode,
    })),
    ...(listed.conversationProfileId ? { bound: listed.conversationProfileId } : {}),
  }
}

/** Whether `cursor` is behind `applied` in the same stored history (D8). Another history replaces. */
function behind(
  cursor: ConversationViewCursor,
  applied: ConversationViewCursor,
): boolean {
  if (cursor.incarnation !== applied.incarnation) return false
  try {
    return BigInt(cursor.position) < BigInt(applied.position)
  } catch {
    return false
  }
}

/**
 * What a message names for an image not yet uploaded, to check the message
 * before anything is sent: its encoding and size, under a digest no bytes have.
 */
function standIn(image: DraftImage): ImageAttachment {
  return {
    digest: `sha256:${"0".repeat(64)}`,
    mimeType: image.mimeType as ImageAttachment["mimeType"],
    size: image.size,
  }
}

/** What a message names for a file not yet uploaded, as `standIn` does for an image. */
function fileStandIn(file: DraftImage): UploadedFileAttachment {
  return {
    digest: `sha256:${"0".repeat(64)}`,
    mimeType: file.mimeType,
    size: file.size,
    name: file.name,
  }
}

/** Puts one of a message's images into its conversation (`upload`, `stageImage`). */
function uploadImage(
  connected: Pick<GatewayClient, "attachments">,
  conversationId: string,
  image: DraftImage,
  read: ImageBytes,
  clock: GatewayClock,
  ended: AbortSignal,
): Promise<ImageAttachment> {
  return upload(image, read, clock, ended, (described, bytes, staging) =>
    stageImage(() => connected.attachments, conversationId, described, bytes, staging),
  )
}

/** Puts one of a message's other files into its conversation (`upload`, `stageFile`). */
function uploadFile(
  connected: Pick<GatewayClient, "attachments">,
  conversationId: string,
  file: DraftImage,
  read: ImageBytes,
  clock: GatewayClock,
  ended: AbortSignal,
): Promise<UploadedFileAttachment> {
  return upload(file, read, clock, ended, (described, bytes, staging) =>
    stageFile(
      () => connected.attachments,
      conversationId,
      { ...described, name: file.name },
      bytes,
      staging,
    ),
  )
}

/**
 * Puts one of a message's attachments into its conversation, reading the
 * bytes back from the object URL the window holds them under, and answers
 * what the message names it by. Staging is the conversation vertical's
 * (`stage`); a refusal comes back as the send's, in its words.
 */
async function upload<T>(
  draft: DraftImage,
  read: ImageBytes,
  clock: GatewayClock,
  /** Aborted when the call this upload is part of ends. */
  ended: AbortSignal,
  stage: (
    described: { digest: string; mimeType: string; size: number },
    bytes: Blob,
    staging: { signal: AbortSignal; wait: (ms: number) => Promise<void> },
  ) => Promise<T>,
): Promise<T> {
  let bytes: Blob
  try {
    bytes = await read.bytes(draft.url)
  } catch {
    throw new WorkspaceSourceError("not-supported", undefined, {
      message: `${draft.name} could not be read.`,
      code: "unreadable",
    })
  }
  try {
    return await stage(
      { digest: await read.digest(bytes), mimeType: draft.mimeType, size: bytes.size },
      bytes,
      {
        signal: ended,
        wait: (ms) => new Promise((resolve) => clock.after(ms, resolve)),
      },
    )
  } catch (error) {
    if (!(error instanceof AttachmentStagingError)) throw error
    // A conversation deleted, or not held, is the session gone, as the
    // same answer to the message itself is (`reasonFor`).
    const gone =
      error.reason === "conversation-deleted" ||
      (error.cause instanceof NessaAttachmentError &&
        error.cause.refusal === "conversation_not_found")
    throw new WorkspaceSourceError(
      gone
        ? "unknown-session"
        : // Only a refusal about the image, or about an agent that takes
          // none, stays the same when tried again; anything else may not.
          worthRetrying(error.reason)
          ? "unavailable"
          : "not-supported",
      undefined,
      { message: uploadFailureSummary(error.reason), code: error.reason },
    )
  }
}

/** Whether a failure says the session is gone: no such conversation, or one taken out. */
function gone(error: unknown): boolean {
  return error instanceof WorkspaceSourceError && error.reason === "unknown-session"
}

/** Whether the gateway answered that a conversation was deleted, which it never reuses the id of. */
function deletedConversation(error: unknown): boolean {
  const code =
    error instanceof NessaConversationMutationError ||
    error instanceof NessaConversationControlError
      ? error.code
      : error instanceof NessaRpcError
        ? conversationErrorCode(error.code)
        : undefined
  return code === ConversationErrorCode.ConversationDeleted
}

/**
 * Why no client connected, by the error's type.
 *
 * A host refusal is `HostRefusalError` (the command's typed payload). A
 * socket that never opened is `RetryableConnectError`, or a close `1006`
 * on this error itself — a health probe that wraps one stays whatever the
 * probe is, so a later RPC timeout is not rewritten as "not answering".
 * `signed-out` is the gateway refusing the credential (`isSignedOut`).
 * Anything else, including a host sentence this code does not parse, is
 * `unavailable`.
 */
function connectFailure(error: unknown): WorkspaceSourceError {
  if (error instanceof HostRefusalError) {
    if (error.reason === "not-provisioned") return new WorkspaceSourceError("not-started")
    if (error.reason === "not-ready") return new WorkspaceSourceError("not-ready")
    if (error.reason === "still-starting")
      return new WorkspaceSourceError("still-starting")
    if (error.reason === "wrong-stage" && error.bundle && error.requested) {
      return new WorkspaceSourceError("wrong-stage", {
        bundle: error.bundle,
        requested: error.requested,
      })
    }
  }
  if (
    error instanceof RetryableConnectError ||
    (error instanceof NessaConnectionClosedError && error.code === 1006)
  )
    return new WorkspaceSourceError("not-listening")
  if (isSignedOut(error)) return new WorkspaceSourceError("signed-out")
  return new WorkspaceSourceError("unavailable")
}

/** Whether a failure is a refusal that asking again changes nothing of (`reasonFor`). */
function refusedForGood(error: unknown): boolean {
  return error instanceof WorkspaceSourceError && error.reason === "not-supported"
}

/**
 * Which subscription the desktop opened. `index` is the list subscription,
 * `conversation.subscribeList`. `conversation` is one
 * conversation's `conversation.subscribe`.
 */
type ReadTrace = { subject: "index" | "conversation"; sessionId?: string }

/**
 * The desktop opened a subscription. A debug line: the dev console forwards
 * warnings, not this. No trace means this call opens none.
 */
function noteReadAsked(trace: ReadTrace | undefined): void {
  if (!trace) return
  try {
    console.debug(
      "[nessa] conversation read asked",
      readTrace(trace.subject, trace.sessionId),
    )
  } catch {
    // A diagnostic must not change the read.
  }
}

/**
 * The read was refused. A warning, so the dev console's existing forward
 * keeps it: the subject, the session, the workspace reason, and a gateway or
 * socket hint already on the error. Never the error's message.
 */
function noteReadRefused(
  subject: "index" | "conversation",
  sessionId: string | undefined,
  refused: unknown,
  cause: unknown,
): void {
  try {
    console.warn("[nessa] conversation read refused", {
      ...readTrace(subject, sessionId),
      reason: refused instanceof WorkspaceSourceError ? refused.reason : "unavailable",
      ...readHint(cause),
    })
  } catch {
    // A diagnostic must not change the refusal.
  }
}

function readTrace(subject: "index" | "conversation", sessionId?: string) {
  return {
    subject,
    method: subject === "index" ? "conversation.subscribeList" : "conversation.subscribe",
    ...(sessionId === undefined ? {} : { sessionId }),
  }
}

/**
 * A delete refused with one of the two codes that say it happened anyway
 * (`conversation.delete`): its stored data, or the record of it, did not
 * finish.
 */
function deletedAnyway(error: unknown): boolean {
  const { code } = readHint(error)
  return (
    code === ConversationErrorCode.ConversationErasureIncomplete ||
    code === ConversationErrorCode.AuditUnavailable
  )
}

/** The gateway or socket fact already on the error, and nothing it says in prose. */
function readHint(error: unknown): {
  code?: string
  closeReason?: string
  socket?: string
} {
  if (error instanceof NessaRpcError) return { code: error.code }
  if (
    error instanceof NessaConversationMutationError ||
    error instanceof NessaConversationControlError
  )
    return error.code === undefined ? {} : { code: error.code }
  if (error instanceof NessaConnectionClosedError)
    return {
      code: String(error.code),
      closeReason: error.closeReason,
      socket: "closed",
    }
  if (error instanceof NessaSessionUnavailableError) return { socket: "unavailable" }
  if (isRetryableConnectionError(error)) return { socket: "retryable" }
  return {}
}

/**
 * The source's reason for a failed call, by the error's type. Whether a
 * refused command may have taken effect is the client's to say (`uncertain`,
 * from `rejectedBeforeDispatch`): one that may have is `unavailable`, sent
 * again under its id. Otherwise the gateway's code says why (`reasonFor`);
 * no answer at all is `unavailable`; and anything else — a fault, such as an
 * answer the client could not read — is passed on as it is.
 */
export function refusalOf(error: unknown): unknown {
  if (error instanceof WorkspaceSourceError) return error
  if (
    error instanceof NessaConversationMutationError ||
    error instanceof NessaConversationControlError
  )
    return new WorkspaceSourceError(
      error.code === undefined ? "unavailable" : reasonFor(error.code, error.uncertain),
      undefined,
      { message: error.message, code: error.code },
    )
  if (error instanceof NessaRpcError) {
    const code = conversationErrorCode(error.code)
    return new WorkspaceSourceError(
      code === undefined ? "unavailable" : reasonFor(code, false),
      undefined,
      { message: error.message, code: error.code },
    )
  }
  if (
    error instanceof NessaConnectionClosedError ||
    error instanceof NessaSessionUnavailableError ||
    isRetryableConnectionError(error)
  )
    return new WorkspaceSourceError("unavailable")
  return error
}

/**
 * A conversation code as the workspace's reason, answered for every code: a
 * `switch` with a declared return does not compile until the next code the
 * gateway adds is answered (gate 11). A code that says where the target
 * stands — no such conversation, no such review waiting — holds whatever this
 * command did. A refusal for good is `not-supported` only when the client says
 * the command certainly did nothing (`uncertain` false); one that may have
 * taken effect is `unavailable`, which `failure.ts` keeps for that.
 */
function reasonFor(
  code: ConversationErrorCode,
  uncertain: boolean,
): WorkspaceFailureReason {
  switch (code) {
    // The gateway holds no such conversation for this caller, or it was deleted.
    case ConversationErrorCode.ConversationNotFound:
    case ConversationErrorCode.ConversationDeleted:
      return "unknown-session"
    // The review was answered, withdrawn, or never asked.
    case ConversationErrorCode.StalePermission:
      return "not-waiting"
    // Refused for good, whatever the timing: the gateway cannot do this here
    // (an SSH host it does not name, or one running another build, included),
    // this window asked it wrongly, or it cannot read this conversation's
    // saved state or its configuration changed under it — asking again
    // changes nothing.
    case ConversationErrorCode.AgentNotConfigured:
      return uncertain ? "unavailable" : "agent-not-configured"
    case ConversationErrorCode.AgentUnavailable:
      return "agent-unavailable"
    case ConversationErrorCode.AgentUnsupported:
    case ConversationErrorCode.ContextNotRestored:
    case ConversationErrorCode.ConversationsNotConfigured:
    case ConversationErrorCode.ChannelNotFound:
    case ConversationErrorCode.EnvironmentNotConfigured:
    case ConversationErrorCode.ModelUnavailable:
    case ConversationErrorCode.ImageInputUnsupported:
    case ConversationErrorCode.ApprovalModeUnavailable:
    case ConversationErrorCode.AgentSignInRequired: // no retry differs until someone signs it in where it runs
    case ConversationErrorCode.UnknownMethod:
    case ConversationErrorCode.InvalidRequest:
    case ConversationErrorCode.SubmissionConflict:
    case ConversationErrorCode.ConversationStateUnreadable:
    case ConversationErrorCode.ConversationConfigurationChanged:
    case ConversationErrorCode.ShareTargetNotPaired:
    case ConversationErrorCode.ShareGrantChanged:
    case ConversationErrorCode.ShareCommentOnly:
    case ConversationErrorCode.CapabilitiesRefused:
    case ConversationErrorCode.IdempotencyConflict:
    case ConversationErrorCode.DrivePolicyUnenforceable:
    case ConversationErrorCode.Revoked:
    case ConversationErrorCode.ProfileRequired:
    case ConversationErrorCode.ProfileNotUsable:
    case ConversationErrorCode.ModelAccountMissing:
    case ConversationErrorCode.OwnerRequired:
    case ConversationErrorCode.SandboxResetDenied:
    case ConversationErrorCode.MethodUnavailable:
      return uncertain ? "unavailable" : "not-supported"
    case ConversationErrorCode.DeferredSourceUnavailable:
      return "source-gone"
    case ConversationErrorCode.DeferredSourceChanged:
      return "source-changed"
    // Not done now, or not known to be: busy, starting, stopped, storage or
    // audit that did not answer, an outcome the gateway could not settle.
    case ConversationErrorCode.ApprovalModeNotApplied:
    case ConversationErrorCode.ApprovalModeUncertain:
    case ConversationErrorCode.ModelChangeNotApplied:
    case ConversationErrorCode.ModelChangeUncertain:
    case ConversationErrorCode.ApprovalRequestConflict:
    case ConversationErrorCode.TurnRunning:
    case ConversationErrorCode.ConversationCapacity:
    case ConversationErrorCode.AppLimitReached:
    case ConversationErrorCode.ConversationClosed:
    case ConversationErrorCode.ConversationStorageUnavailable:
    case ConversationErrorCode.TemporarilyUnavailable:
    case ConversationErrorCode.AuditUnavailable:
    case ConversationErrorCode.SubmissionUnresolved:
    case ConversationErrorCode.SteeringUnconfirmed:
    case ConversationErrorCode.AgentStartupDeadline:
    case ConversationErrorCode.AgentExited:
    case ConversationErrorCode.SandboxUnavailable:
    case ConversationErrorCode.EnvironmentUnavailable:
    case ConversationErrorCode.AgentOperationFailed:
    case ConversationErrorCode.AttachmentNotFound:
    case ConversationErrorCode.AttachmentUnavailable:
    case ConversationErrorCode.AttachmentCapacity:
    case ConversationErrorCode.AttachmentStorageUnavailable:
    case ConversationErrorCode.AttachmentCleanupUnavailable:
    case ConversationErrorCode.UploadTicketInvalid:
    case ConversationErrorCode.UploadFailed:
    case ConversationErrorCode.UnsupportedImage:
    case ConversationErrorCode.ImageTooLarge:
    case ConversationErrorCode.ConversationErasureIncomplete:
    case ConversationErrorCode.MessageQuotaExceeded:
    case ConversationErrorCode.ArtifactNotFound:
    case ConversationErrorCode.StaleVersion:
    case ConversationErrorCode.ReplaceRequired:
    case ConversationErrorCode.EditNotFound:
    case ConversationErrorCode.EditAmbiguous:
    case ConversationErrorCode.NotADocument:
    case ConversationErrorCode.VersionCap:
    case ConversationErrorCode.Quota:
    case ConversationErrorCode.OutputsFull:
    case ConversationErrorCode.CommentTargetGone:
    case ConversationErrorCode.RateLimited:
      return "unavailable"
    // A native steer was saved, then refused because its grant moved before
    // injection. The attempt is settled, so it is not a clean refusal.
    case ConversationErrorCode.RevokedAfterSave:
      return "unavailable"
    // A native steer was saved, then could not be checked because the grant
    // record could not be read. The attempt is settled, so it is not a clean
    // refusal.
    case ConversationErrorCode.UnavailableAfterSave:
      return "unavailable"
    // An MCP App's own calls: this source makes none, so none of these can
    // answer it; one that did would be no answer it knows.
    case ConversationErrorCode.McpAppUnknown:
    case ConversationErrorCode.McpServerMismatch:
    case ConversationErrorCode.McpToolNotForApp:
    case ConversationErrorCode.McpSessionUnavailable:
    case ConversationErrorCode.McpApprovalDenied:
    case ConversationErrorCode.McpApprovalExpired:
    case ConversationErrorCode.McpCancelled:
    case ConversationErrorCode.McpRequestTooLarge:
    case ConversationErrorCode.McpResultTooLarge:
    case ConversationErrorCode.McpTimedOut:
    case ConversationErrorCode.McpRemoteError:
    case ConversationErrorCode.McpUnauthorized:
    case ConversationErrorCode.McpUnreachable:
    case ConversationErrorCode.McpInsufficientScope:
      return "unavailable"
  }
}

function sameRow(held: ConversationSummary, next: ConversationSummary): boolean {
  return JSON.stringify(held) === JSON.stringify(next)
}
