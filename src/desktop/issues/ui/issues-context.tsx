/**
 * The Issues layout's controller, one per window: it keeps one feed follower
 * per project that something on screen follows, and makes the person's
 * writes through the project's own gateway. Everything it learns goes into
 * the Issues slice; views read the slice.
 */
import { createContext, useContext, useEffect, useMemo, type ReactNode } from "react"
import { useStore } from "react-redux"
import { parseQualifiedId } from "../../workspace/model/gateway-id"
import type { IssueStatusId } from "../model/board"
import {
  issuesActions,
  issuesEvents,
  selectProjectCopy,
  selectSourceKind,
  type IssuesState,
} from "../adapters/store/issues-slice"
import type { IssuesGateway, IssuesSource, IssuesTimers } from "../application/ports"
import {
  followProject,
  type ProjectFollower,
} from "../application/usecases/follow-project"
import { moveCard, type MoveMade } from "../application/usecases/move-card"

type IssuesStore = {
  getState(): { issues: IssuesState }
  dispatch(action: { type: string; payload?: unknown }): unknown
}

export interface IssuesController {
  /** Whether this window has issues at all (a gateway, or the sample's). */
  readonly available: boolean
  gateway(project: string): IssuesGateway | undefined
  /** A gateway by its own id, for what is asked before a project exists. */
  gatewayById(gatewayId: string): IssuesGateway | undefined
  /** Follow a project while the returned release is not called. */
  follow(project: string): () => void
  /** Read every open detail of a project that is behind its card. */
  look(project: string): void
  move(
    project: string,
    move: { issueId: string; to: IssueStatusId; threadId?: string },
  ): Promise<MoveMade>
}

const unavailable: IssuesController = {
  available: false,
  gateway: () => undefined,
  gatewayById: () => undefined,
  follow: () => () => undefined,
  look: () => undefined,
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
  const gateway = (project: string) => source.gateway(parseQualifiedId(project).gatewayId)
  const copy = (project: string) => () => selectProjectCopy(store.getState(), project)
  return {
    available: true,
    gateway,
    gatewayById: (gatewayId) => source.gateway(gatewayId),
    follow(project) {
      const held = followers.get(project)
      if (held) {
        held.holders += 1
      } else {
        const projectGateway = gateway(project)
        if (!projectGateway) return () => undefined
        followers.set(project, {
          holders: 1,
          follower: followProject({
            project,
            projectId: parseQualifiedId(project).rawId,
            gateway: projectGateway,
            timers,
            copy: copy(project),
            events: issuesEvents(store.dispatch),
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
    async move(project, move) {
      const projectGateway = gateway(project)
      // Until its source is read, a project's mirrors are not told from its own issues.
      const source = selectSourceKind(store.getState(), project)
      const made =
        !projectGateway || !source || source === "unreadable"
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
      // Every move not sent is said once, in the board's words, whoever asked it.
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

/** Follows a project for as long as the calling view is on screen. */
export function useFollowProject(project: string | null) {
  const issues = useIssues()
  useEffect(() => (project ? issues.follow(project) : undefined), [issues, project])
}
