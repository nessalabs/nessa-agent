import type { Follower } from "../application/connection-follows.js"
import type { Following, FollowOptions } from "../application/following.js"
import {
  ProductMethod,
  type AgentsListResult,
  type ArtifactsFollowed,
  type SessionEvent,
  type SessionEventKind,
  type SessionsListFollowed,
  type SessionViewCursor,
  type SessionViewFollowed,
  type IssuesFollowed,
  type IssuesFollowParams,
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

export type IssuesToFollow = Omit<IssuesFollowParams, "followId" | "after">

export type SessionEventsOptions = Omit<FollowOptions, "shown"> & {
  readonly from?: "first"
  readonly kinds?: readonly SessionEventKind[]
}

export type SessionViewOptions = Omit<FollowOptions, "after" | "shown"> & {
  readonly shown?: SessionViewCursor
}

export type ClientFollows = {
  readonly agents: {
    follow(options?: Omit<FollowOptions, "after">): Following<AgentsListResult>
  }
  readonly artifacts: {
    follow(
      artifactId: string,
      options?: Omit<FollowOptions, "after"> & { readonly sessionId?: string },
    ): Following<ArtifactsFollowed>
  }
  readonly issues: {
    follow(what?: IssuesToFollow, options?: FollowOptions): Following<IssuesFollowed>
  }
  readonly sessions: {
    follow(
      conversationId: string,
      options?: SessionEventsOptions,
    ): Following<SessionEvent>
    followView(
      conversationId: string,
      options?: SessionViewOptions,
    ): Following<SessionViewFollowed>
    followList(
      what?: { readonly archived?: boolean },
      options?: FollowOptions,
    ): Following<SessionsListFollowed>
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
    follow: (artifactId, { sessionId, ...options } = {}) =>
      follower.follow(
        {
          method: ProductMethod.ArtifactsFollow,
          params: { artifactId, ...(sessionId !== undefined && { sessionId }) },
          read: (change) =>
            checkedChange("artifacts.follow", change) as ArtifactsFollowed,
        },
        options,
      ),
  },
  issues: {
    follow: (what = {}, options) =>
      follower.follow(
        {
          method: ProductMethod.IssuesFollow,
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
          method: ProductMethod.SessionsFollow,
          params: {
            sessionId: conversationId,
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
            method: ProductMethod.SessionsFollowView,
            params: { sessionId: conversationId },
            read: (change) => conversationViewFollowed(change, conversationId),
          },
          { ...options, shown: shown !== undefined },
        ),
        shown,
      ),
    followList: ({ archived } = {}, options) =>
      follower.follow(
        {
          method: ProductMethod.SessionsFollowList,
          params: archived === undefined ? {} : { archived },
          read: (change) => conversationListFollowed(change, archived ?? false),
        },
        options,
      ),
  },
})
