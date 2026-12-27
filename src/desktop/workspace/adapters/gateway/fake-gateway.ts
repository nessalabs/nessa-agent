import {
  preparedSubmissionFields,
  NessaRpcError,
  ProductMethod,
  clientFollows,
  following,
  viewEntryBounds,
  type AgentsListResult,
  NativeHooksAgent,
  type Project as WireChannel,
  type ConnectionState,
  CallFailed,
  Refusal,
  type SessionsListFollowed,
  type ClientGroups,
  type ProjectsCreateParams,
  type AgentProfilesListResult,
  type ClientChat,
  type SessionPermission,
  type SessionQuestion,
  type SessionQuestionEntry,
  type SessionReviewEntry,
  type SessionSummary,
  type SessionView,
  type SessionViewFollowed,
  fromBase64,
  type TerminalSummary,
  type WindowAnswerParams,
  type WorkspaceWindow,
} from "@nessa/client/internal"
import type { GatewayClient } from "./gateway-source"
import type {
  Ending,
  Part,
} from "../../../../../packages/nessa-client/src/domain/model/follow"
import { FakeFollowGateway } from "../../../../../packages/nessa-client/src/ports/follow-link-fake"
import type { WindowPublishClient } from "./window-publisher"
import type { WindowCommandClient } from "./window-commands"
import type { TerminalCalls, TerminalClient } from "./terminal-gateway"

export type FakeGatewayClient = GatewayClient &
  WindowPublishClient &
  WindowCommandClient &
  TerminalClient & {
    readonly window: Pick<ClientGroups["window"], "openPreview">
    on(
      event: "pairings.waitingChanged",
      handler: (payload: import("@nessa/client/internal").PairingWaiting) => void,
    ): () => void
    on(
      event: "projects.ruleChanged",
      handler: (payload: import("@nessa/client/internal").RuleChanged) => void,
    ): () => void
  }

/** Canonical identities for named test conversations; display names stay separate. */
export const gatewayConversationIds = {
  a: "00000000-0000-4000-8000-000000000001",
  b: "00000000-0000-4000-8000-000000000002",
  s: "00000000-0000-4000-8000-000000000003",
  fast: "00000000-0000-4000-8000-000000000004",
  slow: "00000000-0000-4000-8000-000000000005",
} as const

type Method =
  | "followView"
  | "followList"
  | "followAgents"
  | "create"
  | "attachmentBegin"
  | "attachmentUpload"
  | "send"
  | "answer"
  | "answerQuestion"
  | "permissionReview"
  | "questionReview"
  | "stop"
  | "withdraw"
  | "peek"
  | "setApprovalMode"
  | "setUsageLimitAutoContinue"
  | "setModel"
  | "switchAgent"
  | "fork"
  | "read"
  | "readEarlier"
  | "whoami"
  | "archive"
  | "rename"
  | "setCompanion"
  | "removeCompanion"
  | "delete"
  | "message"
  | "listChannels"
  | "createChannel"
  | "listAgents"
  | "profilesFor"
  | "setProfile"

/**
 * The product method each recorded call stands for, held to the manifest's
 * generated list (`ProductMethod`): when the manifest renames or drops a
 * method the fake still answers, this table stops compiling. `null` is a
 * call the client makes off the product socket: the upload transport.
 */
export const fakeCallMethods = {
  followView: "sessions.followView",
  followList: "sessions.followList",
  create: "sessions.create",
  attachmentBegin: "attachments.beginUpload",
  attachmentUpload: null,
  send: "sessions.send",
  answer: "reviews.answer",
  answerQuestion: "questions.answer",
  permissionReview: "reviews.read",
  questionReview: "questions.read",
  stop: "turns.stop",
  withdraw: "turns.stop",
  peek: "sessions.getActiveTurn",
  setApprovalMode: "sessions.setApprovalMode",
  setUsageLimitAutoContinue: "gateway.setAutoContinue",
  setModel: "sessions.setModel",
  switchAgent: "sessions.setAgent",
  fork: "sessions.fork",
  read: "sessions.get",
  readEarlier: "sessions.getEarlier",
  whoami: "sessions.getIdentity",
  archive: "sessions.archive",
  rename: "sessions.rename",
  setCompanion: "sessions.setCompanion",
  removeCompanion: "sessions.removeCompanion",
  delete: "sessions.delete",
  message: "sessions.addNote",
  listChannels: "projects.list",
  createChannel: "projects.create",
  listAgents: "agents.list",
  followAgents: "agents.follow",
  profilesFor: "agentProfiles.list",
  setProfile: "sessions.setProfile",
} as const satisfies Record<
  Method,
  (typeof ProductMethod)[keyof typeof ProductMethod] | null
>

/** A turn's reply as a fork copies it: its text, joined. */
function turnReply(turn: SessionView["messages"][number]): string | undefined {
  const text = turn.parts
    .flatMap((part) => (part.kind === "text" ? [part.text] : []))
    .join("")
  return text || undefined
}

const reads: ReadonlySet<Method> = new Set<Method>([
  "listAgents",
  "listChannels",
  "peek",
  "permissionReview",
  "profilesFor",
  "questionReview",
  "readEarlier",
  "whoami",
])

type AnswerArgs = Parameters<ClientChat["answerReview"]>
type AnswerResult = Awaited<ReturnType<ClientChat["answerReview"]>>
type AnswerQuestionArgs = Parameters<ClientChat["answerQuestion"]>
type AnswerQuestionResult = Awaited<ReturnType<ClientChat["answerQuestion"]>>
type AnswerBehaviour = (
  normal: () => AnswerResult,
  args: AnswerArgs,
) => Promise<AnswerResult>
type Call =
  | { readonly method: "answer"; readonly args: AnswerArgs }
  | { readonly method: "answerQuestion"; readonly args: AnswerQuestionArgs }
  | {
      readonly method: Exclude<Method, "answer" | "answerQuestion">
      readonly args: readonly unknown[]
    }

/** How one call is answered instead: given the normal answer, the promise to return. */
type Behaviour = (normal: () => unknown) => Promise<unknown>

export interface Deferred<T> {
  readonly promise: Promise<T>
  resolve(value: T): void
  reject(error: unknown): void
}

export function deferred<T = void>(): Deferred<T> {
  let resolve!: (value: T) => void
  let reject!: (error: unknown) => void
  const promise = new Promise<T>((ok, fail) => {
    resolve = ok
    reject = fail
  })
  return { promise, resolve, reject }
}

/** A list row: what a list frame says of one conversation. */
export function row(
  conversationId: string,
  change: Partial<SessionSummary> = {},
): SessionSummary {
  return {
    sessionId: conversationId,
    title: `Title of ${Object.entries(gatewayConversationIds).find(([, id]) => id === conversationId)?.[0] ?? conversationId}`,
    preview: "Last said",
    createdAtMs: 1_000,
    updatedAtMs: 2_000,
    running: false,
    archived: false,
    ...change,
  }
}

/**
 * A note somebody left in a conversation, as a view lists it: a note the
 * owner left from the desktop, only to be read, unless changed. A view
 * carries it in `notes` (`view(id, { notes: [note("n1")] })`).
 */
export function note(
  messageId: string,
  change: Partial<SessionView["notes"][number]> = {},
): SessionView["notes"][number] {
  return {
    messageId,
    text: `Note ${messageId}`,
    acceptedAtMs: 1_500,
    delivery: "record_only",
    deliveryState: "recorded",
    author: { kind: "owner", surface: "desktop" },
    ...change,
  }
}

/**
 * What a review or question shows, its key optional: a fake view lists it
 * under the key it makes for it (`reviewKey`, `questionKey`).
 */
export type Unkeyed<T extends { reviewId: string } | { questionSetId: string }> = Omit<
  T,
  "reviewId" | "questionSetId"
> &
  Partial<Pick<T, keyof T & ("reviewId" | "questionSetId")>>

/** The gateway's time each fake view is stamped with, unless changed. */
export const GATEWAY_NOW_MS = 1_700_000_000_000

/** A conversation view: what a view frame says, empty unless changed. */
/**
 * The key a fake view lists `permission` under: the same for the same
 * execution and review, so a test can name the approval before the view.
 */
export function reviewKey(permission: Unkeyed<SessionPermission>): string {
  return keyOf([permission.turnId, permission.permissionId])
}

/** 32 hex digits, the same for the same `seed`. */
function keyOf(seed: readonly string[]): string {
  let key = ""
  for (const start of [0x811c9dc5, 0x01000193, 0x2545f491, 0x9e3779b9]) {
    let hash = start
    for (const char of JSON.stringify(seed))
      hash = Math.imul(hash ^ char.charCodeAt(0), 0x01000193) >>> 0
    key += hash.toString(16).padStart(8, "0")
  }
  return key
}

/**
 * The key a fake view lists `question` under unless it names its own: the
 * same for the same execution and ask, so a test can name it before the view.
 */
export function questionKey(
  question: Pick<SessionQuestion, "turnId" | "questionId">,
): string {
  return keyOf(["question", question.turnId, question.questionId])
}

/** How a fake view lists `question`. */
export function questionEntry(question: Unkeyed<SessionQuestion>): SessionQuestionEntry {
  return {
    questionSetId: question.questionSetId ?? questionKey(question),
    message: clipped(question.message, viewEntryBounds.messageBytes),
  }
}

/** All the question a fake view lists under `key` asks. */
export function shownQuestion(key: string): SessionQuestion | undefined {
  return shownQuestions.get(key)
}

/** How a fake view lists `permission`. */
export function reviewEntry(permission: Unkeyed<SessionPermission>): SessionReviewEntry {
  return {
    reviewId: reviewKey(permission),
    origin: permission.origin.kind,
    toolName: clipped(permission.toolName, viewEntryBounds.toolNameBytes),
  }
}

/**
 * The start of `text` whose JSON encoding fits `max` UTF-8 bytes, cut between
 * characters: what the gateway lists in an entry (`projection.rs`,
 * `clipped_encoded`).
 */
function clipped(text: string, max: number): string {
  const encoder = new TextEncoder()
  let end = 0
  let bytes = 0
  for (const character of text) {
    // The quotes JSON wraps one character in are not the text's.
    bytes += encoder.encode(JSON.stringify(character)).byteLength - 2
    if (bytes > max) break
    end += character.length
  }
  return text.slice(0, end)
}

// Every review a fake view was built with, by its key: what any fake
// gateway's `permissionReview` answers with while a view lists it.
const shownReviews = new Map<string, SessionPermission>()
// And every question, which `questionReview` answers with.
const shownQuestions = new Map<string, SessionQuestion>()

/**
 * A gateway view. Its `permissions` may be what each review shows, and its
 * `questions` all each question asks: the view lists each by its key, and
 * `permissionReview` or `questionReview` answers with it.
 */
export function view(
  conversationId: string,
  {
    permissions = [],
    questions = [],
    ...change
  }: Omit<Partial<SessionView>, "permissions" | "questions"> & {
    permissions?: readonly (SessionReviewEntry | Unkeyed<SessionPermission>)[]
    questions?: readonly (SessionQuestionEntry | Unkeyed<SessionQuestion>)[]
  } = {},
): SessionView {
  const entries = permissions.map((listed) => {
    if (!("permissionId" in listed)) return listed
    const entry = reviewEntry(listed)
    shownReviews.set(entry.reviewId, { ...listed, reviewId: entry.reviewId })
    return entry
  })
  const asked = questions.map((listed) => {
    if (!("questionId" in listed)) return listed
    const entry = questionEntry(listed)
    shownQuestions.set(entry.questionSetId, {
      ...listed,
      questionSetId: entry.questionSetId,
    })
    return entry
  })
  return {
    permissions: entries,
    questions: asked,
    sessionId: conversationId,
    revision: "r1",
    serverNowMs: GATEWAY_NOW_MS,
    messages: [],
    pending: [],
    tools: [],
    artifacts: [],
    notes: [],
    unreadable: [],
    unreadableTruncated: false,
    handoffs: [],
    capabilities: {
      queue: true,
      steer: true,
      resume: true,
      permissions: true,
      imageInput: false,
      agentFeatures: {
        permissionDenial: "supported_for_offered_permission_reviews",
        nativeHookSuppression: "unknown",
        nativeHooks: "off",
        compactionReporting: "unsupported_not_implemented",
        modelSwitchReporting: "unsupported_not_implemented",
        permissionDeferral: "unsupported_not_implemented",
        elicitationForwarding: "unknown",
        preToolPolicy: "unknown",
        policyEndTurn: "unknown",
        policyCloseAgentSession: "unknown",
        incomingElicitation: "unknown",
      },
    },
    lifecycle: { phase: "attached" },
    truncated: false,
    earlier: false,
    queueComplete: true,
    transcriptState: "complete",
    title: null,
    approvalMode: "ask",
    approvalModes: [{ id: "ask", name: "Ask", description: "Ask before tools." }],
    agent: change.runtime?.agent ?? "unselected",
    model: "unselected",
    ...change,
    artifactsTotal: change.artifactsTotal ?? change.artifacts?.length ?? 0,
  }
}

export interface FakeGateway {
  readonly client: FakeGatewayClient
  /** Every call made, in order. */
  readonly calls: Call[]
  /** Each window the client was told, newest last, with its revision; `undefined` withdrew it. */
  readonly windows: { revision: number; window: WorkspaceWindow | undefined }[]
  readonly windowAnswers: WindowAnswerParams[]
  readonly rows: Map<string, SessionSummary>
  readonly views: Map<string, SessionView>
  /**
   * Each conversation's turns before the first its view lists, oldest
   * first, whole. `readEarlier` answers two at a time, nearest the point.
   */
  readonly earlier: Map<string, readonly SessionView["messages"][number][]>
  /**
   * The execution each conversation's peek says is active, which a stop
   * names. Apart from the views on purpose: a view's message can still say
   * running after its turn stopped.
   */
  readonly active: Map<string, string>
  /**
   * What each waiting review shows, by the key its view lists it under, that
   * `permissionReview` answers with, as the review's live owner holds it.
   */
  readonly reviews: Map<string, Unkeyed<SessionPermission>>
  readonly channels: {
    readonly requestId: string
    readonly params: ProjectsCreateParams
    readonly channel: WireChannel
  }[]
  sharedSessionIds: string[] | null
  sharedCanBeRead: boolean
  firstListParts: number | null
  firstListRest: Promise<void> | null
  channelsPerPage: number | null
  agentsCatalog: AgentsListResult
  /** The next call of `method` is answered by `behaviour` instead. */
  once(method: Exclude<Method, "answer">, behaviour: Behaviour): void
  /** Answer the next review with its captured SDK arguments, rather than a global last call. */
  onceAnswer(behaviour: AnswerBehaviour): void
  publish(conversationId: string): void
  incarnation: string
  publishList(): void
  endView(conversationId: string, end: ViewEnd): void
  tellList(...parts: Part<SessionsListFollowed>[]): void
  endList(end: Ending<unknown>): void
  followedLists(): number
  endAgents(again: boolean): void
  followedAgents(): number
  live(target: string): number
  setState(state: ConnectionState): void
  /** Delivers a server push to the handlers registered on the client. A push with no handler is dropped. */
  publishEvent(event: string, payload: unknown): void
  readonly profiles: TeamProfile[]
  readonly profileBindings: Map<string, string>
  createChannel(params: ProjectsCreateParams): Promise<WireChannel>
  readonly closed: () => boolean
  readonly count: (method: Method) => number
  readonly chatSignals: readonly (AbortSignal | undefined)[]
}

type TeamProfile = AgentProfilesListResult["items"][number]

type ViewEnd =
  | { readonly again: true; readonly code?: string }
  | { readonly again: false; readonly code: string }
  | { readonly again: false; readonly error: unknown }

const refusedForGood = new Set([
  "session_deleted",
  "session_not_found",
  "session_unreadable",
  "not_supported",
  "session_setup_changed",
  "not_allowed",
  "invalid_request",
])

export function fakeGateway(
  options: {
    /**
     * The gateway's own clock. When given, each view frame is stamped with it
     * as it is sent, as the gateway stamps each read; otherwise a view is sent
     * with the `serverNowMs` it was stored with.
     */
    readonly now?: () => number
  } = {},
): FakeGateway {
  const calls: FakeGateway["calls"] = []
  const chatSignals: (AbortSignal | undefined)[] = []
  const windows: FakeGateway["windows"] = []
  const windowAnswers: FakeGateway["windowAnswers"] = []
  const rows = new Map<string, SessionSummary>()
  const views = new Map<string, SessionView>()
  const earlier: FakeGateway["earlier"] = new Map()
  const active = new Map<string, string>()
  const reviews = new Map<string, SessionPermission>()
  const channels: FakeGateway["channels"] = []
  const profiles: TeamProfile[] = []
  const profileBindings = new Map<string, string>()
  const overrides = new Map<Exclude<Method, "answer">, Behaviour[]>()
  const answerOverrides: AnswerBehaviour[] = []
  const observers = new Set<(state: ConnectionState) => void>()
  const eventListeners = new Map<string, Set<(payload: unknown) => void>>()
  const publish = (event: string, payload: unknown) => {
    const handlers = eventListeners.get(event)
    if (!handlers) return
    for (const handler of [...handlers]) handler(payload)
  }
  const positions = new Map<string, number>()
  type ViewLink = FakeFollowGateway<SessionViewFollowed, unknown>
  const viewLinks = new Map<ViewLink, string>()
  let state: ConnectionState = { status: "connected" }
  let closed = false
  const fake = {
    incarnation: "history-1",
    // `null` omits the field. An array, including an empty one, is the
    // shared membership the list claims.
    sharedSessionIds: null as string[] | null,
    sharedCanBeRead: true,
    firstListParts: null as number | null,
    firstListRest: null as Promise<void> | null,
    channelsPerPage: null as number | null,
    get agentsCatalog() {
      return agentsCatalog
    },
    set agentsCatalog(listing: AgentsListResult) {
      agentsCatalog = listing
      for (const link of agentLinks) tellAgents(link)
    },
  }
  let agentsCatalog: AgentsListResult = {
    items: [
      {
        agent: "fixture",
        defaultModel: "unlisted",
        models: [],
        launchSource: "default",
      },
    ],
    defaultAgent: "fixture",
    nativeHooks: Object.fromEntries(
      Object.values(NativeHooksAgent).map((agent) => [agent, "off"]),
    ) as Record<NativeHooksAgent, "off">,
    launchSources: [],
    runtimes: [],
    catalog: { revision: 1, source: "baseline", overrideState: "none" },
    snapshotId: 1,
    gatewayEpoch: "0123456789abcdef0123456789abcdef",
  } as AgentsListResult
  const listed = (): SessionsListFollowed[] => {
    const all = [...rows.values()]
    const shared = new Set(fake.sharedSessionIds)
    return [
      {
        live: {
          part: 0,
          of: 1,
          serverNowMs: options.now ? options.now() : GATEWAY_NOW_MS,
          sessions: all.map(doing).filter(busy),
        },
      },
      {
        shared: {
          part: 0,
          of: 1,
          complete: fake.sharedCanBeRead,
          sessions: all.filter((row) => shared.has(row.sessionId)),
        },
      },
      { rows: all.filter((row) => !shared.has(row.sessionId)).map(stored) },
    ]
  }

  const answer = <T>(
    method: Exclude<Method, "answer" | "answerQuestion">,
    args: readonly unknown[],
    normal: () => T,
  ): Promise<T> => {
    calls.push({ method, args })
    const behaviour = overrides.get(method)?.shift()
    return (behaviour ? behaviour(normal) : Promise.resolve().then(normal)) as Promise<T>
  }
  const refuse =
    (method: Method) =>
    (cause: unknown): never => {
      if (cause instanceof TypeError || cause instanceof Refusal) throw cause
      if (cause instanceof CallFailed) throw cause
      const isRead = reads.has(method)
      if (!(cause instanceof NessaRpcError))
        throw new CallFailed(method, "lost", isRead ? "no" : "unknown", { cause })
      throw new Refusal(
        method,
        cause.code,
        isRead ? "no" : (cause.applied ?? "unknown"),
        {
          message: cause.code,
          listed: true,
          details: cause.details,
          cause,
        },
      )
    }
  const asked: typeof answer = (method, args, normal) =>
    answer(method, args, normal).catch(refuse(method))
  const notFound = (): never => {
    throw new NessaRpcError("session_not_found", "No such conversation")
  }
  const sendView = (link: ViewLink) =>
    later(() => {
      const conversationId = viewLinks.get(link)
      const held = conversationId === undefined ? undefined : views.get(conversationId)
      if (conversationId === undefined || held === undefined) return
      link.tell({
        whole: true,
        change: {
          cursor: {
            incarnation: fake.incarnation,
            position: String(positions.get(conversationId) ?? 1),
          },
          view: options.now ? { ...held, serverNowMs: options.now() } : held,
        },
      })
    })
  const viewEnding = (end: ViewEnd): Ending<unknown> => {
    if ("error" in end) return { again: false, refusal: end.error }
    const { again, code } = end
    return again
      ? { again, ...(code !== undefined && { code }) }
      : {
          again,
          refusal: new Refusal(ProductMethod.SessionsFollowView, code, "no", {
            message: code,
            listed: true,
          }),
        }
  }
  const endingOf = (error: unknown): Ending<unknown> => {
    const code = error instanceof NessaRpcError ? error.code : undefined
    if (code === undefined) return { again: false, refusal: error }
    return viewEnding(
      refusedForGood.has(code) ? { again: false, code } : { again: true, code },
    )
  }
  const viewLink = (conversationId: string): ViewLink => {
    const link: ViewLink = new FakeFollowGateway(state.status === "connected")
    if (state.status === "closed")
      link.giveUp(new CallFailed("follow", "not_connected", "no"))
    link.whenOpened = () => {
      const open = link.newest()
      answer("followView", [conversationId], () => {
        if (!views.has(conversationId)) notFound()
        sendView(link)
      }).catch((error: unknown) => {
        if (link.newest() !== open) return
        link.end(endingOf(error))
      })
    }
    viewLinks.set(link, conversationId)
    return link
  }
  const everyLink = () => [...agentLinks, ...listLinks, ...viewLinks.keys()]
  const soon = (run: () => void) => {
    let over = false
    void Promise.resolve().then(() => {
      if (!over) run()
    })
    return () => {
      over = true
    }
  }
  const followTiming = {
    after: (_ms: number, run: () => void) => soon(run),
    chance: () => 0,
  }
  const linkTo = <Change>(
    links: Set<FakeFollowGateway<Change, unknown>>,
    method: "followAgents" | "followList",
    args: readonly unknown[],
    told: (link: FakeFollowGateway<Change, unknown>) => void,
  ): FakeFollowGateway<Change, unknown> => {
    const link = new FakeFollowGateway<Change, unknown>(state.status === "connected")
    if (state.status === "closed")
      link.giveUp(new CallFailed("follow", "not_connected", "no"))
    link.whenOpened = () => {
      const open = link.newest()
      answer(method, args, () => told(link)).catch((error: unknown) => {
        if (link.newest() === open) link.end(endingOf(error))
      })
    }
    links.add(link)
    return link
  }
  const later = (run: () => void) =>
    void Promise.resolve()
      .then(() => undefined)
      .then(run)
  const agentLinks = new Set<FakeFollowGateway<AgentsListResult, unknown>>()
  const tellAgents = (link: FakeFollowGateway<AgentsListResult, unknown>) =>
    later(() => link.tell({ whole: true, change: agentsCatalog }))
  type ListLink = FakeFollowGateway<SessionsListFollowed, unknown>
  const listLinks = new Set<ListLink>()
  const tellWhole = (link: ListLink) => {
    const changes = listed()
    link.tell(
      ...changes.map((change, at) => ({
        ...(at === 0 ? { whole: true } : {}),
        change,
        ...(at < changes.length - 1 ? { more: true } : {}),
      })),
    )
  }
  const tellList = (link: ListLink) => later(() => tellWhole(link))
  const tellFirstList = (link: ListLink) =>
    later(() => {
      const size = fake.firstListParts
      if (size === null) return tellWhole(link)
      const newest = [...rows.values()].sort(
        (left, right) => right.updatedAtMs - left.updatedAtMs,
      )
      link.tell({ whole: true, more: true, change: listed()[0] })
      for (let from = 0; from + size < newest.length; from += size)
        link.tell({
          more: true,
          change: { rows: newest.slice(from, from + size).map(stored) },
        })
      const open = link.newest()
      void (fake.firstListRest ?? Promise.resolve()).then(() => {
        if (link.newest() === open) tellWhole(link)
      })
    })
  const createChannel = (params: ProjectsCreateParams) =>
    answer("createChannel", [params], () => {
      const held = channels.find((entry) => entry.requestId === params.requestId)
      if (held) return held.channel
      const channelId = `ch_${"a".repeat(9)}${"abcdefghijklmnopqrstuvwxyz234567"[channels.length % 32]}`
      const channel: WireChannel = {
        projectId: channelId,
        owner: params.owner ?? { kind: "person", id: "person" },
        name: params.name,
        folder: params.folder ?? `/data/channels/${channelId}`,
        folderMade: params.folder === undefined,
        agent: params.agent,
        model: params.model,
        approvalMode: params.approvalMode ?? "ask",
        notes: params.notes ?? "",
        coordinatorSessionId: null,
        coordinatorOn: params.coordinator ?? true,
        place: { revision: 0, homeBox: null, twins: [] },
        twinOf: null,
        createdAtMs: channels.length + 1,
      }
      channels.push({ requestId: params.requestId, params, channel })
      return channel
    }) as Promise<WireChannel>
  const stopActive = (conversationId: string, executionId: string) =>
    asked("stop", [conversationId, executionId], () => {
      active.delete(conversationId)
      const current = views.get(conversationId)
      if (current)
        views.set(conversationId, {
          ...current,
          messages: current.messages.map((turn) =>
            turn.turnId === executionId ? { ...turn, status: "cancelled" } : turn,
          ),
          permissions: current.permissions.filter(
            (entry) => reviews.get(entry.reviewId)?.turnId !== executionId,
          ),
          questions: current.questions.filter(
            (asked) => shownQuestions.get(asked.questionSetId)?.turnId !== executionId,
          ),
        })
      return { requestId: "stop", stage: "accepted" as const }
    })
  const client: FakeGatewayClient = {
    chat: {
      send: async (prepared, { signal, ...options } = {}) => {
        chatSignals.push(signal)
        preparedSubmissionFields(prepared)
        return asked(
          "send",
          [
            prepared.sessionId,
            prepared.text,
            prepared.attachments,
            prepared.files,
            {
              turnId: prepared.turnId,
              requestId: prepared.requestId,
              ...(prepared.ifAskId ? { ifAskId: prepared.ifAskId } : {}),
              ...(prepared.returnsAsk ? { returnsAsk: true as const } : {}),
              ...(prepared.followUpOf === undefined
                ? {}
                : { followUpOf: prepared.followUpOf }),
              ifSelection: prepared.ifSelection,
              // Named only when the message carries other files.
              ...(prepared.uploads.length ? { uploads: prepared.uploads } : {}),
              ...(prepared.mode === "steering" ? { mode: "steering" } : {}),
            },
            // Recorded only when given, so a plain send's arguments stay as they were.
            ...(options.waitsOnWorkspace ? [options] : []),
          ],
          () => ({
            conversationId: prepared.sessionId,
            target: prepared.target,
            executionId: prepared.turnId,
            disposition: "queued",
            requestId: prepared.requestId,
          }),
        ) as never
      },
      answerReview: (...args) => {
        calls.push({ method: "answer", args })
        const normal = (): AnswerResult => ({ requestId: "answer", applied: true })
        const behaviour = answerOverrides.shift()
        return (
          behaviour ? behaviour(normal, args) : Promise.resolve().then(normal)
        ).catch(refuse("answer"))
      },
      readReview: ({ sessionId: conversationId, reviewId: key }, options) =>
        asked("permissionReview", [conversationId, key, options], () => {
          const review = reviews.get(key) ?? shownReviews.get(key)
          const listed = views
            .get(conversationId)
            ?.permissions.some((entry) => entry.reviewId === key)
          if (review === undefined || !listed)
            throw new NessaRpcError("stale_permission", "No such review is waiting")
          return { ...review, reviewId: key }
        }) as never,
      readQuestion: ({ sessionId: conversationId, questionSetId: key }, options) =>
        asked("questionReview", [conversationId, key, options], () => {
          const question = shownQuestions.get(key)
          const listed = views
            .get(conversationId)
            ?.questions.some((entry) => entry.questionSetId === key)
          if (question === undefined || !listed)
            throw new NessaRpcError("stale_permission", "No such question is waiting")
          return question
        }) as never,
      answerQuestion: (...args) => {
        calls.push({ method: "answerQuestion", args })
        const normal = (): AnswerQuestionResult => {
          const [target] = args
          const current = views.get(target.sessionId)
          if (current)
            views.set(target.sessionId, {
              ...current,
              questions: current.questions.filter(
                (question) => question.questionSetId !== target.questionSetId,
              ),
            })
          return { requestId: "answer-question", applied: true }
        }
        const behaviour = overrides.get("answerQuestion")?.shift()
        return (behaviour ? behaviour(normal) : Promise.resolve().then(normal)).catch(
          refuse("answerQuestion"),
        ) as never
      },
      setModel: ({ sessionId: id, model, agent }, { requestId }) =>
        asked("setModel", [id, model, { requestId, agent }], () => {
          const current = views.get(id)
          if (current)
            views.set(id, {
              ...current,
              model,
              runtime: current.runtime && { ...current.runtime, model },
            })
          return {
            requestId,
            model,
            approvalMode: current?.approvalMode ?? "ask",
            effect: "nextTurn",
          }
        }) as never,
      // As the gateway: the conversation carries on under the agent and
      // model asked for, and its view lists the switch after its last turn.
      setAgent: ({ sessionId: id, agent, model }, { requestId }) =>
        asked("switchAgent", [id, agent, model, { requestId }], () => {
          const current = views.get(id)
          if (!current) return { requestId, applied: false }
          const last = current.messages.at(-1)?.turnId
          views.set(id, {
            ...current,
            model,
            handoffs: [
              ...current.handoffs,
              {
                handoffId: `switch-${requestId}`,
                kind: "switch",
                atMs: current.serverNowMs,
                ...(last === undefined ? {} : { afterTurnId: last }),
                from: {
                  agent: current.agent,
                  model: current.model ?? "",
                },
                to: { agent, model },
              },
            ],
            agent,
            runtime: current.runtime && { ...current.runtime, agent, model },
          })
          return { requestId, applied: true, approvalMode: current.approvalMode }
        }) as never,
      addNote: ({ sessionId: conversationId, text, delivery }, { requestId, signal }) => {
        chatSignals.push(signal)
        return asked("message", [conversationId, text, delivery, { requestId }], () => ({
          requestId,
        })) as never
      },
    },
    agents: {
      follow: (options) =>
        following(
          linkTo(agentLinks, "followAgents", [], tellAgents),
          followTiming,
          options,
        ),
      list: () => asked("listAgents", [], () => fake.agentsCatalog),
    },
    projects: {
      list: ({ after } = {}) =>
        asked("listChannels", after === undefined ? [] : [after], () => {
          const every = channels.map((held) => held.channel)
          const from = every.findIndex((channel) => channel.projectId === after) + 1
          const page = every.slice(from, from + (fake.channelsPerPage ?? every.length))
          const complete = from + page.length >= every.length
          return {
            items: page,
            complete,
            ...(complete ? {} : { next: page.at(-1)?.projectId }),
          }
        }),
    },
    connection: {
      setGatewayAutoContinue: ({ enabled }) =>
        asked("setUsageLimitAutoContinue", [enabled], () => {
          for (const [id, current] of views)
            views.set(id, { ...current, usageLimitAutoContinue: enabled })
          return { requestId: "usage-limit", enabled }
        }),
    },
    organization: {
      listAgentProfiles: (target = {}) =>
        asked("profilesFor", [target], () => ({
          revision: 1,
          items: [...profiles],
          ...(target.sessionId !== undefined && profileBindings.has(target.sessionId)
            ? { sessionProfileId: profileBindings.get(target.sessionId) }
            : {}),
        })),
    },
    sessions: {
      followView: clientFollows({
        follow: ({ params }, options) =>
          following(
            viewLink(String((params as { sessionId?: unknown }).sessionId)),
            followTiming,
            options,
          ) as never,
      }).sessions.followView,
      followList: (what = {}, options) =>
        following(
          linkTo(listLinks, "followList", [what], tellFirstList),
          followTiming,
          options,
        ),
      beginAttachmentUpload: ({ sessionId: conversationId, ...file }) =>
        answer("attachmentBegin", [conversationId, file], () => {
          if (!views.has(conversationId)) notFound()
          return {
            requestId: "begin",
            state: "upload_required" as const,
            ticket: `ticket:${file.digest}`,
            expiresAtMs: Number.MAX_SAFE_INTEGER,
            digest: null,
            mediaType: null,
            size: null,
          }
        }) as never,
      create: (options) =>
        asked("create", [options], () => {
          const conversationId = options?.sessionId ?? ""
          if (!views.has(conversationId))
            views.set(
              conversationId,
              view(conversationId, {
                revision: "created",
                ...(options?.approvalMode ? { approvalMode: options.approvalMode } : {}),
              }),
            )
          return { sessionId: conversationId }
        }),
      stopTurn: (target) => {
        if (active.get(target.sessionId) === target.turnId)
          return stopActive(target.sessionId, target.turnId)
        return asked("withdraw", [target], () => {
          const current = views.get(target.sessionId)
          if (current)
            views.set(target.sessionId, {
              ...current,
              messages: current.messages.map((turn) =>
                turn.turnId === target.turnId ? { ...turn, status: "cancelled" } : turn,
              ),
              pending: current.pending.filter(
                (waiting) => waiting.turnId !== target.turnId,
              ),
            })
          return { requestId: "withdraw", stage: "accepted" }
        })
      },
      getActiveTurn: ({ sessionId: conversationId }) =>
        asked("peek", [conversationId], () => ({
          sessionId: conversationId,
          turnId: active.get(conversationId) ?? null,
        })),
      getEarlier: ({
        sessionId: id,
        before: point,
        beforeTurn,
        after: from,
        fromTurn,
      }) => {
        const before = beforeTurn ?? point
        const after = fromTurn ?? from
        return asked("readEarlier", [id, before, after], () => {
          const turns = [...(earlier.get(id) ?? []), ...(views.get(id)?.messages ?? [])]
          const at = (point: { turnId: string } | number) =>
            turns.findIndex((turn) =>
              typeof point === "number"
                ? turn.turn === point
                : turn.turnId === point.turnId,
            )
          if (before === undefined) throw new NessaRpcError("invalid_request", "No point")
          const end = at(before)
          const from = after === undefined ? 0 : at(after)
          if (end < 0 || from < 0)
            throw new NessaRpcError("invalid_request", "No such point")
          const start = Math.max(from, end - 2)
          return {
            sessionId: id,
            messages: turns.slice(start, end),
            tools: [],
            handoffs: [],
            more: start > from,
            truncated: false,
          }
        })
      },
      fork: ({ sourceSessionId: sourceId, ...options }) =>
        asked("fork", [sourceId, options], () => {
          const conversationId = options?.sessionId ?? ""
          const source = views.get(sourceId) ?? view(sourceId)
          if (!views.has(conversationId))
            views.set(conversationId, {
              ...view(conversationId, { revision: "forked" }),
              model: source.model,
              approvalMode: source.approvalMode,
              title: source.title,
              handoffs: [
                {
                  handoffId: `fork-${conversationId}`,
                  kind: "fork",
                  atMs: source.serverNowMs,
                  turns: source.messages.map((turn) => ({
                    ...(turn.userText ? { said: turn.userText } : {}),
                    ...(turnReply(turn) ? { reply: turnReply(turn) } : {}),
                  })),
                },
              ],
            })
          const row = rows.get(sourceId)
          if (row && !rows.has(conversationId))
            rows.set(conversationId, { ...row, sessionId: conversationId })
          return { sessionId: conversationId }
        }) as never,
      setApprovalMode: ({ sessionId: conversationId, mode }) =>
        asked("setApprovalMode", [conversationId, mode], () => {
          const current = views.get(conversationId)
          if (current) views.set(conversationId, { ...current, approvalMode: mode })
          return { requestId: "set-approval-mode", mode }
        }) as never,
      startFresh: () =>
        Promise.reject(new Error("Starting fresh is not in this fixture")),
      getIdentity: ({ sessionId: conversationId }) =>
        asked("whoami", [conversationId], () => ({})) as never,
      setProfile: (
        { sessionId: conversationId, profileId, ifUnbound = false },
        options,
      ) =>
        asked(
          "setProfile",
          [conversationId, profileId, { ...options, ifUnbound }],
          () => {
            const bound = profileBindings.get(conversationId)
            const applied = bound !== profileId && (!ifUnbound || bound === undefined)
            if (applied) profileBindings.set(conversationId, profileId)
            return { applied }
          },
        ) as never,
      archive: ({ sessionId: conversationId }) =>
        asked("archive", [conversationId], () => {
          rows.delete(conversationId)
          return { requestId: "archive", applied: true }
        }),
      setCompanion: ({ sessionId: conversationId, ...companion }) =>
        asked("setCompanion", [conversationId, companion], () => {
          const view = views.get(conversationId)
          if (view)
            views.set(conversationId, {
              ...view,
              companions: [...(view.companions ?? []), companion],
            })
          return { requestId: "set", applied: true }
        }) as never,
      removeCompanion: ({ sessionId: conversationId, pluginId, view: name }) =>
        asked("removeCompanion", [conversationId, pluginId, name], () => {
          const view = views.get(conversationId)
          const left = view?.companions?.filter(
            (each) => each.pluginId !== pluginId || each.view !== name,
          )
          if (view) views.set(conversationId, { ...view, companions: left })
          return { requestId: "remove", applied: true }
        }) as never,
      rename: ({ sessionId: conversationId, title }) =>
        asked("rename", [conversationId, title], () => {
          const row = rows.get(conversationId)
          if (!row || row.title === title) return { requestId: "rename", applied: false }
          rows.set(conversationId, { ...row, title })
          const view = views.get(conversationId)
          if (view) views.set(conversationId, { ...view, title })
          return { requestId: "rename", applied: true }
        }) as never,
      delete: ({ sessionId: conversationId }, options) =>
        asked("delete", [conversationId, options], () => {
          rows.delete(conversationId)
          return { requestId: "delete", applied: true }
        }),
    },
    window: {
      ...fakeTerminals((event, payload) => publish(event, payload)),
      publish: async ({ revision, window }) => {
        const held = windows.at(-1)?.revision ?? -1
        if (revision >= held) windows.push({ revision, window })
        return { revision: Math.max(revision, held), applied: revision >= held }
      },
      openPreview: async ({ sessionId: conversationId, port }) => ({
        ticket: `preview:${conversationId}:${port}`,
      }),
      answer: async (answer) => {
        windowAnswers.push(answer)
        return { settled: true }
      },
    },
    files: {
      upload: ({ ticket, ...file }) =>
        answer("attachmentUpload", [ticket, file], () => ({
          digest: ticket.slice("ticket:".length),
          mediaType: file.mediaType,
          size: file.bytes.size,
        })) as never,
    },
    get connectionState() {
      return state
    },
    onConnectionStateChange(handler) {
      observers.add(handler)
      return () => observers.delete(handler)
    },
    on(event: string, handler: (payload: never) => void) {
      const handlers = eventListeners.get(event) ?? new Set()
      handlers.add(handler as (payload: unknown) => void)
      eventListeners.set(event, handlers)
      return () => {
        handlers.delete(handler as (payload: unknown) => void)
      }
    },
    close() {
      closed = true
      for (const link of everyLink())
        link.giveUp(new CallFailed("follow", "not_connected", "no"))
    },
  }
  return Object.assign(fake, {
    client,
    calls,
    profiles,
    profileBindings,
    windows,
    windowAnswers,
    rows,
    views,
    earlier,
    active,
    reviews,
    channels,
    createChannel,
    once(method: Exclude<Method, "answer">, behaviour: Behaviour) {
      overrides.set(method, [...(overrides.get(method) ?? []), behaviour])
    },
    onceAnswer(behaviour: AnswerBehaviour) {
      answerOverrides.push(behaviour)
    },
    publish(conversationId: string) {
      positions.set(conversationId, (positions.get(conversationId) ?? 1) + 1)
      for (const [link, target] of viewLinks)
        if (target === conversationId) sendView(link)
    },
    publishList() {
      for (const link of listLinks) tellList(link)
    },
    endView(conversationId: string, end: ViewEnd) {
      for (const [link, target] of viewLinks)
        if (target === conversationId) link.end(viewEnding(end))
    },
    tellList(...parts: Part<SessionsListFollowed>[]) {
      for (const link of listLinks) link.tell(...parts)
    },
    endList(end: Ending<unknown>) {
      for (const link of listLinks) link.end(end)
    },
    followedLists: () =>
      [...listLinks].reduce((held, link) => held + link.served.size, 0),
    endAgents(again: boolean) {
      const end = again ? { again } : viewEnding({ again, code: "not_allowed" })
      for (const link of agentLinks) link.end(end)
    },
    followedAgents: () =>
      [...agentLinks].reduce((held, link) => held + link.served.size, 0),
    live: (target: string) =>
      [...viewLinks].reduce(
        (held, [link, conversationId]) =>
          held + (conversationId === target ? link.served.size : 0),
        0,
      ),
    setState(next: ConnectionState) {
      state = next
      for (const link of everyLink())
        if (next.status === "closed")
          link.giveUp(new CallFailed("follow", "not_connected", "no"))
        else link.connect(next.status === "connected")
      for (const observer of [...observers]) observer(next)
    },
    publishEvent: publish,
    closed: () => closed,
    chatSignals,
    count: (method: Method) => calls.filter((call) => call.method === method).length,
  })
}

/**
 * Terminals as the gateway keeps them, with a pretend shell: an attached view
 * is sent a prompt, what is typed is echoed, and Enter answers a line. It
 * speaks the runtime's protocol, so a view draws it as it draws a real one.
 */
function fakeTerminals(
  publish: (event: string, payload: unknown) => void,
): TerminalCalls {
  const terminals: TerminalSummary[] = []
  const screens = new Map<
    string,
    { lines: string[]; typed: string; views: Map<string, number> }
  >()
  let next = 0
  const listed = () => publish("terminals.listChanged", { terminals: [...terminals] })
  const paint = (terminalId: string, viewId: string, cols: number, rows: number) => {
    const screen = screens.get(terminalId)
    if (!screen) return
    const all = [...screen.lines, `$ ${screen.typed}`].slice(-rows)
    const send = (message: unknown) =>
      publish("terminals.outputAdded", {
        terminalId,
        viewId,
        message: JSON.stringify({ v: 1, ...(message as object) }),
      })
    send({ type: "ready", cols, rows })
    send({
      type: "frame",
      seq: 1,
      cursor: { col: `$ ${screen.typed}`.length, row: all.length - 1, visible: true },
      rows: Array.from({ length: rows }, (_, y) => ({
        y,
        cells: [...(all[y] ?? "")].map((char) => [char, 1, 0]),
      })),
      total: all.length,
    })
  }
  const repaint = (terminalId: string) => {
    for (const [viewId, size] of screens.get(terminalId)?.views ?? [])
      paint(terminalId, viewId, size >> 16, size & 0xffff)
  }
  return {
    openTerminal: (params, options) => {
      const requestId = options?.requestId ?? `terminal-${next}`
      const known = terminals.find((terminal) => terminal.ofRequestId === requestId)
      if (known) return Promise.resolve({ terminal: known })
      next += 1
      const terminal: TerminalSummary = {
        terminalId: `t_${next.toString(16).padStart(32, "0")}`,
        title: params.command ? (params.command.split("\n")[0] ?? "").trim() : "zsh",
        kind: params.command ? "run" : "shell",
        ...(params.projectId ? { projectId: params.projectId } : {}),
        ...(params.sessionId ? { sessionId: params.sessionId } : {}),
        ofRequestId: requestId,
        folder: "/Users/you/project",
        shell: "/bin/zsh",
        runsOn: "here",
        startedAtMs: Date.now(),
        state: "running",
      }
      terminals.push(terminal)
      screens.set(terminal.terminalId, {
        lines: params.command ? [`$ ${params.command}`] : ["Last login on ttys001"],
        typed: "",
        views: new Map(),
      })
      listed()
      return Promise.resolve({ terminal })
    },
    listTerminals: () => Promise.resolve({ items: [...terminals] }),
    attachTerminal: ({ terminalId, viewId, cols, rows }) => {
      const screen = screens.get(terminalId)
      if (!screen)
        return Promise.reject(new NessaRpcError("terminal_not_found", "No such terminal"))
      screen.views.set(viewId, (cols << 16) | rows)
      paint(terminalId, viewId, cols, rows)
      return Promise.resolve({})
    },
    focusTerminal: () => Promise.resolve({}),
    fitTerminal: ({ terminalId, viewId, cols, rows }) => {
      screens.get(terminalId)?.views.set(viewId, (cols << 16) | rows)
      paint(terminalId, viewId, cols, rows)
      return Promise.resolve({})
    },
    detachTerminal: ({ terminalId, viewId }) => {
      screens.get(terminalId)?.views.delete(viewId)
      return Promise.resolve({})
    },
    writeTerminal: ({ terminalId, data }) => {
      const screen = screens.get(terminalId)
      if (!screen)
        return Promise.reject(new NessaRpcError("terminal_not_found", "No such terminal"))
      for (const char of new TextDecoder().decode(fromBase64(data))) {
        if (char === "\r") {
          screen.lines.push(`$ ${screen.typed}`, `ran: ${screen.typed}`)
          screen.typed = ""
        } else if (char === "\x7f") screen.typed = screen.typed.slice(0, -1)
        else if (char >= " ") screen.typed += char
      }
      repaint(terminalId)
      return Promise.resolve({})
    },
    getTerminalHistory: () => Promise.resolve({}),
    closeTerminal: ({ terminalId }) => {
      const at = terminals.findIndex((terminal) => terminal.terminalId === terminalId)
      if (at < 0)
        return Promise.reject(new NessaRpcError("terminal_not_found", "No such terminal"))
      terminals.splice(at, 1)
      screens.delete(terminalId)
      listed()
      return Promise.resolve({})
    },
    renameTerminal: ({ terminalId, title }) => {
      const at = terminals.findIndex((terminal) => terminal.terminalId === terminalId)
      const found = terminals[at]
      if (!found)
        return Promise.reject(new NessaRpcError("terminal_not_found", "No such terminal"))
      terminals[at] = { ...found, title }
      listed()
      return Promise.resolve({})
    },
  }
}

const stored = ({
  running: _running,
  runningSinceMs: _runningSinceMs,
  plan: _plan,
  questions: _questions,
  ...row
}: SessionSummary) => row

const doing = ({
  sessionId: conversationId,
  running,
  runningSinceMs,
  plan,
  questions,
}: SessionSummary) => ({
  sessionId: conversationId,
  running,
  ...(runningSinceMs === undefined ? {} : { runningSinceMs }),
  ...(plan === undefined ? {} : { plan }),
  ...(questions === undefined ? {} : { questions }),
})

const busy = (one: ReturnType<typeof doing>) =>
  one.running || one.plan !== undefined || one.questions !== undefined
