import type { Follower } from "../application/connection-follows.js"
import type { Following, FollowOptions } from "../application/following.js"
import {
  ProductMethod,
  type ConversationEvent,
  type ConversationEventKind,
} from "../generated/product.js"
import { conversationEvent } from "../protocol/event-validate.js"

/** Which events of a chat to follow, and where a fresh start begins. */
export interface ConversationEventsOptions extends Omit<FollowOptions, "shown"> {
  /** Begin at the chat's first event. Without it, only events saved from now on. */
  readonly from?: "first"
  /** Only these kinds. Without it, every kind. */
  readonly kinds?: readonly ConversationEventKind[]
}

export interface ConversationEventsApi {
  /** Each saved event once and in order, across lost connections. Opens no agent. */
  follow(
    conversationId: string,
    options?: ConversationEventsOptions,
  ): Following<ConversationEvent>
}

export function createConversationEventsApi(follower: Follower): ConversationEventsApi {
  return {
    follow: (conversationId, { from, kinds, ...options } = {}) =>
      follower.follow(
        {
          method: ProductMethod.ConversationFollowEvents,
          params: {
            conversationId,
            ...(from === undefined ? {} : { from }),
            ...(kinds === undefined ? {} : { kinds: [...kinds] }),
          },
          read: conversationEvent,
        },
        options,
      ),
  }
}
