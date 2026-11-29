/**
 * The Issues slice: the one owner of every issue fact the window shows. Each
 * project's copy is keyed by its gateway-qualified id, so `default` on two
 * gateways is two copies whose numbers are never compared. The reducers only
 * apply the copy's rules (`model/issue-copy.ts`); the feed follower decides
 * when to call them.
 */
import { createSlice, type PayloadAction } from "@reduxjs/toolkit"
import type { Issue, IssueCard, IssueEntry } from "@nessa/client"
import {
  detailClosed,
  detailOpened,
  detailRead,
  detailReadFailed,
  detailReadSent,
  emptyCopy,
  feedDown,
  feedRefused,
  frameArrived,
  moveSent,
  moveSettled,
  pageArrived,
  subscribed,
  subscribing,
  type FeedCursor,
  type ProjectCopy,
} from "../../model/issue-copy"

/** What an open peek or issue page shows beyond the card. */
export interface IssueDetailData {
  readonly description: string
  readonly descriptionCut: boolean
  readonly entries: readonly IssueEntry[]
  readonly moreEntries: boolean
}

export type IssuesCopy = ProjectCopy<IssueCard, IssueDetailData>

/** A refusal said once, in the board's words. */
export interface IssuesNotice {
  readonly id: number
  readonly project: string
  readonly issueId?: string
  readonly code?: string
}

export interface IssuesState {
  readonly projects: Readonly<Record<string, IssuesCopy>>
  readonly notice?: IssuesNotice
}

const initialState: IssuesState = { projects: {} }

/** The card an answered issue stands for. Counts the issue does not carry keep the card's. */
export function cardFromIssue(issue: Issue, held: IssueCard | undefined): IssueCard {
  const {
    description,
    descriptionCut: _cut,
    descriptionSourceBytes: _source,
    ...fields
  } = issue
  const counts = issue as Partial<Pick<IssueCard, "entryCount" | "lastEntryAt">>
  return {
    ...fields,
    descriptionBytes: new TextEncoder().encode(description).length,
    helperCount: issue.helpers.length,
    entryCount: counts.entryCount ?? held?.entryCount ?? 0,
    lastEntryAt: counts.lastEntryAt ?? held?.lastEntryAt ?? 0,
  }
}

const idle: IssuesCopy = emptyCopy<IssueCard, IssueDetailData>()

function copyOf(state: IssuesState, project: string): IssuesCopy {
  return (Object.hasOwn(state.projects, project) ? state.projects[project] : undefined) ?? idle
}

type At<T> = PayloadAction<T & { project: string }>

function update(state: IssuesState, project: string, next: IssuesCopy): IssuesState {
  if (Object.hasOwn(state.projects, project) && state.projects[project] === next)
    return state
  return { ...state, projects: { ...state.projects, [project]: next } }
}

let notices = 0

const issuesSlice = createSlice({
  name: "issues",
  initialState,
  reducers: {
    feedSubscribing: (state, { payload }: At<object>) =>
      update(state, payload.project, subscribing(copyOf(state, payload.project))),
    feedSubscribed: (
      state,
      { payload }: At<{ feed: number; head: FeedCursor; resumed: boolean }>,
    ) =>
      update(state, payload.project, subscribed(copyOf(state, payload.project), payload)),
    feedPage: (
      state,
      {
        payload,
      }: At<{
        feed: number
        issues: readonly IssueCard[]
        complete: boolean
        cursor?: number
      }>,
    ) =>
      update(
        state,
        payload.project,
        pageArrived(copyOf(state, payload.project), payload),
      ),
    feedFrame: (
      state,
      {
        payload,
      }: At<{
        feed: number
        after: FeedCursor
        cursor: FeedCursor
        issues: readonly IssueCard[]
      }>,
    ) =>
      update(
        state,
        payload.project,
        frameArrived(copyOf(state, payload.project), payload),
      ),
    feedDown: (state, { payload }: At<{ feed: number; connectionLost: boolean }>) =>
      update(state, payload.project, feedDown(copyOf(state, payload.project), payload)),
    feedRefused: (state, { payload }: At<{ feed: number; code: string }>) => {
      const before = copyOf(state, payload.project)
      const next = update(state, payload.project, feedRefused(before, payload))
      if (before.phase === "ended") return next
      return {
        ...next,
        notice: { id: ++notices, project: payload.project, code: payload.code },
      }
    },
    moveSent: (
      state,
      { payload }: At<{ issueId: string; requestId: string; to: string }>,
    ) =>
      update(state, payload.project, moveSent(copyOf(state, payload.project), payload)),
    moveSettled: (
      state,
      {
        payload,
      }: At<{
        issueId: string
        requestId: string
        issue?: Issue
        refused?: string | null
      }>,
    ) => {
      const copy = copyOf(state, payload.project)
      const waiting = Object.hasOwn(copy.pending, payload.issueId)
        ? copy.pending[payload.issueId]
        : undefined
      const held = Object.hasOwn(copy.held, payload.issueId)
        ? copy.held[payload.issueId]
        : undefined
      const issue = payload.issue ? cardFromIssue(payload.issue, held) : undefined
      const next = update(
        state,
        payload.project,
        moveSettled(copy, {
          issueId: payload.issueId,
          requestId: payload.requestId,
          issue,
        }),
      )
      // A refused or lost move is said once; one whose move no longer waits says nothing.
      if (payload.issue || waiting?.requestId !== payload.requestId) return next
      return {
        ...next,
        notice: {
          id: ++notices,
          project: payload.project,
          issueId: payload.issueId,
          code: payload.refused ?? undefined,
        },
      }
    },
    detailOpened: (state, { payload }: At<{ issueId: string }>) =>
      update(
        state,
        payload.project,
        detailOpened(copyOf(state, payload.project), payload.issueId),
      ),
    detailClosed: (state, { payload }: At<{ issueId: string }>) =>
      update(
        state,
        payload.project,
        detailClosed(copyOf(state, payload.project), payload.issueId),
      ),
    detailReadSent: (state, { payload }: At<{ issueId: string; at: number }>) =>
      update(
        state,
        payload.project,
        detailReadSent(copyOf(state, payload.project), payload.issueId, payload.at),
      ),
    detailRead: (
      state,
      {
        payload,
      }: At<{
        feed: number
        issue: Issue
        entries: readonly IssueEntry[]
        moreEntries: boolean
      }>,
    ) => {
      const copy = copyOf(state, payload.project)
      const held = Object.hasOwn(copy.held, payload.issue.issueId)
        ? copy.held[payload.issue.issueId]
        : undefined
      return update(
        state,
        payload.project,
        detailRead(copy, {
          feed: payload.feed,
          card: cardFromIssue(payload.issue, held),
          data: {
            description: payload.issue.description,
            descriptionCut: payload.issue.descriptionCut === true,
            entries: payload.entries,
            moreEntries: payload.moreEntries,
          },
        }),
      )
    },
    detailReadFailed: (state, { payload }: At<{ issueId: string }>) =>
      update(
        state,
        payload.project,
        detailReadFailed(copyOf(state, payload.project), payload.issueId),
      ),
    noticeSeen: (state, { payload }: PayloadAction<{ id: number }>) =>
      state.notice?.id === payload.id ? { projects: state.projects } : state,
  },
})

export const issuesActions = issuesSlice.actions
export const issuesReducer = issuesSlice.reducer

/** The copy of one project, by its qualified id; an empty idle copy when none is held. */
export function selectProjectCopy(
  state: { issues: IssuesState },
  project: string,
): IssuesCopy {
  return copyOf(state.issues, project)
}
