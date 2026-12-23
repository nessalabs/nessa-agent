/**
 * A gateway client for tests (`gateway-source.test.ts`): conversations held
 * in memory, every call recorded, and any call made to wait, fail, or answer
 * something else — the orderings the adapter's tables on #248 and #702 name.
 * Its subscriptions behave as the gateway's (`docs/design/record-subscriptions.md`):
 * the reply, then a first frame; a frame whenever the test says the stored
 * conversation changed (`publish`, `publishList`); an end when the test says
 * (`end`); and every subscription ended `disconnected` when the connection is
 * lost, as `@nessa/client` does. An open given up on its way (its `signal`)
 * is closed once answered, and the next open of its target waits for that
 * close: the client's own gate (`createSubscriptionGate`), not a copy. For tests, and the browser fixtures of an
 * app's review and of message sync (`verification/desktop/fixtures/`).
 */
import {
  preparedSubmissionFields,
  NessaRpcError,
  ProductMethod,
  createSubscriptionGate,
  following,
  subscriptionLimits,
  viewEntryBounds,
  type AgentsListResult,
  NativeHooksAgent,
  type Channel as WireChannel,
  type ChannelCreateParams,
  type ConnectionState,
  type ConversationApi,
  type ConversationListFollowed,
  type ConversationPermission,
  type ConversationQuestion,
  type ConversationQuestionEntry,
  type ConversationReviewEntry,
  type ConversationSummary,
  type ConversationView,
  type ConversationViewCursor,
  type Subscription,
  type SubscriptionEnd,
  type TerminalApi,
  type TerminalResumeSettings,
  type TerminalSummary,
  type ViewSubscriptionHandlers,
  type WorkspaceAnswerParams,
  type WorkspaceWindow,
} from "@nessa/client/internal"
import type { GatewayClient } from "./gateway-source"
import type {
  Ending,
  Part,
} from "../../../../../packages/nessa-client/src/domain/model/follow"
import { FakeFollowGateway } from "../../../../../packages/nessa-client/src/ports/follow-link-fake"
import type { SharingClient } from "./sharing-gateway"
import type { WindowPublishClient } from "./window-publisher"
import type { WindowCommandClient } from "./window-commands"
import type { TerminalClient } from "./terminal-gateway"
import { wholeAppView } from "../../../installed-apps/model/app-views"

/**
 * The fake's client: the source's, sharing's conversation methods (which
 * reject — no test of the source shares), and the permission-rule calls
 * Settings makes on the same conversation. The workspace adapter never calls
 * those. A window fake still has to answer, because the window's client
 * requires them.
 */
export type FakeGatewayClient = {
  readonly boat: import("@nessa/client/internal").BoatApi
  readonly agent37: import("@nessa/client/internal").Agent37Api
  readonly cloud: import("@nessa/client/internal").CloudApi
  readonly remote: import("@nessa/client/internal").RemoteApi
  readonly replyStyle: import("@nessa/client/internal").ReplyStyleApi
  readonly apps: import("@nessa/client/internal").AppsApi
} & GatewayClient &
  WindowPublishClient &
  WindowCommandClient &
  TerminalClient & {
    on(
      event: "pairing.waiting",
      handler: (payload: import("@nessa/client/internal").PairingWaiting) => void,
    ): () => void
    readonly conversation: GatewayClient["conversation"] &
      SharingClient["conversation"] &
      Pick<
        ConversationApi,
        | "permissionRules"
        | "revokePermissionRule"
        | "decisions"
        | "pauseAutoPick"
        | "decisionHelperSettings"
        | "explainDecision"
        | "decisionLog"
        | "decisionOverview"
        | "projectRules"
        | "changeRule"
        | "setDecisionHelper"
      >
  }

/** The default channel, as the gateway lists it first. */
const defaultChannel: WireChannel = {
  channelId: "default",
  owner: { kind: "person", id: "person" },
  name: "Conversations",
  folder: "/workspace",
  folderMade: false,
  agent: null,
  model: null,
  approvalMode: "ask",
  notes: "",
  coordinatorConversationId: null,
  coordinatorOn: false,
  place: { version: 0, homeBox: null, twins: [] },
  twinOf: null,
  createdAtMs: 0,
}

const notShared = () => Promise.reject(new Error("the fake gateway does not share"))

/** Canonical identities for named test conversations; display names stay separate. */
export const gatewayConversationIds = {
  a: "00000000-0000-4000-8000-000000000001",
  b: "00000000-0000-4000-8000-000000000002",
  s: "00000000-0000-4000-8000-000000000003",
  fast: "00000000-0000-4000-8000-000000000004",
  slow: "00000000-0000-4000-8000-000000000005",
} as const

type Method =
  | "subscribe"
  | "followList"
  | "followAgents"
  | "unsubscribe"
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
  | "delete"
  | "permissionRules"
  | "revokePermissionRule"
  | "decisions"
  | "pauseAutoPick"
  | "decisionHelperSettings"
  | "explainDecision"
  | "decisionLog"
  | "decisionOverview"
  | "projectRules"
  | "changeRule"
  | "setDecisionHelper"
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
  subscribe: "conversation.subscribe",
  followList: "conversation.followList",
  unsubscribe: "conversation.unsubscribe",
  create: "conversation.create",
  attachmentBegin: "attachment.begin",
  attachmentUpload: null,
  send: "conversation.send",
  answer: "conversation.answer",
  answerQuestion: "conversation.answerQuestion",
  permissionReview: "conversation.permissionReview",
  questionReview: "conversation.questionReview",
  // `stopThread`: the peek names the turn, then it is stopped.
  stop: "conversation.stop",
  withdraw: "conversation.stop",
  setApprovalMode: "conversation.setApprovalMode",
  setUsageLimitAutoContinue: "conversation.setUsageLimitAutoContinue",
  setModel: "conversation.setModel",
  switchAgent: "conversation.switchAgent",
  fork: "conversation.fork",
  read: "conversation.read",
  readEarlier: "conversation.readEarlier",
  whoami: "conversation.whoami",
  archive: "conversation.archive",
  rename: "conversation.rename",
  delete: "conversation.delete",
  permissionRules: "conversation.permissionRules",
  revokePermissionRule: "conversation.revokePermissionRule",
  decisions: "conversation.decisions",
  pauseAutoPick: "conversation.pauseAutoPick",
  decisionHelperSettings: "decision.helperSettings",
  explainDecision: "decision.explain",
  decisionLog: "decision.log",
  decisionOverview: "decision.overview",
  projectRules: "project.rules",
  changeRule: "rule.change",
  setDecisionHelper: "decision.setHelper",
  listChannels: "channel.list",
  createChannel: "channel.create",
  listAgents: "agents.list",
  followAgents: "agents.follow",
  profilesFor: "profile.list",
  setProfile: "conversation.setProfile",
} as const satisfies Record<
  Method,
  (typeof ProductMethod)[keyof typeof ProductMethod] | null
>

/** A turn's reply as a fork copies it: its text, joined. */
function turnReply(turn: ConversationView["messages"][number]): string | undefined {
  const text = turn.parts
    .flatMap((part) => (part.kind === "text" ? [part.text] : []))
    .join("")
  return text || undefined
}

type AnswerArgs = Parameters<ConversationApi["answer"]>
type AnswerResult = Awaited<ReturnType<ConversationApi["answer"]>>
type AnswerQuestionArgs = Parameters<ConversationApi["answerQuestion"]>
type AnswerQuestionResult = Awaited<ReturnType<ConversationApi["answerQuestion"]>>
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
  change: Partial<ConversationSummary> = {},
): ConversationSummary {
  return {
    conversationId,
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
  change: Partial<ConversationView["notes"][number]> = {},
): ConversationView["notes"][number] {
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
export type Unkeyed<T extends { review: string } | { question: string }> = Omit<
  T,
  "review" | "question"
> &
  Partial<Pick<T, keyof T & ("review" | "question")>>

/** The gateway's time each fake view is stamped with, unless changed. */
export const GATEWAY_NOW_MS = 1_700_000_000_000

/** A conversation view: what a view frame says, empty unless changed. */
/**
 * The key a fake view lists `permission` under: the same for the same
 * execution and review, so a test can name the approval before the view.
 */
export function reviewKey(permission: Unkeyed<ConversationPermission>): string {
  return keyOf([permission.executionId, permission.permissionId])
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
  question: Pick<ConversationQuestion, "executionId" | "questionId">,
): string {
  return keyOf(["question", question.executionId, question.questionId])
}

/** How a fake view lists `question`. */
export function questionEntry(
  question: Unkeyed<ConversationQuestion>,
): ConversationQuestionEntry {
  return {
    question: question.question ?? questionKey(question),
    message: clipped(question.message, viewEntryBounds.messageBytes),
  }
}

/** All the question a fake view lists under `key` asks. */
export function shownQuestion(key: string): ConversationQuestion | undefined {
  return shownQuestions.get(key)
}

/** How a fake view lists `permission`. */
export function reviewEntry(
  permission: Unkeyed<ConversationPermission>,
): ConversationReviewEntry {
  return {
    review: reviewKey(permission),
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
const shownReviews = new Map<string, ConversationPermission>()
// And every question, which `questionReview` answers with.
const shownQuestions = new Map<string, ConversationQuestion>()

/** What the review a fake view lists under `key` shows. */
export function shownReview(key: string): ConversationPermission | undefined {
  return shownReviews.get(key)
}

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
  }: Omit<Partial<ConversationView>, "permissions" | "questions"> & {
    permissions?: readonly (ConversationReviewEntry | Unkeyed<ConversationPermission>)[]
    questions?: readonly (ConversationQuestionEntry | Unkeyed<ConversationQuestion>)[]
  } = {},
): ConversationView {
  const entries = permissions.map((listed) => {
    if (!("permissionId" in listed)) return listed
    const entry = reviewEntry(listed)
    shownReviews.set(entry.review, { ...listed, review: entry.review })
    return entry
  })
  const asked = questions.map((listed) => {
    if (!("questionId" in listed)) return listed
    const entry = questionEntry(listed)
    shownQuestions.set(entry.question, { ...listed, question: entry.question })
    return entry
  })
  return {
    permissions: entries,
    questions: asked,
    conversationId,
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
        policyCloseSession: "unknown",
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
  /** Every `workspace.answer` the window gave a command, in order. */
  readonly windowAnswers: WorkspaceAnswerParams[]
  readonly rows: Map<string, ConversationSummary>
  readonly views: Map<string, ConversationView>
  /**
   * Each conversation's turns before the first its view lists, oldest
   * first, whole. `readEarlier` answers two at a time, nearest the point.
   */
  readonly earlier: Map<string, readonly ConversationView["messages"][number][]>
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
  readonly reviews: Map<string, Unkeyed<ConversationPermission>>
  /**
   * The person's channels past the default one, oldest first, each with what
   * made it, as `channel.list` answers them; `channel.create` adds to it, once
   * per request id as the gateway does.
   */
  readonly channels: {
    readonly requestId: string
    readonly params: ChannelCreateParams
    readonly channel: WireChannel
  }[]
  /** The stored history's incarnation: every cursor names it. */
  incarnation: string
  sharedConversationIds: string[] | null
  sharedCanBeRead: boolean
  firstListParts: number | null
  firstListRest: Promise<void> | null
  agentsCatalog: AgentsListResult
  /** The next call of `method` is answered by `behaviour` instead. */
  once(method: Exclude<Method, "answer">, behaviour: Behaviour): void
  /** Answer the next review with its captured SDK arguments, rather than a global last call. */
  onceAnswer(behaviour: AnswerBehaviour): void
  /**
   * The conversation's stored history moved on: its position is the next,
   * and each live subscription to it is sent its view at that cursor.
   */
  publish(conversationId: string): void
  publishList(): void
  end(target: string, end: SubscriptionEnd): void
  tellList(...parts: Part<ConversationListFollowed>[]): void
  endList(end: Ending<unknown>): void
  followedLists(): number
  endAgents(again: boolean): void
  followedAgents(): number
  live(target: string): number
  /** The cursor a frame of the conversation would carry now. */
  cursor(conversationId: string): ConversationViewCursor
  /** Sets the conversation's stored position, sending nothing: a history that went back. */
  rewind(conversationId: string, position: number): void
  /** Moves the connection to `state`, telling every observer; any but connected ends every subscription. */
  setState(state: ConnectionState): void
  /** Delivers a server push to the handlers registered on the client. A push with no handler is dropped. */
  publishEvent(event: string, payload: unknown): void
  readonly profiles: TeamProfile[]
  readonly profileBindings: Map<string, string>
  readonly closed: () => boolean
  readonly count: (method: Method) => number
}

type TeamProfile = Awaited<
  ReturnType<NonNullable<GatewayClient["team"]>["profilesFor"]>
>["profiles"][number]

/** One live subscription: its target, and how its frames and end are told. */
type Live = {
  readonly target: string
  readonly handlers: ViewSubscriptionHandlers
}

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
  const windows: FakeGateway["windows"] = []
  const windowAnswers: FakeGateway["windowAnswers"] = []
  const rows = new Map<string, ConversationSummary>()
  const views = new Map<string, ConversationView>()
  const earlier: FakeGateway["earlier"] = new Map()
  const active = new Map<string, string>()
  const reviews = new Map<string, ConversationPermission>()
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
  const subscriptions = new Map<string, Live>()
  // View subscribes on their way, which the gateway counts against its limit.
  let openingViews = 0
  const gated = createSubscriptionGate()
  let state: ConnectionState = { status: "connected" }
  let closed = false
  let ids = 0
  let helper = {
    defaults: {
      screen: true,
      sendBack: false,
      easyChoices: "wait",
      easyAfterSeconds: 300,
      askWhy: true,
      ruleQuestions: true,
    },
    rev: 1,
  }
  const fake = {
    incarnation: "history-1",
    // `null` omits the field. An array, including an empty one, is the
    // shared membership the list claims.
    sharedConversationIds: null as string[] | null,
    sharedCanBeRead: true,
    firstListParts: null as number | null,
    firstListRest: null as Promise<void> | null,
    get agentsCatalog() {
      return agentsCatalog
    },
    set agentsCatalog(listing: AgentsListResult) {
      agentsCatalog = listing
      for (const link of agentLinks) tellAgents(link)
    },
  }
  let agentsCatalog: AgentsListResult = {
    agents: [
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
  const listed = (): ConversationListFollowed[] => {
    const all = [...rows.values()]
    const shared = new Set(fake.sharedConversationIds)
    return [
      {
        live: {
          part: 0,
          of: 1,
          serverNowMs: options.now ? options.now() : GATEWAY_NOW_MS,
          conversations: all.map(doing).filter(busy),
        },
      },
      {
        shared: {
          part: 0,
          of: 1,
          complete: fake.sharedCanBeRead,
          conversations: all.filter((row) => shared.has(row.conversationId)),
        },
      },
      { rows: all.filter((row) => !shared.has(row.conversationId)).map(stored) },
    ]
  }

  const answer = (
    method: Exclude<Method, "answer" | "answerQuestion">,
    args: readonly unknown[],
    normal: () => unknown,
  ) => {
    calls.push({ method, args })
    const behaviour = overrides.get(method)?.shift()
    return behaviour ? behaviour(normal) : Promise.resolve().then(normal)
  }
  const noProfiles = () =>
    Promise.reject(new Error("Team profiles are not managed in this fixture"))
  const notFound = () => {
    throw new NessaRpcError("conversation_not_found", "No such conversation")
  }
  const cursor = (conversationId: string): ConversationViewCursor => ({
    incarnation: fake.incarnation,
    position: String(positions.get(conversationId) ?? 1),
  })
  // A frame of a subscription still live, in a later task than the reply, as
  // a socket delivers it.
  const deliver = (id: string, send: (live: Live) => void) => {
    void Promise.resolve()
      .then(() => undefined)
      .then(() => {
        const live = subscriptions.get(id)
        if (live) send(live)
      })
  }
  const sendView = (id: string) =>
    deliver(id, (live) => {
      const held = views.get(live.target)
      if (held)
        live.handlers.view({
          cursor: cursor(live.target),
          view: options.now ? { ...held, serverNowMs: options.now() } : held,
        })
    })
  /** Takes `live` as a new subscription, and returns its handle. */
  const opened = (live: Live) => {
    const id = `sub-${++ids}`
    subscriptions.set(id, live)
    return {
      id,
      close: () => {
        if (subscriptions.get(id) !== live) return Promise.resolve()
        subscriptions.delete(id)
        return answer("unsubscribe", [id], () => undefined).then(() => undefined)
      },
    }
  }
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
    if (state.status === "closed") link.giveUp(state.error)
    link.whenOpened = () => {
      const open = link.newest()
      answer(method, args, () => told(link)).catch((refusal: unknown) => {
        if (link.newest() === open) link.end({ again: false, refusal })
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
  type ListLink = FakeFollowGateway<ConversationListFollowed, unknown>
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
  const endAll = (target: string | undefined, end: SubscriptionEnd) => {
    for (const [id, live] of [...subscriptions])
      if (target === undefined || live.target === target) {
        subscriptions.delete(id)
        live.handlers.ended(end)
      }
  }
  const client: FakeGatewayClient = {
    boat: {
      status: async () => ({ state: "disconnected" as const }),
      save: async () => {
        throw new Error("Boat provisioning is unavailable in this fixture")
      },
      signIn: async () => {
        throw new Error("Boat sign-in is unavailable in this fixture")
      },
      cancelSignIn: async () => ({ state: "disconnected" as const }),
      disconnect: async () => ({ state: "disconnected" as const }),
    },
    agent37: {
      status: async () => ({ state: "disconnected" as const }),
      save: async () => {
        throw new Error("Agent37 provisioning is unavailable in this fixture")
      },
      disconnect: async () => ({ state: "disconnected" as const }),
    },
    replyStyle: fakeReplyStyle(),
    apps: fakeApps(),
    remote: {
      list: async () => ({ items: [] }),
      credential: async () => {
        throw new Error("No SSH hosts are added in this fixture")
      },
      remove: async () => {
        throw new Error("No SSH hosts are added in this fixture")
      },
    },
    cloud: {
      read: async () => ({ cloud: "boat" as const }),
      choose: async (cloud) => {
        if (cloud !== "boat") throw new Error("Agent37 is not connected in this fixture")
        return { cloud }
      },
      boxes: {
        list: async () => [],
        create: async () => {
          throw new Error("Cloud boxes are unavailable in this fixture")
        },
        ensure: async () => {
          throw new Error("Cloud boxes are unavailable in this fixture")
        },
        wake: async () => {
          throw new Error("Cloud boxes are unavailable in this fixture")
        },
        sleep: async () => {
          throw new Error("Cloud boxes are unavailable in this fixture")
        },
        rename: async () => {
          throw new Error("Cloud boxes are unavailable in this fixture")
        },
        delete: async () => {
          throw new Error("Cloud boxes are unavailable in this fixture")
        },
      },
    },
    conversation: {
      share: notShared,
      unshare: notShared,
      shares: notShared,
      create: (options) =>
        answer("create", [options], () => {
          const conversationId = options?.conversationId ?? ""
          if (!views.has(conversationId))
            views.set(
              conversationId,
              view(conversationId, {
                revision: "created",
                ...(options?.approvalMode ? { approvalMode: options.approvalMode } : {}),
              }),
            )
          return { conversationId }
        }) as never,
      submit: (prepared, options) => {
        preparedSubmissionFields(prepared)
        return answer(
          "send",
          [
            prepared.conversationId,
            prepared.text,
            prepared.attachments,
            prepared.files,
            {
              executionId: prepared.executionId,
              requestId: prepared.requestId,
              ...(prepared.expectedAskId
                ? { expectedAskId: prepared.expectedAskId }
                : {}),
              ...(prepared.returnsAsk ? { returnsAsk: true as const } : {}),
              ...(prepared.followUpOf === undefined
                ? {}
                : { followUpOf: prepared.followUpOf }),
              expectedSelection: prepared.expectedSelection,
              // Named only when the message carries other files.
              ...(prepared.uploads.length ? { uploads: prepared.uploads } : {}),
              ...(prepared.mode === "steering" ? { mode: "steering" } : {}),
            },
            // Recorded only when given, so a plain send's arguments stay as they were.
            ...(options ? [options] : []),
          ],
          () => ({
            conversationId: prepared.conversationId,
            target: prepared.target,
            executionId: prepared.executionId,
            disposition: "queued",
            requestId: prepared.requestId,
          }),
        ) as never
      },
      answer: (...args) => {
        calls.push({ method: "answer", args })
        const normal = (): AnswerResult => ({ requestId: "answer", applied: true })
        const behaviour = answerOverrides.shift()
        return behaviour ? behaviour(normal, args) : Promise.resolve().then(normal)
      },
      permissionReview: (...args) =>
        answer("permissionReview", args, () => {
          const [conversationId, key] = args
          const review = reviews.get(key) ?? shownReviews.get(key)
          const listed = views
            .get(conversationId)
            ?.permissions.some((entry) => entry.review === key)
          if (review === undefined || !listed)
            throw new NessaRpcError("stale_permission", "No such review is waiting")
          return { ...review, review: key }
        }) as never,
      questionReview: (...args) =>
        answer("questionReview", args, () => {
          const [conversationId, key] = args
          const question = shownQuestions.get(key)
          const listed = views
            .get(conversationId)
            ?.questions.some((entry) => entry.question === key)
          if (question === undefined || !listed)
            throw new NessaRpcError("stale_permission", "No such question is waiting")
          return question
        }) as never,
      answerQuestion: (...args) => {
        calls.push({ method: "answerQuestion", args })
        const normal = (): AnswerQuestionResult => {
          const [target] = args
          const current = views.get(target.conversationId)
          if (current)
            views.set(target.conversationId, {
              ...current,
              questions: current.questions.filter(
                (question) => question.question !== target.question,
              ),
            })
          return { requestId: "answer-question", applied: true }
        }
        const behaviour = overrides.get("answerQuestion")?.shift()
        return (behaviour ? behaviour(normal) : Promise.resolve().then(normal)) as never
      },
      // A queued turn named is withdrawn: it ends cancelled and never runs.
      stop: (...args) =>
        answer("withdraw", args, () => {
          const [target] = args
          const current = views.get(target.conversationId)
          if (current)
            views.set(target.conversationId, {
              ...current,
              messages: current.messages.map((turn) =>
                turn.executionId === target.executionId
                  ? { ...turn, status: "cancelled" }
                  : turn,
              ),
              pending: current.pending.filter(
                (waiting) => waiting.executionId !== target.executionId,
              ),
            })
          return { requestId: "withdraw", stage: "accepted" }
        }) as never,
      readEarlier: (...args) =>
        answer("readEarlier", args, () => {
          const [id, before, after] = args
          const turns = [...(earlier.get(id) ?? []), ...(views.get(id)?.messages ?? [])]
          const at = (point: { executionId: string } | number) =>
            turns.findIndex((turn) =>
              typeof point === "number"
                ? turn.turn === point
                : turn.executionId === point.executionId,
            )
          const end = at(before)
          const from = after === undefined ? 0 : at(after)
          if (end < 0 || from < 0)
            throw new NessaRpcError("invalid_request", "No such point")
          const start = Math.max(from, end - 2)
          return {
            conversationId: id,
            messages: turns.slice(start, end),
            tools: [],
            handoffs: [],
            more: start > from,
            truncated: false,
          }
        }) as never,
      // Committed as asked; the view says it from now on.
      read: (id) => answer("read", [id], () => views.get(id) ?? view(id)) as never,
      setModel: (...args) =>
        answer("setModel", args, () => {
          const [id, model, options] = args
          const current = views.get(id)
          if (current)
            views.set(id, {
              ...current,
              model,
              runtime: current.runtime && { ...current.runtime, model },
            })
          return {
            requestId: options?.requestId ?? "model",
            model,
            approvalMode: current?.approvalMode ?? "ask",
            effect: "nextTurn",
          }
        }) as never,
      // As the gateway: the conversation carries on under the agent and
      // model asked for, and its view lists the switch after its last turn.
      switchAgent: (...args) =>
        answer("switchAgent", args, () => {
          const [id, agent, model, options] = args
          const requestId = options?.requestId ?? "switch-agent"
          const current = views.get(id)
          if (!current) return { requestId, applied: false }
          const last = current.messages.at(-1)?.executionId
          views.set(id, {
            ...current,
            model,
            handoffs: [
              ...current.handoffs,
              {
                handoffId: `switch-${requestId}`,
                kind: "switch",
                atMs: current.serverNowMs,
                ...(last === undefined ? {} : { afterExecutionId: last }),
                from: {
                  ...(current.runtime?.agent ? { agent: current.runtime.agent } : {}),
                  model: current.model ?? "",
                },
                to: { agent, model },
              },
            ],
            runtime: current.runtime && { ...current.runtime, agent, model },
          })
          return { requestId, applied: true, approvalMode: current.approvalMode }
        }) as never,
      // As the gateway: a new conversation on the source's model, whose view
      // lists the source's turns as the fork it began as, and says nothing
      // of its own yet.
      fork: (...args) =>
        answer("fork", args, () => {
          const [sourceId, options] = args
          const conversationId = options?.conversationId ?? ""
          const source = views.get(sourceId) ?? view(sourceId)
          if (!views.has(conversationId))
            views.set(conversationId, {
              ...view(conversationId, { revision: "forked" }),
              model: source.model,
              approvalMode: source.approvalMode,
              title: source.title,
              handoffs: [
                {
                  handoffId: `fork-${options?.requestId ?? conversationId}`,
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
            rows.set(conversationId, { ...row, conversationId })
          return { conversationId }
        }) as never,
      setApprovalMode: (...args) =>
        answer("setApprovalMode", args, () => {
          const [conversationId, mode] = args
          const current = views.get(conversationId)
          if (current) views.set(conversationId, { ...current, approvalMode: mode })
          return { requestId: "set-approval-mode", mode }
        }) as never,
      setUsageLimitAutoContinue: (...args) =>
        answer("setUsageLimitAutoContinue", args, () => {
          const enabled = args[0] === true
          for (const [id, current] of views)
            views.set(id, { ...current, usageLimitAutoContinue: enabled })
          return { requestId: "usage-limit", enabled }
        }) as never,
      whoami: (...args) => answer("whoami", args, () => ({})) as never,
      archive: (...args) =>
        answer("archive", args, () => {
          rows.delete(args[0])
          return { requestId: "archive", applied: true }
        }) as never,
      // As the gateway: the row and the open view take the title, and the
      // title it already had is not applied.
      rename: (...args) =>
        answer("rename", args, () => {
          const [conversationId, title] = args
          const row = rows.get(conversationId)
          if (!row || row.title === title) return { requestId: "rename", applied: false }
          rows.set(conversationId, { ...row, title })
          const view = views.get(conversationId)
          if (view) views.set(conversationId, { ...view, title })
          return { requestId: "rename", applied: true }
        }) as never,
      delete: (...args) =>
        answer("delete", args, () => {
          rows.delete(args[0])
          return { requestId: "delete", applied: true }
        }) as never,
      permissionRules: () =>
        answer("permissionRules", [], () => ({ requestId: "rules", rules: [] })) as never,
      revokePermissionRule: (...args) =>
        answer("revokePermissionRule", args, () => ({
          requestId: "revoke",
          applied: false,
        })) as never,
      // Nothing asked in any fake conversation.
      decisions: (...args) =>
        answer("decisions", args, () => ({ decisions: [], complete: true })) as never,
      // Nothing waits, so there is nothing to pause.
      pauseAutoPick: (...args) => answer("pauseAutoPick", args, () => false) as never,
      decisionHelperSettings: (...args) =>
        answer("decisionHelperSettings", args, () => helper) as never,
      explainDecision: (...args) =>
        answer("explainDecision", args, () => ({
          askId: args[0],
          reason: args[1],
          explainedAtMs: 0,
        })) as never,
      decisionLog: (...args) =>
        answer("decisionLog", args, () => ({ rows: [] })) as never,
      decisionOverview: (...args) =>
        answer("decisionOverview", args, () => ({
          ...(args[0] === undefined ? {} : { projectId: args[0] }),
          days: [],
          totals: {
            decided: 0,
            byYou: 0,
            byHelper: 0,
            against: 0,
            sentBack: 0,
            guessed: 0,
            predicted: 0,
            rules: 0,
          },
          projects: [],
          recent: [],
          proposals: [],
          guesses: [],
          helper,
          truncated: false,
        })) as never,
      projectRules: (...args) =>
        answer("projectRules", args, () => ({
          projectId: args[0],
          rules: [],
          proposals: [],
          truncated: false,
        })) as never,
      changeRule: (...args) =>
        answer("changeRule", args, () => ({
          projectId: args[0].projectId,
          truncated: false,
        })) as never,
      setDecisionHelper: (...args) =>
        answer("setDecisionHelper", args, () => {
          const { kind: _kind, key, value, ...rest } = args[0].change
          const changed = key === undefined ? rest : { [key]: value }
          helper = { defaults: { ...helper.defaults, ...changed }, rev: helper.rev + 1 }
          return { helper }
        }) as never,
    },
    agents: {
      list: () => answer("listAgents", [], () => fake.agentsCatalog) as never,
      follow: (options) =>
        following(
          linkTo(agentLinks, "followAgents", [], tellAgents),
          followTiming,
          options,
        ),
    },
    channels: {
      list: () =>
        answer("listChannels", [], () => ({
          channels: [defaultChannel, ...channels.map((held) => held.channel)],
          complete: true,
        })) as never,
      create: (params) =>
        answer("createChannel", [params], () => {
          const held = channels.find((entry) => entry.requestId === params.requestId)
          if (held) return held.channel
          const channelId = `ch_${"a".repeat(9)}${"abcdefghijklmnopqrstuvwxyz234567"[channels.length % 32]}`
          const channel: WireChannel = {
            channelId,
            owner: params.owner ?? { kind: "person", id: "person" },
            name: params.name,
            folder: params.folder ?? `/data/channels/${channelId}`,
            folderMade: params.folder === undefined,
            agent: params.agent,
            model: params.model,
            approvalMode: params.approvalMode ?? "ask",
            notes: params.notes ?? "",
            coordinatorConversationId: null,
            coordinatorOn: params.coordinator ?? true,
            place: { version: 0, homeBox: null, twins: [] },
            twinOf: null,
            createdAtMs: channels.length + 1,
          }
          channels.push({ requestId: params.requestId, params, channel })
          return channel
        }) as never,
    },
    team: {
      profiles: noProfiles,
      saveProfile: noProfiles,
      removeProfile: noProfiles,
      attachConnector: noProfiles,
      detachConnector: noProfiles,
      connectors: noProfiles,
      createConnector: noProfiles,
      removeConnector: noProfiles,
      authorizeConnector: noProfiles,
      revokeConnector: noProfiles,
      githubApp: noProfiles,
      registerGithubApp: noProfiles,
      profilesFor: (target) =>
        answer("profilesFor", [target], () => ({
          revision: 1,
          profiles: [...profiles],
          ...("conversationId" in target && profileBindings.has(target.conversationId)
            ? { conversationProfileId: profileBindings.get(target.conversationId) }
            : {}),
        })) as never,
      setProfile: (conversationId, profileId, options) =>
        answer("setProfile", [conversationId, profileId, options], () => {
          const bound = profileBindings.get(conversationId)
          const applied =
            bound !== profileId && (!options?.ifUnbound || bound === undefined)
          if (applied) profileBindings.set(conversationId, profileId)
          return { applied }
        }) as never,
    },
    terminals: fakeTerminals((event, payload) => publish(event, payload)),
    workspace: {
      publish: (_windowId, revision, window) => {
        const held = windows.at(-1)?.revision ?? -1
        if (revision >= held) windows.push({ revision, window })
        return Promise.resolve({
          revision: Math.max(revision, held),
          applied: revision >= held,
        })
      },
      answer: (answer) => {
        windowAnswers.push(answer)
        return Promise.resolve({ settled: true })
      },
    },
    // The peek names the active execution; it ends cancelled, with what it waited on.
    stopThread: (...args) =>
      answer("stop", args, () => {
        const [conversationId] = args
        const executionId = active.get(conversationId)
        if (executionId === undefined) return { outcome: "no_active_turn" as const }
        active.delete(conversationId)
        const current = views.get(conversationId)
        if (current)
          views.set(conversationId, {
            ...current,
            messages: current.messages.map((turn) =>
              turn.executionId === executionId ? { ...turn, status: "cancelled" } : turn,
            ),
            permissions: current.permissions.filter(
              (entry) => reviews.get(entry.review)?.executionId !== executionId,
            ),
            questions: current.questions.filter(
              (asked) => shownQuestions.get(asked.question)?.executionId !== executionId,
            ),
          })
        return { requestId: "stop", stage: "accepted" }
      }) as never,
    // The conversation keeps every image as it was sent: the gateway's
    // normalizing is not this fake's to play.
    calls: {
      sessions: {
        beginAttachmentUpload: ({ conversationId, ...file }) =>
          answer("attachmentBegin", [conversationId, file], () => {
            if (!views.has(conversationId)) notFound()
            return {
              requestId: "begin",
              state: "upload_required" as const,
              ticket: `ticket:${file.digest}`,
              expiresAtMs: Number.MAX_SAFE_INTEGER,
              digest: null,
              mimeType: null,
              size: null,
            }
          }) as never,
      },
    },
    files: {
      upload: ({ ticket, ...file }) =>
        answer("attachmentUpload", [ticket, file], () => ({
          digest: ticket.slice("ticket:".length),
          mimeType: file.mimeType,
          size: file.bytes.size,
        })) as never,
    },
    subscriptions: {
      view: (conversationId, handlers, { signal, ...options } = {}) =>
        gated(`view:${conversationId}`, signal, () => {
          // As the gateway counts: a subscribe on its way holds its place
          // until it is answered, and one past the limit is refused.
          const inUse = openingViews + subscriptions.size
          if (inUse >= subscriptionLimits.conversationTargets) {
            calls.push({ method: "subscribe", args: [conversationId, options] })
            return Promise.reject(
              new NessaRpcError("subscription_capacity", "Past the subscription limit"),
            )
          }
          openingViews += 1
          return (
            answer("subscribe", [conversationId, options], () => {
              if (!views.has(conversationId)) notFound()
              const after = options.after
              if (
                after &&
                after.incarnation === fake.incarnation &&
                BigInt(after.position) > BigInt(cursor(conversationId).position)
              )
                throw new NessaRpcError("cursor_ahead", "after names a later position")
              const handle = opened({ target: conversationId, handlers })
              sendView(handle.id)
              return handle
            }) as Promise<Subscription>
          ).finally(() => {
            openingViews -= 1
          })
        }) as never,
    },
    conversationList: {
      follow: (what = {}, options) =>
        following(
          linkTo(listLinks, "followList", [what], tellFirstList),
          followTiming,
          options,
        ),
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
      endAll(undefined, { reason: "disconnected" })
      const error = new Error("The client was closed")
      for (const link of [...agentLinks, ...listLinks]) link.giveUp(error)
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
    once(method: Exclude<Method, "answer">, behaviour: Behaviour) {
      overrides.set(method, [...(overrides.get(method) ?? []), behaviour])
    },
    onceAnswer(behaviour: AnswerBehaviour) {
      answerOverrides.push(behaviour)
    },
    publish(conversationId: string) {
      positions.set(conversationId, (positions.get(conversationId) ?? 1) + 1)
      for (const [id, live] of subscriptions)
        if (live.target === conversationId) sendView(id)
    },
    publishList() {
      for (const link of listLinks) tellList(link)
    },
    end(target: string, end: SubscriptionEnd) {
      endAll(target, end)
    },
    tellList(...parts: Part<ConversationListFollowed>[]) {
      for (const link of listLinks) link.tell(...parts)
    },
    endList(end: Ending<unknown>) {
      for (const link of listLinks) link.end(end)
    },
    followedLists: () =>
      [...listLinks].reduce((held, link) => held + link.served.size, 0),
    endAgents(again: boolean) {
      const refusal = new NessaRpcError("forbidden", "Not permitted")
      for (const link of agentLinks) link.end(again ? { again } : { again, refusal })
    },
    followedAgents: () =>
      [...agentLinks].reduce((held, link) => held + link.served.size, 0),
    live: (target: string) =>
      [...subscriptions.values()].filter((live) => live.target === target).length,
    cursor,
    rewind(conversationId: string, position: number) {
      positions.set(conversationId, position)
    },
    setState(next: ConnectionState) {
      state = next
      // The client ends its subscriptions before anyone hears the state.
      if (next.status !== "connected") {
        endAll(undefined, { reason: "disconnected" })
      }
      for (const link of [...agentLinks, ...listLinks])
        if (next.status === "closed") link.giveUp(next.error)
        else link.connect(next.status === "connected")
      for (const observer of [...observers]) observer(next)
    },
    publishEvent: publish,
    closed: () => closed,
    count: (method: Method) => calls.filter((call) => call.method === method).length,
  })
}

/**
 * How agents talk, kept in memory as the gateway keeps it: each level's own
 * choice per role, and what a role gets where nothing is chosen.
 */
/**
 * Installed apps, kept in memory: a starter is one page, its "digest" a
 * label of its id and version. The real gateway verifies and hashes.
 */
function fakeApps(): import("@nessa/client/internal").AppsApi {
  type Checked = import("@nessa/client/internal").CheckedAppPackage
  const installed = new Map<string, Checked>()
  const mounted = new Set<string>()
  const approved = new Map<string, Checked>()
  const offered = () =>
    [...approved.values()].filter(({ review }) => !installed.has(review.appId))
  const checked = (appId: string, packageVersion: string): Checked => ({
    package: {
      manifest: btoa(JSON.stringify({ appId, packageVersion })),
      assets: [{ path: "index.html", bytes: btoa(`<!doctype html><h1>${appId}</h1>`) }],
    },
    review: {
      appId,
      packageVersion,
      entrypoint: "index.html",
      assetCount: 1,
      digest: `fake-${appId}-${packageVersion}`.padEnd(64, "0"),
      requestedCapabilities: [],
      desktop: [],
      views: [wholeAppView],
      trust: "local",
    },
  })
  const unpack = (pkg: Checked["package"]): Checked => {
    const { appId, packageVersion } = JSON.parse(atob(pkg.manifest)) as {
      appId: string
      packageVersion: string
    }
    return checked(appId, packageVersion)
  }
  return {
    trusted: async () => [],
    untrust: async () => false,
    starter: async (appId, packageVersion) => checked(appId, packageVersion),
    pageStarter: async (appId, packageVersion) => checked(appId, packageVersion),
    review: async (pkg) => unpack(pkg).review,
    install: async (pkg, reviewedDigest) => {
      const app = unpack(pkg)
      if (app.review.digest !== reviewedDigest) throw new Error("app_review_stale")
      installed.set(app.review.appId, app)
      return {
        appId: app.review.appId,
        packageVersion: app.review.packageVersion,
        digest: app.review.digest,
        views: app.review.views,
        commands: [],
      }
    },
    update: async (pkg, _requestId, approval) => {
      const app = unpack(pkg)
      if (!installed.has(app.review.appId)) throw new Error("app_not_installed")
      if (approval === undefined)
        return { kind: "asked", review: app.review, turnedOff: [], added: [] }
      if (app.review.digest !== approval.reviewedDigest)
        throw new Error("app_review_stale")
      installed.set(app.review.appId, app)
      return {
        kind: "updated",
        review: app.review,
        app: {
          appId: app.review.appId,
          packageVersion: app.review.packageVersion,
          digest: app.review.digest,
          views: app.review.views,
          commands: [],
        },
      }
    },
    installed: async () =>
      [...installed.values()]
        .map(({ review }) => ({
          appId: review.appId,
          packageVersion: review.packageVersion,
          digest: review.digest,
          views: review.views,
          commands: [],
          ...(mounted.has(review.appId) ? { mountedSidebar: true as const } : {}),
          // A starter signs in to nothing, so it starts no chats.
          conversations: 0,
          running: 0,
        }))
        .sort((a, b) => a.appId.localeCompare(b.appId)),
    read: async (appId) => {
      const app = installed.get(appId)
      if (!app) throw new Error("app_not_installed")
      return app
    },
    setMounted: async (appId, sidebar) => {
      const app = installed.get(appId)
      if (!app) throw new Error("app_not_installed")
      if (sidebar) mounted.add(appId)
      else mounted.delete(appId)
      return {
        appId: app.review.appId,
        packageVersion: app.review.packageVersion,
        digest: app.review.digest,
        views: app.review.views,
        commands: [],
        ...(sidebar ? { mountedSidebar: true as const } : {}),
      }
    },
    uninstall: async (appId) => {
      mounted.delete(appId)
      if (!installed.delete(appId)) throw new Error("app_not_installed")
    },
    permissions: async (appId) => {
      if (!installed.has(appId)) throw new Error("app_not_installed")
      return { requested: [], turnedOff: [] }
    },
    setPermission: async (appId) => {
      throw new Error(installed.has(appId) ? "app_requests_nothing" : "app_not_installed")
    },
    // A starter asks for nothing, so it has nothing to sign in for.
    issueCredential: async (appId) => {
      throw new Error(installed.has(appId) ? "app_requests_nothing" : "app_not_installed")
    },
    revokeCredentials: async () => 0,
    stop: async (appId) => {
      if (!installed.has(appId)) throw new Error("app_not_installed")
      return 0
    },
    catalogue: async () =>
      offered().map(({ review }) => ({
        appId: review.appId,
        name: review.appId,
        packageVersion: review.packageVersion,
        digest: review.digest,
        trust: "team",
        requestedCapabilities: review.requestedCapabilities,
        desktop: review.desktop,
      })),
    catalogueRead: async (appId, digest) => {
      const app = offered().find(
        ({ review }) => review.appId === appId && review.digest === digest,
      )
      if (!app) throw new Error("app_not_installed")
      return app
    },
    approveVersion: async (appId, digest, approval) => {
      if (!approval.approved) return approved.delete(digest)
      const app = unpack(approval.package)
      if (app.review.appId !== appId || app.review.digest !== digest)
        throw new Error("app_review_stale")
      const changed = !approved.has(digest)
      approved.set(digest, { ...app, review: { ...app.review, trust: "team" } })
      return changed
    },
    blockSource: async () => [],
  }
}

function fakeReplyStyle(): import("@nessa/client/internal").ReplyStyleApi {
  type Roles = import("@nessa/client/internal").ReplyStyleRoles
  type Choice = import("@nessa/client/internal").ReplyStyleChoice
  const levels = new Map<string, Roles>()
  const own = (level: string): Roles => levels.get(level) ?? {}
  const plain: Choice = { mode: "plain" }
  const read = (channelId?: string) => {
    const nessa = own("")
    const channel = channelId === undefined ? undefined : own(channelId)
    const effective = (role: "coordinator" | "thread") =>
      channel?.[role] ?? nessa[role] ?? plain
    return {
      ...(channelId === undefined ? {} : { channelId, channel: channel ?? {} }),
      nessa,
      effective: { coordinator: effective("coordinator"), thread: effective("thread") },
    }
  }
  return {
    read: async (channelId) => read(channelId),
    set: async (role, choice, channelId) => {
      const level = channelId ?? ""
      const next: Roles = { ...own(level) }
      if (choice === undefined) delete next[role]
      else next[role] = choice
      levels.set(level, next)
      return read(channelId)
    },
  }
}

/**
 * Terminals as the gateway keeps them, with a pretend shell: an attached view
 * is sent a prompt, what is typed is echoed, and Enter answers a line. It
 * speaks the runtime's protocol, so a view draws it as it draws a real one.
 */
function fakeTerminals(publish: (event: string, payload: unknown) => void): TerminalApi {
  const terminals: TerminalSummary[] = []
  const screens = new Map<
    string,
    { lines: string[]; typed: string; views: Map<string, number> }
  >()
  let next = 0
  let resume: TerminalResumeSettings = { enabled: false, rules: [] }
  const listed = () => publish("terminal.listed", { terminals: [...terminals] })
  const paint = (terminalId: string, viewId: string, cols: number, rows: number) => {
    const screen = screens.get(terminalId)
    if (!screen) return
    const all = [...screen.lines, `$ ${screen.typed}`].slice(-rows)
    const send = (message: unknown) =>
      publish("terminal.output", {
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
    open: (params) => {
      const known = terminals.find((terminal) => terminal.requestId === params.requestId)
      if (known) return Promise.resolve(known)
      next += 1
      const terminal: TerminalSummary = {
        terminalId: `t_${next.toString(16).padStart(32, "0")}`,
        title: params.command ? (params.command.split("\n")[0] ?? "").trim() : "zsh",
        kind: params.command ? "run" : "shell",
        ...(params.channelId ? { channelId: params.channelId } : {}),
        ...(params.conversationId ? { conversationId: params.conversationId } : {}),
        requestId: params.requestId,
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
      return Promise.resolve(terminal)
    },
    list: () => Promise.resolve([...terminals]),
    attach: ({ terminalId, viewId, cols, rows }) => {
      const screen = screens.get(terminalId)
      if (!screen)
        return Promise.reject(new NessaRpcError("terminal_not_found", "No such terminal"))
      screen.views.set(viewId, (cols << 16) | rows)
      paint(terminalId, viewId, cols, rows)
      return Promise.resolve()
    },
    focus: () => Promise.resolve(),
    fit: ({ terminalId, viewId, cols, rows }) => {
      screens.get(terminalId)?.views.set(viewId, (cols << 16) | rows)
      paint(terminalId, viewId, cols, rows)
      return Promise.resolve()
    },
    detach: (terminalId, viewId) => {
      screens.get(terminalId)?.views.delete(viewId)
      return Promise.resolve()
    },
    input: (terminalId, bytes) => {
      const screen = screens.get(terminalId)
      if (!screen)
        return Promise.reject(new NessaRpcError("terminal_not_found", "No such terminal"))
      for (const char of new TextDecoder().decode(bytes)) {
        if (char === "\r") {
          screen.lines.push(`$ ${screen.typed}`, `ran: ${screen.typed}`)
          screen.typed = ""
        } else if (char === "\x7f") screen.typed = screen.typed.slice(0, -1)
        else if (char >= " ") screen.typed += char
      }
      repaint(terminalId)
      return Promise.resolve()
    },
    history: () => Promise.resolve(),
    close: (terminalId) => {
      const at = terminals.findIndex((terminal) => terminal.terminalId === terminalId)
      if (at < 0)
        return Promise.reject(new NessaRpcError("terminal_not_found", "No such terminal"))
      terminals.splice(at, 1)
      screens.delete(terminalId)
      listed()
      return Promise.resolve()
    },
    rename: (terminalId, title) => {
      const at = terminals.findIndex((terminal) => terminal.terminalId === terminalId)
      const found = terminals[at]
      if (!found)
        return Promise.reject(new NessaRpcError("terminal_not_found", "No such terminal"))
      terminals[at] = { ...found, title }
      listed()
      return Promise.resolve()
    },
    // Resume settings kept as the gateway keeps them; it keeps no programs.
    resumeSettings: () =>
      Promise.resolve({ settings: { ...resume }, saved: [], more: false }),
    setResumeSettings: (settings) => {
      resume = { enabled: settings.enabled, rules: [...settings.rules] }
      return Promise.resolve({ settings: { ...resume }, saved: [], more: false })
    },
    forgetSaved: () =>
      Promise.reject(new NessaRpcError("terminal_not_found", "No such kept program")),
  }
}

const stored = ({
  running: _running,
  runningSinceMs: _runningSinceMs,
  plan: _plan,
  questions: _questions,
  ...row
}: ConversationSummary) => row

const doing = ({
  conversationId,
  running,
  runningSinceMs,
  plan,
  questions,
}: ConversationSummary) => ({
  conversationId,
  running,
  ...(runningSinceMs === undefined ? {} : { runningSinceMs }),
  ...(plan === undefined ? {} : { plan }),
  ...(questions === undefined ? {} : { questions }),
})

const busy = (one: ReturnType<typeof doing>) =>
  one.running || one.plan !== undefined || one.questions !== undefined
