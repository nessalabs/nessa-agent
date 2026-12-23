import type { Follower } from "../application/connection-follows.js"
import type { Following, FollowOptions } from "../application/following.js"
import { ProductMethod, type ConversationListFollowed } from "../generated/product.js"
import { conversationListFollowed } from "../protocol/conversation-validate.js"

export interface ConversationListApi {
  follow(
    what?: { readonly archived?: boolean },
    options?: FollowOptions,
  ): Following<ConversationListFollowed>
}

export function createConversationListApi(follower: Follower): ConversationListApi {
  return {
    follow: ({ archived } = {}, options) =>
      follower.follow(
        {
          method: ProductMethod.ConversationFollowList,
          params: archived === undefined ? {} : { archived },
          read: (change) => conversationListFollowed(change, archived ?? false),
        },
        options,
      ),
  }
}
