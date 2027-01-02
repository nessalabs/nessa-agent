import type { Follower } from "../application/connection-follows.js"
import { answerOf, type Answer, type AnswerOptions } from "../application/answer.js"
import type { Following, FollowOptions } from "../application/following.js"
import {
  ProductMethod,
  type AgentsListResult,
  type AgentTabsFollowed,
  type ArtifactsFollowed,
  type BookmarksFollowed,
  type SessionEvent,
  type SessionEventKind,
  type SessionsListFollowed,
  type SessionViewCursor,
  type SessionViewFollowed,
  type IssuesFollowed,
  type IssuesFollowParams,
  type KeptPagesFollowed,
  type PluginRecord,
  type ProjectRulesFollowed,
  type RemindersFollowed,
  type TurnFollowed,
  type WorkflowRun,
  type WorkflowRunsListResult,
  type WorkflowsListResult,
} from "../generated/product.js"
import type { pluginFollows } from "../generated/product-groups.js"
import { agentsList } from "../protocol/agents-validate.js"
import {
  conversationListFollowed,
  conversationViewFollowed,
} from "../protocol/conversation-validate.js"
import { conversationEvent } from "../protocol/event-validate.js"
import { issueFollowed } from "../protocol/issue-validate.js"
import { checkedChange } from "../protocol/product-shape.js"
import { turnFollowed } from "../protocol/turn-validate.js"
import { neverBack } from "./never-back.js"

export type IssuesToFollow = Omit<IssuesFollowParams, "followId" | "after">

export type SessionEventsOptions = Omit<FollowOptions, "shown"> & {
  readonly from?: "first"
  readonly kinds?: readonly SessionEventKind[]
}

export type SessionViewOptions = Omit<FollowOptions, "after" | "shown"> & {
  readonly shown?: SessionViewCursor
}

export type TurnToFollow = {
  readonly sessionId: string
  readonly turnId: string
}

type PictureOptions = Omit<FollowOptions, "after">

export type ClientFollows = {
  readonly agents: {
    follow(options?: PictureOptions): Following<AgentsListResult>
  }
  readonly artifacts: {
    follow(
      artifactId: string,
      options?: PictureOptions & { readonly sessionId?: string },
    ): Following<ArtifactsFollowed>
    followKeptPages(options?: PictureOptions): Following<KeptPagesFollowed>
  }
  readonly issues: {
    follow(what?: IssuesToFollow, options?: FollowOptions): Following<IssuesFollowed>
  }
  readonly projects: {
    followRules(options?: PictureOptions): Following<ProjectRulesFollowed>
  }
  readonly records: {
    follow(
      what?: { readonly prefix?: string },
      options?: FollowOptions,
    ): Following<PluginRecord>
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
    followTurnView(turn: TurnToFollow, options?: PictureOptions): Following<TurnFollowed>
    answer(turn: TurnToFollow, options?: AnswerOptions): Promise<Answer>
  }
  readonly window: {
    followAgentTabs(options?: PictureOptions): Following<AgentTabsFollowed>
    followBookmarks(options?: PictureOptions): Following<BookmarksFollowed>
    followReminders(options?: PictureOptions): Following<RemindersFollowed>
  }
  readonly workflows: {
    followList(options?: PictureOptions): Following<WorkflowsListResult>
    followRunList(
      workflowId: string,
      options?: PictureOptions,
    ): Following<WorkflowRunsListResult>
    followRunView(runId: string, options?: PictureOptions): Following<WorkflowRun>
  }
}

type Allowed = typeof pluginFollows

export type PluginFollows = {
  readonly [Group in keyof Allowed]: Pick<
    ClientFollows[Group],
    (keyof Allowed[Group] | "answer") & keyof ClientFollows[Group]
  >
}

export const pluginClientFollows: (follower: Follower) => PluginFollows = (follower) => {
  const {
    window: _window,
    projects: _projects,
    artifacts,
    ...open
  } = clientFollows(follower)
  return { ...open, artifacts: { follow: artifacts.follow } }
}

const followTurnView = (
  follower: Follower,
  { sessionId, turnId }: TurnToFollow,
  options?: PictureOptions,
) =>
  follower.follow(
    {
      method: ProductMethod.TurnsFollowView,
      params: { sessionId, turnId },
      read: turnFollowed,
    },
    options,
  )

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
    followKeptPages: (options) =>
      follower.follow(
        {
          method: ProductMethod.KeptPagesFollow,
          params: {},
          read: (change) =>
            checkedChange("keptPages.follow", change) as KeptPagesFollowed,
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
  projects: {
    followRules: (options) =>
      follower.follow(
        {
          method: ProductMethod.ProjectsFollowRules,
          params: {},
          read: (change) =>
            checkedChange("projects.followRules", change) as ProjectRulesFollowed,
        },
        options,
      ),
  },
  records: {
    follow: ({ prefix } = {}, options) =>
      follower.follow(
        {
          method: ProductMethod.RecordsFollow,
          params: prefix === undefined ? {} : { prefix },
          read: (change) => checkedChange("records.follow", change) as PluginRecord,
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
    followTurnView: (turn, options) => followTurnView(follower, turn, options),
    answer: (turn, options) =>
      answerOf((signal) => followTurnView(follower, turn, signal && { signal }), options),
  },
  window: {
    followAgentTabs: (options) =>
      follower.follow(
        {
          method: ProductMethod.WindowFollowAgentTabs,
          params: {},
          read: (change) =>
            checkedChange("window.followAgentTabs", change) as AgentTabsFollowed,
        },
        options,
      ),
    followBookmarks: (options) =>
      follower.follow(
        {
          method: ProductMethod.BookmarksFollow,
          params: {},
          read: (change) =>
            checkedChange("bookmarks.follow", change) as BookmarksFollowed,
        },
        options,
      ),
    followReminders: (options) =>
      follower.follow(
        {
          method: ProductMethod.RemindersFollow,
          params: {},
          read: (change) =>
            checkedChange("reminders.follow", change) as RemindersFollowed,
        },
        options,
      ),
  },
  workflows: {
    followList: (options) =>
      follower.follow(
        {
          method: ProductMethod.WorkflowsFollowList,
          params: {},
          read: (change) =>
            checkedChange("workflows.followList", change) as WorkflowsListResult,
        },
        options,
      ),
    followRunList: (workflowId, options) =>
      follower.follow(
        {
          method: ProductMethod.WorkflowRunsFollowList,
          params: { workflowId },
          read: (change) =>
            checkedChange("workflowRuns.followList", change) as WorkflowRunsListResult,
        },
        options,
      ),
    followRunView: (runId, options) =>
      follower.follow(
        {
          method: ProductMethod.WorkflowRunsFollowView,
          params: { runId },
          read: (change) =>
            checkedChange("workflowRuns.followView", change) as WorkflowRun,
        },
        options,
      ),
  },
})
