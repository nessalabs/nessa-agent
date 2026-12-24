import type { Follower } from "../application/connection-follows.js"
import type { Following, FollowOptions } from "../application/following.js"
import {
  ProductMethod,
  type ConversationViewCursor,
  type ConversationViewFollowed,
} from "../generated/product.js"
import { conversationViewFollowed } from "../protocol/conversation-validate.js"

export interface ConversationViewOptions extends Omit<FollowOptions, "after" | "shown"> {
  readonly shown?: ConversationViewCursor
}

export interface ConversationViewApi {
  follow(
    conversationId: string,
    options?: ConversationViewOptions,
  ): Following<ConversationViewFollowed>
}

export function createConversationViewApi(follower: Follower): ConversationViewApi {
  return {
    follow: (conversationId, { shown, ...options } = {}) =>
      neverBack(
        follower.follow(
          {
            method: ProductMethod.ConversationFollowView,
            params: { conversationId },
            read: (change) => conversationViewFollowed(change, conversationId),
          },
          { ...options, shown: shown !== undefined },
        ),
        shown,
      ),
  }
}

function neverBack(
  views: Following<ConversationViewFollowed>,
  shown: ConversationViewCursor | undefined,
): Following<ConversationViewFollowed> {
  let whole = shown
  return {
    [Symbol.asyncIterator]() {
      return this
    },
    async next() {
      for (;;) {
        const step = await views.next()
        const newest = step.done ? undefined : step.value.changes.at(-1)
        if (!newest) return step
        if (!whole || !isBehind(newest.cursor, whole)) {
          if (!step.value.more) whole = newest.cursor
          return step
        }
        if (!step.value.more) return { value: { ...step.value, changes: [] } }
      }
    },
    return: () => views.return(),
    throw: (error) => views.throw(error),
  }
}

function isBehind(
  cursor: ConversationViewCursor,
  shown: ConversationViewCursor,
): boolean {
  return (
    cursor.incarnation === shown.incarnation &&
    BigInt(cursor.position) < BigInt(shown.position)
  )
}
