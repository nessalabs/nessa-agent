import type { BoardOwner } from "../model/board-key"
import type { ProjectCopy } from "../model/issue-copy"
import type {
  Issue,
  IssueCard,
  IssueEntry,
  IssueEntryAck,
  IssueGithubRefresh,
  IssueReadGithubResult,
  IssueReadResult,
  IssueChildrenResult,
  IssueFollowed,
  IssueProjectCount,
  FollowOptions,
  IssueSourceResult,
  ProviderBoard,
  GithubRepositoriesResult,
  IssueSlotCall,
  IssueSlotCallResult,
  IssueSlotRead,
} from "@nessa/client"
import type { McpAppPorts } from "../../widgets"

export interface StartLead {
  readonly agent?: string
  readonly model?: string
}

export type LeadPick = { readonly threadId: string } | { readonly startLead: StartLead }

export {
  nessaSource,
  sourceSeen,
  type SourceSeen,
  type SourceSync,
} from "../model/issue-source"
import type { SourceSeen } from "../model/issue-source"
import type { IssueTextBounds } from "../model/issue-text"

export interface Followed {
  readonly start: boolean
  readonly changes: readonly IssueFollowed[]
}

export interface IssuesGateway {
  readonly bounds: IssueTextBounds
  projectOf(projectId: string): string
  follow(
    project: string,
    options: Pick<FollowOptions, "signal" | "onState"> & { closedSince: number },
  ): AsyncIterable<Followed>
  children(issueId: string, cursor?: number): Promise<IssueChildrenResult>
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
    startLead?: StartLead
  }): Promise<Issue>
  setStatus(params: {
    issue: string
    version: number
    action: "close" | "cancel" | "reopen" | "park" | "unpark"
  }): Promise<Issue>
  handOff(params: {
    issue: string
    version: number
    threadId?: string | null
    startLead?: StartLead
  }): Promise<Issue>
  comment(params: { issue: string; body: string }): Promise<IssueEntryAck>
  readSource(project: string): Promise<IssueSourceResult>
  setSource(params: {
    project: string
    source: {
      kind: "nessa" | "github" | "provider"
      repository?: string
      providerId?: string
    }
    sourceVersion?: number
  }): Promise<IssueSourceResult>
  sync(project: string): Promise<unknown>
  providerBoard?(
    project: string,
    version: number,
    poll: boolean,
    open?: ProviderOpen,
  ): Promise<ProviderBoard | undefined>
  repositories(): Promise<GithubRepositoriesResult>
  readGithub(issueId: string, refresh: IssueGithubRefresh): Promise<IssueReadGithubResult>
  slot?(issueId: string): Promise<IssueSlotRead>
  slotCall?(params: { page: string; call: IssueSlotCall }): Promise<IssueSlotCallResult>
  slotClose?(pageId: string): Promise<void>
}

export type ProviderOpen = { reviews: string } | { discussion: string }

export interface IssuesSource {
  gateway(gatewayId: string, owner?: BoardOwner): IssuesGateway | undefined
  readonly pages?: SlotPagePorts
}

export type SlotPagePorts = Pick<
  McpAppPorts,
  "timers" | "newId" | "sandbox" | "hostInfo" | "page"
>

export interface IssuesTimers {
  after(ms: number, run: () => void): () => void
  now(): number
}

export interface IssuesDependencies {
  readonly issues?: IssuesSource
  readonly issueTimers: IssuesTimers
  readonly newId: () => string
}

export type { IssueCard }

export interface IssueDetailData {
  readonly description: string
  readonly descriptionCut: boolean
  readonly entries: readonly IssueEntry[]
  readonly moreEntries: boolean
}

export type IssuesCopy = ProjectCopy<IssueCard, IssueDetailData>

export interface IssuesEvents {
  feedFollowing(at: { project: string }): void
  feedStart(at: { project: string; feed: number; issues: readonly IssueCard[] }): void
  feedChanges(at: { project: string; feed: number; issues: readonly IssueCard[] }): void
  feedLive(at: { project: string; feed: number }): void
  feedDown(at: {
    project: string
    feed: number
    catchingUp?: boolean
    code?: string
  }): void
  feedRefused(at: { project: string; feed: number; code: string }): void
  feedReopened(at: { project: string }): void
  feedReleased(at: { project: string; feed: number }): void
  sourceAsked(at: { project: string; feed: number }): void
  sourceAnswered(at: { project: string; feed: number; source: SourceSeen }): void
  sourceFrame(at: { project: string; feed: number; source: SourceSeen }): void
  sourceRefused(at: { project: string; feed: number; code: string }): void
  countsFrame(at: {
    project: string
    feed: number
    projects: readonly IssueProjectCount[]
  }): void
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
  childRowsSent(at: { project: string; parent: string; epoch: number }): void
  childRowsPage(at: {
    project: string
    feed: number
    parent: string
    epoch: number
    issues: readonly IssueCard[]
    complete: boolean
    cursor?: number
  }): void
  childRowsFailed(at: {
    project: string
    feed: number
    parent: string
    epoch: number
    final: boolean
  }): void
  githubChanged(at: { project: string; issueId: string }): void
}

export class IssuesNotOffered extends Error {
  constructor() {
    super("This gateway offers no issues")
    this.name = "IssuesNotOffered"
  }
}
