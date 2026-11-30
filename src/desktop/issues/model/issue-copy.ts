/**
 * The window's copy of one project's issues, and the rules it keeps
 * (`docs/state/services/desktop/workspace/issues-view.md`,
 * `issues-board-moves.md`, `issues-store-history.md`). Every function here is
 * pure: it takes the copy as it stands and an event, and answers the next
 * copy. The Issues slice (`adapters/store/issues-slice.ts`) is the one owner
 * that holds it; the feed follower (`application/usecases/follow-project.ts`)
 * turns gateway answers into these events.
 *
 * A copy is good only for the feed it was read on. Each subscribe gets a new
 * `feed` number, and an answer or frame stamped with another one is dropped,
 * so a page that was on its way when the feed ended never lands.
 */

import type { FeedSource } from "./issue-source"

/** Where a project's feed stands. */
export type FeedPhase = "idle" | "loading" | "live" | "down" | "replacing" | "ended"

/** A position in the store's change numbers, good only within its incarnation. */
export interface FeedCursor {
  readonly incarnation: string
  readonly changeSeq: number
}

/** What the copy needs of an issue card; the real card carries more. */
export interface CardShape {
  readonly issueId: string
  readonly changeSeq: number
  readonly version: number
  readonly status: string
}

/** A move the person made that the gateway has not answered yet. */
export interface PendingMove {
  readonly requestId: string
  /** The version the card was drawn at when it was dragged. */
  readonly baseVersion: number
  /** The column the card is drawn in until the answer. */
  readonly to: string
}

/** What an open peek or issue page shows beyond the card. */
export interface IssueDetail<D> {
  /** The change number of the issue the shown read was made at; 0 before the first. */
  readonly changeSeq: number
  /** The highest card change number a read was sent for. */
  readonly requested: number
  readonly data?: D
}

/** A new copy paged beside the old one after the store's history changed. */
export interface StagedCopy<C> {
  readonly incarnation: string
  readonly cursor: FeedCursor
  readonly pageCursor?: number
  readonly held: Readonly<Record<string, C>>
}

export interface ProjectCopy<C extends CardShape, D = unknown> {
  readonly phase: FeedPhase
  /** The subscribe this copy follows; answers of another are dropped. */
  readonly feed: number
  readonly incarnation?: string
  /** The last frame applied, or the head the pages were read after. */
  readonly cursor?: FeedCursor
  /** Every snapshot page of this history has been read. */
  readonly complete: boolean
  readonly pageCursor?: number
  readonly held: Readonly<Record<string, C>>
  readonly staging?: StagedCopy<C>
  readonly pending: Readonly<Record<string, PendingMove>>
  readonly details: Readonly<Record<string, IssueDetail<D>>>
  /** Why the feed was refused, said once by the board. */
  readonly ended?: string
  readonly downBecause?: string
  /** Where the project's issues come from, as a feed said (`issue-source.ts`). */
  readonly source?: FeedSource
}

export function emptyCopy<C extends CardShape, D = unknown>(): ProjectCopy<C, D> {
  return { phase: "idle", feed: 0, complete: false, held: {}, pending: {}, details: {} }
}

/** Rule 1: an issue is replaced only by the same issue at a higher change number. */
export function newer<C extends CardShape>(held: C | undefined, next: C): boolean {
  return held === undefined || next.changeSeq > held.changeSeq
}

function keepNewer<C extends CardShape>(
  held: Readonly<Record<string, C>>,
  issues: readonly C[],
): Readonly<Record<string, C>> {
  let next: Record<string, C> | undefined
  for (const issue of issues) {
    const current = Object.hasOwn(next ?? held, issue.issueId)
      ? (next ?? held)[issue.issueId]
      : undefined
    if (!newer(current, issue)) continue
    next ??= { ...held }
    next[issue.issueId] = issue
  }
  return next ?? held
}

/** A new subscribe went out; everything of the feed before it is now stale. */
export function subscribing<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
): ProjectCopy<C, D> {
  if (copy.phase === "ended") return copy
  // A read sent on the old feed is answered into nothing, so it covers nothing.
  const details = Object.fromEntries(
    Object.entries(copy.details).map(([id, detail]) => [
      id,
      { ...detail, requested: detail.changeSeq },
    ]),
  )
  return {
    ...copy,
    feed: copy.feed + 1,
    // A copy is Live only while a feed holds it: until this one answers,
    // nothing may be dragged on what it last showed (rule 8).
    phase:
      copy.phase === "idle" ? "loading" : copy.phase === "live" ? "down" : copy.phase,
    details,
  }
}

/**
 * The subscribe answered. `resumed` keeps the copy and its pages (rule 4);
 * anything else pages a new copy, beside the old one when there is one to
 * show (rule 5), so the board never paints empty.
 */
export function subscribed<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  answer: { feed: number; head: FeedCursor; resumed: boolean },
): ProjectCopy<C, D> {
  if (answer.feed !== copy.feed || copy.phase === "ended") return copy
  if (answer.resumed && copy.incarnation === answer.head.incarnation && copy.cursor) {
    return { ...copy, phase: copy.complete ? "live" : "loading", staging: undefined }
  }
  const hasCopy = copy.complete || Object.keys(copy.held).length > 0
  if (!hasCopy) {
    return {
      ...copy,
      phase: "loading",
      incarnation: answer.head.incarnation,
      cursor: answer.head,
      complete: false,
      pageCursor: undefined,
      held: {},
      staging: undefined,
      pending: {},
    }
  }
  return {
    ...copy,
    phase: "replacing",
    // A move sent from the old copy carries an old history's version (NoCrossHistory).
    pending: {},
    staging: { incarnation: answer.head.incarnation, cursor: answer.head, held: {} },
  }
}

/** Whether a frame applies, was applied already, or follows a cursor the copy does not hold. */
export function frameFit<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  frame: { feed: number; after: FeedCursor },
): "apply" | "stale" | "gap" {
  if (frame.feed !== copy.feed || copy.phase === "ended") return "stale"
  const at = copy.staging?.cursor ?? copy.cursor
  if (!at || at.incarnation !== frame.after.incarnation) return "gap"
  if (frame.after.changeSeq === at.changeSeq) return "apply"
  return frame.after.changeSeq < at.changeSeq ? "stale" : "gap"
}

/** Rule 2: a frame applies only when it follows the cursor the copy holds. */
export function frameArrived<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  frame: { feed: number; after: FeedCursor; cursor: FeedCursor; issues: readonly C[] },
): ProjectCopy<C, D> {
  const fit = frameFit(copy, frame)
  if (fit === "stale") return copy
  if (fit === "gap") return feedDown(copy, { feed: frame.feed, connectionLost: false })
  if (copy.staging) {
    return {
      ...copy,
      staging: {
        ...copy.staging,
        cursor: frame.cursor,
        held: keepNewer(copy.staging.held, frame.issues),
      },
    }
  }
  return { ...copy, cursor: frame.cursor, held: keepNewer(copy.held, frame.issues) }
}

/**
 * A snapshot page answered. It lands in the copy it was asked for: the
 * staged one while replacing. The last page makes the copy live (rule 3),
 * and a staged copy is swapped in in one step (rule 5).
 */
export function pageArrived<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  page: { feed: number; issues: readonly C[]; complete: boolean; cursor?: number },
): ProjectCopy<C, D> {
  if (page.feed !== copy.feed) return copy
  if (copy.phase !== "loading" && copy.phase !== "replacing") return copy
  if (copy.staging) {
    const held = keepNewer(copy.staging.held, page.issues)
    if (!page.complete) {
      return { ...copy, staging: { ...copy.staging, held, pageCursor: page.cursor } }
    }
    return {
      ...copy,
      phase: "live",
      downBecause: undefined,
      incarnation: copy.staging.incarnation,
      cursor: copy.staging.cursor,
      complete: true,
      pageCursor: undefined,
      held,
      staging: undefined,
      // Details were read from the old history; reread on the next look.
      details: Object.fromEntries(
        Object.keys(copy.details).map((id) => [id, { changeSeq: 0, requested: 0 }]),
      ),
    }
  }
  const held = keepNewer(copy.held, page.issues)
  if (!page.complete) return { ...copy, held, pageCursor: page.cursor }
  return {
    ...copy,
    held,
    complete: true,
    pageCursor: undefined,
    phase: "live",
    downBecause: undefined,
  }
}

/**
 * The feed stopped: the connection was lost, the gateway ended it `lagging`
 * or `source_closed`, or a frame was missing. The copy stays on screen. Moves
 * whose answers went with a lost connection go back (rule 7); they are never
 * sent again.
 */
export function feedDown<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  cause: { feed: number; connectionLost: boolean; code?: string },
): ProjectCopy<C, D> {
  if (cause.feed !== copy.feed || copy.phase === "ended" || copy.phase === "idle") {
    return copy
  }
  return {
    ...copy,
    phase: copy.staging ? "replacing" : "down",
    downBecause: cause.code,
    pending: cause.connectionLost ? {} : copy.pending,
  }
}

/** Rule 6: a refused feed takes the copy off screen and is not opened again. */
export function feedRefused<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  refusal: { feed: number; code: string },
): ProjectCopy<C, D> {
  if (refusal.feed !== copy.feed) return copy
  return {
    phase: "ended",
    feed: copy.feed,
    complete: false,
    held: {},
    pending: {},
    details: {},
    ended: refusal.code,
  }
}

/** Rule 8: a card can be dragged only on a live copy, and only with no move waiting. */
export function canMove<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  issueId: string,
): boolean {
  return (
    copy.phase === "live" &&
    Object.hasOwn(copy.held, issueId) &&
    !Object.hasOwn(copy.pending, issueId)
  )
}

/** Rule 7: a drag becomes a pending move drawn on its card; the copy is untouched. */
export function moveSent<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  move: { issueId: string; requestId: string; to: string },
): ProjectCopy<C, D> {
  const card = Object.hasOwn(copy.held, move.issueId)
    ? copy.held[move.issueId]
    : undefined
  if (!card || !canMove(copy, move.issueId)) return copy
  return {
    ...copy,
    pending: {
      ...copy.pending,
      [move.issueId]: {
        requestId: move.requestId,
        baseVersion: card.version,
        to: move.to,
      },
    },
  }
}

/**
 * A move's answer clears its own card only. Taken, the answered issue goes
 * into the copy by the change-number rule; refused or lost, the card goes
 * back to where the copy has it. An answer whose move is no longer waiting
 * (the connection dropped, the history changed) is dropped whole: the feed
 * says whether it landed.
 */
export function moveSettled<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  answer: { issueId: string; requestId: string; issue?: C },
): ProjectCopy<C, D> {
  const waiting = Object.hasOwn(copy.pending, answer.issueId)
    ? copy.pending[answer.issueId]
    : undefined
  if (waiting?.requestId !== answer.requestId) return copy
  const { [answer.issueId]: _settled, ...pending } = copy.pending
  const held = answer.issue ? keepNewer(copy.held, [answer.issue]) : copy.held
  return { ...copy, pending, held }
}

/** Where a card is drawn: its pending move's column, else the copy's. */
export function shownStatus<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  card: C,
): string {
  const pending = Object.hasOwn(copy.pending, card.issueId)
    ? copy.pending[card.issueId]
    : undefined
  return pending ? pending.to : card.status
}

/** A peek or issue page opened on an issue. */
export function detailOpened<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  issueId: string,
): ProjectCopy<C, D> {
  if (Object.hasOwn(copy.details, issueId) || copy.phase === "ended") return copy
  return {
    ...copy,
    details: { ...copy.details, [issueId]: { changeSeq: 0, requested: 0 } },
  }
}

export function detailClosed<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  issueId: string,
): ProjectCopy<C, D> {
  if (!Object.hasOwn(copy.details, issueId)) return copy
  const { [issueId]: _closed, ...details } = copy.details
  return { ...copy, details }
}

/**
 * Rule 9: an open detail needs a read when its card moved past both what it
 * shows and every read already sent. Answers the change number to read at,
 * or undefined when no read is needed.
 */
export function detailNeedsRead<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  issueId: string,
): number | undefined {
  const detail = Object.hasOwn(copy.details, issueId) ? copy.details[issueId] : undefined
  if (!detail || copy.phase === "ended") return undefined
  const card = Object.hasOwn(copy.held, issueId) ? copy.held[issueId] : undefined
  const at = card?.changeSeq ?? 0
  if (detail.changeSeq === 0 && detail.requested === 0) return Math.max(at, 1)
  return at > Math.max(detail.changeSeq, detail.requested) ? at : undefined
}

export function detailReadSent<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  issueId: string,
  at: number,
): ProjectCopy<C, D> {
  const detail = Object.hasOwn(copy.details, issueId) ? copy.details[issueId] : undefined
  if (!detail || at <= detail.requested) return copy
  return {
    ...copy,
    details: { ...copy.details, [issueId]: { ...detail, requested: at } },
  }
}

/** Of two reads, the newer is kept; the card takes the read's issue by rule 1. */
export function detailRead<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  answer: { feed: number; card: C; data: D },
): ProjectCopy<C, D> {
  const id = answer.card.issueId
  const detail = Object.hasOwn(copy.details, id) ? copy.details[id] : undefined
  if (answer.feed !== copy.feed || !detail) return copy
  if (copy.phase === "replacing" || copy.phase === "ended") return copy
  const held = keepNewer(copy.held, [answer.card])
  if (answer.card.changeSeq <= detail.changeSeq) return { ...copy, held }
  return {
    ...copy,
    held,
    details: {
      ...copy.details,
      [id]: { ...detail, changeSeq: answer.card.changeSeq, data: answer.data },
    },
  }
}

/** A read that failed lets the next frame ask again; one sent on another feed changes nothing. */
export function detailReadFailed<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  failed: { feed: number; issueId: string },
): ProjectCopy<C, D> {
  const { issueId } = failed
  const detail = Object.hasOwn(copy.details, issueId) ? copy.details[issueId] : undefined
  if (!detail || failed.feed !== copy.feed) return copy
  return {
    ...copy,
    details: { ...copy.details, [issueId]: { ...detail, requested: detail.changeSeq } },
  }
}
