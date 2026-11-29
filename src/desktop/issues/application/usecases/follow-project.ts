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

/** Refusals of a subscribe that may pass when asked again later. */
const retried = new Set(["subscription_capacity", "issues_unavailable"])

/** The code a subscribe was refused with, or undefined when nothing answered. */
function refusedWith(error: unknown): string | undefined {
  if (error instanceof IssuesNotOffered) return "issues_not_offered"
  return error instanceof NessaRpcError ? error.code : undefined
}

export function followProject(context: FollowContext): ProjectFollower {
  const { project, projectId, gateway, timers, copy, events } = context
  let stopped = false
  let feed: IssueFeed | undefined
  let controller: AbortController | undefined
  let tries = 0
  let cancelWait: (() => void) | undefined
  const reading = new Set<string>()

  const current = (stamp: number) => !stopped && copy().feed === stamp

  function look() {
    if (stopped) return
    const now = copy()
    if (now.phase === "replacing" || now.phase === "ended") return
    for (const issueId of Object.keys(now.details)) {
      const at = detailNeedsRead(now, issueId)
      if (at === undefined) continue
      const stamp = now.feed
      events.detailReadSent({ project, issueId, at })
      reading.add(issueId)
      gateway.read(issueId).then(
        (answer) => {
          reading.delete(issueId)
          if (stopped) return
          readFailures = 0
          events.detailRead({ project, feed: stamp, ...answer })
          look()
        },
        () => {
          reading.delete(issueId)
          if (stopped) return
          events.detailReadFailed({ project, issueId })
          // A quiet project sends no frame to ask again: ask once more later.
          retryRead()
        },
      )
    }
  }

  let readFailures = 0
  let cancelRetry: (() => void) | undefined
  function retryRead() {
    if (cancelRetry) return
    const delay =
      reopenDelays[Math.min(++readFailures, reopenDelays.length - 1)] ?? 10_000
    cancelRetry = timers.after(delay, () => {
      cancelRetry = undefined
      look()
    })
  }

  function reopen() {
    if (stopped || cancelWait) return
    const delay = reopenDelays[Math.min(tries, reopenDelays.length - 1)] ?? 10_000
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
      } catch {
        if (!current(stamp)) return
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
      const code = refusedWith(error)
      if (code === undefined || retried.has(code)) {
        // No answer: the connection went, and the moves on it with it. A
        // refusal worth asking again leaves the moves to their own answers.
        events.feedDown({ project, feed: stamp, connectionLost: code === undefined })
        reopen()
        return
      }
      events.feedRefused({ project, feed: stamp, code })
      stop()
      return
    }
    if (!current(stamp)) {
      void opened.close().catch(() => undefined)
      return
    }
    feed = opened
    tries = 0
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
    look()
    await page(stamp, opened.id)
  }

  function stop() {
    if (stopped) return
    stopped = true
    cancelWait?.()
    cancelWait = undefined
    cancelRetry?.()
    cancelRetry = undefined
    closeFeed()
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
