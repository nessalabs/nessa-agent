import type { Follower } from "../application/connection-follows.js"
import type { Following, FollowOptions } from "../application/following.js"
import {
  ProductMethod,
  type ConversationEvent,
  type ConversationEventKind,
} from "../generated/product.js"
import { conversationEvent } from "../protocol/event-validate.js"

export interface ConversationEventsOptions extends Omit<FollowOptions, "shown"> {
  readonly from?: "first"
  readonly kinds?: readonly ConversationEventKind[]
}

export interface ConversationEventsApi {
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
