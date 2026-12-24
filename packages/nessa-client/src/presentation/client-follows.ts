import type { Follower } from "../application/connection-follows.js"
import type { Following, FollowOptions } from "../application/following.js"
import {
  ProductMethod,
  type AgentsListResult,
  type ArtifactFollowed,
  type ConversationListFollowed,
  type IssueFollowed,
  type IssueFollowParams,
} from "../generated/product.js"
import { agentsList } from "../protocol/agents-validate.js"
import { conversationListFollowed } from "../protocol/conversation-validate.js"
import { issueFollowed } from "../protocol/issue-validate.js"
import { checkedChange } from "../protocol/product-shape.js"

export type IssuesFollowed = Omit<IssueFollowParams, "followId" | "after">

export type ClientFollows = {
  readonly agents: {
    follow(options?: Omit<FollowOptions, "after">): Following<AgentsListResult>
  }
  readonly artifacts: {
    follow(
      artifactId: string,
      options?: Omit<FollowOptions, "after">,
    ): Following<ArtifactFollowed>
  }
  readonly issues: {
    follow(what?: IssuesFollowed, options?: FollowOptions): Following<IssueFollowed>
  }
  readonly sessions: {
    followList(
      what?: { readonly archived?: boolean },
      options?: FollowOptions,
    ): Following<ConversationListFollowed>
  }
}

export const clientFollows = (follower: Follower): ClientFollows => ({
  agents: {
    follow: (options) =>
      follower.follow(
        {
          method: ProductMethod.AgentsFollow,
          params: {},
          read: (change) => agentsList(checkedChange("agents.follow", change)),
        },
        options,
      ),
  },
  artifacts: {
    follow: (artifactId, options) =>
      follower.follow(
        {
          method: ProductMethod.ArtifactFollow,
          params: { artifactId },
          read: (change) => checkedChange("artifact.follow", change) as ArtifactFollowed,
        },
        options,
      ),
  },
  issues: {
    follow: (what = {}, options) =>
      follower.follow(
        {
          method: ProductMethod.IssueFollow,
          params: what,
          read: issueFollowed,
        },
        options,
      ),
  },
  sessions: {
    followList: ({ archived } = {}, options) =>
      follower.follow(
        {
          method: ProductMethod.ConversationFollowList,
          params: archived === undefined ? {} : { archived },
          read: (change) => conversationListFollowed(change, archived ?? false),
        },
        options,
      ),
  },
})
