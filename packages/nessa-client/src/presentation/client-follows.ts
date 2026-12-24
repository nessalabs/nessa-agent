import type { Follower } from "../application/connection-follows.js"
import type { Following, FollowOptions } from "../application/following.js"
import {
  ProductMethod,
  type AgentsListResult,
  type ArtifactFollowed,
  type ConversationEvent,
  type ConversationEventKind,
  type ConversationListFollowed,
  type ConversationViewCursor,
  type ConversationViewFollowed,
  type IssueFollowed,
  type IssueFollowParams,
} from "../generated/product.js"
import { agentsList } from "../protocol/agents-validate.js"
import {
  conversationListFollowed,
  conversationViewFollowed,
} from "../protocol/conversation-validate.js"
import { conversationEvent } from "../protocol/event-validate.js"
import { issueFollowed } from "../protocol/issue-validate.js"
import { checkedChange } from "../protocol/product-shape.js"
import { neverBack } from "./never-back.js"

export type IssuesFollowed = Omit<IssueFollowParams, "followId" | "after">

export type SessionEventsOptions = Omit<FollowOptions, "shown"> & {
  readonly from?: "first"
  readonly kinds?: readonly ConversationEventKind[]
}

export type SessionViewOptions = Omit<FollowOptions, "after" | "shown"> & {
  readonly shown?: ConversationViewCursor
}

export type ClientFollows = {
  readonly agents: {
    follow(options?: Omit<FollowOptions, "after">): Following<AgentsListResult>
  }
  readonly artifacts: {
    follow(
      artifactId: string,
      options?: Omit<FollowOptions, "after"> & { readonly conversationId?: string },
    ): Following<ArtifactFollowed>
  }
  readonly issues: {
    follow(what?: IssuesFollowed, options?: FollowOptions): Following<IssueFollowed>
  }
  readonly sessions: {
    follow(
      conversationId: string,
      options?: SessionEventsOptions,
    ): Following<ConversationEvent>
    followView(
      conversationId: string,
      options?: SessionViewOptions,
    ): Following<ConversationViewFollowed>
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
    follow: (artifactId, { conversationId, ...options } = {}) =>
      follower.follow(
        {
          method: ProductMethod.ArtifactFollow,
          params: { artifactId, ...(conversationId !== undefined && { conversationId }) },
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
    followView: (conversationId, { shown, ...options } = {}) =>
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
