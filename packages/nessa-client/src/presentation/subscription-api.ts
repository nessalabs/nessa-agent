import type { RpcRequester } from "../application/session-port.js"
import type { ConnectionState } from "../application/managed-session.js"
import {
  passiveReadTiming,
  ProductEvent,
  ProductMethod,
  subscriptionLimits,
} from "../generated/product.js"
import type {
  AgentsListResult,
  ArtifactSubscribeResult,
  IssueChanged,
  IssueSourceChanged,
  IssueCounts,
  IssueGithubChanged,
  IssueCursor,
  WorkOwner,
  ConversationListResult,
  ConversationSubscriptionEnded,
  ConversationView,
  ConversationViewCursor,
  ConversationEventKind,
  ConversationEvents,
} from "../generated/product.js"
import { conversationIdPattern } from "../protocol/conversation-validate.js"
import {
  agentsListedFrame,
  endedFrame,
  framedSubscription,
  listedFrame,
  listFold,
  subscribeResult,
  validViewCursor,
  viewedFrame,
  eventsFrame,
  eventSubscribeOptions,
} from "../protocol/subscription-validate.js"
import {
  issueChangedFrame,
  issueCountsFrame,
  issueGithubChangedFrame,
  issueSourceChangedFrame,
  issueSubscribeResult,
} from "../protocol/issue-validate.js"
import { createSubscriptionGate } from "./subscription-gate.js"
import { checkedRequests } from "./checked-requests.js"
import { checkedEvent } from "../protocol/product-shape.js"

/** @internal Batches retained while opening or waiting for an async consumer. */
export const eventSubscriptionBufferBatches = 16

/** Why a subscription ended. The gateway's reasons, and two of this client's:
 * `disconnected` when the connection it lived on was lost (its identity goes
 * with it; subscribe again on the next one), and `invalid_frame` when a frame
 * failed the same checks a one-shot read's answer must pass. */
export type SubscriptionEnd = Omit<
  ConversationSubscriptionEnded,
  "subscriptionId" | "reason"
> & {
  reason: ConversationSubscriptionEnded["reason"] | "disconnected" | "invalid_frame"
}

/** One view frame: the bounded replacement `conversation.read` returns, and where it was read. */
export type ViewFrame = { cursor: ConversationViewCursor; view: ConversationView }

export type ViewSubscriptionHandlers = {
  /** Replace what is held with this view. */
  view(frame: ViewFrame): void
  /** Called once; nothing of the subscription follows. */
  ended(end: SubscriptionEnd): void
}

export type ListSubscriptionHandlers = {
  list(list: ConversationListResult): void
  firstRows?(list: ConversationListResult): void
  /** Called once; nothing of the subscription follows. */
  ended(end: SubscriptionEnd): void
}

export type AgentsSubscriptionHandlers = {
  /** Replace what is held with this catalog. */
  catalog(catalog: AgentsListResult): void
  /** Called once; nothing of the subscription follows. */
  ended(end: SubscriptionEnd): void
}

/** Ordered event batches and terminal evidence on the connection that opened them. */
export type EventSubscriptionHandlers = {
  /** Apply every event before retaining this batch's cursor. */
  batch(batch: Omit<ConversationEvents, "subscriptionId">): void
  /** Called once when the subscription ends. */
  ended(end: SubscriptionEnd): void
}

/** One `issue.changed` frame: the project's issues past `after`, lowest change number first. */
export type IssueChangesFrame = Omit<IssueChanged, "subscriptionId">

/** Ordered change frames of one project's issues, and how the feed ended. */
export type IssueFeedHandlers = {
  /** Apply each frame in order; a frame whose `after` is not the cursor held means one is missing. */
  changes(frame: IssueChangesFrame): void
  /** Called once; nothing of the subscription follows. `refused` with
   * `issue_not_permitted` means the project is no longer the caller's: let
   * go of what is held and do not follow it again. */
  ended(end: SubscriptionEnd): void
  /** Where the project takes its issues from changed, or a sync of it
   * started or ended. Each frame is the latest state, not every step. */
  sourceChanged?(frame: IssueSourceFrame): void
  /** On a feed of every project: each project's open count, as a whole list
   * that replaces the last one. */
  counts?(frame: IssueCountsFrame): void
  /** The gateway read an issue's linked GitHub work again and it changed:
   * a sheet showing it reads it again with `issues.readGithub`. */
  githubChanged?(frame: IssueGithubFrame): void
}

/** One `issue.sourceChanged` frame. */
export type IssueSourceFrame = Omit<IssueSourceChanged, "subscriptionId">

/** One `issue.counts` frame. */
export type IssueCountsFrame = Omit<IssueCounts, "subscriptionId">
/** One `issue.githubChanged` frame. */
export type IssueGithubFrame = Omit<IssueGithubChanged, "subscriptionId">

/** A live subscription on this connection. */
export interface Subscription {
  readonly id: string
  /** Stop it. Nothing of it is delivered once this is called. */
  close(): Promise<void>
}

/** How following one artifact ended. */
export type ArtifactSubscriptionHandlers = {
  /** Called once; no `artifact.changed` event of it follows. `refused` with
   * `artifact_not_found` means it was deleted, or the caller may no longer read it. */
  ended(end: SubscriptionEnd): void
}

/** One followed artifact, with where it stood as the follow began. Its
 * changes come as `artifact.changed` events of the client: read it again when
 * a change number, this one included, is higher than the one shown. */
export interface ArtifactSubscription extends Subscription {
  readonly change: number
}

/** An issue feed, with where it opened: frames follow `head`, or the
 * `after` it was opened with when `resumed`. */
export interface IssueFeedSubscription extends Subscription {
  readonly head: IssueCursor
  /** true: what the caller held from this project stays valid and frames
   * follow its `after`. false: page a new copy with `issues.page`. */
  readonly resumed: boolean
}

/** Replay-to-live views and lists, and the agent catalog. Each lives on the connection it was made on;
 * when that connection is lost it ends `disconnected`, and the caller subscribes
 * again — a view from the last cursor it applied.
 *
 * `signal` gives an open up: aborted before the answer, the open rejects with
 * the signal's reason and the subscription is closed once answered; aborted
 * after, it is closed. Either way the next open of the same target is sent
 * only after that close (`subscription-gate.ts`), so a follower that stops and
 * follows again is never refused as its own duplicate. */
export interface SubscriptionApi {
  /** Follow semantic events without opening an agent. No batch is coalesced. */
  events(
    conversationId: string,
    handlers: EventSubscriptionHandlers,
    options?: {
      after?: string
      replay?: boolean
      kinds?: readonly ConversationEventKind[]
      signal?: AbortSignal
    },
  ): Promise<Subscription>
  /** Follow one conversation's view. With `after`, nothing behind that cursor is sent. */
  view(
    conversationId: string,
    handlers: ViewSubscriptionHandlers,
    options?: { after?: ConversationViewCursor; signal?: AbortSignal },
  ): Promise<Subscription>
  /** Follow the caller's conversation list. */
  list(
    handlers: ListSubscriptionHandlers,
    options?: { archived?: boolean; signal?: AbortSignal },
  ): Promise<Subscription>
  /** Follow the gateway's agent catalog: the catalog `agents.list` answers,
   * sent first and again whenever a paired environment connects,
   * disconnects or is revoked. Asks the same grant `agents.list` does. */
  agents(
    handlers: AgentsSubscriptionHandlers,
    options?: { signal?: AbortSignal },
  ): Promise<Subscription>
  /** Follow one artifact by itself, without following a chat it is in. */
  artifact(
    artifactId: string,
    handlers: ArtifactSubscriptionHandlers,
    options?: { signal?: AbortSignal },
  ): Promise<ArtifactSubscription>
  /** Follow one project's issues, or every project's when `projectId` is
   * null: the change feed from its head, or from `after` when that still
   * resumes. Page the snapshot with `issues.page` on the subscription this
   * answers. */
  issues(
    projectId: string | null,
    handlers: IssueFeedHandlers,
    options?: { after?: IssueCursor; owner?: WorkOwner; signal?: AbortSignal },
  ): Promise<IssueFeedSubscription>
}

/** What the API needs of the managed session: requests, events, and its state. */
export interface SubscriptionPort extends RpcRequester {
  onEvent(event: string, handler: (payload: unknown) => void): () => void
  onState(handler: (state: ConnectionState) => void): () => void
}

type Live = {
  event: string
  /** Other events of the same subscription, each frame the latest state. */
  sides?: readonly { event: string; check(payload: unknown): () => void }[]
  /** The method that stops it: the one beside the method that made it. */
  stop: string
  /** Check a frame; the returned delivery hands it to the caller. */
  check(payload: unknown): () => void
  ended(end: SubscriptionEnd): void
}

/** What arrived for an identity before its open registered it. */
type Unclaimed = {
  frame?: { event: string; payload: unknown }
  /** The latest frame of each side event, kept apart so it never replaces the main one. */
  sides?: Map<string, unknown>
  batches?: { event: string; payload: unknown }[]
  end?: SubscriptionEnd
}

/** Events whose frames are changes: each one is kept, in order. */
export const orderedEvents: ReadonlySet<string> = new Set([
  ProductEvent.ConversationEvents,
  ProductEvent.IssueChanged,
  ProductEvent.ConversationListed,
])

/** Events that are a subscription's second, latest-state stream. */
export const sideEvents: ReadonlySet<string> = new Set([
  ProductEvent.IssueSourceChanged,
  ProductEvent.IssueCounts,
  ProductEvent.IssueGithubChanged,
])

export function createSubscriptionApi(port: SubscriptionPort): SubscriptionApi {
  const session = {
    ...checkedRequests(port),
    onEvent: port.onEvent.bind(port),
    onState: port.onState.bind(port),
  }
  // The first read can take the passive delivery budget before the reply.
  const deadline = { atLeastMs: passiveReadTiming.minRequestTimeoutMs }
  const live = new Map<string, Live>()
  const gated = createSubscriptionGate()
  // Changes whenever the connection is lost: an identity from before means nothing after.
  let connection = 0
  // Frames of no live subscription, kept while an open is on its way: the
  // transport may hand over a subscribe's answer and its first frames in one
  // turn, before the open registers the identity the answer names. Its open
  // claims them; nothing else does. Views are replacements, so the last one
  // of each identity is enough, and its end after it. Semantic batches retain
  // their order within eventSubscriptionBufferBatches and end lagging past it.
  // A late frame of a
  // subscription already closed is kept too, never claimed (the gateway
  // never reuses an identity on a connection: `minted` in
  // `crates/nessa-gateway/src/product/subscription/connection.rs`): at most one frame for each
  // identity, and all of them let go once no open is on its way.
  let opening = 0
  const unclaimed = new Map<string, Unclaimed>()
  // Views, lists, and the single agent catalogue share this connection. The
  // published target limits bound identities even before an open names its own.
  const maxUnclaimedIdentities =
    subscriptionLimits.conversationTargets +
    subscriptionLimits.listTargets +
    subscriptionLimits.issueTargets +
    subscriptionLimits.artifactTargets +
    1
  let unclaimedBatches = 0
  let openingFailure: SubscriptionEnd | undefined
  const failOpening = (reason: "lagging" | "invalid_frame") => {
    openingFailure ??= { reason }
    unclaimed.clear()
    unclaimedBatches = 0
  }
  const hold = (id: string) => {
    if (opening === 0 || openingFailure) return undefined
    if (!unclaimed.has(id) && unclaimed.size >= maxUnclaimedIdentities) {
      failOpening("lagging")
      return undefined
    }
    const held = unclaimed.get(id) ?? {}
    unclaimed.set(id, held)
    return held
  }

  const invalidEnd = (entry: Live, end: SubscriptionEnd) =>
    (end.lastEventCursor !== undefined &&
      entry.event !== ProductEvent.ConversationEvents) ||
    (end.lastDelivered !== undefined && entry.event !== ProductEvent.ConversationView)

  const finish = (id: string, end: SubscriptionEnd) => {
    const entry = live.get(id)
    if (!entry) {
      const held = hold(id)
      if (held) held.end ??= end
      return
    }
    live.delete(id)
    if (invalidEnd(entry, end)) end = { reason: "invalid_frame" }
    if (end.reason === "invalid_frame") void unsubscribe(id, entry.stop)
    entry.ended(end)
  }
  const unsubscribe = (id: string, stop: string) =>
    session.request(stop, { subscriptionId: id }).then(
      () => undefined,
      // Already ended, or the connection is gone with it.
      () => undefined,
    )
  const route = (event: string, payload: unknown) => {
    const id = framedSubscription(payload)
    if (id === undefined) return
    const entry = live.get(id)
    if (!entry) {
      if (orderedEvents.has(event)) {
        if (opening === 0 || openingFailure) return
        let batch: object
        try {
          // Check before retaining: an unanswered open has no live owner to
          // validate a frame later, and malformed payloads cannot consume its budget.
          const checked = checkedEvent(event, payload)
          batch =
            event === ProductEvent.IssueChanged
              ? issueChangedFrame(payload)
              : event === ProductEvent.ConversationEvents
                ? (eventsFrame(payload) satisfies Omit<
                    ConversationEvents,
                    "subscriptionId"
                  >)
                : (checked as object)
        } catch {
          failOpening("invalid_frame")
          return
        }
        const held = hold(id)
        if (!held || held.end) return
        if (unclaimedBatches >= eventSubscriptionBufferBatches) {
          failOpening("lagging")
          return
        }
        held.batches ??= []
        held.batches.push({ event, payload: { subscriptionId: id, ...batch } })
        unclaimedBatches += 1
        return
      }
      const held = hold(id)
      if (held && held.end === undefined) {
        if (sideEvents.has(event)) (held.sides ??= new Map()).set(event, payload)
        else held.frame = { event, payload }
      }
      return
    }
    const check =
      entry.event === event
        ? entry.check
        : entry.sides?.find((side) => side.event === event)?.check
    if (!check) return
    let deliver: () => void
    try {
      deliver = check(checkedEvent(event, payload))
    } catch {
      live.delete(id)
      void unsubscribe(id, entry.stop)
      entry.ended({ reason: "invalid_frame" })
      return
    }
    deliver()
  }
  session.onEvent(ProductEvent.ConversationView, (payload) =>
    route(ProductEvent.ConversationView, payload),
  )
  session.onEvent(ProductEvent.ConversationEvents, (payload) =>
    route(ProductEvent.ConversationEvents, payload),
  )
  session.onEvent(ProductEvent.ConversationListed, (payload) =>
    route(ProductEvent.ConversationListed, payload),
  )
  session.onEvent(ProductEvent.AgentsListed, (payload) =>
    route(ProductEvent.AgentsListed, payload),
  )
  session.onEvent(ProductEvent.IssueChanged, (payload) =>
    route(ProductEvent.IssueChanged, payload),
  )
  session.onEvent(ProductEvent.IssueSourceChanged, (payload) =>
    route(ProductEvent.IssueSourceChanged, payload),
  )
  session.onEvent(ProductEvent.IssueCounts, (payload) =>
    route(ProductEvent.IssueCounts, payload),
  )
  session.onEvent(ProductEvent.IssueGithubChanged, (payload) =>
    route(ProductEvent.IssueGithubChanged, payload),
  )
  const onEnded = (payload: unknown) => {
    let ended: ConversationSubscriptionEnded
    try {
      ended = endedFrame(
        checkedEvent(ProductEvent.ConversationSubscriptionEnded, payload),
      )
    } catch {
      const id = framedSubscription(payload)
      if (id !== undefined) finish(id, { reason: "invalid_frame" })
      return
    }
    const { subscriptionId, ...end } = ended
    finish(subscriptionId, end)
  }
  session.onEvent(ProductEvent.ConversationSubscriptionEnded, onEnded)
  session.onEvent(ProductEvent.IssueSubscriptionEnded, onEnded)
  session.onState((state) => {
    if (state.status === "connected") return
    connection += 1
    unclaimed.clear()
    unclaimedBatches = 0
    openingFailure = undefined
    for (const id of [...live.keys()]) finish(id, { reason: "disconnected" })
  })

  async function open<A extends { subscriptionId: string } = { subscriptionId: string }>(
    method: string,
    params: unknown,
    entry: Live,
    signal: AbortSignal | undefined,
    answered: (value: unknown) => A = subscribeResult as unknown as (value: unknown) => A,
  ): Promise<Subscription & Omit<A, "subscriptionId">> {
    const on = connection
    let subscriptionId: string
    let answer: A
    let held: Unclaimed | undefined
    let failed: SubscriptionEnd | undefined
    opening += 1
    try {
      answer = answered(await session.request(method, params, deadline))
      subscriptionId = answer.subscriptionId
      held = unclaimed.get(subscriptionId)
      unclaimed.delete(subscriptionId)
      unclaimedBatches -= held?.batches?.length ?? 0
      failed = openingFailure
    } finally {
      opening -= 1
      if (opening === 0) {
        unclaimed.clear()
        unclaimedBatches = 0
        openingFailure = undefined
      }
    }
    const { subscriptionId: _id, ...opened } = answer
    if (on !== connection) {
      // Answered just before that connection was lost.
      queueMicrotask(() => entry.ended({ reason: "disconnected" }))
      return { ...opened, id: subscriptionId, close: async () => undefined }
    }
    if (failed) {
      // An early frame cannot yet be attributed to its unanswered open. End
      // every affected open honestly and release the actual identity it returns.
      entry.ended(failed)
      await unsubscribe(subscriptionId, entry.stop)
      return { ...opened, id: subscriptionId, close: async () => undefined }
    }
    live.set(subscriptionId, entry)
    // What arrived with the answer, in the order it came; nothing of an open
    // given up on its way, which the gate closes next.
    if (signal?.aborted) held = undefined
    if (held?.end && invalidEnd(entry, held.end)) {
      finish(subscriptionId, { reason: "invalid_frame" })
      held = undefined
    }
    if (held?.frame) route(held.frame.event, held.frame.payload)
    for (const batch of held?.batches ?? []) route(batch.event, batch.payload)
    for (const [event, payload] of held?.sides ?? [])
      if (live.has(subscriptionId)) route(event, payload)
    // A held frame that failed its checks has ended it already.
    if (held?.end && live.has(subscriptionId)) finish(subscriptionId, held.end)
    return {
      ...opened,
      id: subscriptionId,
      close: async () => {
        if (live.get(subscriptionId) !== entry) return
        live.delete(subscriptionId)
        await unsubscribe(subscriptionId, entry.stop)
      },
    }
  }

  return {
    events: async (conversationId, handlers, options = {}) => {
      if (!conversationIdPattern.test(conversationId))
        return Promise.reject(new TypeError("Invalid conversation ID"))
      const params = eventSubscribeOptions(conversationId, options)
      return gated(`events:${conversationId}`, options.signal, () =>
        open(
          ProductMethod.ConversationSubscribeEvents,
          params,
          {
            event: ProductEvent.ConversationEvents,
            stop: ProductMethod.ConversationUnsubscribe,
            check: (payload) => {
              const batch = eventsFrame(payload)
              return () => handlers.batch(batch)
            },
            ended: (end) => handlers.ended(end),
          },
          options.signal,
        ),
      )
    },
    view: (conversationId, handlers, options = {}) => {
      if (!conversationIdPattern.test(conversationId))
        return Promise.reject(new TypeError("Invalid conversation ID"))
      if (options.after !== undefined && !validViewCursor(options.after))
        return Promise.reject(new TypeError("Invalid view cursor"))
      return gated(`view:${conversationId}`, options.signal, () =>
        open(
          ProductMethod.ConversationSubscribe,
          options.after === undefined
            ? { conversationId }
            : { conversationId, after: options.after },
          {
            event: ProductEvent.ConversationView,
            stop: ProductMethod.ConversationUnsubscribe,
            check: (payload) => {
              const frame = viewedFrame(payload, conversationId)
              return () => handlers.view(frame)
            },
            ended: (end) => handlers.ended(end),
          },
          options.signal,
        ),
      )
    },
    list: (handlers, options = {}) => {
      const archived = options.archived ?? false
      const fold = listFold()
      return gated(`list:${archived}`, options.signal, () =>
        open(
          ProductMethod.ConversationSubscribeList,
          options.archived === undefined ? {} : { archived },
          {
            event: ProductEvent.ConversationListed,
            stop: ProductMethod.ConversationUnsubscribe,
            check: (payload) => {
              const frame = listedFrame(payload, archived)
              return () => {
                const list = fold(frame)
                if (list?.complete) handlers.list(list)
                else if (list) handlers.firstRows?.(list)
              }
            },
            ended: (end) => handlers.ended(end),
          },
          options.signal,
        ),
      )
    },
    agents: (handlers, options = {}) =>
      gated("agents", options.signal, () =>
        open(
          ProductMethod.AgentsSubscribe,
          {},
          {
            event: ProductEvent.AgentsListed,
            stop: ProductMethod.AgentsUnsubscribe,
            check: (payload) => {
              const catalog = agentsListedFrame(payload)
              return () => handlers.catalog(catalog)
            },
            ended: (end) => handlers.ended(end),
          },
          options.signal,
        ),
      ),
    artifact: (artifactId, handlers, options = {}) =>
      gated(`artifact:${artifactId}`, options.signal, () =>
        open(
          ProductMethod.ArtifactSubscribe,
          { artifactId },
          {
            event: ProductEvent.ArtifactChanged,
            stop: ProductMethod.ArtifactUnsubscribe,
            check: () => () => undefined,
            ended: (end) => handlers.ended(end),
          },
          options.signal,
          (value) => {
            const { subscriptionId, change } = value as ArtifactSubscribeResult
            return { subscriptionId, change }
          },
        ),
      ),
    issues: (projectId, handlers, options = {}) => {
      if (projectId !== null && projectId.length === 0)
        return Promise.reject(new TypeError("Invalid project ID"))
      const whose = options.owner ? `${options.owner.kind}:${options.owner.id}@` : ""
      return gated(`issues:${whose}${projectId ?? "*"}`, options.signal, () =>
        open(
          ProductMethod.IssueSubscribe,
          {
            ...(options.owner === undefined ? {} : { owner: options.owner }),
            ...(projectId === null ? {} : { projectId }),
            ...(options.after === undefined ? {} : { after: options.after }),
          },
          {
            event: ProductEvent.IssueChanged,
            stop: ProductMethod.IssueUnsubscribe,
            check: (payload) => {
              const frame = issueChangedFrame(payload)
              return () => handlers.changes(frame)
            },
            sides: [
              {
                event: ProductEvent.IssueSourceChanged,
                check: (payload) => {
                  const frame = issueSourceChangedFrame(payload)
                  return () => handlers.sourceChanged?.(frame)
                },
              },
              {
                event: ProductEvent.IssueCounts,
                check: (payload) => {
                  const frame = issueCountsFrame(payload)
                  return () => handlers.counts?.(frame)
                },
              },
              {
                event: ProductEvent.IssueGithubChanged,
                check: (payload) => {
                  const frame = issueGithubChangedFrame(payload)
                  return () => handlers.githubChanged?.(frame)
                },
              },
            ],
            ended: (end) => handlers.ended(end),
          },
          options.signal,
          issueSubscribeResult,
        ),
      )
    },
  }
}
