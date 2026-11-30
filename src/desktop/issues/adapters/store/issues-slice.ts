/**
 * The Issues slice: the one owner of every issue fact the window shows. Each
 * project's copy is keyed by its gateway-qualified id, so `default` on two
 * gateways is two copies whose numbers are never compared. The reducers only
 * apply the copy's rules (`model/issue-copy.ts`); the feed follower decides
 * when to call them.
 */
import { createSlice, isAnyOf, type PayloadAction } from "@reduxjs/toolkit"
import { workspaceActions } from "../../../workspace/adapters/store/slice"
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
} from "../../model/issue-copy"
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

/** A refusal said once, in the board's words. */
export interface IssuesNotice {
  readonly id: number
  readonly project: string
  readonly issueId?: string
  readonly code?: string
  /** The board's own words, when it said why itself. */
  readonly text?: string
}

/** Where a project's issues come from, once its source has been read. */
export type IssueSourceKind = "nessa" | "github"

/** A project's source as the current feed knows it: said, or refused for good. */
export type KnownSource = SourceSeen | "unreadable"

/** What the Issues layout's content region shows. */
export type IssuesShown =
  | { readonly kind: "issues" }
  /** An issue's page; it belongs to its project, and shows nothing for another. */
  | { readonly kind: "page"; readonly project: string; readonly issueId: string }
  | { readonly kind: "panes" }

export interface IssuesState {
  readonly projects: Readonly<Record<string, IssuesCopy>>
  /** At most one refusal waiting to be said, per project. */
  readonly notices: Readonly<Record<string, IssuesNotice>>
  readonly shown: IssuesShown
}

const initialState: IssuesState = {
  projects: {},
  notices: {},
  shown: { kind: "issues" },
}

/**
 * Going to a chat, a terminal, a draft or a widget — from the sidebar, the
 * switcher, a notice, the overview or an agent — hands the content region to
 * the panes, even when what it opens is already in front. Choosing a project
 * shows its issues.
 */
const goesToPanes = isAnyOf(
  workspaceActions.focusPane,
  workspaceActions.openSession,
  workspaceActions.openTerminal,
  workspaceActions.openedBeside,
  workspaceActions.openedTerminalBeside,
  workspaceActions.sessionDropped,
  workspaceActions.draftCreated,
  workspaceActions.widgetOpened,
  workspaceActions.channelOpened,
)
const goesToIssues = isAnyOf(workspaceActions.selectChannel)

function withNotice(state: IssuesState, notice: Omit<IssuesNotice, "id">): IssuesState {
  return {
    ...state,
    notices: { ...state.notices, [notice.project]: { id: ++notices, ...notice } },
  }
}

/** The card an answered issue stands for. Counts the issue does not carry keep the card's. */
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

function copyOf(state: IssuesState, project: string): IssuesCopy {
  return (
    (Object.hasOwn(state.projects, project) ? state.projects[project] : undefined) ?? idle
  )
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
    /** The follower let the feed go: the copy stays on screen, but is not Live. */
    feedReleased: (state, { payload }: At<{ feed: number }>) =>
      update(
        state,
        payload.project,
        feedDown(copyOf(state, payload.project), { ...payload, connectionLost: false }),
      ),
    // The project's source lives in its copy, ordered by the feed (`issue-source.ts`).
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
    sourceRefused: (state, { payload }: At<{ feed: number; code: string }>) => {
      const before = copyOf(state, payload.project)
      const after = sourceRefused(before, payload)
      if (after === before) return state
      return withNotice(update(state, payload.project, after), {
        project: payload.project,
        code: payload.code,
      })
    },
    /** A move the board could not make, said in the board's words. */
    moveNotMade: (
      state,
      { payload }: At<{ issueId: string; code: string; text?: string }>,
    ) => withNotice(state, payload),
    shown: (state, { payload }: PayloadAction<IssuesShown>) => ({
      ...state,
      shown: payload,
    }),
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
      // A refused or lost move is said once; one whose move no longer waits says nothing.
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
    noticeSeen: (state, { payload }: At<{ id: number }>) => {
      const held = Object.hasOwn(state.notices, payload.project)
        ? state.notices[payload.project]
        : undefined
      if (held?.id !== payload.id) return state
      const { [payload.project]: _seen, ...rest } = state.notices
      return { ...state, notices: rest }
    },
  },
  extraReducers: (builder) =>
    builder
      .addMatcher(goesToPanes, (state) =>
        state.shown.kind === "panes" ? state : { ...state, shown: { kind: "panes" } },
      )
      .addMatcher(goesToIssues, (state) =>
        state.shown.kind === "issues" ? state : { ...state, shown: { kind: "issues" } },
      ),
})

export const issuesActions = issuesSlice.actions
export const issuesReducer = issuesSlice.reducer

/** The use cases' events, as this slice's actions. */
export function issuesEvents(
  dispatch: (action: { type: string; payload?: unknown }) => unknown,
): IssuesEvents {
  const a = issuesActions
  return {
    feedSubscribing: (at) => void dispatch(a.feedSubscribing(at)),
    feedSubscribed: (at) => void dispatch(a.feedSubscribed(at)),
    feedPage: (at) => void dispatch(a.feedPage(at)),
    feedFrame: (at) => void dispatch(a.feedFrame(at)),
    feedDown: (at) => void dispatch(a.feedDown(at)),
    feedRefused: (at) => void dispatch(a.feedRefused(at)),
    feedReleased: (at) => void dispatch(a.feedReleased(at)),
    sourceAsked: (at) => void dispatch(a.sourceAsked(at)),
    sourceAnswered: (at) => void dispatch(a.sourceAnswered(at)),
    sourceFrame: (at) => void dispatch(a.sourceFrame(at)),
    sourceRefused: (at) => void dispatch(a.sourceRefused(at)),
    moveSent: (at) => void dispatch(a.moveSent(at)),
    moveSettled: (at) => void dispatch(a.moveSettled(at)),
    detailReadSent: (at) => void dispatch(a.detailReadSent(at)),
    detailRead: (at) => void dispatch(a.detailRead(at)),
    detailReadFailed: (at) => void dispatch(a.detailReadFailed(at)),
  }
}

/** The copy of one project, by its qualified id; an empty idle copy when none is held. */
export function selectProjectCopy(
  state: { issues: IssuesState },
  project: string,
): IssuesCopy {
  return copyOf(state.issues, project)
}

/** A project's source as its current feed holds it; undefined until that feed says. */
export function selectProjectSource(
  state: { issues: IssuesState },
  project: string,
): KnownSource | undefined {
  return currentSource(copyOf(state.issues, project))
}

/** The kind of a project's source; undefined until read, `unreadable` when refused. */
export function selectSourceKind(
  state: { issues: IssuesState },
  project: string,
): IssueSourceKind | "unreadable" | undefined {
  const source = selectProjectSource(state, project)
  return source === undefined || source === "unreadable" ? source : source.kind
}

/** How the project's GitHub syncs stand, when its source has been read. */
export function selectSourceSync(
  state: { issues: IssuesState },
  project: string,
): SourceSeen["sync"] | undefined {
  const source = selectProjectSource(state, project)
  return source === undefined || source === "unreadable" ? undefined : source.sync
}

export function selectProjectNotice(
  state: { issues: IssuesState },
  project: string,
): IssuesNotice | undefined {
  return Object.hasOwn(state.issues.notices, project)
    ? state.issues.notices[project]
    : undefined
}

export const selectIssuesShown = (state: { issues: IssuesState }) => state.issues.shown
