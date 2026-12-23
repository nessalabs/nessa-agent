import { createContext, useContext, useEffect, useMemo, type ReactNode } from "react"
import type { ProviderBoard } from "@nessa/client/internal"
import { watchProviderReview } from "../application/usecases/watch-provider-review"
import { useStore } from "react-redux"
import { parseQualifiedId } from "../../workspace/model/gateway-id"
import type { IssueStatusId } from "../model/board"
import { sharedBoardOf } from "../model/board-key"
import {
  issuesActions,
  issuesEvents,
  selectGithubSheet,
  selectProjectCopy,
  selectSourceKind,
  type IssuesState,
} from "../adapters/store/issues-store"
import type {
  IssuesGateway,
  IssuesSource,
  IssuesTimers,
  LeadPick,
  ProviderOpen,
  SlotPagePorts,
} from "../application/ports"
import {
  followProject,
  type ProjectFollower,
} from "../application/usecases/follow-project"
import { moveCard, type MoveMade } from "../application/usecases/move-card"
import {
  githubSheetReader,
  type GithubSheetReader,
} from "../application/usecases/read-github"

type IssuesStore = {
  getState(): { issues: IssuesState }
  dispatch(action: { type: string; payload?: unknown }): unknown
}

export interface IssuesController {
  readonly available: boolean
  readonly pages: SlotPagePorts | undefined
  watchReview(
    project: string,
    board: ProviderBoard,
    open: ProviderOpen,
    withdraw: () => void,
  ): () => void
  gateway(project: string): IssuesGateway | undefined
  gatewayById(gatewayId: string): IssuesGateway | undefined
  follow(project: string, refused?: (issueId: string, error: unknown) => void): () => void
  look(project: string): void
  refresh(project: string): void
  reread(project: string): void
  move(
    project: string,
    move: { issueId: string; to: IssueStatusId; lead?: LeadPick },
  ): Promise<MoveMade>
  readonly github: GithubSheetReader
}

const noSheet: GithubSheetReader = {
  open: () => undefined,
  close: () => undefined,
  refresh: () => undefined,
  changed: () => undefined,
}

const unavailable: IssuesController = {
  github: noSheet,
  available: false,
  pages: undefined,
  watchReview: (_project, _board, _issue, withdraw) => {
    withdraw()
    return () => undefined
  },
  gateway: () => undefined,
  gatewayById: () => undefined,
  follow: () => () => undefined,
  look: () => undefined,
  refresh: () => undefined,
  reread: () => undefined,
  move: async () => ({ made: "not-movable" }),
}

const Context = createContext<IssuesController>(unavailable)

export function createIssuesController(
  store: IssuesStore,
  source: IssuesSource | undefined,
  timers: IssuesTimers,
  newId: () => string,
): IssuesController {
  if (!source) return unavailable
  const followers = new Map<string, { follower: ProjectFollower; holders: number }>()
  const gateway = (project: string) => {
    const shared = sharedBoardOf(project)
    return shared
      ? source.gateway(shared.gatewayId, shared.owner)
      : source.gateway(parseQualifiedId(project).gatewayId)
  }
  const copy = (project: string) => () => selectProjectCopy(store.getState(), project)
  const github = githubSheetReader({
    gateway,
    timers,
    sheet: () => selectGithubSheet(store.getState()),
    step: (event) => void store.dispatch(issuesActions.githubSheetStepped(event)),
  })
  const events = {
    ...issuesEvents(store.dispatch),
    githubChanged: (at: { project: string; issueId: string }) => github.changed(at),
  }
  return {
    available: true,
    pages: source.pages,
    watchReview: (project, board, open, withdraw) =>
      watchProviderReview(timers, () => gateway(project), project, board, open, withdraw),
    github,
    gateway,
    gatewayById: (gatewayId) => source.gateway(gatewayId),
    follow(project, refused) {
      const held = followers.get(project)
      if (held) {
        held.holders += 1
      } else {
        const projectGateway = gateway(project)
        if (!projectGateway) return () => undefined
        const shared = sharedBoardOf(project)
        followers.set(project, {
          holders: 1,
          follower: followProject({
            project,
            gateway: projectGateway,
            timers,
            copy: copy(project),
            events,
            feed: shared === undefined || shared.project !== undefined,
            readsSource: shared === undefined,
            reopensEnded: shared !== undefined,
            ...(refused ? { refused } : {}),
          }),
        })
      }
      let released = false
      return () => {
        if (released) return
        released = true
        const entry = followers.get(project)
        if (!entry) return
        entry.holders -= 1
        if (entry.holders > 0) return
        entry.follower.stop()
        followers.delete(project)
      }
    },
    look(project) {
      followers.get(project)?.follower.look()
    },
    refresh(project) {
      followers.get(project)?.follower.refresh()
    },
    reread(project) {
      followers.get(project)?.follower.reread()
    },
    async move(project, move) {
      const projectGateway = gateway(project)
      const source = selectSourceKind(store.getState(), project)
      const made =
        !projectGateway || !source || source === "unreadable" || source === "provider"
          ? ({ made: "not-movable" } as const)
          : await moveCard(
              {
                project,
                gateway: projectGateway,
                copy: copy(project),
                events: issuesEvents(store.dispatch),
                newId,
                tracked: source === "github",
              },
              move,
            )
      if (made.made !== "sent")
        store.dispatch(
          issuesActions.moveNotMade({
            project,
            issueId: move.issueId,
            ...(made.made === "refused"
              ? { code: "board", text: made.reason }
              : { code: "not_movable" }),
          }),
        )
      return made
    },
  }
}

export function IssuesProvider({
  source,
  timers,
  newId,
  children,
}: {
  source: IssuesSource | undefined
  timers: IssuesTimers
  newId: () => string
  children: ReactNode
}) {
  const store = useStore() as unknown as IssuesStore
  const controller = useMemo(
    () => createIssuesController(store, source, timers, newId),
    [store, source, timers, newId],
  )
  return <Context.Provider value={controller}>{children}</Context.Provider>
}

export const useIssues = () => useContext(Context)

export function useFollowProject(
  project: string | null,
  refused?: (issueId: string, error: unknown) => void,
) {
  const issues = useIssues()
  useEffect(
    () => (project ? issues.follow(project, refused) : undefined),
    [issues, project, refused],
  )
}
