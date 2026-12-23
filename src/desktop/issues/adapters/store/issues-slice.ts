import { createSlice, type PayloadAction } from "@reduxjs/toolkit"
import type { Issue, IssueCard, IssueEntry } from "@nessa/client/internal"
import { githubSheetActions } from "./github-sheet-slice"
import {
  detailClosed,
  detailOpened,
  detailRead,
  detailReadFailed,
  detailReadSent,
  countsArrived,
  emptyCopy,
  feedDown,
  feedRefused,
  reopened,
  frameArrived,
  moveSent,
  moveSettled,
  pageArrived,
  subscribed,
  subscribing,
  type FeedCursor,
} from "../../model/issue-copy"
import { childRowsFailed, childRowsPage, childRowsSent } from "../../model/sub-issues"
import {
  currentSource,
  sourceAnswered,
  sourceAsked,
  sourceFrame,
  sourceRefused,
} from "../../model/issue-source"

import type {
  IssueDetailData,
  IssuesCopy,
  IssuesEvents,
  SourceSeen,
} from "../../application/ports"

export type { IssueDetailData, IssuesCopy }

export interface IssuesNotice {
  readonly id: number
  readonly project: string
  readonly issueId?: string
  readonly code?: string
  readonly text?: string
}

export type IssueSourceKind = "nessa" | "github" | "provider"

export type KnownSource = SourceSeen | "unreadable"

export interface CopiesState {
  readonly projects: Readonly<Record<string, IssuesCopy>>
  readonly notices: Readonly<Record<string, IssuesNotice>>
}

const initialState: CopiesState = {
  projects: {},
  notices: {},
}

function withNotice(state: CopiesState, notice: Omit<IssuesNotice, "id">): CopiesState {
  return {
    ...state,
    notices: { ...state.notices, [notice.project]: { id: ++notices, ...notice } },
  }
}

export function cardFromIssue(issue: Issue): IssueCard {
  const {
    description,
    descriptionCut: _cut,
    descriptionSourceBytes: _source,
    ...fields
  } = issue
  return {
    ...fields,
    descriptionBytes: new TextEncoder().encode(description).length,
    helperCount: issue.helpers.length,
  }
}

const idle: IssuesCopy = emptyCopy<IssueCard, IssueDetailData>()

function copyOf(state: CopiesState, project: string): IssuesCopy {
  return (
    (Object.hasOwn(state.projects, project) ? state.projects[project] : undefined) ?? idle
  )
}

type At<T> = PayloadAction<T & { project: string }>

function update(state: CopiesState, project: string, next: IssuesCopy): CopiesState {
  if (Object.hasOwn(state.projects, project) && state.projects[project] === next)
    return state
  return { ...state, projects: { ...state.projects, [project]: next } }
}

let notices = 0

const copiesSlice = createSlice({
  name: "issues/copies",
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
    feedDown: (
      state,
      { payload }: At<{ feed: number; connectionLost: boolean; code?: string }>,
    ) =>
      update(state, payload.project, feedDown(copyOf(state, payload.project), payload)),
    feedRefused: (state, { payload }: At<{ feed: number; code: string }>) => {
      const before = copyOf(state, payload.project)
      const next = update(state, payload.project, feedRefused(before, payload))
      if (before.phase === "ended") return next
      return withNotice(next, { project: payload.project, code: payload.code })
    },
    feedReopened: (state, { payload }: At<object>) => {
      const before = copyOf(state, payload.project)
      const after = reopened(before)
      if (after === before) return state
      const next = update(state, payload.project, after)
      if (!Object.hasOwn(next.notices, payload.project)) return next
      const { [payload.project]: _ended, ...notices } = next.notices
      return { ...next, notices }
    },
    feedReleased: (state, { payload }: At<{ feed: number }>) =>
      update(
        state,
        payload.project,
        feedDown(copyOf(state, payload.project), { ...payload, connectionLost: false }),
      ),
    sourceAsked: (state, { payload }: At<{ feed: number }>) =>
      update(
        state,
        payload.project,
        sourceAsked(copyOf(state, payload.project), payload),
      ),
    sourceAnswered: (state, { payload }: At<{ feed: number; source: SourceSeen }>) =>
      update(
        state,
        payload.project,
        sourceAnswered(copyOf(state, payload.project), {
          feed: payload.feed,
          seen: payload.source,
        }),
      ),
    sourceFrame: (state, { payload }: At<{ feed: number; source: SourceSeen }>) =>
      update(
        state,
        payload.project,
        sourceFrame(copyOf(state, payload.project), {
          feed: payload.feed,
          seen: payload.source,
        }),
      ),
    countsFrame: (
      state,
      {
        payload,
      }: At<{ feed: number; projects: readonly { projectId: string; open: number }[] }>,
    ) =>
      update(
        state,
        payload.project,
        countsArrived(copyOf(state, payload.project), payload),
      ),
    sourceRefused: (state, { payload }: At<{ feed: number; code: string }>) => {
      const before = copyOf(state, payload.project)
      const after = sourceRefused(before, payload)
      if (after === before) return state
      return withNotice(update(state, payload.project, after), {
        project: payload.project,
        code: payload.code,
      })
    },
    moveNotMade: (
      state,
      { payload }: At<{ issueId: string; code: string; text?: string }>,
    ) => withNotice(state, payload),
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
      const issue = payload.issue ? cardFromIssue(payload.issue) : undefined
      const next = update(
        state,
        payload.project,
        moveSettled(copy, {
          issueId: payload.issueId,
          requestId: payload.requestId,
          issue,
        }),
      )
      if (payload.issue || waiting?.requestId !== payload.requestId) return next
      return withNotice(next, {
        project: payload.project,
        issueId: payload.issueId,
        code: payload.refused ?? undefined,
      })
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
      return update(
        state,
        payload.project,
        detailRead(copy, {
          feed: payload.feed,
          card: cardFromIssue(payload.issue),
          data: {
            description: payload.issue.description,
            descriptionCut: payload.issue.descriptionCut === true,
            entries: payload.entries,
            moreEntries: payload.moreEntries,
          },
        }),
      )
    },
    detailReadFailed: (state, { payload }: At<{ feed: number; issueId: string }>) =>
      update(
        state,
        payload.project,
        detailReadFailed(copyOf(state, payload.project), payload),
      ),
    childRowsSent: (state, { payload }: At<{ parent: string; epoch: number }>) =>
      update(
        state,
        payload.project,
        childRowsSent(copyOf(state, payload.project), payload),
      ),
    childRowsPage: (
      state,
      {
        payload,
      }: At<{
        feed: number
        parent: string
        epoch: number
        issues: readonly IssueCard[]
        complete: boolean
        cursor?: number
      }>,
    ) =>
      update(
        state,
        payload.project,
        childRowsPage(copyOf(state, payload.project), payload),
      ),
    childRowsFailed: (
      state,
      { payload }: At<{ feed: number; parent: string; epoch: number; final: boolean }>,
    ) =>
      update(
        state,
        payload.project,
        childRowsFailed(copyOf(state, payload.project), payload),
      ),
    noticeSeen: (state, { payload }: At<{ id: number }>) => {
      const held = Object.hasOwn(state.notices, payload.project)
        ? state.notices[payload.project]
        : undefined
      if (held?.id !== payload.id) return state
      const { [payload.project]: _seen, ...rest } = state.notices
      return { ...state, notices: rest }
    },
  },
})

export const copiesActions = copiesSlice.actions
export const copiesReducer = copiesSlice.reducer

type WithCopies = { issues: { copies: CopiesState } }

export function issuesEvents(
  dispatch: (action: { type: string; payload?: unknown }) => unknown,
): IssuesEvents {
  const a = copiesActions
  return {
    feedSubscribing: (at) => void dispatch(a.feedSubscribing(at)),
    feedSubscribed: (at) => void dispatch(a.feedSubscribed(at)),
    feedPage: (at) => void dispatch(a.feedPage(at)),
    feedFrame: (at) => void dispatch(a.feedFrame(at)),
    feedDown: (at) => void dispatch(a.feedDown(at)),
    feedRefused: (at) => void dispatch(a.feedRefused(at)),
    feedReopened: (at) => void dispatch(a.feedReopened(at)),
    feedReleased: (at) => void dispatch(a.feedReleased(at)),
    sourceAsked: (at) => void dispatch(a.sourceAsked(at)),
    sourceAnswered: (at) => void dispatch(a.sourceAnswered(at)),
    sourceFrame: (at) => void dispatch(a.sourceFrame(at)),
    countsFrame: (at) => void dispatch(a.countsFrame(at)),
    sourceRefused: (at) => void dispatch(a.sourceRefused(at)),
    moveSent: (at) => void dispatch(a.moveSent(at)),
    moveSettled: (at) => void dispatch(a.moveSettled(at)),
    detailReadSent: (at) => void dispatch(a.detailReadSent(at)),
    detailRead: (at) => void dispatch(a.detailRead(at)),
    detailReadFailed: (at) => void dispatch(a.detailReadFailed(at)),
    childRowsSent: (at) => void dispatch(a.childRowsSent(at)),
    childRowsPage: (at) => void dispatch(a.childRowsPage(at)),
    childRowsFailed: (at) => void dispatch(a.childRowsFailed(at)),
    githubChanged: (at) =>
      void dispatch(
        githubSheetActions.githubSheetStepped({ kind: "changed", target: at }),
      ),
  }
}

export function selectProjectCopy(state: WithCopies, project: string): IssuesCopy {
  return copyOf(state.issues.copies, project)
}

export function selectProjectSource(
  state: WithCopies,
  project: string,
): KnownSource | undefined {
  return currentSource(copyOf(state.issues.copies, project))
}

export function selectSourceKind(
  state: WithCopies,
  project: string,
): IssueSourceKind | "unreadable" | undefined {
  const source = selectProjectSource(state, project)
  return source === undefined || source === "unreadable" ? source : source.kind
}

export function selectSourceSync(
  state: WithCopies,
  project: string,
): SourceSeen["sync"] | undefined {
  const source = selectProjectSource(state, project)
  return source === undefined || source === "unreadable" ? undefined : source.sync
}

export function selectProjectNotice(
  state: WithCopies,
  project: string,
): IssuesNotice | undefined {
  const { notices } = state.issues.copies
  return Object.hasOwn(notices, project) ? notices[project] : undefined
}
