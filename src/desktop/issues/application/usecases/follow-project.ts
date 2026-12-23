import {
  NessaRpcError,
  type IssueChangesFrame,
  type IssueCountsFrame,
  type SubscriptionEnd,
} from "@nessa/client/internal"
import { detailNeedsRead, frameFit } from "../../model/issue-copy"
import { childRowsNeedRead } from "../../model/sub-issues"
import { isEveryProject } from "../../model/feed-key"
import { doneColumnDays } from "../../model/board"
import {
  IssuesNotOffered,
  sourceSeen,
  type IssueFeed,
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
  "subscription_capacity",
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
  let feed: IssueFeed | undefined
  let controller: AbortController | undefined
  let opening = 0
  let cancelSettled: (() => void) | undefined
  let openedBefore = false
  const again = retrier(timers)
  const refused = new Set<string>()
  const asked = new Set<string>()
  const childrenAsked = new Set<string>()

  const alive = (stamp: number, mine: number) =>
    !stopped && opening === mine && copy().feed === stamp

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
    if (now.phase === "replacing" || now.phase === "ended") return
    readChildren()
    for (const issueId of Object.keys(now.details)) {
      if (force) refused.delete(issueId)
      if (refused.has(issueId) || again.waiting(detailKey(issueId))) continue
      const at = fresh
        ? Math.max(now.details[issueId]?.changeSeq ?? 0, 1)
        : detailNeedsRead(now, issueId)
      if (at === undefined) continue
      const stamp = now.feed
      const mine = () => !stopped && copy().feed === stamp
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
    const now = copy()
    const subscription = feed
    if (!subscription) return
    for (const parent of Object.keys(now.children)) {
      if (again.waiting(childrenKey(parent))) continue
      const want = childRowsNeedRead(now, parent)
      if (!want) continue
      const stamp = now.feed
      const { epoch } = want
      const bound = opening
      const mine = () => alive(stamp, bound) && copy().children[parent]?.epoch === epoch
      childrenAsked.add(parent)
      events.childRowsSent({ project, parent, epoch })
      gateway
        .page(subscription.id, {
          parent,
          ...(want.cursor === undefined ? {} : { cursor: { number: want.cursor } }),
        })
        .then(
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
  function readSource(stamp: number, mine: number) {
    if (!alive(stamp, mine) || isEveryProject(project) || context.readsSource === false)
      return
    const read = ++sourceRead
    events.sourceAsked({ project, feed: stamp })
    gateway.readSource(project).then(
      (answer) => {
        if (read !== sourceRead || !alive(stamp, mine)) return
        again.succeeded(sourceKey)
        events.sourceAnswered({ project, feed: stamp, source: sourceSeen(answer) })
      },
      (error: unknown) => {
        if (read !== sourceRead || !alive(stamp, mine)) return
        const failure = failureOf(error)
        if (failure.kind !== "final") {
          again.later(sourceKey, () => readSource(stamp, mine))
          return
        }
        events.sourceRefused({ project, feed: stamp, code: failure.code })
      },
    )
  }

  function settling() {
    if (stopped || copy().phase !== "live") return
    if (cancelSettled) return
    cancelSettled = timers.after(settledAfter, () => {
      cancelSettled = undefined
      if (!stopped && copy().phase === "live" && feed) again.succeeded(feedKey)
    })
  }

  function closeFeed() {
    opening += 1
    again.forget(sourceKey)
    for (const parent of childrenAsked) again.forget(childrenKey(parent))
    cancelSettled?.()
    cancelSettled = undefined
    controller?.abort()
    controller = undefined
    const closing = feed
    feed = undefined
    void closing?.close().catch(() => undefined)
  }

  function feedFailed(stamp: number, failure: Failure) {
    if (failure.kind === "final") {
      events.feedRefused({ project, feed: stamp, code: failure.code })
      stop()
      return
    }
    events.feedDown({
      project,
      feed: stamp,
      connectionLost: failure.kind === "lost",
      ...(failure.kind === "retry" ? { code: failure.code } : {}),
    })
    closeFeed()
    again.later(feedKey, () => void open())
  }

  function apply(stamp: number, mine: number, frame: IssueChangesFrame) {
    if (!alive(stamp, mine)) return
    const fit = frameFit(copy(), { feed: stamp, after: frame.after })
    events.feedFrame({ project, feed: stamp, ...frame })
    if (fit === "gap") feedFailed(stamp, { kind: "retry", code: "gap" })
    else look()
  }

  function ended(stamp: number, mine: number, end: SubscriptionEnd) {
    if (!alive(stamp, mine)) return
    feed = undefined
    feedFailed(
      stamp,
      end.reason === "refused"
        ? { kind: "final", code: end.code ?? "refused" }
        : end.reason === "disconnected"
          ? { kind: "lost" }
          : { kind: "retry", code: end.reason },
    )
  }

  async function page(stamp: number, mine: number, subscriptionId: string) {
    while (alive(stamp, mine)) {
      const now = copy()
      if (now.phase !== "loading" && now.phase !== "replacing") return
      const at = now.staging ? now.staging.pageCursor : now.pageCursor
      let answer
      try {
        answer = await gateway.page(subscriptionId, {
          ...(at === undefined ? {} : { cursor: { number: at } }),
          closedSince: Math.floor(timers.now()) - doneColumnDays * day,
        })
      } catch (error) {
        if (alive(stamp, mine)) feedFailed(stamp, failureOf(error))
        return
      }
      if (!alive(stamp, mine)) return
      events.feedPage({
        project,
        feed: stamp,
        issues: answer.issues,
        complete: answer.complete,
        cursor: answer.cursor?.number,
      })
      settling()
      look()
    }
  }

  async function open() {
    if (stopped) return
    const first = !openedBefore
    openedBefore = true
    if (copy().phase === "ended") {
      if (!context.reopensEnded || !first) return
      events.feedReopened({ project })
    }
    events.feedSubscribing({ project })
    const before = copy()
    const stamp = before.feed
    const mine = ++opening
    const after = before.staging ? undefined : before.cursor
    let ready = false
    const early: IssueChangesFrame[] = []
    let earlyCounts: IssueCountsFrame | undefined
    controller = new AbortController()
    let opened: IssueFeed
    try {
      opened = await gateway.follow(
        project,
        {
          changes: (frame) => (ready ? apply(stamp, mine, frame) : early.push(frame)),
          ended: (end) => (ready ? ended(stamp, mine, end) : early.push(endMark(end))),
          sourceChanged: (frame) => {
            if (!alive(stamp, mine)) return
            events.sourceFrame({ project, feed: stamp, source: sourceSeen(frame) })
            if (ready && frame.source.kind !== "github") readSource(stamp, mine)
          },
          counts: (frame) => {
            if (!ready) earlyCounts = frame
            else if (!stopped && opening === mine)
              events.countsFrame({ project, feed: stamp, projects: frame.projects })
          },
          githubChanged: (frame) => {
            if (!stopped && opening === mine)
              events.githubChanged({ project, issueId: frame.issueId })
          },
        },
        { ...(after ? { after } : {}), signal: controller.signal },
      )
    } catch (error) {
      if (alive(stamp, mine)) feedFailed(stamp, failureOf(error))
      return
    }
    if (!alive(stamp, mine)) {
      void opened.close().catch(() => undefined)
      return
    }
    feed = opened
    events.feedSubscribed({
      project,
      feed: stamp,
      head: opened.head,
      resumed: opened.resumed,
    })
    ready = true
    if (earlyCounts)
      events.countsFrame({ project, feed: stamp, projects: earlyCounts.projects })
    for (const item of early) {
      if (isEndMark(item)) ended(stamp, mine, item.end)
      else apply(stamp, mine, item)
    }
    readSource(stamp, mine)
    if (!alive(stamp, mine)) return
    settling()
    look()
    await page(stamp, mine, opened.id)
  }

  function stop() {
    if (stopped) return
    stopped = true
    again.cancelAll()
    closeFeed()
    events.feedReleased({ project, feed: copy().feed })
  }

  if (opensFeed) void open()
  else look()
  return {
    look: () => look(),
    refresh: () => look(true),
    reread: () => look(false, true),
    stop,
  }
}

type EndMark = IssueChangesFrame & { readonly end: SubscriptionEnd; readonly mark: true }

function endMark(end: SubscriptionEnd): EndMark {
  return { end, mark: true } as unknown as EndMark
}

function isEndMark(item: IssueChangesFrame | EndMark): item is EndMark {
  return (item as Partial<EndMark>).mark === true
}
