import type { Follower } from "../application/connection-follows.js"
import type { Following, FollowOptions } from "../application/following.js"
import { ProductMethod, type ConversationViewFollowed } from "../generated/product.js"
import { conversationViewFollowed } from "../protocol/conversation-validate.js"

export interface ConversationViewApi {
  follow(
    conversationId: string,
    options?: Omit<FollowOptions, "after">,
  ): Following<ConversationViewFollowed>
}

export function createConversationViewApi(follower: Follower): ConversationViewApi {
  return {
    follow: (conversationId, options) =>
      follower.follow(
        {
          method: ProductMethod.ConversationFollowView,
          params: { conversationId },
          read: (change) => conversationViewFollowed(change, conversationId),
        },
        options,
      ),
  }
}
