/**
 * What the Issues layout needs of the world: one gateway's issue methods and
 * feed, found by the gateway that owns a project. Every call on a project goes
 * through that gateway; nothing here holds issue state.
 */
import type {
  Issue,
  IssueCard,
  IssueChangesFrame,
  IssueCursor,
  IssueEntryAck,
  IssuePageResult,
  IssueReadResult,
  IssueSourceResult,
  SubscriptionEnd,
} from "@nessa/client"

/** An open feed: where it started and how to stop it. */
export interface IssueFeed {
  readonly id: string
  readonly head: IssueCursor
  readonly resumed: boolean
  close(): Promise<void>
}

export interface IssueFeedEvents {
  changes(frame: IssueChangesFrame): void
  ended(end: SubscriptionEnd): void
}

/** One gateway's issues (`client.issues` and `client.subscriptions.issues`). */
export interface IssuesGateway {
  follow(
    projectId: string,
    events: IssueFeedEvents,
    options: { after?: IssueCursor; signal?: AbortSignal },
  ): Promise<IssueFeed>
  page(
    subscriptionId: string,
    options: { cursor?: { number: number }; closedSince?: number },
  ): Promise<IssuePageResult>
  read(issueId: string, options?: { before?: string }): Promise<IssueReadResult>
  readText(params: {
    issue: string
    entryId?: string
    field?: "description" | "body" | "from" | "to"
  }): Promise<{ text: string; bytes: number }>
  create(params: {
    projectId: string
    title: string
    description?: string
    parent?: string
    leadThreadId?: string
  }): Promise<Issue>
  setStatus(params: {
    issue: string
    version: number
    action: "close" | "cancel" | "reopen" | "park" | "unpark"
  }): Promise<Issue>
  handOff(params: {
    issue: string
    version: number
    threadId: string | null
  }): Promise<Issue>
  comment(params: { issue: string; body: string }): Promise<IssueEntryAck>
  readSource(projectId: string): Promise<IssueSourceResult>
  setSource(params: {
    projectId: string
    source: { kind: "nessa" | "github"; repository?: string }
  }): Promise<IssueSourceResult>
  sync(projectId: string): Promise<unknown>
}

/** Finds the gateway that owns a project; undefined when the window has none for it. */
export interface IssuesSource {
  gateway(gatewayId: string): IssuesGateway | undefined
}

/** What the follower waits with: injected so tests and the seeded window control time. */
export interface IssuesTimers {
  after(ms: number, run: () => void): () => void
  now(): number
}

export interface IssuesDependencies {
  readonly issues?: IssuesSource
  readonly issueTimers: IssuesTimers
  readonly newId: () => string
}

export type { IssueCard, IssueCursor }
