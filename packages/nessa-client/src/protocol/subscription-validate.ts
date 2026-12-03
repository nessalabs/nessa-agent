import {
  conversationSubscriptionIdPattern,
  ConversationSubscriptionEndReason,
  ConversationEventKind,
  eventSubscriptionBounds,
  conversationEventMetadataRules,
} from "../generated/product.js"
import type {
  AgentsListResult,
  ConversationListResult,
  ConversationSubscribeResult,
  ConversationSubscriptionEnded,
  ConversationView,
  ConversationViewCursor,
  ConversationEvent,
  ConversationEvents,
  ConversationSubscribeEventsParams,
} from "../generated/product.js"
import { agentsList } from "./agents-validate.js"
import {
  conversationListChange,
  conversationView,
  type ConversationListChange,
} from "./conversation-validate.js"
import { fitsProductShape } from "./product-shape.js"

const ID = new RegExp(conversationSubscriptionIdPattern)
const REASONS: readonly string[] = Object.values(ConversationSubscriptionEndReason)
const EVENT_KINDS: readonly string[] = Object.values(ConversationEventKind)

function boundedCharacters(value: unknown, max: number): value is string {
  return typeof value === "string" && value.length > 0 && [...value].length <= max
}

/** Opaque event cursors are bounded at the boundary and interpreted by the gateway. */
export function validEventCursor(value: unknown): value is string {
  return boundedCharacters(value, eventSubscriptionBounds.maxCursorCharacters)
}

/** Capture and validate event subscription input before the first await. */
export function eventSubscribeOptions(
  conversationId: string,
  options: { after?: string; replay?: boolean; kinds?: readonly ConversationEventKind[] },
): ConversationSubscribeEventsParams {
  const { after, replay } = options
  if (after !== undefined && !validEventCursor(after))
    throw new TypeError("Invalid event cursor")
  if (replay !== undefined && typeof replay !== "boolean")
    throw new TypeError("Invalid replay option")
  if (after !== undefined && replay !== undefined)
    throw new TypeError("Choose after or replay")
  if (
    options.kinds !== undefined &&
    (!Array.isArray(options.kinds) ||
      options.kinds.length < eventSubscriptionBounds.minKinds ||
      options.kinds.length > eventSubscriptionBounds.maxKinds)
  )
    throw new TypeError("Invalid event kinds")
  const kinds = options.kinds === undefined ? undefined : [...options.kinds]
  if (
    kinds !== undefined &&
    (kinds.length < eventSubscriptionBounds.minKinds ||
      kinds.length > eventSubscriptionBounds.maxKinds ||
      (eventSubscriptionBounds.uniqueKinds && new Set(kinds).size !== kinds.length) ||
      kinds.some((kind) => !EVENT_KINDS.includes(kind)))
  )
    throw new TypeError("Invalid event kinds")
  return {
    conversationId,
    ...(after === undefined ? {} : { after }),
    ...(replay === undefined ? {} : { replay }),
    ...(kinds === undefined ? {} : { kinds }),
  }
}

/** A bounded semantic batch. Its cursor is a checkpoint, not a view cursor. */
export function eventsFrame(value: unknown): Omit<ConversationEvents, "subscriptionId"> {
  if (
    !record(value) ||
    !validEventCursor(value.cursor) ||
    !Array.isArray(value.events) ||
    value.events.length > eventSubscriptionBounds.maxBatchEvents
  )
    throw new TypeError("Invalid event batch")
  const events = value.events.map((event: unknown): ConversationEvent => {
    if (
      !record(event) ||
      !validEventCursor(event.id) ||
      !validEventCursor(event.cursor) ||
      event.id !== event.cursor ||
      typeof event.kind !== "string" ||
      !EVENT_KINDS.includes(event.kind)
    )
      throw new TypeError("Invalid semantic event")
    for (const [key, max] of [
      ["executionId", eventSubscriptionBounds.maxExecutionIdCharacters],
      ["toolId", eventSubscriptionBounds.maxToolIdCharacters],
      ["name", eventSubscriptionBounds.maxNameCharacters],
      ["status", eventSubscriptionBounds.maxStatusCharacters],
      ["outcome", eventSubscriptionBounds.maxOutcomeCharacters],
    ] as const) {
      if (Object.hasOwn(event, key) && !boundedCharacters(event[key], max))
        throw new TypeError("Invalid semantic event metadata")
    }
    if (
      !conversationEventMetadataRules.some(
        (rule) =>
          rule.kind === event.kind &&
          rule.required.every((field) => Object.hasOwn(event, field)) &&
          rule.forbidden.every((field) => !Object.hasOwn(event, field)) &&
          Object.entries(rule.values).every(
            ([field, values]) =>
              !Object.hasOwn(event, field) ||
              (values as readonly unknown[]).includes(event[field]),
          ),
      )
    )
      throw new TypeError("Contradictory semantic event metadata")
    return { ...event } as unknown as ConversationEvent
  })
  return { cursor: value.cursor, events }
}

function record(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value)
}

/** An identity this connection minted; it means nothing on another one. */
export function validSubscriptionId(value: unknown): value is string {
  return typeof value === "string" && ID.test(value)
}

/** A view cursor as the schema bounds it. */
export function validViewCursor(value: unknown): value is ConversationViewCursor {
  return fitsProductShape(value, "ConversationViewCursor")
}

export function subscribeResult(value: unknown): ConversationSubscribeResult {
  if (!record(value)) throw new TypeError("Invalid subscription response")
  if (!validSubscriptionId(value.subscriptionId))
    throw new TypeError("Invalid subscription response")
  return { subscriptionId: value.subscriptionId }
}

/** The subscription a frame names, before its body is checked by the one that holds it. */
export function framedSubscription(value: unknown): string | undefined {
  return record(value) && validSubscriptionId(value.subscriptionId)
    ? value.subscriptionId
    : undefined
}

/** A `conversation.view` frame for `conversationId`, checked as `conversation.read` is. */
export function viewedFrame(
  value: unknown,
  conversationId: string,
): { cursor: ConversationViewCursor; view: ConversationView } {
  if (!record(value)) throw new TypeError("Invalid conversation view frame")
  if (!validViewCursor(value.cursor))
    throw new TypeError("Invalid conversation view cursor")
  return { cursor: value.cursor, view: conversationView(value.view, conversationId) }
}

/** A `conversation.listed` frame, checked as `conversation.list` is. */
export function listedFrame(value: unknown, archived: boolean): ConversationListChange {
  if (!record(value)) throw new TypeError("Invalid conversation list frame")
  return conversationListChange(value, archived)
}

/**
 * Folds a list subscription's frames into the list they add up to. A replay
 * collects into a list of its own, so what was held stays until the pass
 * that replaces it is whole. A pass's list is answered on its last frame,
 * newest first; earlier frames answer nothing.
 */
export function listFold(): (
  frame: ConversationListChange,
) => ConversationListResult | undefined {
  let held = new Map<string, ConversationListChange["conversations"][number]>()
  let replay: typeof held | undefined
  return (frame) => {
    if (frame.replace) replay = new Map()
    const into = replay ?? held
    for (const id of frame.removed) into.delete(id)
    for (const row of frame.conversations) into.set(row.conversationId, row)
    if (!frame.complete) return undefined
    if (replay) held = replay
    replay = undefined
    return {
      conversations: [...held.values()].sort(
        (left, right) =>
          right.updatedAtMs - left.updatedAtMs ||
          (left.conversationId < right.conversationId ? -1 : 1),
      ),
      complete: true,
      serverNowMs: frame.serverNowMs,
    }
  }
}

/** An `agents.listed` frame, checked as `agents.list` is. */
export function agentsListedFrame(value: unknown): AgentsListResult {
  if (!record(value)) throw new TypeError("Invalid agent catalog frame")
  return agentsList(value.catalog)
}

/** A `conversation.subscriptionEnded` frame. */
export function endedFrame(value: unknown): ConversationSubscriptionEnded {
  if (
    !record(value) ||
    !validSubscriptionId(value.subscriptionId) ||
    typeof value.reason !== "string" ||
    !REASONS.includes(value.reason) ||
    (Object.hasOwn(value, "code") &&
      (typeof value.code !== "string" || value.code.length === 0)) ||
    (Object.hasOwn(value, "lastDelivered") && Object.hasOwn(value, "lastEventCursor")) ||
    (Object.hasOwn(value, "lastDelivered") && !validViewCursor(value.lastDelivered)) ||
    (Object.hasOwn(value, "lastEventCursor") && !validEventCursor(value.lastEventCursor))
  )
    throw new TypeError("Invalid subscription end frame")
  return value as unknown as ConversationSubscriptionEnded
}
