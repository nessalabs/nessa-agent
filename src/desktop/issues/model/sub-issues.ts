import {
  admitAside,
  shownStatus,
  type CardShape,
  type ChildRows,
  type ProjectCopy,
} from "./issue-copy"

export const subIssueRowsShown = 50

export const subIssuePlaceholders = 5

const statusOrder: Readonly<Record<string, number>> = {
  working: 0,
  review: 1,
  todo: 2,
  backlog: 3,
  done: 4,
  canceled: 5,
}

const rank = (status: string) =>
  (Object.hasOwn(statusOrder, status) ? statusOrder[status] : undefined) ?? 6

function rowsOf<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  parent: string,
): ChildRows | undefined {
  return Object.hasOwn(copy.children, parent) ? copy.children[parent] : undefined
}

function withRows<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  parent: string,
  rows: ChildRows,
): ProjectCopy<C, D> {
  return { ...copy, children: { ...copy.children, [parent]: rows } }
}

export function childRowsNeedRead<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  parent: string,
): { epoch: number; cursor?: number } | undefined {
  const rows = rowsOf(copy, parent)
  if (!rows || rows.phase !== "want" || copy.phase !== "live") return undefined
  const card = Object.hasOwn(copy.held, parent) ? copy.held[parent] : undefined
  if (!card || !card.childCount) return undefined
  return rows.cursor === undefined
    ? { epoch: rows.epoch }
    : { epoch: rows.epoch, cursor: rows.cursor }
}

export function childRowsSent<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  sent: { parent: string; epoch: number },
): ProjectCopy<C, D> {
  const rows = rowsOf(copy, sent.parent)
  if (rows?.epoch !== sent.epoch || rows.phase !== "want") return copy
  return withRows(copy, sent.parent, { ...rows, phase: "reading" })
}

export function childRowsPage<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  page: {
    feed: number
    parent: string
    epoch: number
    issues: readonly C[]
    complete: boolean
    cursor?: number
  },
): ProjectCopy<C, D> {
  const rows = rowsOf(copy, page.parent)
  if (page.feed !== copy.feed || copy.phase !== "live") return copy
  if (rows?.epoch !== page.epoch || rows.phase !== "reading") return copy
  const admitted = admitAside(
    copy,
    page.issues.filter((issue) => issue.parentId === page.parent),
  )
  return withRows(
    admitted,
    page.parent,
    page.complete || page.cursor === undefined
      ? { epoch: rows.epoch, phase: "complete" }
      : { epoch: rows.epoch, phase: "want", cursor: page.cursor },
  )
}

export function childRowsFailed<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  failed: { feed: number; parent: string; epoch: number; final: boolean },
): ProjectCopy<C, D> {
  const rows = rowsOf(copy, failed.parent)
  if (failed.feed !== copy.feed) return copy
  if (rows?.epoch !== failed.epoch || rows.phase !== "reading") return copy
  return withRows(copy, failed.parent, {
    ...rows,
    phase: failed.final ? "refused" : "want",
  })
}

export interface SubIssueRow<C> {
  readonly card: C
  readonly status: string
}

export interface SubIssues<C> {
  readonly rows: readonly SubIssueRow<C>[]
  readonly reading: boolean
  readonly refused: boolean
}

export function subIssues<C extends CardShape, D>(
  copy: ProjectCopy<C, D>,
  parent: string,
): SubIssues<C> {
  const rows = rowsOf(copy, parent)
  const cards = Object.values(copy.held)
    .filter((card) => card.parentId === parent)
    .map((card) => ({ card, status: shownStatus(copy, card) }))
    .sort(
      (a, b) =>
        rank(a.status) - rank(b.status) || (a.card.number ?? 0) - (b.card.number ?? 0),
    )
  return {
    rows: cards,
    reading: rows !== undefined && rows.phase !== "complete" && rows.phase !== "refused",
    refused: rows?.phase === "refused",
  }
}
