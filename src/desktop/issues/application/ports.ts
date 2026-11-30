/**
 * What the Issues layout needs of the world: one gateway's issue methods and
 * feed, found by the gateway that owns a project. Every call on a project goes
 * through that gateway; nothing here holds issue state.
 */
import type { FeedCursor, ProjectCopy } from "../model/issue-copy"
import type {
  Issue,
  IssueCard,
  IssueEntry,
  IssueChangesFrame,
  IssueCursor,
  IssueEntryAck,
  IssuePageResult,
  IssueReadResult,
  IssueSourceFrame,
  IssueSourceResult,
  GithubRepositoriesResult,
  SubscriptionEnd,
} from "@nessa/client"

/**
 * Where a project takes its issues from, as the board holds it: the kind,
 * the repository for GitHub, and the gateway's source version, which orders
 * a read's answer against the feed's frames (the higher is kept).
 */
export interface SourceSeen {
  readonly kind: "nessa" | "github"
  readonly repository?: string
  readonly version: number
}

/** The source as a gateway answer names it. */
export function sourceSeen(answer: {
  source: { kind: "nessa" | "github"; repository?: string }
  sync: { sourceVersion: number }
}): SourceSeen {
  return {
    kind: answer.source.kind,
    ...(answer.source.kind === "github" && answer.source.repository
      ? { repository: answer.source.repository }
      : {}),
    version: answer.sync.sourceVersion,
  }
}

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
  sourceChanged?(frame: IssueSourceFrame): void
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
    /** Refused `issue_source_stale` when the source moved on since this version. */
    sourceVersion?: number
  }): Promise<IssueSourceResult>
  sync(projectId: string): Promise<unknown>
  /** The GitHub repositories a project can take its issues from (`github.repositories`). */
  repositories(): Promise<GithubRepositoriesResult>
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

/** What an open peek or issue page shows beyond the card. */
export interface IssueDetailData {
  readonly description: string
  readonly descriptionCut: boolean
  readonly entries: readonly IssueEntry[]
  readonly moreEntries: boolean
}

/** One project's copy of its issues, as the window holds it. */
export type IssuesCopy = ProjectCopy<IssueCard, IssueDetailData>

/**
 * What the use cases tell the window's copy (the Issues slice implements it).
 * Every event names its project by the qualified id.
 */
export interface IssuesEvents {
  feedSubscribing(at: { project: string }): void
  feedSubscribed(at: {
    project: string
    feed: number
    head: FeedCursor
    resumed: boolean
  }): void
  feedPage(at: {
    project: string
    feed: number
    issues: readonly IssueCard[]
    complete: boolean
    cursor?: number
  }): void
  feedFrame(at: {
    project: string
    feed: number
    after: FeedCursor
    cursor: FeedCursor
    issues: readonly IssueCard[]
  }): void
  feedDown(at: { project: string; feed: number; connectionLost: boolean }): void
  feedRefused(at: { project: string; feed: number; code: string }): void
  /** The follower stopped following: the copy stays, no longer Live. */
  feedReleased(at: { project: string; feed: number }): void
  sourceRead(at: { project: string; source: SourceSeen }): void
  /** Where the project's issues come from could not be read, for good. */
  sourceRefused(at: { project: string; code: string }): void
  moveSent(at: { project: string; issueId: string; requestId: string; to: string }): void
  moveSettled(at: {
    project: string
    issueId: string
    requestId: string
    issue?: Issue
    refused?: string | null
  }): void
  detailReadSent(at: { project: string; issueId: string; at: number }): void
  detailRead(at: {
    project: string
    feed: number
    issue: Issue
    entries: readonly IssueEntry[]
    moreEntries: boolean
  }): void
  detailReadFailed(at: { project: string; feed: number; issueId: string }): void
}

/** A gateway whose client offers no issues: nothing to follow, and no use asking again. */
export class IssuesNotOffered extends Error {
  constructor() {
    super("This gateway offers no issues")
    this.name = "IssuesNotOffered"
  }
}
