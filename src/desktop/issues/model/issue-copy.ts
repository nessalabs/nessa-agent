import type { FeedSource } from "./issue-source"

export type FeedPhase = "idle" | "loading" | "live" | "catchingUp" | "down" | "ended"

export interface CardShape {
  readonly issueId: string
  readonly changeSeq: number
  readonly revision: number
  readonly status: string
  readonly number?: number
  readonly parentId?: string
  readonly childCount?: number
}

export type ChildRowsPhase = "want" | "reading" | "complete" | "refused"

export interface ChildRows {
  readonly epoch: number
  readonly phase: ChildRowsPhase
  readonly cursor?: number
}

export interface PendingMove {
  readonly requestId: string
  readonly baseVersion: number
  readonly to: string
}

export interface IssueDetail<D> {
  readonly changeSeq: number
  readonly requested: number
  readonly data?: D
}

export interface ProjectCopy<C extends CardShape, D = unknown> {
  readonly phase: FeedPhase
  readonly feed: number
  readonly complete: boolean
  readonly held: Readonly<Record<string, C>>
  readonly pending: Readonly<Record<string, PendingMove>>
  readonly details: Readonly<Record<string, IssueDetail<D>>>
  readonly offBoard: Readonly<Record<string, true>>
  readonly children: Readonly<Record<string, ChildRows>>
  readonly childEpoch: number
  readonly ended?: string
  readonly downBecause?: string
  readonly source?: FeedSource
  readonly counts?: Readonly<Record<string, number>>
}

export function emptyCopy<C extends CardShape, D = unknown>(): ProjectCopy<C, D> {
  return {
    phase: "idle",
    feed: 0,
    complete: false,
    held: {},
    pending: {},
    details: {},
    offBoard: {},
    children: {},
    childEpoch: 0,
  }
}

export function boardCards<C extends CardShape, D>(copy: ProjectCopy<C, D>): C[] {
  return Object.values(copy.held).filter(
    (card) => !Object.hasOwn(copy.offBoard, card.issueId),
  )
}

export function providerOnly<
  P extends { readonly issueId: string },
  C extends CardShape,
  D,
>(offered: readonly P[], copy: ProjectCopy<C, D>): P[] {
  const local = new Set(boardCards(copy).map((card) => card.issueId))
  return offered.filter((card) => !local.has(card.issueId))
}

function onBoard(
  offBoard: Readonly<Record<string, true>>,
  issues: readonly CardShape[],
): Readonly<Record<string, true>> {
  if (!issues.some((issue) => Object.hasOwn(offBoard, issue.issueId))) return offBoard
  const next = { ...offBoard }
  for (const issue of issues) delete next[issue.issueId]
  return next
}

export function admitAside<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  issues: readonly C[],
): ProjectCopy<C, D> {
  const fresh = issues.filter((issue) => !Object.hasOwn(copy.held, issue.issueId))
  const held = keepNewer(copy.held, issues)
  if (held === copy.held) return copy
  if (fresh.length === 0) return { ...copy, held }
  const offBoard = { ...copy.offBoard }
  for (const issue of fresh) offBoard[issue.issueId] = true
  return { ...copy, held, offBoard }
}

function rowsAgain(
  children: Readonly<Record<string, ChildRows>>,
  epoch: number,
): { children: Readonly<Record<string, ChildRows>>; childEpoch: number } {
  let next = epoch
  const rows = Object.fromEntries(
    Object.keys(children).map((parent) => [
      parent,
      { epoch: ++next, phase: "want" } as ChildRows,
    ]),
  )
  return { children: rows, childEpoch: next }
}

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

export function following<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
): ProjectCopy<C, D> {
  if (copy.phase === "ended") return copy
  const details = Object.fromEntries(
    Object.entries(copy.details).map(([id, detail]) => [
      id,
      { ...detail, requested: detail.changeSeq },
    ]),
  )
  const children = Object.fromEntries(
    Object.entries(copy.children).map(([parent, rows]) => [
      parent,
      rows.phase === "complete" ? rows : { epoch: rows.epoch, phase: "want" as const },
    ]),
  )
  return {
    ...copy,
    feed: copy.feed + 1,
    phase: copy.complete ? "catchingUp" : "loading",
    downBecause: undefined,
    details,
    children,
  }
}

export function startArrived<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  start: { feed: number; issues: readonly C[] },
): ProjectCopy<C, D> {
  if (start.feed !== copy.feed || copy.phase === "ended") return copy
  return {
    ...copy,
    held: keepNewer<C>({}, start.issues),
    offBoard: {},
    details: Object.fromEntries(
      Object.entries(copy.details).map(([id, detail]) => [
        id,
        { ...detail, changeSeq: 0, requested: 0 },
      ]),
    ),
    ...rowsAgain(copy.children, copy.childEpoch),
  }
}

export function changesArrived<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  changes: { feed: number; issues: readonly C[] },
): ProjectCopy<C, D> {
  if (changes.feed !== copy.feed || copy.phase === "ended") return copy
  const held = keepNewer(copy.held, changes.issues)
  const offBoard = onBoard(copy.offBoard, changes.issues)
  return held === copy.held && offBoard === copy.offBoard
    ? copy
    : { ...copy, held, offBoard }
}

export function feedLive<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  at: { feed: number },
): ProjectCopy<C, D> {
  if (at.feed !== copy.feed || copy.phase === "ended") return copy
  return { ...copy, phase: "live", complete: true, downBecause: undefined }
}

export function feedDown<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  cause: { feed: number; catchingUp?: boolean; code?: string },
): ProjectCopy<C, D> {
  if (cause.feed !== copy.feed || copy.phase === "ended" || copy.phase === "idle") {
    return copy
  }
  return {
    ...copy,
    phase: cause.catchingUp ? "catchingUp" : "down",
    downBecause: cause.code ?? (cause.catchingUp ? copy.downBecause : undefined),
  }
}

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
    offBoard: {},
    children: {},
    childEpoch: copy.childEpoch,
    ended: refusal.code,
  }
}

export function reopened<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
): ProjectCopy<C, D> {
  if (copy.phase !== "ended") return copy
  return { ...emptyCopy<C, D>(), feed: copy.feed, childEpoch: copy.childEpoch }
}

export function countsArrived<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  list: { feed: number; projects: readonly { projectId: string; open: number }[] },
): ProjectCopy<C, D> {
  if (list.feed !== copy.feed) return copy
  if (copy.phase === "ended" || copy.phase === "idle") return copy
  return {
    ...copy,
    counts: Object.fromEntries(list.projects.map((each) => [each.projectId, each.open])),
  }
}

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
        baseVersion: card.revision,
        to: move.to,
      },
    },
  }
}

export function moveSettled<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  answer: { issueId: string; requestId: string; issue?: C },
): ProjectCopy<C, D> {
  const waiting = Object.hasOwn(copy.pending, answer.issueId)
    ? copy.pending[answer.issueId]
    : undefined
  if (waiting?.requestId !== answer.requestId) return copy
  const { [answer.issueId]: _settled, ...pending } = copy.pending
  const admitted = answer.issue ? admitAside(copy, [answer.issue]) : copy
  return { ...admitted, pending }
}

export function shownStatus<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  card: C,
): string {
  const pending = Object.hasOwn(copy.pending, card.issueId)
    ? copy.pending[card.issueId]
    : undefined
  return pending ? pending.to : card.status
}

export function detailOpened<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  issueId: string,
): ProjectCopy<C, D> {
  if (Object.hasOwn(copy.details, issueId) || copy.phase === "ended") return copy
  const childEpoch = copy.childEpoch + 1
  return {
    ...copy,
    details: { ...copy.details, [issueId]: { changeSeq: 0, requested: 0 } },
    children: { ...copy.children, [issueId]: { epoch: childEpoch, phase: "want" } },
    childEpoch,
  }
}

export function detailClosed<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  issueId: string,
): ProjectCopy<C, D> {
  if (!Object.hasOwn(copy.details, issueId)) return copy
  const { [issueId]: _closed, ...details } = copy.details
  const { [issueId]: _rows, ...children } = copy.children
  return { ...copy, details, children }
}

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

export function detailRead<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  answer: { feed: number; card: C; data: D },
): ProjectCopy<C, D> {
  const id = answer.card.issueId
  const detail = Object.hasOwn(copy.details, id) ? copy.details[id] : undefined
  if (answer.feed !== copy.feed || !detail) return copy
  if (copy.phase === "ended") return copy
  const admitted = admitAside(copy, [answer.card])
  if (answer.card.changeSeq <= detail.changeSeq) return admitted
  return {
    ...admitted,
    details: {
      ...copy.details,
      [id]: { ...detail, changeSeq: answer.card.changeSeq, data: answer.data },
    },
  }
}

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
