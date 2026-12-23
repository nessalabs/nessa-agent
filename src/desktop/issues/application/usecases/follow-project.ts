import {
  NessaRpcError,
  type IssueCard,
  type IssueGithubMark,
  type FollowState,
} from "@nessa/client"
import { detailNeedsRead } from "../../model/issue-copy"
import { childRowsNeedRead } from "../../model/sub-issues"
import { isEveryProject } from "../../model/feed-key"
import { doneColumnDays } from "../../model/board"
import {
  IssuesNotOffered,
  sourceSeen,
  type Followed,
  type IssuesCopy,
  type IssuesEvents,
  type IssuesGateway,
  type IssuesTimers,
} from "../ports"

export interface FollowContext {
  readonly project: string
  readonly gateway: IssuesGateway
  readonly timers: IssuesTimers
  readonly copy: () => IssuesCopy
  readonly events: IssuesEvents
  readonly feed?: boolean
  readonly readsSource?: boolean
  readonly reopensEnded?: boolean
  readonly refused?: (issueId: string, error: unknown) => void
}

export interface ProjectFollower {
  look(): void
  refresh(): void
  reread(): void
  stop(): void
}

export const reopenDelays = [0, 250, 1000, 2000, 5000, 10000] as const

const day = 24 * 60 * 60 * 1000

export const settledAfter = 10_000

const retried = new Set([
  "follow_limit_reached",
  "issues_unavailable",
  "issue_source_unreachable",
])

export type Failure =
  | { readonly kind: "lost" }
  | { readonly kind: "retry"; readonly code: string }
  | { readonly kind: "final"; readonly code: string }

export function failureOf(error: unknown): Failure {
  if (error instanceof IssuesNotOffered)
    return { kind: "final", code: "issues_not_offered" }
  if (!(error instanceof NessaRpcError)) return { kind: "lost" }
  return retried.has(error.code)
    ? { kind: "retry", code: error.code }
    : { kind: "final", code: error.code }
}

export function backoff(failures: number): number {
  return reopenDelays[Math.min(failures, reopenDelays.length - 1)] ?? 10_000
}

function retrier(timers: IssuesTimers) {
  const failures = new Map<string, number>()
  const waiting = new Map<string, () => void>()
  return {
    waiting: (key: string) => waiting.has(key),
    later(key: string, again: () => void) {
      if (waiting.has(key)) return
      const count = failures.get(key) ?? 0
      failures.set(key, count + 1)
      waiting.set(
        key,
        timers.after(backoff(count), () => {
          waiting.delete(key)
          again()
        }),
      )
    },
    forget(key: string) {
      failures.delete(key)
      waiting.get(key)?.()
      waiting.delete(key)
    },
    succeeded(key: string) {
      failures.delete(key)
    },
    cancelAll() {
      for (const cancel of waiting.values()) cancel()
      waiting.clear()
    },
  }
}

const feedKey = "feed"
const sourceKey = "source"
const detailKey = (issueId: string) => `detail:${issueId}`
const childrenKey = (parent: string) => `children:${parent}`

export function followProject(context: FollowContext): ProjectFollower {
  const { project, gateway, timers, copy, events } = context
  const opensFeed = context.feed !== false
  let stopped = false
  let controller: AbortController | undefined
  const again = retrier(timers)
  const refused = new Set<string>()
  const asked = new Set<string>()
  const childrenAsked = new Set<string>()

  const alive = (stamp: number) => !stopped && copy().feed === stamp

  function look(force = false, fresh = force) {
    if (stopped) return
    const now = copy()
    for (const issueId of asked) {
      if (Object.hasOwn(now.details, issueId)) continue
      asked.delete(issueId)
      refused.delete(issueId)
      again.forget(detailKey(issueId))
    }
    for (const parent of childrenAsked) {
      if (Object.hasOwn(now.children, parent)) continue
      childrenAsked.delete(parent)
      again.forget(childrenKey(parent))
    }
    if (now.phase === "ended") return
    readChildren()
    for (const issueId of Object.keys(now.details)) {
      if (force) refused.delete(issueId)
      if (refused.has(issueId) || again.waiting(detailKey(issueId))) continue
      const at = fresh
        ? Math.max(now.details[issueId]?.changeSeq ?? 0, 1)
        : detailNeedsRead(now, issueId)
      if (at === undefined) continue
      const stamp = now.feed
      const mine = () => alive(stamp)
      asked.add(issueId)
      events.detailReadSent({ project, issueId, at })
      gateway.read(issueId).then(
        (answer) => {
          if (!mine()) return
          again.succeeded(detailKey(issueId))
          events.detailRead({ project, feed: stamp, ...answer })
          look()
        },
        (error: unknown) => {
          if (!mine()) return
          events.detailReadFailed({ project, feed: stamp, issueId })
          if (failureOf(error).kind === "final") {
            refused.add(issueId)
            context.refused?.(issueId, error)
            return
          }
          again.later(detailKey(issueId), look)
        },
      )
    }
  }

  function readChildren() {
    if (!opensFeed) return
    const now = copy()
    for (const parent of Object.keys(now.children)) {
      if (again.waiting(childrenKey(parent))) continue
      const want = childRowsNeedRead(now, parent)
      if (!want) continue
      const stamp = now.feed
      const { epoch } = want
      const mine = () => alive(stamp) && copy().children[parent]?.epoch === epoch
      childrenAsked.add(parent)
      events.childRowsSent({ project, parent, epoch })
      gateway.children(parent, want.cursor).then(
        (answer) => {
          if (!mine()) return
          again.succeeded(childrenKey(parent))
          events.childRowsPage({
            project,
            feed: stamp,
            parent,
            epoch,
            issues: answer.issues,
            complete: answer.complete,
            ...(answer.cursor ? { cursor: answer.cursor.number } : {}),
          })
          look()
        },
        (error: unknown) => {
          if (!mine()) return
          const final = failureOf(error).kind === "final"
          events.childRowsFailed({ project, feed: stamp, parent, epoch, final })
          if (!final) again.later(childrenKey(parent), look)
        },
      )
    }
  }

  let sourceRead = 0
  function readSource(stamp: number) {
    if (!alive(stamp) || isEveryProject(project) || context.readsSource === false) return
    const read = ++sourceRead
    again.forget(sourceKey)
    events.sourceAsked({ project, feed: stamp })
    gateway.readSource(project).then(
      (answer) => {
        if (read !== sourceRead || !alive(stamp)) return
        events.sourceAnswered({ project, feed: stamp, source: sourceSeen(answer) })
      },
      (error: unknown) => {
        if (read !== sourceRead || !alive(stamp)) return
        const failure = failureOf(error)
        if (failure.kind !== "final") {
          again.later(sourceKey, () => readSource(stamp))
          return
        }
        events.sourceRefused({ project, feed: stamp, code: failure.code })
      },
    )
  }

  const githubMarks = new Map<string, number>()
  function githubRead(reads: readonly IssueGithubMark[]) {
    for (const { issueId, mark } of reads) {
      if (githubMarks.get(issueId) === mark) continue
      githubMarks.set(issueId, mark)
      events.githubChanged({ project, issueId })
    }
  }

  async function follow(stamp: number, signal: AbortSignal) {
    const keepsShown = copy().complete
    let gathered: IssueCard[] | undefined
    const shown = (state: FollowState, code?: string) => {
      if (!alive(stamp)) return
      if (state === "opening") return
      if (state !== "live") {
        githubMarks.clear()
        events.feedDown({
          project,
          feed: stamp,
          ...(state === "catching up" ? { catchingUp: true } : {}),
          ...(code === undefined ? {} : { code }),
        })
        return
      }
      if (gathered) events.feedStart({ project, feed: stamp, issues: gathered })
      gathered = undefined
      events.feedLive({ project, feed: stamp })
      liveSince = timers.now()
      look()
    }
    const closedSince = Math.floor(timers.now()) - doneColumnDays * day
    const taken = (step: Followed) => {
      const issues = step.changes.flatMap(({ issue }) => (issue ? [issue] : []))
      const partly = keepsShown && copy().phase !== "live" && liveSince === undefined
      if (partly) gathered = step.start ? issues : [...(gathered ?? []), ...issues]
      else if (step.start) events.feedStart({ project, feed: stamp, issues })
      else if (issues.length > 0) events.feedChanges({ project, feed: stamp, issues })
      for (const { source, counts, github } of step.changes) {
        if (source) {
          events.sourceFrame({ project, feed: stamp, source: sourceSeen(source) })
          if (source.source.kind !== "github") readSource(stamp)
        }
        if (counts)
          events.countsFrame({ project, feed: stamp, projects: counts.projects })
        if (github) githubRead(github.reads)
      }
      look()
    }
    for await (const step of gateway.follow(project, {
      closedSince,
      signal,
      onState: shown,
    })) {
      if (!alive(stamp)) return
      taken(step)
    }
  }

  let liveSince: number | undefined
  async function open() {
    if (stopped) return
    controller = new AbortController()
    const { signal } = controller
    liveSince = undefined
    githubMarks.clear()
    events.feedFollowing({ project })
    const stamp = copy().feed
    readSource(stamp)
    look()
    try {
      await follow(stamp, signal)
    } catch (error) {
      if (!alive(stamp)) return
      const failure = failureOf(error)
      if (failure.kind === "final") {
        events.feedRefused({ project, feed: stamp, code: failure.code })
        stop()
        return
      }
      events.feedDown({
        project,
        feed: stamp,
        ...(failure.kind === "retry" ? { code: failure.code } : {}),
      })
      if (liveSince !== undefined && timers.now() - liveSince >= settledAfter)
        again.forget(feedKey)
      again.later(feedKey, () => void open())
    }
  }

  function start() {
    if (copy().phase === "ended") {
      if (!context.reopensEnded) return
      events.feedReopened({ project })
    }
    void open()
  }

  function stop() {
    if (stopped) return
    stopped = true
    again.cancelAll()
    controller?.abort()
    events.feedReleased({ project, feed: copy().feed })
  }

  if (opensFeed) start()
  else look()
  return {
    look: () => look(),
    refresh: () => look(true),
    reread: () => look(false, true),
    stop,
  }
}
