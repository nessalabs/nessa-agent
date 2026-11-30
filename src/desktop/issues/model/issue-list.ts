/**
 * What the list shows: the tab's issues, matched by the search, grouped by
 * where they stand with the ones waiting on the person first. Pure: the
 * caller says which issues wait on the person (the lead thread's state is
 * the conversation's fact, read from the window's sessions).
 */
import type { IssueStatusId } from "./board"

/** The list's tabs, as the mock names them. */
export const issueTabs = [
  { id: "active", label: "Active" },
  { id: "backlog", label: "Backlog" },
  { id: "done", label: "Done" },
  { id: "all", label: "All" },
] as const

export type IssueTab = (typeof issueTabs)[number]["id"]

const tabStatuses: Readonly<Record<IssueTab, readonly IssueStatusId[]>> = {
  active: ["working", "review", "todo"],
  backlog: ["backlog"],
  done: ["done", "canceled"],
  all: ["working", "review", "todo", "backlog", "done", "canceled"],
}

/** A group in the list: the needs-you group, or one status. */
export type IssueGroupId = "waiting" | IssueStatusId

export const groupLabels: Readonly<Record<IssueGroupId, string>> = {
  waiting: "Waiting on you",
  working: "Working",
  review: "In review",
  todo: "Todo",
  backlog: "Backlog",
  done: "Done",
  canceled: "Canceled",
}

const groupOrder: readonly IssueGroupId[] = [
  "waiting",
  "working",
  "review",
  "todo",
  "backlog",
  "done",
  "canceled",
]

/** What the list needs of a card. */
export interface ListedIssue {
  readonly issueId: string
  readonly number: number
  readonly title: string
  readonly labels: readonly string[]
  readonly updatedAt: number
}

/** Whether a card is in a tab, by the status it is drawn at. */
export function inTab(tab: IssueTab, status: string): boolean {
  return (tabStatuses[tab] as readonly string[]).includes(status)
}

/**
 * Whether a card matches what the person typed: every word is found in its
 * title, its labels, or its number written as `#n` or `n`.
 */
export function matches(card: ListedIssue, query: string): boolean {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean)
  if (words.length === 0) return true
  const text = `${card.title} ${card.labels.join(" ")} #${card.number}`.toLowerCase()
  return words.every((word) => text.includes(word))
}

export type ListRow<C> =
  | { readonly kind: "group"; readonly group: IssueGroupId; readonly count: number }
  | {
      readonly kind: "issue"
      readonly card: C
      readonly group: IssueGroupId
      readonly status: IssueStatusId
      /** The first and last row of its group, which round its surface. */
      readonly first: boolean
      readonly last: boolean
    }

/**
 * The rows of one tab: a heading per group, then its issues, the most
 * recently changed first. An issue waiting on the person leaves its status
 * group for the needs-you group, which comes first.
 */
export function listRows<C extends ListedIssue>(
  cards: Iterable<C>,
  options: {
    readonly tab: IssueTab
    readonly query: string
    readonly status: (card: C) => IssueStatusId
    readonly waiting: (card: C) => boolean
  },
): ListRow<C>[] {
  const groups = new Map<IssueGroupId, { card: C; status: IssueStatusId }[]>()
  for (const card of cards) {
    const status = options.status(card)
    if (!inTab(options.tab, status) || !matches(card, options.query)) continue
    const open = status !== "done" && status !== "canceled"
    const group: IssueGroupId = open && options.waiting(card) ? "waiting" : status
    const held = groups.get(group) ?? []
    held.push({ card, status })
    groups.set(group, held)
  }
  const rows: ListRow<C>[] = []
  for (const group of groupOrder) {
    const held = groups.get(group)
    if (!held?.length) continue
    held.sort(
      (a, b) => b.card.updatedAt - a.card.updatedAt || b.card.number - a.card.number,
    )
    rows.push({ kind: "group", group, count: held.length })
    held.forEach(({ card, status }, index) =>
      rows.push({
        kind: "issue",
        card,
        group,
        status,
        first: index === 0,
        last: index === held.length - 1,
      }),
    )
  }
  return rows
}

/** How many issues each tab holds, by the status each is drawn at. */
export function tabCounts(statuses: Iterable<string>): Record<IssueTab, number> {
  const counts: Record<IssueTab, number> = { active: 0, backlog: 0, done: 0, all: 0 }
  for (const status of statuses)
    for (const tab of issueTabs) if (inTab(tab.id, status)) counts[tab.id] += 1
  return counts
}

/** The issues of a list in the order it draws them, for stepping from a page. */
export function listOrder<C extends ListedIssue>(rows: readonly ListRow<C>[]): string[] {
  return rows.flatMap((row) => (row.kind === "issue" ? [row.card.issueId] : []))
}
