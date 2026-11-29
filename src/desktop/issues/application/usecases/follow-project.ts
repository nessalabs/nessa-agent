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
  type IssueFeed,
  type IssuesCopy,
  type IssuesEvents,
  type IssuesGateway,
  type IssuesTimers,
} from "../ports"

export interface FollowContext {
  /** The qualified project id the slice keys the copy by. */
  readonly project: string
  /** The project's id on its own gateway. */
  readonly projectId: string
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

/** How long to wait before reopening a feed, by how many tries in a row failed. */
export const reopenDelays = [0, 250, 1000, 2000, 5000, 10000] as const

const day = 24 * 60 * 60 * 1000

/** How long a feed must stay Live before its failed tries are forgotten. */
export const settledAfter = 10_000

/** Refusals that may pass when asked again later. */
const retried = new Set(["subscription_capacity", "issues_unavailable"])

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
function backoff(failures: number): number {
  return reopenDelays[Math.min(failures, reopenDelays.length - 1)] ?? 10_000
}

export function followProject(context: FollowContext): ProjectFollower {
  const { project, projectId, gateway, timers, copy, events } = context
  let stopped = false
  let feed: IssueFeed | undefined
  let controller: AbortController | undefined
  let tries = 0
  let cancelWait: (() => void) | undefined
  let cancelSettled: (() => void) | undefined
  // Failed reads in a row, per issue; an issue refused for good is not asked again.
  const readFailures = new Map<string, number>()
  const readRefused = new Set<string>()
  let source: "unread" | "reading" | "read" = "unread"
  let sourceFailures = 0
  let cancelSource: (() => void) | undefined

  const current = (stamp: number) => !stopped && copy().feed === stamp

  function look() {
    if (stopped) return
    const now = copy()
    if (now.phase === "replacing" || now.phase === "ended") return
    for (const issueId of Object.keys(now.details)) {
      if (readRefused.has(issueId) || retries.has(issueId)) continue
      const at = detailNeedsRead(now, issueId)
      if (at === undefined) continue
      const stamp = now.feed
      events.detailReadSent({ project, issueId, at })
      gateway.read(issueId).then(
        (answer) => {
          if (stopped) return
          readFailures.delete(issueId)
          events.detailRead({ project, feed: stamp, ...answer })
          look()
        },
        (error: unknown) => {
          if (stopped) return
          events.detailReadFailed({ project, issueId })
          if (failureOf(error).kind === "final") {
            // Gone or not this person's to read: the open detail shows what it has.
            readRefused.add(issueId)
            return
          }
          // A quiet project sends no frame to ask again: ask once more later.
          retryRead(issueId)
        },
      )
    }
  }

  const retries = new Map<string, () => void>()
  function retryRead(issueId: string) {
    if (retries.has(issueId)) return
    const failures = (readFailures.get(issueId) ?? 0) + 1
    readFailures.set(issueId, failures)
    retries.set(
      issueId,
      timers.after(backoff(failures), () => {
        retries.delete(issueId)
        look()
      }),
    )
  }

  /**
   * Reads where the project's issues come from, once per follow, after the
   * copy is first Live; a read that may pass is asked again with backoff. A
   * gateway that does not answer the method keeps its issues in Nessa.
   */
  function readSource() {
    if (stopped || source !== "unread") return
    source = "reading"
    gateway.readSource(projectId).then(
      (answer) => {
        if (stopped) return
        source = "read"
        events.sourceRead({
          project,
          kind: answer.source.kind === "github" ? "github" : "nessa",
        })
      },
      (error: unknown) => {
        if (stopped) return
        const failure = failureOf(error)
        if (failure.kind === "final") {
          source = "read"
          if (failure.code === "unknown_method" || failure.code === "issues_not_offered")
            events.sourceRead({ project, kind: "nessa" })
          return
        }
        source = "unread"
        cancelSource = timers.after(backoff(++sourceFailures), () => {
          cancelSource = undefined
          readSource()
        })
      },
    )
  }

  /** Once the copy is Live, forget earlier failures only after it stays up a while. */
  function settling() {
    if (stopped || copy().phase !== "live") return
    readSource()
    if (cancelSettled) return
    cancelSettled = timers.after(settledAfter, () => {
      cancelSettled = undefined
      if (!stopped && copy().phase === "live" && !cancelWait) tries = 0
    })
  }

  function reopen() {
    if (stopped || cancelWait) return
    cancelSettled?.()
    cancelSettled = undefined
    const delay = backoff(tries)
    tries += 1
    cancelWait = timers.after(delay, () => {
      cancelWait = undefined
      void open()
    })
  }

  function closeFeed() {
    controller?.abort()
    controller = undefined
    const closing = feed
    feed = undefined
    void closing?.close().catch(() => undefined)
  }

  function apply(stamp: number, frame: IssueChangesFrame) {
    if (!current(stamp)) return
    const fit = frameFit(copy(), { feed: stamp, after: frame.after })
    events.feedFrame({ project, feed: stamp, ...frame })
    if (fit === "gap") {
      // A frame is missing: reopen from the copy's own cursor.
      closeFeed()
      reopen()
      return
    }
    look()
  }

  function ended(stamp: number, end: SubscriptionEnd) {
    if (!current(stamp)) return
    feed = undefined
    if (end.reason === "refused") {
      events.feedRefused({ project, feed: stamp, code: end.code ?? "refused" })
      stop()
      return
    }
    events.feedDown({
      project,
      feed: stamp,
      connectionLost: end.reason === "disconnected",
    })
    reopen()
  }

  async function page(stamp: number, subscriptionId: string) {
    while (current(stamp)) {
      const now = copy()
      if (now.phase !== "loading" && now.phase !== "replacing") return
      const at = now.staging ? now.staging.pageCursor : now.pageCursor
      let answer
      try {
        answer = await gateway.page(subscriptionId, {
          ...(at === undefined ? {} : { cursor: { number: at } }),
          closedSince: timers.now() - doneColumnDays * day,
        })
      } catch (error) {
        if (!current(stamp)) return
        const failure = failureOf(error)
        if (failure.kind === "final") {
          events.feedRefused({ project, feed: stamp, code: failure.code })
          stop()
          return
        }
        // The feed's pages stay valid: reopen and carry on where it stopped.
        events.feedDown({ project, feed: stamp, connectionLost: false })
        closeFeed()
        reopen()
        return
      }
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
    // A staged copy follows a head of its own; resume only the copy on screen.
    const after = before.staging ? undefined : before.cursor
    // Frames the client hands over before the open's answer is applied wait for it.
    let ready = false
    const early: IssueChangesFrame[] = []
    controller = new AbortController()
    let opened: IssueFeed
    try {
      opened = await gateway.follow(
        projectId,
        {
          changes: (frame) => (ready ? apply(stamp, frame) : early.push(frame)),
          ended: (end) => (ready ? ended(stamp, end) : early.push(endMark(end))),
        },
        { ...(after ? { after } : {}), signal: controller.signal },
      )
    } catch (error) {
      if (!current(stamp)) return
      const failure = failureOf(error)
      if (failure.kind !== "final") {
        // No answer: the connection went, and the moves on it with it. A
        // refusal worth asking again leaves the moves to their own answers.
        events.feedDown({
          project,
          feed: stamp,
          connectionLost: failure.kind === "lost",
        })
        reopen()
        return
      }
      events.feedRefused({ project, feed: stamp, code: failure.code })
      stop()
      return
    }
    if (!current(stamp)) {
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
      if (isEndMark(item)) ended(stamp, item.end)
      else apply(stamp, item)
    }
    settling()
    look()
    await page(stamp, opened.id)
  }

  function stop() {
    if (stopped) return
    stopped = true
    for (const cancel of [cancelWait, cancelSettled, cancelSource, ...retries.values()])
      cancel?.()
    cancelWait = cancelSettled = cancelSource = undefined
    retries.clear()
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
