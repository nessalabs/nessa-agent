import {
  executionTargets,
  prepareSubmission,
  permissionTargets,
  questionDetails,
  questionTargets,
  reviewDetails,
  SessionErrorCode,
  conversationErrorCode,
  isRetryableConnectionError,
  NessaConnectionClosedError,
  RetryableConnectError,
  NessaRpcError,
  refusalCode,
  NessaSessionUnavailableError,
  CallFailed,
  Refusal,
  conversationCommandFailed,
  conversationRefusalText,
  channelRules,
  type Project as WireChannel,
  type ClientChat,
  type ClientFollows,
  type ClientGroups,
  type AgentProfilesListResult,
  type ConnectionState,
  heldConversationList,
  conversationTitle,
  conversationWorkspaceTimeoutMs,
  ordinaryWaitMs,
  type AgentsListResult,
  type SessionQuestionEntry,
  type HeldSession as SessionRow,
  type SessionEarlier,
  type SessionPoint,
  type SessionView,
  type SessionViewCursor,
  type ImageAttachment,
  type UploadedFileAttachment,
  type PermissionReviewWaiting,
  type PreparedSubmission,
  type QuestionDetail,
  type QuestionDetails,
  type ReviewDetail,
  type ReviewDetails,
  type SessionViewFollowed,
} from "@nessa/client/internal"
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
import { aboutOf } from "../../model/chat-base"
import { usableSelection } from "../../model/model-choice"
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
  type UploadingClient,
  uploadFailureSummary,
  worthRetrying,
  joinsRunningAnswer,
  isSaid,
} from "../../../../conversation"
import type { Channel, SessionSummary, WorkspaceIndex } from "../../model/workspace-index"
import { isScreeningAsk } from "../../model/waiting-decisions"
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
import {
  noticeKey,
  rangTimer,
  waitingAsk,
  waitingReviews,
  type WaitingReview,
} from "./review-notices"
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

export interface GatewayClient {
  readonly chat: Pick<
    ClientChat,
    | "send"
    | "readReview"
    | "readQuestion"
    | "answerReview"
    | "answerQuestion"
    | "setModel"
    | "setAgent"
    | "addNote"
  >
  readonly files: UploadingClient["files"]
  readonly agents: Pick<ClientGroups["agents"], "list"> & ClientFollows["agents"]
  readonly projects: Pick<ClientGroups["projects"], "list">
  readonly organization: Pick<ClientGroups["organization"], "listAgentProfiles">
  readonly connection: Pick<ClientGroups["connection"], "setGatewayAutoContinue">
  readonly sessions: UploadingClient["sessions"] &
    Pick<ClientFollows["sessions"], "followView" | "followList"> &
    Pick<
      ClientGroups["sessions"],
      | "create"
      | "getActiveTurn"
      | "stopTurn"
      | "setApprovalMode"
      | "setProfile"
      | "startFresh"
      | "fork"
      | "getEarlier"
      | "getIdentity"
      | "archive"
      | "rename"
      | "setCompanion"
      | "pressTimer"
      | "removeCompanion"
      | "delete"
    >
  readonly connectionState: ConnectionState
  onConnectionStateChange(handler: (state: ConnectionState) => void): () => void
  on(
    event: "reviews.waitingChanged",
    handler: (payload: PermissionReviewWaiting) => void,
  ): () => void
  close(): void
}

export interface GatewayClock {
  now(): number
  after(ms: number, run: () => void): () => void
}

type Caller = "person" | "stream" | "app" | "held"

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
  readonly callMs: number
  readonly workspaceCallMs: number
  readonly retryMs: number
}

const pastTheClientMs = 5_000

export const defaultGatewayTiming: GatewayTiming = {
  callMs: ordinaryWaitMs + pastTheClientMs,
  workspaceCallMs: conversationWorkspaceTimeoutMs + pastTheClientMs,
  retryMs: 5_000,
}

export interface GatewaySource<
  C extends GatewayClient = GatewayClient,
> extends WorkspaceSource {
  connected(): Promise<C>
  agents(): Promise<AgentsListResult>
  followClient(listener: (client: C) => void): () => void
  followListings(listener: (stamp: DescribedStamp) => void): () => void
  appCall<T>(conversationId: string, call: () => Promise<T>): Promise<T>
  guests(chats: readonly GuestChat[]): void
  comment(sessionId: string, text: string): Promise<void>
  onGuestRefused(listener: (conversationId: string, refusal: unknown) => void): () => void
  dispose(): void
}

export interface GuestChat {
  readonly conversationId: string
  readonly title?: string
  readonly access: Viewer | "ended"
  readonly ownerName?: string
  readonly channelId?: string
  readonly row?: SessionRow
  readonly away?: string
}

export interface GatewayViewObserver {
  observe(view: SessionView): void
  forget(conversationId: string): void
}

interface Read {
  readonly sent: SessionView
  readonly view: ViewWithEarlier
  readonly receivedAtMs: number
  readonly key: string
  readonly transcript: Transcript
  readonly cursor: SessionViewCursor
  readonly whole: boolean
}

function viewKey(
  view: SessionView,
  details: readonly ReviewDetail[],
  questions: readonly QuestionDetail[],
): string {
  return JSON.stringify({
    ...view,
    revision: undefined,
    serverNowMs: undefined,
    reviews: details.map((detail) => [detail.entry.reviewId, detail.state]),
    asked: questions.map((detail) => [detail.entry.questionSetId, detail.state]),
  })
}

function waitsOnPerson(transcript: Transcript | undefined): boolean {
  return (
    (transcript?.approvals.length ?? 0) > 0 || (transcript?.questions?.length ?? 0) > 0
  )
}

interface Waiter<T> {
  readonly snapshot?: "selection" | "preference"
  resolve(value: T): void
  reject(error: unknown): void
}

const MOST_CHATS_FOLLOWED = 8

interface FollowedView {
  stop: AbortController | undefined
  applied: boolean
  readonly waiters: Set<Waiter<Transcript>>
}

interface ListedRows {
  readonly conversations: readonly SessionRow[]
  readonly complete: boolean
}

const letGo = (follow: FollowedView) => {
  follow.stop?.abort()
  follow.stop = undefined
  follow.applied = false
}

const settle = <T>(
  follow: { readonly waiters: Set<Waiter<T>> },
  outcome: { value: T } | { error: unknown },
) => {
  const waiters = [...follow.waiters]
  follow.waiters.clear()
  for (const waiter of waiters)
    if ("value" in outcome) waiter.resolve(outcome.value)
    else waiter.reject(outcome.error)
}

export interface ImageBytes {
  readonly bytes: (url: string) => Promise<Blob>
  readonly digest: (bytes: Blob) => Promise<string>
}

export function gatewaySource<C extends GatewayClient = GatewayClient>(options: {
  readonly connect: () => Promise<C>
  readonly clock: GatewayClock
  readonly timing?: GatewayTiming
  readonly apps?: GatewayViewObserver
  readonly onReviewWaiting?: (reviews: readonly WaitingReview[]) => void
  readonly onTimersRang?: (rings: readonly WaitingReview[]) => void
  readonly onAsksWaiting?: (asks: readonly WaitingReview[]) => void
  readonly imageBytes?: ImageBytes
  readonly listed?: false
}): GatewaySource<C> {
  const { clock } = options
  const timing = options.timing ?? defaultGatewayTiming
  const listeners = new Set<(update: WorkspaceUpdate) => void>()
  const clientListeners = new Set<(client: C) => void>()
  const listingListeners = new Set<(stamp: DescribedStamp) => void>()
  let disposed = false

  const summaryCounts = new Map<string, number>()
  const summaries = new Map<string, SessionSummary>()
  const removedIds = new Set<string>()
  const takenOut = (sessionId: string) => removedIds.has(sessionId)
  const rows = new Map<string, SessionRow>()
  let gatewayOffsetMs = 0
  let channels: readonly Channel[] = [gatewayChannel]
  let gatewayAgents: AgentsListResult | undefined
  let agentsWrites = 0
  let agentsFollow: AbortController | undefined
  let indexOwed = false
  const transcriptCounts = new Map<string, number>()
  const reads = new Map<string, Read>()
  const firstSeen = new Map<string, Map<string, number>>()
  const reviews = new Map<string, ReviewDetails>()
  const earlier = new Map<string, EarlierTurns>()
  const readingEarlier = new Map<string, Promise<unknown>>()
  const generations = new Map<string, number>()
  const unpageable = new Set<string>()
  type QuestionReads = {
    readonly loader: QuestionDetails
    lists: Record<"view" | "row", readonly SessionQuestionEntry[]>
  }
  const questionReads = new Map<string, QuestionReads>()
  const followQuestions = (one: QuestionReads) => {
    const seen = new Set<string>()
    one.loader.follow(
      [...one.lists.view, ...one.lists.row].filter((entry) => {
        if (seen.has(entry.questionSetId)) return false
        seen.add(entry.questionSetId)
        return true
      }),
    )
  }
  const askedQuestions = (
    sessionId: string,
    place: "view" | "row",
    entries: readonly SessionQuestionEntry[],
  ): readonly QuestionDetail[] => {
    let one = questionReads.get(sessionId)
    if (!one) {
      if (entries.length === 0) return []
      one = {
        loader: questionDetails({
          read: (question, signal) =>
            client("person").then((connected) =>
              connected.chat.readQuestion(
                { sessionId: sessionId, questionSetId: question },
                { signal },
              ),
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
    return entries.flatMap((entry) => one.loader.get(entry.questionSetId) ?? [])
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
  const rowQuestionDetails = (sessionId: string, row: SessionRow) =>
    askedQuestions(sessionId, "row", row.questions ?? [])
  const readBefore = new Map<string, ReadonlySet<string>>()
  const dropReviews = (sessionId: string, remember = false) => {
    if (remember)
      readBefore.set(
        sessionId,
        new Set([
          ...(reviews.get(sessionId)?.details() ?? []).flatMap((detail) =>
            detail.state === "loaded" ? [detail.entry.reviewId] : [],
          ),
          ...(reads.get(sessionId)?.sent.questions ?? []).flatMap((entry) =>
            questionReads.get(sessionId)?.loader.get(entry.questionSetId)?.state ===
            "loaded"
              ? [entry.questionSetId]
              : [],
          ),
        ]),
      )
    else readBefore.delete(sessionId)
    reviews.get(sessionId)?.dispose()
    reviews.delete(sessionId)
    letQuestionsGo(sessionId, "view")
  }

  const emit = (update: WorkspaceUpdate) => {
    for (const listener of [...listeners]) {
      try {
        listener(update)
      } catch (error) {
        console.error("A workspace listener failed", error)
      }
    }
  }

  const tellApps = (tell: () => void) => {
    try {
      tell()
    } catch (error) {
      console.error("The window's MCP Apps failed to take a conversation view", error)
    }
  }

  let gap = false
  let indexAnswered = false
  let listWhole = false
  let heldWhole = false
  const resync = () => {
    gap = false
    indexOwed = false
    emit({ kind: "resync" })
  }

  const noteTraced = (
    trace: ReadTrace | undefined,
    refused: unknown,
    cause?: unknown,
  ) => {
    if (!trace || disposed) return
    noteReadRefused(trace.subject, trace.sessionId, refused, cause ?? refused)
  }

  const callEnds = new Set<AbortController>()
  const within = <T>(
    work: (live: () => boolean, ended: AbortSignal) => Promise<T>,
    trace?: ReadTrace,
    budgetMs: number = timing.callMs,
  ): Promise<T> =>
    new Promise<T>((resolve, reject) => {
      if (disposed) return reject(new WorkspaceSourceError("unavailable"))
      let settled = false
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

  let current: { client: C; off: () => void } | undefined
  let connecting: Promise<C> | undefined
  let connectedBefore = false
  let drops = 0
  const noteReviews = (reviews: readonly WaitingReview[]) => {
    options.onReviewWaiting?.(reviews)
  }
  const clearReviews = () => {
    options.onReviewWaiting?.([])
  }
  let waitUntil = 0
  const connectFailed = () => {
    waitUntil = clock.now() + timing.retryMs
  }
  const adopt = (connected: C): WorkspaceSourceError | undefined => {
    const offReviews = connected.on("reviews.waitingChanged", (payload) => {
      const reviews = waitingReviews(payload)
      if (reviews) noteReviews(reviews)
    })
    const off = connected.onConnectionStateChange((state) => {
      if (current?.client !== connected) return
      if (state.status === "connected") {
        restore()
        resync()
      } else if (state.status === "reconnecting" || state.status === "closed") {
        drops += 1
        clearReviews()
        if (state.status === "closed") {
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
      return connectFailure(state.error)
    }
    current = {
      client: connected,
      off: () => {
        off()
        offReviews()
      },
    }
    for (const listener of clientListeners) listener(connected)
    waitUntil = 0
    if (connectedBefore) {
      restore()
      resync()
    }
    connectedBefore = true
    return undefined
  }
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
          if (disposed) return giveUp()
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

  const runsOn = (view: SessionView | undefined) =>
    runningModel(view, gatewayAgents) ?? heldModel(view)
  const knownModel = (sessionId: string) => runsOn(reads.get(sessionId)?.view)
  const mayWaitOnWorkspace = (sessionId: string): boolean => {
    const environment = reads.get(sessionId)?.view?.lease?.environment
    if (environment !== undefined) return environment !== "here"
    const summary = summaries.get(sessionId)
    return summary !== undefined && gatewayChannelId(summary.channelId) !== undefined
  }
  const modelOf = (sessionId: string) =>
    modelFor(knownModel(sessionId), gatewayAgents && gatewayDefaultModel(gatewayAgents))

  const SESSION_BATCH_LIMIT = 128

  const prepareSummary = (
    sessionId: string,
  ): { readonly summary: SessionSummary; readonly listed: boolean } | undefined => {
    const own = rows.get(sessionId)
    const guest = own ? undefined : guestChats.get(sessionId)
    const sideOf = own || guest ? undefined : sideChats.get(sessionId)
    const row = own ?? guest?.row ?? (sideOf && sideChatRow(sessionId, sideOf))
    if (!row) return undefined
    const said = {
      ...summaryFrom(row, {
        model: modelOf(sessionId),
        waitingOnPerson: waitsOnPerson(reads.get(sessionId)?.transcript),
        onWindowClock: (gatewayMs) => gatewayMs + gatewayOffsetMs,
        questionDetails: rowQuestionDetails(sessionId, row),
      }),
      ...(sideOf === undefined ? {} : { sideOf }),
      ...(guest ? { access: guest.access } : {}),
      ...(guest?.ownerName === undefined ? {} : { ownerName: guest.ownerName }),
      ...(guest?.away === undefined ? {} : { away: guest.away }),
    }
    const held = summaries.get(sessionId)
    if (held && !takenOut(sessionId) && sameSummary(held, said)) return undefined
    const revision = (summaryCounts.get(sessionId) ?? 0) + 1
    summaryCounts.set(sessionId, revision)
    const summary: SessionSummary = { ...said, revision }
    summaries.set(sessionId, summary)
    removedIds.delete(sessionId)
    return { summary, listed: own !== undefined }
  }

  const emitSummaryBatch = (batch: readonly SessionSummary[]): void => {
    if (batch.length === 0) return
    if (batch.length === 1) emit({ kind: "session", session: batch[0] })
    else emit({ kind: "sessions", sessions: batch })
  }

  const publish = (sessionId: string): void => {
    const prepared = prepareSummary(sessionId)
    if (!prepared) return
    emit({ kind: "session", session: prepared.summary })
    if (indexAnswered && prepared.listed) askForUnknownChannel(prepared.summary.channelId)
  }

  const publishMany = (sessionIds: Iterable<string>): void => {
    let batch: SessionSummary[] = []
    const unknownCandidates: string[] = []
    for (const sessionId of sessionIds) {
      const prepared = prepareSummary(sessionId)
      if (!prepared) continue
      batch.push(prepared.summary)
      if (indexAnswered && prepared.listed)
        unknownCandidates.push(prepared.summary.channelId)
      if (batch.length >= SESSION_BATCH_LIMIT) {
        emitSummaryBatch(batch)
        batch = []
      }
    }
    emitSummaryBatch(batch)
    for (const channelId of unknownCandidates) askForUnknownChannel(channelId)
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
  const unknownChannels = new Set<string>()

  const views = new Map<string, FollowedView>()
  let kept: string | null = null
  const guestChats = new Map<string, GuestChat & { readonly row: SessionRow }>()
  const sideChats = new Map<string, string>()
  const sideChatRow = (sessionId: string, sideOf: string): SessionRow | undefined => {
    const source = rows.get(sideOf) ?? guestChats.get(sideOf)?.row
    if (!source) return undefined
    const { projectId, title, createdAtMs } = source
    const said = reads.get(sessionId)?.sent
    return {
      sessionId,
      ...(projectId === undefined ? {} : { projectId }),
      title,
      preview: null,
      createdAtMs,
      updatedAtMs: createdAtMs,
      running: false,
      archived: false,
      ...(said?.sideAsk === undefined ? {} : { ask: said.sideAsk }),
      ...(said?.questions.length ? { questions: said.questions } : {}),
    }
  }
  const holdSideChat = (sessionId: string, sideOf: string) => {
    if (takenOut(sessionId)) return
    sideChats.set(sessionId, sideOf)
    publish(sessionId)
  }
  const guestRefusals = new Map<string, number>()
  const guestRetries = new Map<string, () => void>()
  const notes = new Map<string, { text: string; requestId: string }>()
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
  const list = { applied: false, waiters: new Set<Waiter<void>>() }
  let listFollow: AbortController | undefined
  const archiving = new Set<string>()
  const renaming = new Map<
    string,
    { title: string; stored: boolean; before: ReadonlySet<string | null> }
  >()
  let listFrames = 0
  let listClock = 0
  const namedAt = new Map<string, number>()
  const omittedAt = new Map<string, number>()

  const unfollow = (sessionId: string, why: unknown) => {
    const follow = views.get(sessionId)
    if (!follow) return
    views.delete(sessionId)
    letGo(follow)
    settle(follow, { error: why })
  }

  const remove = (sessionId: string): void => {
    if (takenOut(sessionId)) return
    const revision = (summaryCounts.get(sessionId) ?? 0) + 1
    summaryCounts.set(sessionId, revision)
    removedIds.add(sessionId)
    rows.delete(sessionId)
    sideChats.delete(sessionId)
    unfollow(sessionId, new WorkspaceSourceError("unknown-session"))
    reads.delete(sessionId)
    forget(sessionId)
    unpageable.delete(sessionId)
    dropReviews(sessionId)
    letQuestionsGo(sessionId, "all")
    emit({ kind: "session-removed", sessionId, revision })
    for (const [side, sideOf] of sideChats) if (sideOf === sessionId) remove(side)
  }

  const applyList = (result: ListedRows, clock: number): void => {
    const listed = new Set<string>()
    const toPublish: string[] = []
    for (const row of result.conversations) {
      if ((omittedAt.get(row.sessionId) ?? 0) > clock) continue
      listed.add(row.sessionId)
      const named = namedAt.get(row.sessionId) ?? 0
      if (clock >= named) namedAt.set(row.sessionId, clock)
      rows.set(row.sessionId, row)
      toPublish.push(row.sessionId)
    }
    publishMany(toPublish)
    if (!result.complete) {
      noteAsks()
      return
    }
    for (const sessionId of summaries.keys()) {
      if (listed.has(sessionId) || onlyGuest(sessionId) || sideChats.has(sessionId))
        continue
      omittedAt.set(sessionId, Math.max(omittedAt.get(sessionId) ?? 0, clock))
      if (takenOut(sessionId)) continue
      if ((namedAt.get(sessionId) ?? 0) > clock) continue
      remove(sessionId)
    }
    noteAsks()
  }

  let toldRings = ""
  const noteRings = (): void => {
    const rings = [...rows].flatMap(([sessionId, row]) =>
      takenOut(sessionId)
        ? []
        : (row.rings ?? []).map((ring) => rangTimer(sessionId, ring, row.title)),
    )
    const key = rings.map(noticeKey).sort().join("\n")
    if (key === toldRings) return
    toldRings = key
    options.onTimersRang?.(rings)
  }

  let toldAsks = ""
  const noteAsks = (): void => {
    noteRings()
    const asks: WaitingReview[] = []
    for (const [sessionId, row] of rows)
      if (row.ask && !takenOut(sessionId) && !isScreeningAsk(row.ask))
        asks.push(waitingAsk(sessionId, row.ask, row.title))
    const key = asks
      .map((ask) => `${ask.conversationId}\u0000${ask.executionId}`)
      .sort()
      .join("\n")
    if (key === toldAsks) return
    toldAsks = key
    options.onAsksWaiting?.(asks)
  }

  const listFrame = (result: ListedRows, current: () => boolean, clock: number) => {
    const crossed = new Set(archiving)
    const crossedRenames = new Map(renaming)
    const mine = ++listFrames
    const { settled } = inTurn(listing, async () => {
      if (!current() || mine !== listFrames) return
      const apply = (applied: ListedRows) =>
        applyList(
          {
            ...applied,
            conversations: applied.conversations
              .filter((row) => !(crossed.has(row.sessionId) && takenOut(row.sessionId)))
              .map((row) => {
                const renamed = crossedRenames.get(row.sessionId)
                const newest =
                  renaming.get(row.sessionId) === renamed ||
                  (!renaming.has(row.sessionId) &&
                    rows.get(row.sessionId)?.title === renamed?.title)
                if (!renamed?.stored) return row
                if (!renamed.before.has(row.title)) return row
                if (newest) return { ...row, title: renamed.title }
                const later = renaming.get(row.sessionId)
                const title = later?.stored ? later.title : rows.get(row.sessionId)?.title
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
        if (gap && !indexOwed) resync()
        settle(list, { value: undefined })
      } else if (!indexAnswered) {
        list.applied = true
        settle(list, { value: undefined })
      }
    })
    listing = settled
  }

  const openList = (who: Caller): void => {
    if (options.listed === false || listFollow) return
    listFollow = new AbortController()
    void followList(who, listFollow)
  }

  const notListed = () => {
    list.applied = false
    listWhole = false
  }

  const heldList = heldConversationList()
  const followList = async (who: Caller, stop: AbortController): Promise<void> => {
    const current = () => listFollow === stop && !disposed
    let whole = heldWhole
    const show = () => {
      const listed = { conversations: heldList.rows(), complete: whole }
      const clock = ++listClock
      applyList(listed, clock)
      listFrame(listed, current, clock)
    }
    const trace: ReadTrace = { subject: "index" }
    const failed = (error: unknown, cause: unknown = error) => {
      gap = true
      noteTraced(trace, error, cause)
      settle(list, { error })
    }
    notListed()
    noteReadAsked(trace)
    try {
      const { sessions } = await client(who)
      const steps = sessions.followList(
        {},
        {
          shown: whole,
          signal: stop.signal,
          onState: (state, code) => {
            if (!current()) return
            if (state === "live") {
              whole = true
              return show()
            }
            notListed()
            if (code !== undefined)
              failed(refusedWith(code), new NessaRpcError(code, code))
          },
        },
      )
      for await (const step of steps) {
        if (!current()) return
        for (const { live } of step.changes)
          if (live) gatewayOffsetMs = options.clock.now() - live.serverNowMs
        heldList.take(step)
        if (!step.more) whole = true
        else if (whole || heldList.rows().length === 0) continue
        show()
      }
    } catch (error) {
      if (!current()) return
      listFollow = undefined
      notListed()
      const closed = error instanceof CallFailed && error.reason === "not_connected"
      if (!closed) failed(followRefusal(error), error)
      scheduleRetry()
    }
  }

  const followAgents = async (): Promise<void> => {
    if (agentsFollow) return
    const stop = new AbortController()
    agentsFollow = stop
    try {
      const { agents } = await client("stream")
      for await (const { changes } of agents.follow({ signal: stop.signal }))
        for (const listing of changes) holdAgents(listing)
    } catch (error) {
      if (!stop.signal.aborted && current)
        console.warn("The gateway's agents are not followed; trying again", error)
    }
    if (agentsFollow !== stop) return
    agentsFollow = undefined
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
    publishMany([...rows.keys(), ...guestChats.keys()])
    if (before && indexAnswered && !sameStarts(before, listing)) resync()
  }

  const stopDescriptions = subscribeAgents(() => {
    if (disposed || !gatewayAgents) return
    publishMany([...rows.keys(), ...guestChats.keys()])
    if (indexAnswered) resync()
  })

  const readAgents = async (live: () => boolean): Promise<AgentsListResult> => {
    const asked = agentsWrites
    try {
      const catalog = await dispatch(live, (connected) => connected.agents.list({}))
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

  const listChannels = async (live: () => boolean): Promise<readonly Channel[]> => {
    const read = dispatch(live, (connected) => everyProject(connected.projects))
    read.catch(noop)
    const asked = await readAgents(live)
    const latest = () => {
      const catalog = gatewayAgents ?? asked
      return { catalog, startsOn: gatewayDefaultModel(catalog) }
    }
    try {
      const listed = await read
      const { catalog, startsOn } = latest()
      const made = listed.map((wire) => channelFrom(wire, catalog))
      return [runningAgents(startingOn(gatewayChannel, startsOn), catalog), ...made]
    } catch (error) {
      if (!live()) throw error
      console.warn("The gateway's channels were not read; the last ones are kept", error)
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

  const listReady = async (who: Caller): Promise<void> => {
    if (list.applied && (listWhole || !indexAnswered)) return
    const ready = new Promise<void>((resolve, reject) =>
      list.waiters.add({ resolve, reject }),
    )
    openList(who)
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

  const reapply = (sessionId: string) => {
    const latest = reads.get(sessionId)
    if (!disposed && latest)
      applyRead(sessionId, latest.sent, latest.cursor, latest.receivedAtMs, latest.whole)
  }

  const forget = (sessionId: string) => {
    earlier.delete(sessionId)
    generations.set(sessionId, (generations.get(sessionId) ?? 0) + 1)
  }

  const readEarlierPage = async (
    sessionId: string,
    before: SessionPoint | number,
    after?: number,
  ): Promise<SessionEarlier | undefined> => {
    return within((live) =>
      dispatch(live, (connected) =>
        connected.sessions.getEarlier({
          sessionId: sessionId,
          ...(typeof before === "number" ? { beforeTurn: before } : { before }),
          ...(after === undefined ? {} : { fromTurn: after }),
        }),
      ).catch((error: unknown) => {
        if (refusalCode(error) === SessionErrorCode.InvalidRequest) return undefined
        throw error
      }),
    )
  }

  const serially = <T>(sessionId: string, work: () => Promise<T>): Promise<T> => {
    const next = (readingEarlier.get(sessionId) ?? Promise.resolve()).then(work)
    readingEarlier.set(sessionId, next)
    void next.then(noop, noop).then(() => {
      if (readingEarlier.get(sessionId) === next) readingEarlier.delete(sessionId)
    })
    return next
  }

  const withHeld = (
    sessionId: string,
    view: SessionView,
    cursor: SessionViewCursor,
  ): ViewWithEarlier => {
    const before = reads.get(sessionId)
    const sameHistory = before?.cursor.incarnation === cursor.incarnation
    if (before && !sameHistory) {
      forget(sessionId)
      unpageable.delete(sessionId)
    }
    if (!view.earlier) unpageable.delete(sessionId)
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

  const applyRead = (
    sessionId: string,
    view: SessionView,
    cursor: SessionViewCursor,
    receivedAtMs: number,
    whole: boolean,
  ): Transcript => {
    const sent = view
    const shown = withHeld(sessionId, sent, cursor)
    const changed = () => reapply(sessionId)
    let loader = reviews.get(sessionId)
    if (!loader) {
      loader = reviewDetails({
        read: (review, signal) =>
          client("person").then((connected) =>
            connected.chat.readReview(
              { sessionId: sessionId, reviewId: review },
              { signal },
            ),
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
    reads.set(sessionId, {
      sent,
      view: shown,
      receivedAtMs,
      key,
      transcript,
      cursor,
      whole,
    })
    tellApps(() => options.apps?.observe(sent))
    emit({ kind: "transcript", transcript })
    guestRefusals.delete(sessionId)
    publish(sessionId)
    const before = held?.sent.sideSession
    if (before !== undefined && before !== sent.sideSession) remove(before)
    if (sent.sideSession !== undefined) holdSideChat(sent.sideSession, sessionId)
    return transcript
  }

  const viewFrame = (
    sessionId: string,
    follow: FollowedView,
    { cursor, view }: SessionViewFollowed,
    whole: boolean,
  ) => {
    const receivedAtMs = clock.now()
    const choosing = [...follow.waiters].some((waiter) => waiter.snapshot === "selection")
    if (!follow.applied && choosing) {
      if (!usableSelection(view.agent, heldModel(view))) {
        settle(follow, { error: new WorkspaceSourceError("unavailable") })
        return
      }
    }
    const transcript = applyRead(sessionId, view, cursor, receivedAtMs, whole)
    notCreated.delete(sessionId)
    follow.applied = true
    settle(follow, { value: transcript })
  }

  const stillShown = (sessionId: string, follow: FollowedView) => {
    const last = reads.get(sessionId)
    if (!last) return
    if ([...follow.waiters].some((waiter) => waiter.snapshot === "selection")) {
      settle(follow, { error: new WorkspaceSourceError("unavailable") })
      return
    }
    follow.applied = true
    settle(follow, { value: last.transcript })
  }

  const held = (sessionId: string) => {
    if (takenOut(sessionId)) throw new WorkspaceSourceError("unknown-session")
  }

  const refused = (
    sessionId: string,
    follow: FollowedView,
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
      console.warn("[nessa] conversation follow let go", { sessionId })
      unfollow(sessionId, refusal)
      return
    }
    gap = true
    settle(follow, { error: refusal })
    scheduleRetry()
  }

  const open = (sessionId: string, follow: FollowedView, who: Caller) => {
    if (follow.stop) return
    follow.stop = new AbortController()
    void followView(sessionId, follow, follow.stop, who)
  }

  const followView = async (
    sessionId: string,
    follow: FollowedView,
    stop: AbortController,
    who: Caller,
  ): Promise<void> => {
    const current = () => follow.stop === stop && !disposed
    const trace: ReadTrace = { subject: "conversation", sessionId }
    noteReadAsked(trace)
    let asked = false
    try {
      const held = await client(who)
      const { sessions } = held
      asked = true
      const last = reads.get(sessionId)
      const steps = sessions.followView(sessionId, {
        shown: last?.whole ? last.cursor : undefined,
        signal: stop.signal,
        onState: (state, code) => {
          if (!current() || state !== "waiting") return
          follow.applied = false
          if (code === undefined) {
            if (held.connectionState.status !== "connected")
              settle(follow, { error: new WorkspaceSourceError("unavailable") })
            return
          }
          gap = true
          const error = refusedWith(code)
          noteTraced(trace, error, new NessaRpcError(code, code))
          settle(follow, { error })
        },
      })
      for await (const { changes, more } of steps) {
        if (!current()) return
        const newest = changes.at(-1)
        if (newest) viewFrame(sessionId, follow, newest, !more)
        else stillShown(sessionId, follow)
      }
    } catch (error) {
      if (!current()) return
      letGo(follow)
      if (error instanceof CallFailed && error.reason === "not_connected") {
        settle(follow, { error: new WorkspaceSourceError("unavailable") })
        return scheduleRetry()
      }
      const said = followRefusal(error)
      const unreadable = asked && !(said instanceof WorkspaceSourceError)
      const refusal = unreadable ? new WorkspaceSourceError("not-supported") : said
      noteTraced(trace, refusal, error)
      refused(sessionId, follow, refusal, deletedConversation(error))
    }
  }

  const viewFollow = (sessionId: string): FollowedView => {
    let follow = views.get(sessionId)
    if (follow) views.delete(sessionId)
    else {
      follow = { stop: undefined, applied: false, waiters: new Set() }
      while (views.size >= MOST_CHATS_FOLLOWED) {
        const oldest = [...views.keys()].find((id) => id !== kept)
        if (oldest === undefined) break
        unfollow(oldest, new WorkspaceSourceError("unavailable"))
        reads.delete(oldest)
        forget(oldest)
        unpageable.delete(oldest)
        dropReviews(oldest, true)
        publish(oldest)
      }
    }
    views.set(sessionId, follow)
    return follow
  }

  const follow = (sessionId: string, who: Caller) =>
    open(sessionId, viewFollow(sessionId), who)

  const waitForView = (
    sessionId: string,
    following: FollowedView,
    who: Caller,
    ended?: AbortSignal,
    snapshot?: Waiter<Transcript>["snapshot"],
  ) =>
    new Promise<Transcript>((resolve, reject) => {
      if (ended?.aborted) return reject(new WorkspaceSourceError("unavailable"))
      if (snapshot) letGo(following)
      const waiter: Waiter<Transcript> = { resolve, reject, snapshot }
      following.waiters.add(waiter)
      ended?.addEventListener(
        "abort",
        () => {
          if (following.waiters.delete(waiter))
            reject(new WorkspaceSourceError("unavailable"))
        },
        { once: true },
      )
      open(sessionId, following, who)
    })

  const followGuest = (sessionId: string) => {
    follow(sessionId, "person")
  }

  const creating = new Set<string>()
  const notCreated = new Set<string>()

  const transcriptOf = (
    sessionId: string,
    who: Caller,
    ended?: AbortSignal,
    snapshot?: "selection",
  ): Promise<Transcript> => {
    held(sessionId)
    if (onlyGuest(sessionId) && !guestOpen(sessionId))
      return Promise.reject(new WorkspaceSourceError("unavailable"))
    const following = viewFollow(sessionId)
    const last = reads.get(sessionId)
    if (!snapshot && following.applied && last) return Promise.resolve(last.transcript)
    return waitForView(sessionId, following, who, ended, snapshot)
  }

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
    openList("stream")
    if (options.listed !== false) void followAgents()
    for (const [sessionId, follow] of views) open(sessionId, follow, "stream")
  }
  const stopStreams = () => {
    cancelRetry?.()
    cancelRetry = undefined
    listFollow?.abort()
    listFollow = undefined
    notListed()
    agentsFollow?.abort()
    agentsFollow = undefined
    for (const follow of views.values()) letGo(follow)
  }

  const waitingReview = async (
    sessionId: string,
    approvalId: string,
    ended: AbortSignal,
  ) => {
    const key = reviewOf(approvalId)
    if (!key) throw new WorkspaceSourceError("not-waiting")
    const held = reviews.get(sessionId)?.get(key)
    if (!held && !readBefore.get(sessionId)?.has(key))
      throw new WorkspaceSourceError("not-waiting")
    await transcriptOf(sessionId, "person", ended)
    const listed = reads
      .get(sessionId)
      ?.sent.permissions.some((entry) => entry.reviewId === key)
    const loader = reviews.get(sessionId)
    const detail = held ? loader?.get(key) : await loader?.settled(key)
    if (!listed || !detail) throw new WorkspaceSourceError("not-waiting")
    if (detail.state !== "loaded") throw new WorkspaceSourceError("not-supported")
    const permission = detail.shown
    const [target] = permissionTargets({
      sessionId: sessionId,
      permissions: [permission],
    })
    if (!target) throw new WorkspaceSourceError("not-waiting")
    return { permission, target }
  }

  const answer = (
    sessionId: string,
    approvalId: string,
    optionId: string,
    effect: "allow" | "deny",
    lasting = false,
  ) =>
    within(async (live, ended) => {
      const { permission, target } = await waitingReview(sessionId, approvalId, ended)
      const option = permission.options.find((offered) => offered.id === optionId)
      if (
        !option ||
        option.effect !== effect ||
        (effect === "allow" && lasting !== remembersAllow(option))
      )
        throw new WorkspaceSourceError("not-supported")
      await dispatch(live, (connected) => connected.chat.answerReview(target, option.id))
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
            if (rows.has(summary.id)) askForUnknownChannel(summary.channelId)
        }
        const index: WorkspaceIndex = {
          sections: [gatewaySection],
          channels,
          sessions: [...summaries.values()].filter(
            (summary) =>
              summary.access === undefined &&
              summary.sideOf === undefined &&
              !takenOut(summary.id),
          ),
        }
        return index
      }),
    transcript: (sessionId, freshness) =>
      within((_, ended) =>
        transcriptOf(
          sessionId,
          "person",
          ended,
          freshness === "fresh" ? "selection" : undefined,
        ),
      ),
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
      const model = Object.freeze({ ...message.model })
      const {
        sessionId,
        messageId,
        text,
        expectedAskId,
        returnsAsk,
        followUpOf,
        voiceGrantId,
      } = message
      const start = message.start !== undefined
      const access = message.start?.access
      const base = message.start?.base
      const channelId = message.start && gatewayChannelId(message.start.channelId)
      const waitsOnWorkspace = start ? Boolean(channelId) : mayWaitOnWorkspace(sessionId)
      const budgetMs = waitsOnWorkspace ? timing.workspaceCallMs : timing.callMs
      const drafts = (message.images ?? []).map((image) => Object.freeze({ ...image }))
      const images = drafts.filter((draft) => draft.kind === "image")
      const files = drafts.filter((draft) => draft.kind === "file")
      const known = reads.get(sessionId)?.view
      const agent = message.selection?.agent ?? agentForProvider(model.provider)
      if (!agent) return Promise.reject(new WorkspaceSourceError("not-supported"))
      const modelId = message.selection?.modelId ?? model.modelId
      const mode =
        !message.queued &&
        !message.press &&
        !start &&
        known !== undefined &&
        joinsRunningAnswer({
          running: known.messages.some((turn) => turn.status === "running"),
          waiting:
            known.pending.filter(isSaid).length +
            known.messages.filter(
              (turn) =>
                turn.status === "queued" && isSaid({ ...turn, text: turn.userText }),
            ).length,
        })
          ? "steering"
          : "queued"
      const submission = (
        attachments: ImageAttachment[],
        uploads: UploadedFileAttachment[],
      ) => {
        try {
          return prepareSubmission({
            sessionId: sessionId,
            turnId: messageId,
            ifAskId: expectedAskId,
            ...(returnsAsk ? { returnsAsk: true as const } : {}),
            ...(followUpOf === undefined ? {} : { followUpOf }),
            ...(voiceGrantId === undefined ? {} : { voiceGrantId }),
            ifSelection: { agent, model: modelId },
            requestId: crypto.randomUUID(),
            text,
            attachments,
            ...(uploads.length ? { uploads } : {}),
            ...(message.spoken ? { spoken: true } : {}),
            ...(message.artifact ? { artifact: message.artifact } : {}),
            ...(message.press ? { press: message.press } : {}),
            mode,
          })
        } catch (error) {
          if (error instanceof TypeError) throw new WorkspaceSourceError("not-supported")
          throw error
        }
      }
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
          const result = await dispatch(live, (connected) =>
            connected.sessions.setProfile(
              {
                sessionId: sessionId,
                profileId,
                ...(message.profileIfUnbound ? { ifUnbound: true } : {}),
              },
              { requestId: profileRequestId },
            ),
          )
          message.onProfileBindingResult?.(result.applied)
        }
      }
      const create = async (live: () => boolean) => {
        if (!start) return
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
            return connected.sessions.create({
              sessionId: sessionId,
              agent,
              model: model.modelId,
              ...(access ? { approvalMode: access } : {}),
              ...(channelId ? { projectId: channelId } : {}),
              ...(base ? { base: { ...base, ...aboutOf(text) } } : {}),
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
      let dispatched = false
      const submit = async (
        live: () => boolean,
        ended: AbortSignal,
        submitted: PreparedSubmission,
      ) => {
        await dispatch(live, async (connected) => {
          held(submitted.sessionId)
          try {
            dispatched = true
            return await connected.chat.send(submitted, {
              signal: ended,
              ...(waitsOnWorkspace ? { waitsOnWorkspace } : {}),
            })
          } catch (error) {
            if (error instanceof TypeError)
              throw new WorkspaceSourceError("not-supported")
            throw error
          }
        })
        if (!takenOut(submitted.sessionId)) follow(submitted.sessionId, "held")
        publish(submitted.sessionId)
      }
      const send = async () => {
        if (prepared) {
          const submitted = prepared
          if (!waitsOnWorkspace)
            return within(async (live, ended) => {
              await open(live)
              await submit(live, ended, submitted)
            })
          await within((live) => open(live), undefined, budgetMs)
          await within(
            (live, ended) => submit(live, ended, submitted),
            undefined,
            budgetMs,
          )
          return
        }
        const read = options.imageBytes
        if (!read) return Promise.reject(new WorkspaceSourceError("not-supported"))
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
        await within((live, ended) => submit(live, ended, submitted), undefined, budgetMs)
      }
      return send().catch((error: unknown) => {
        if (dispatched) throw error
        WorkspaceSourceError.beforeAnswerSubmission(error, expectedAskId)
      })
    },
    profiles: (sessionId, channelId) =>
      within(async (live) => {
        const channel = channelId === undefined ? undefined : gatewayChannelId(channelId)
        const listed = await dispatch(live, (connected) => {
          return connected.organization.listAgentProfiles(
            channel ? { projectId: channel } : { sessionId: sessionId },
          )
        })
        return chatProfiles(listed)
      }),
    approve: (sessionId, approvalId, scope, _initiator, optionId) =>
      answer(sessionId, approvalId, optionId, "allow", scope === "always"),
    deny: (sessionId, approvalId, _initiator, optionId) =>
      answer(sessionId, approvalId, optionId, "deny"),
    chatFate: (sessionId) =>
      within(async (live) => {
        try {
          await dispatch(live, (connected) => {
            return connected.sessions.getIdentity({ sessionId: sessionId })
          })
          return "kept"
        } catch (error) {
          const code = conversationCodeOf(error)
          if (code === SessionErrorCode.SessionDeleted) return "deleted"
          if (code === SessionErrorCode.SessionNotFound) return "missing"
          throw error
        }
      }),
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
        dispatch(live, (connected) =>
          connected.sessions.startFresh({ sessionId: sessionId }),
        ).then(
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
      within(async (live, ended) => {
        const shared = () => questionReads.get(sessionId)?.loader
        const held = key === undefined ? undefined : shared()?.get(key)
        if (key === undefined || (!held && !readBefore.get(sessionId)?.has(key)))
          throw new WorkspaceSourceError("not-waiting")
        const rowLists = () =>
          rows.get(sessionId)?.questions?.some((entry) => entry.questionSetId === key) ??
          false
        if (!(held?.state === "loaded" && rowLists()))
          await transcriptOf(sessionId, "person", ended)
        const listed =
          rowLists() ||
          (reads
            .get(sessionId)
            ?.sent.questions.some((entry) => entry.questionSetId === key) ??
            false)
        const detail = held ? shared()?.get(key) : await shared()?.settled(key)
        const target =
          listed && detail?.state === "loaded"
            ? questionTargets({
                sessionId: sessionId,
                questions: [detail.shown],
              }).find(
                (asked) =>
                  asked.turnId === executionId && asked.questionId === questionId,
              )
            : undefined
        if (!target) throw new WorkspaceSourceError("not-waiting")
        await dispatch(live, async (connected) => {
          try {
            return await connected.chat.answerQuestion(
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
            if (error instanceof TypeError) throw new WorkspaceSourceError("not-waiting")
            throw error
          }
        })
      }),
    stop: (sessionId, _initiator) =>
      within(async (live, ended) => {
        await transcriptOf(sessionId, "person", ended)
        const view = reads.get(sessionId)?.view
        const queued = view
          ? executionTargets({
              sessionId: view.sessionId,
              messages: view.messages.filter((turn) => turn.status === "queued"),
              pending: view.pending,
            })
          : []
        for (const target of queued)
          await dispatch(live, (connected) => {
            held(sessionId)
            return connected.sessions.stopTurn({
              sessionId: target.sessionId,
              turnId: target.turnId,
            })
          })
        const stopped = await dispatch(live, async (connected) => {
          held(sessionId)
          const { sessions } = connected
          const dropsBefore = drops
          const { turnId: executionId } = await sessions.getActiveTurn(
            { sessionId: sessionId },
            { signal: ended },
          )
          if (!live() || drops !== dropsBefore)
            throw new WorkspaceSourceError("unavailable")
          if (executionId === null) return false
          await sessions.stopTurn({ sessionId: sessionId, turnId: executionId })
          return true
        })
        if (!stopped && queued.length === 0) throw new WorkspaceSourceError("not-waiting")
      }),
    setAccess: (sessionId, mode, _initiator) =>
      within(async (live) => {
        await dispatch(live, (connected) => {
          held(sessionId)
          return connected.sessions.setApprovalMode({
            sessionId: sessionId,
            mode,
          })
        })
      }),
    setUsageLimitAutoContinue: (enabled, _initiator) =>
      within(async (live, ended) => {
        await dispatch(live, (connected) =>
          connected.connection.setGatewayAutoContinue({ enabled }),
        )
        await Promise.all(
          [...views].map(([sessionId, following]) =>
            waitForView(sessionId, following, "person", ended, "preference"),
          ),
        )
      }),
    setModel: (sessionId, { agent, modelId }, { requestId, method }, _initiator) =>
      within(async (live) => {
        try {
          return await dispatch(live, async (connected) => {
            held(sessionId)
            if (method === "setModel")
              return connected.chat.setModel(
                { sessionId: sessionId, agent, model: modelId },
                { requestId },
              )
            const switched = await connected.chat.setAgent(
              { sessionId: sessionId, agent, model: modelId },
              { requestId },
            )
            if (switched.requestId !== requestId)
              throw new WorkspaceModelError("unavailable", true)
            if (!switched.applied)
              throw new WorkspaceModelError("not-supported", false, {
                message: "model_change_not_applied",
                code: "model_change_not_applied",
              })
            if (!switched.approvalMode) throw new WorkspaceModelError("unavailable", true)
            return {
              requestId,
              model: modelId,
              approvalMode: switched.approvalMode,
              effect: "nextTurn" as const,
            }
          })
        } catch (error) {
          if (error instanceof WorkspaceModelError) throw error
          const refused = refusalOf(error)
          throw new WorkspaceModelError(
            refused instanceof WorkspaceSourceError ? refused.reason : "unavailable",
            mayHaveHappened(error),
            refused instanceof WorkspaceSourceError ? refused.diagnostic : undefined,
          )
        }
      }),
    setPinned: () => Promise.reject(new WorkspaceSourceError("not-supported")),
    archive: (sessionId) =>
      within(async (live) => {
        archiving.add(sessionId)
        const { turn, settled } = inTurn(listing, async () => {
          held(sessionId)
          await within(() =>
            dispatch(live, (connected) =>
              connected.sessions.archive({ sessionId: sessionId }),
            ),
          )
          remove(sessionId)
        })
        listing = settled
        void settled.then(() => archiving.delete(sessionId))
        await turn
      }),
    setCompanion: (sessionId, { view, at, title, status, lends }) =>
      within(async (live) => {
        held(sessionId)
        await dispatch(live, (connected) =>
          connected.sessions.setCompanion({
            sessionId,
            view,
            title,
            ...(at === undefined ? {} : { at }),
            ...(status === undefined ? {} : { status }),
            ...(lends === undefined ? {} : { lends }),
          }),
        )
      }),
    removeCompanion: (sessionId, { appId, view, at }) =>
      within(async (live) => {
        held(sessionId)
        await dispatch(live, (connected) =>
          connected.sessions.removeCompanion({
            sessionId,
            view,
            ...(appId === null ? {} : { pluginId: appId }),
            ...(at === undefined ? {} : { at }),
          }),
        )
      }),
    pressTimer: (sessionId, press) =>
      within(async (live) => {
        held(sessionId)
        await dispatch(live, (connected) =>
          connected.sessions
            .pressTimer({ sessionId, ...press })
            .catch((error: unknown) => {
              if (!(error instanceof Refusal && error.code === "revision_moved"))
                throw error
            }),
        )
      }),
    rename: (sessionId, typed) =>
      within(async (live) => {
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
              return connected.sessions.rename({ sessionId: sessionId, title })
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
    fork: (sessionId) =>
      within(async (live) => {
        const conversationId = crypto.randomUUID()
        await dispatch(live, (connected) => {
          held(sessionId)
          return connected.sessions.fork({
            sourceSessionId: sessionId,
            sessionId: conversationId,
          })
        })
        const { turn, settled } = inTurn(listing, async () => {
          const source = rows.get(sessionId)
          if (source && !rows.has(conversationId) && !takenOut(conversationId)) {
            const at = clock.now()
            rows.set(conversationId, {
              ...source,
              sessionId: conversationId,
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
    startSideChat: (sessionId) =>
      within(async (live) => {
        const sideChatId = crypto.randomUUID()
        await dispatch(live, (connected) => {
          held(sessionId)
          return connected.sessions.fork({
            sourceSessionId: sessionId,
            sessionId: sideChatId,
            side: true,
          })
        })
        holdSideChat(sideChatId, sessionId)
        return sideChatId
      }),
    delete: (sessionId) =>
      within(async (live) => {
        archiving.add(sessionId)
        const gone = () => {
          remove(sessionId)
          tellApps(() => options.apps?.forget(sessionId))
        }
        const { turn, settled } = inTurn(listing, async () => {
          held(sessionId)
          await within((_live, ended) =>
            dispatch(live, (connected) =>
              connected.sessions.delete({ sessionId: sessionId }, { signal: ended }),
            ).catch((error: unknown) => {
              if (deletedAnyway(error)) gone()
              throw error
            }),
          )
          gone()
        })
        listing = settled
        void settled.then(() => archiving.delete(sessionId))
        await turn
      }),
    markRead: () => within(() => Promise.resolve()),
    keepFollowing(sessionId) {
      kept = sessionId
      if (sessionId === null || disposed || views.has(sessionId)) return
      if (takenOut(sessionId)) return
      transcriptOf(sessionId, "person").catch((error: unknown) =>
        console.warn("Could not follow the held conversation", sessionId, error),
      )
    },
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
            sessionId: sessionId,
            ...(chat.channelId === undefined ? {} : { projectId: chat.channelId }),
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
        within(async (_live, ended) => {
          const connected = await client("person")
          const unsettled = notes.get(sessionId)
          const requestId =
            unsettled?.text === text ? unsettled.requestId : crypto.randomUUID()
          try {
            await connected.chat.addNote(
              { sessionId: sessionId, text, delivery: "record_only" },
              { requestId, signal: ended },
            )
            notes.delete(sessionId)
          } catch (error) {
            if (mayHaveHappened(error)) notes.set(sessionId, { text, requestId })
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

function refusedWith(code: string): WorkspaceSourceError {
  if (code === "too_large") return new WorkspaceSourceError("not-supported")
  const known = conversationErrorCode(code)
  return new WorkspaceSourceError(
    known === undefined ? "unavailable" : reasonFor(known, false),
  )
}

function followRefusal(error: unknown): unknown {
  if (error instanceof Refusal) return refusedWith(error.code)
  if (error instanceof CallFailed)
    return new WorkspaceSourceError(
      error.reason === "too_large" ? "not-supported" : "unavailable",
    )
  return refusalOf(error)
}

function chatProfiles(listed: AgentProfilesListResult): ChatProfiles {
  return {
    profiles: listed.items.map(({ profileId, name, agent, model, approvalMode }) => ({
      id: profileId,
      name,
      agent,
      model,
      access: approvalMode,
    })),
    ...(listed.sessionProfileId ? { bound: listed.sessionProfileId } : {}),
  }
}

function standIn(image: DraftImage): ImageAttachment {
  return {
    digest: `sha256:${"0".repeat(64)}`,
    mediaType: image.mimeType as ImageAttachment["mediaType"],
    size: image.size,
  }
}

function fileStandIn(file: DraftImage): UploadedFileAttachment {
  return {
    digest: `sha256:${"0".repeat(64)}`,
    mediaType: file.mimeType,
    size: file.size,
    name: file.name,
  }
}

function uploadImage(
  connected: UploadingClient,
  conversationId: string,
  image: DraftImage,
  read: ImageBytes,
  clock: GatewayClock,
  ended: AbortSignal,
): Promise<ImageAttachment> {
  return upload(image, read, clock, ended, (described, bytes, staging) =>
    stageImage(() => connected, conversationId, described, bytes, staging),
  )
}

function uploadFile(
  connected: UploadingClient,
  conversationId: string,
  file: DraftImage,
  read: ImageBytes,
  clock: GatewayClock,
  ended: AbortSignal,
): Promise<UploadedFileAttachment> {
  return upload(file, read, clock, ended, (described, bytes, staging) =>
    stageFile(
      () => connected,
      conversationId,
      { ...described, name: file.name },
      bytes,
      staging,
    ),
  )
}

async function upload<T>(
  draft: DraftImage,
  read: ImageBytes,
  clock: GatewayClock,
  ended: AbortSignal,
  stage: (
    described: { digest: string; mediaType: string; size: number },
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
      { digest: await read.digest(bytes), mediaType: draft.mimeType, size: bytes.size },
      bytes,
      {
        signal: ended,
        wait: (ms) => new Promise((resolve) => clock.after(ms, resolve)),
      },
    )
  } catch (error) {
    if (!(error instanceof AttachmentStagingError)) throw error
    const gone =
      error.reason === "conversation-deleted" ||
      refusalCode(error) === "session_not_found"
    throw new WorkspaceSourceError(
      gone
        ? "unknown-session"
        : worthRetrying(error.reason)
          ? "unavailable"
          : "not-supported",
      undefined,
      { message: uploadFailureSummary(error.reason), code: error.reason },
    )
  }
}

function gone(error: unknown): boolean {
  return error instanceof WorkspaceSourceError && error.reason === "unknown-session"
}

function deletedConversation(error: unknown): boolean {
  return conversationCodeOf(error) === SessionErrorCode.SessionDeleted
}

function conversationCodeOf(error: unknown): SessionErrorCode | undefined {
  const code = refusalCode(error)
  return code === undefined ? undefined : conversationErrorCode(code)
}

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
  if (error instanceof RetryableConnectError && error.cause instanceof HostRefusalError)
    return new WorkspaceSourceError("still-starting")
  if (
    error instanceof RetryableConnectError ||
    (error instanceof NessaConnectionClosedError && error.code === 1006)
  )
    return new WorkspaceSourceError("not-listening")
  if (isSignedOut(error)) return new WorkspaceSourceError("signed-out")
  return new WorkspaceSourceError("unavailable")
}

function refusedForGood(error: unknown): boolean {
  return error instanceof WorkspaceSourceError && error.reason === "not-supported"
}

type ReadTrace = { subject: "index" | "conversation"; sessionId?: string }

function noteReadAsked(trace: ReadTrace | undefined): void {
  if (!trace) return
  try {
    console.debug(
      "[nessa] conversation read asked",
      readTrace(trace.subject, trace.sessionId),
    )
  } catch (ignored) {
    void ignored
  }
}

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
  } catch (ignored) {
    void ignored
  }
}

function readTrace(subject: "index" | "conversation", sessionId?: string) {
  return {
    subject,
    method: subject === "index" ? "sessions.followList" : "sessions.followView",
    ...(sessionId === undefined ? {} : { sessionId }),
  }
}

function deletedAnyway(error: unknown): boolean {
  const { code } = readHint(error)
  return (
    code === SessionErrorCode.SessionEraseIncomplete ||
    code === SessionErrorCode.AuditUnavailable
  )
}

function readHint(error: unknown): {
  code?: string
  closeReason?: string
  socket?: string
} {
  if (error instanceof NessaRpcError || error instanceof Refusal)
    return { code: error.code }
  if (error instanceof CallFailed) return { socket: error.reason }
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

async function everyProject(
  projects: Pick<ClientGroups["projects"], "list">,
): Promise<readonly WireChannel[]> {
  const found: WireChannel[] = []
  let after: string | undefined
  for (let page = 0; page <= channelRules.maxChannels + 1; page += 1) {
    const listed = await projects.list(after === undefined ? {} : { after })
    found.push(...listed.items)
    if (listed.complete) return found
    after = listed.next
  }
  throw new Error("The gateway's channels do not end")
}

function mayHaveHappened(error: unknown): boolean {
  return !(
    (error instanceof Refusal || error instanceof CallFailed) &&
    error.applied === "no"
  )
}

export function refusalOf(error: unknown): unknown {
  if (error instanceof WorkspaceSourceError) return error
  if (error instanceof Refusal) {
    const code = conversationErrorCode(error.code)
    const uncertain = mayHaveHappened(error)
    return new WorkspaceSourceError(
      code === undefined ? "unavailable" : reasonFor(code, uncertain),
      undefined,
      {
        message: conversationRefusalText(error) ?? conversationCommandFailed,
        code: error.code,
      },
      uncertain,
    )
  }
  if (error instanceof CallFailed)
    return new WorkspaceSourceError(
      "unavailable",
      undefined,
      undefined,
      mayHaveHappened(error),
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

function reasonFor(code: SessionErrorCode, uncertain: boolean): WorkspaceFailureReason {
  switch (code) {
    case SessionErrorCode.SessionNotFound:
    case SessionErrorCode.SessionDeleted:
      return "unknown-session"
    case SessionErrorCode.StalePermission:
    case SessionErrorCode.ViewChanged:
    case SessionErrorCode.AskNotSettled:
      return "not-waiting"
    case SessionErrorCode.AgentNotConfigured:
      return uncertain ? "unavailable" : "agent-not-configured"
    case SessionErrorCode.AgentUnavailable:
      return "agent-unavailable"
    case SessionErrorCode.AgentUnsupported:
    case SessionErrorCode.ContextNotRestored:
    case SessionErrorCode.NotSupported:
    case SessionErrorCode.ProjectNotFound:
    case SessionErrorCode.DefinitionNotFound:
    case SessionErrorCode.DefinitionNotUsable:
    case SessionErrorCode.NotARepository:
    case SessionErrorCode.BranchNotFound:
    case SessionErrorCode.FolderOnOtherBranch:
    case SessionErrorCode.EnvironmentNotConfigured:
    case SessionErrorCode.ModelChangeNotApplied:
    case SessionErrorCode.SelectionChanged:
    case SessionErrorCode.ModelUnavailable:
    case SessionErrorCode.ModelNotOfferedByProvider:
    case SessionErrorCode.ImageInputUnsupported:
    case SessionErrorCode.ApprovalModeUnavailable:
    case SessionErrorCode.AgentSignInRequired:
    case SessionErrorCode.InvalidRequest:
    case SessionErrorCode.RequestReused:
    case SessionErrorCode.SessionUnreadable:
    case SessionErrorCode.SessionSetupChanged:
    case SessionErrorCode.DeviceNotPaired:
    case SessionErrorCode.ShareCommentOnly:
    case SessionErrorCode.CapabilitiesRefused:
    case SessionErrorCode.DrivePolicyUnenforceable:
    case SessionErrorCode.Revoked:
    case SessionErrorCode.ProfileRequired:
    case SessionErrorCode.ProfileNotUsable:
    case SessionErrorCode.ModelAccountMissing:
    case SessionErrorCode.OwnerRequired:
    case SessionErrorCode.SandboxResetDenied:
      return uncertain ? "unavailable" : "not-supported"
    case SessionErrorCode.DeferredSourceUnavailable:
      return "source-gone"
    case SessionErrorCode.DeferredSourceChanged:
      return "source-changed"
    case SessionErrorCode.ApprovalModeNotApplied:
    case SessionErrorCode.ApprovalModeUncertain:
    case SessionErrorCode.ModelChangeUncertain:
    case SessionErrorCode.TurnRunning:
    case SessionErrorCode.SessionLimitReached:
    case SessionErrorCode.PluginLimitReached:
    case SessionErrorCode.SessionClosed:
    case SessionErrorCode.Unavailable:
    case SessionErrorCode.Busy:
    case SessionErrorCode.AuditUnavailable:
    case SessionErrorCode.SubmissionUnresolved:
    case SessionErrorCode.SteeringUnconfirmed:
    case SessionErrorCode.AgentStartupDeadline:
    case SessionErrorCode.AgentExited:
    case SessionErrorCode.SandboxUnavailable:
    case SessionErrorCode.EnvironmentUnavailable:
    case SessionErrorCode.OwnCopyNotMade:
    case SessionErrorCode.AgentOperationFailed:
    case SessionErrorCode.AttachmentNotFound:
    case SessionErrorCode.AttachmentUnavailable:
    case SessionErrorCode.AttachmentLimitReached:
    case SessionErrorCode.AttachmentCleanupUnavailable:
    case SessionErrorCode.UploadTicketInvalid:
    case SessionErrorCode.UploadFailed:
    case SessionErrorCode.UnsupportedImage:
    case SessionErrorCode.ImageTooLarge:
    case SessionErrorCode.SessionEraseIncomplete:
    case SessionErrorCode.NoteLimitReached:
    case SessionErrorCode.ArtifactNotFound:
    case SessionErrorCode.RevisionMoved:
    case SessionErrorCode.ReplaceRequired:
    case SessionErrorCode.EditNotFound:
    case SessionErrorCode.EditAmbiguous:
    case SessionErrorCode.NotADocument:
    case SessionErrorCode.VersionLimitReached:
    case SessionErrorCode.ArtifactLimitReached:
    case SessionErrorCode.OutputLimitReached:
    case SessionErrorCode.CommentTargetGone:
    case SessionErrorCode.RateLimited:
    case SessionErrorCode.ExplainWindowExpired:
    case SessionErrorCode.RuleNotFound:
    case SessionErrorCode.RuleBasisMoved:
    case SessionErrorCode.RuleLimitReached:
    case SessionErrorCode.RuleQuestionNotAllowed:
    case SessionErrorCode.AskNotReturned:
      return "unavailable"
    case SessionErrorCode.RevokedAfterSave:
      return "unavailable"
    case SessionErrorCode.UnavailableAfterSave:
      return "unavailable"
    case SessionErrorCode.McpAppUnknown:
    case SessionErrorCode.McpServerMismatch:
    case SessionErrorCode.McpToolNotForApp:
    case SessionErrorCode.McpServerUnavailable:
    case SessionErrorCode.McpApprovalDenied:
    case SessionErrorCode.McpApprovalExpired:
    case SessionErrorCode.McpCancelled:
    case SessionErrorCode.McpRequestTooLarge:
    case SessionErrorCode.McpResultTooLarge:
    case SessionErrorCode.McpTimedOut:
    case SessionErrorCode.McpRemoteError:
    case SessionErrorCode.McpUnauthorized:
    case SessionErrorCode.McpUnreachable:
    case SessionErrorCode.McpInsufficientScope:
      return "unavailable"
  }
}

function sameRow(held: SessionRow, next: SessionRow): boolean {
  return JSON.stringify(held) === JSON.stringify(next)
}
