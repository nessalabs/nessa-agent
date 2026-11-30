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

export {
  nessaSource,
  sourceSeen,
  type SourceSeen,
  type SourceSync,
} from "../model/issue-source"
import type { SourceSeen } from "../model/issue-source"
import type { IssueTextBounds } from "../model/issue-text"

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

/**
 * One gateway's issues (`client.issues` and `client.subscriptions.issues`).
 *
 * It speaks the window's words: a project is the workspace's channel id, as
 * the window holds it, and the adapter turns it into the gateway's project id
 * once. Text is sent as given; `bounds` are the gateway's own, for the caller
 * to keep within (`model/issue-text.ts`).
 */
export interface IssuesGateway {
  /** The gateway's bounds on an issue's text. */
  readonly bounds: IssueTextBounds
  follow(
    project: string,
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
    project: string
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
  readSource(project: string): Promise<IssueSourceResult>
  setSource(params: {
    project: string
    source: { kind: "nessa" | "github"; repository?: string }
    /** Refused `issue_source_stale` when the source moved on since this version. */
    sourceVersion?: number
  }): Promise<IssueSourceResult>
  sync(project: string): Promise<unknown>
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
  feedDown(at: {
    project: string
    feed: number
    connectionLost: boolean
    code?: string
  }): void
  feedRefused(at: { project: string; feed: number; code: string }): void
  /** The follower stopped following: the copy stays, no longer Live. */
  feedReleased(at: { project: string; feed: number }): void
  /** A source read went out on this feed; a frame after it outranks its answer. */
  sourceAsked(at: { project: string; feed: number }): void
  /** The source as a read answered it on this feed. */
  sourceAnswered(at: { project: string; feed: number; source: SourceSeen }): void
  /** The source as this feed's `issue.sourceChanged` said it. */
  sourceFrame(at: { project: string; feed: number; source: SourceSeen }): void
  /** Where the project's issues come from could not be read on this feed, for good. */
  sourceRefused(at: { project: string; feed: number; code: string }): void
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
