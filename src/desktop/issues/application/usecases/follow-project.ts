/**
 * Follows one project's issues: subscribes, pages the snapshot after the
 * head, applies frames in order, reopens a feed that went down from the
 * copy's own cursor, and keeps every open peek current. It turns gateway
 * answers into the Issues slice's events and decides nothing the copy's rules
 * decide (`model/issue-copy.ts`).
 *
 * Reopening a feed is not a retried write: it asks the gateway where the copy
 * stands. A write whose answer was lost is never sent again.
 */
import {
  NessaRpcError,
  type IssueChangesFrame,
  type SubscriptionEnd,
} from "@nessa/client"
import { detailNeedsRead, frameFit } from "../../model/issue-copy"
import { doneColumnDays } from "../../model/board"
import {
  IssuesNotOffered,
  nessaSource,
  sourceSeen,
  type IssueFeed,
  type SourceSeen,
  type IssuesCopy,
  type IssuesEvents,
  type IssuesGateway,
  type IssuesTimers,
} from "../ports"

export interface FollowContext {
  /** The workspace project: the slice keys the copy by it, and the gateway port takes it. */
  readonly project: string
  readonly gateway: IssuesGateway
  readonly timers: IssuesTimers
  readonly copy: () => IssuesCopy
  readonly events: IssuesEvents
}

export interface ProjectFollower {
  /** Read every open detail that is behind its card. */
  look(): void
  stop(): void
}

/** How long to wait before asking again, by how many tries in a row failed. */
export const reopenDelays = [0, 250, 1000, 2000, 5000, 10000] as const

const day = 24 * 60 * 60 * 1000

/** How long a feed must stay Live before its failed tries are forgotten. */
export const settledAfter = 10_000

/** Refusals that may pass when asked again later. */
const retried = new Set([
  "subscription_capacity",
  "issues_unavailable",
  "issue_source_unreachable",
])

/** Refusals that say this gateway has no such method: its projects keep their own issues. */
const notOffered = new Set(["unknown_method", "issues_not_offered"])

/**
 * A source read refused because the gateway has no such method: its projects
 * keep their issues in Nessa, and nothing there can change that.
 */
export function sourceNotOffered(failure: Failure): SourceSeen | undefined {
  return failure.kind === "final" && notOffered.has(failure.code)
    ? nessaSource
    : undefined
}

/**
 * What one failed request means, for every request the follower makes: with
 * no answer (the connection went) or a refusal that may pass, it is asked
 * again later; any other refusal is final, and is not asked again.
 */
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

/** The wait before the next try, after this many failed tries in a row. */
export function backoff(failures: number): number {
  return reopenDelays[Math.min(failures, reopenDelays.length - 1)] ?? 10_000
}

/**
 * Each thing the follower asks again (the feed, the source, one issue's
 * detail) waits by its own count of failures in a row, so one failing read
 * never pushes back another, and every wait is cancelled together.
 */
function retrier(timers: IssuesTimers) {
  const failures = new Map<string, number>()
  const waiting = new Map<string, () => void>()
  return {
    waiting: (key: string) => waiting.has(key),
    /** Run `again` after this key's next wait; one wait per key at a time. */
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
    /** The key's failures are forgotten, its pending wait left as it is. */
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

export function followProject(context: FollowContext): ProjectFollower {
  const { project, gateway, timers, copy, events } = context
  let stopped = false
  let feed: IssueFeed | undefined
  let controller: AbortController | undefined
  // Every open, and every close, moves this on: a closed feed's callbacks are dropped.
  let opening = 0
  let cancelSettled: (() => void) | undefined
  const again = retrier(timers)
  // Details refused for good while open; reopening the detail asks again.
  const refused = new Set<string>()
  // Details this follower has read, so a closed one's wait and count are dropped.
  const asked = new Set<string>()

  const alive = (stamp: number, mine: number) =>
    !stopped && opening === mine && copy().feed === stamp

  function look() {
    if (stopped) return
    const now = copy()
    // A closed detail starts over when it is opened again: no refusal, no wait.
    for (const issueId of asked) {
      if (Object.hasOwn(now.details, issueId)) continue
      asked.delete(issueId)
      refused.delete(issueId)
      again.forget(detailKey(issueId))
    }
    if (now.phase === "replacing" || now.phase === "ended") return
    for (const issueId of Object.keys(now.details)) {
      if (refused.has(issueId) || again.waiting(detailKey(issueId))) continue
      const at = detailNeedsRead(now, issueId)
      if (at === undefined) continue
      const stamp = now.feed
      // An answer read for a feed that has since been replaced is not this copy's.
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
            // Gone or not this person's to read: the open detail shows what it has.
            refused.add(issueId)
            return
          }
          // A quiet project sends no frame to ask again: ask once more later.
          again.later(detailKey(issueId), look)
        },
      )
    }
  }

  /**
   * Reads where the project's issues come from, once on every feed that
   * opens: a source learnt on an earlier connection is not this one's. The
   * answer is stamped with the feed, and the copy keeps it only if no frame
   * came after the read went out (`model/issue-source.ts`). A gateway
   * without the method keeps its issues in Nessa; any other final refusal
   * is said, and the board stays read-only until the next feed.
   */
  function readSource(stamp: number, mine: number) {
    if (!alive(stamp, mine)) return
    events.sourceAsked({ project, feed: stamp })
    gateway.readSource(project).then(
      (answer) => {
        if (!alive(stamp, mine)) return
        again.succeeded(sourceKey)
        events.sourceAnswered({ project, feed: stamp, source: sourceSeen(answer) })
      },
      (error: unknown) => {
        if (!alive(stamp, mine)) return
        const failure = failureOf(error)
        if (failure.kind !== "final") {
          again.later(sourceKey, () => readSource(stamp, mine))
          return
        }
        const kept = sourceNotOffered(failure)
        if (kept) events.sourceAnswered({ project, feed: stamp, source: kept })
        else events.sourceRefused({ project, feed: stamp, code: failure.code })
      },
    )
  }

  /** Once the copy is Live, forget the feed's failures only after it stays up a while. */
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
    // A source read waiting to be asked again belongs to the feed going away.
    again.forget(sourceKey)
    cancelSettled?.()
    cancelSettled = undefined
    controller?.abort()
    controller = undefined
    const closing = feed
    feed = undefined
    void closing?.close().catch(() => undefined)
  }

  /**
   * The one place a feed's failure is decided, whatever failed (the open, a
   * page, a missing frame, the gateway's end): a final refusal ends the
   * board; anything else takes the feed down and opens it again later. Only
   * a lost connection takes the moves sent on it with it (rule 7).
   */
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
    // A frame is missing: reopen from the copy's own cursor.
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
          // The gateway takes whole milliseconds, and a skew-corrected clock has fractions.
          closedSince: Math.floor(timers.now()) - doneColumnDays * day,
        })
      } catch (error) {
        // The feed's pages stay valid: a reopen carries on where it stopped.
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
    if (stopped || copy().phase === "ended") return
    events.feedSubscribing({ project })
    const before = copy()
    const stamp = before.feed
    const mine = ++opening
    // A staged copy follows a head of its own; resume only the copy on screen.
    const after = before.staging ? undefined : before.cursor
    // Frames the client hands over before the open's answer is applied wait for it.
    let ready = false
    const early: IssueChangesFrame[] = []
    controller = new AbortController()
    let opened: IssueFeed
    try {
      opened = await gateway.follow(
        project,
        {
          changes: (frame) => (ready ? apply(stamp, mine, frame) : early.push(frame)),
          ended: (end) => (ready ? ended(stamp, mine, end) : early.push(endMark(end))),
          // The latest source only: the slice keeps the higher version.
          // This feed's own word on the source; the copy drops another feed's.
          sourceChanged: (frame) => {
            if (!stopped && opening === mine)
              events.sourceFrame({ project, feed: stamp, source: sourceSeen(frame) })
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
    // Nothing follows the copy now: it stays on screen, but is not Live (rule 8).
    events.feedReleased({ project, feed: copy().feed })
  }

  void open()
  return { look, stop }
}

/** An end that came with the frames before the open's answer, kept in their order. */
type EndMark = IssueChangesFrame & { readonly end: SubscriptionEnd; readonly mark: true }

function endMark(end: SubscriptionEnd): EndMark {
  return { end, mark: true } as unknown as EndMark
}

function isEndMark(item: IssueChangesFrame | EndMark): item is EndMark {
  return (item as Partial<EndMark>).mark === true
}
