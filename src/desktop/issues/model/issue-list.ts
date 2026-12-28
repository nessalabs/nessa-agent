import { statusLabels, type IssueStatusId } from "./board"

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

export interface ListedIssue {
  readonly issueId: string
  readonly number?: number
  readonly native?: string
  readonly status?: IssueStatusId
  readonly title: string
  readonly labels: readonly string[]
  readonly updatedAtMs?: number
}

export function inTab(tab: IssueTab, status: string): boolean {
  return (tabStatuses[tab] as readonly string[]).includes(status)
}

export function providerFields(
  card: Pick<ListedIssue, "native" | "labels">,
): readonly string[] {
  const state = card.native?.trim()
  if (!state) return card.labels
  if (state.startsWith("{") || state.startsWith("[")) {
    try {
      JSON.parse(state)
      return card.labels
    } catch {
      return [state, ...card.labels]
    }
  }
  return [state, ...card.labels]
}

export function matches(card: ListedIssue, query: string): boolean {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean)
  if (words.length === 0) return true
  const fields =
    card.number === undefined ? providerFields(card) : [...card.labels, `#${card.number}`]
  const status = card.number === undefined && card.status ? statusLabels[card.status] : ""
  const text = [card.title, status, ...fields].join(" ").toLowerCase()
  return words.every((word) => text.includes(word))
}

export type ListRow<C> =
  | { readonly kind: "group"; readonly group: IssueGroupId; readonly count: number }
  | {
      readonly kind: "issue"
      readonly card: C
      readonly group: IssueGroupId
      readonly status: IssueStatusId
      readonly first: boolean
      readonly last: boolean
    }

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
  const headed = groups.size > 1
  for (const group of groupOrder) {
    const held = groups.get(group)
    if (!held?.length) continue
    held.sort(
      (a, b) =>
        (b.card.updatedAtMs ?? 0) - (a.card.updatedAtMs ?? 0) ||
        (b.card.number ?? 0) - (a.card.number ?? 0),
    )
    if (headed) rows.push({ kind: "group", group, count: held.length })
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

export function tabCounts(statuses: Iterable<string>): Record<IssueTab, number> {
  const counts: Record<IssueTab, number> = { active: 0, backlog: 0, done: 0, all: 0 }
  for (const status of statuses)
    for (const tab of issueTabs) if (inTab(tab.id, status)) counts[tab.id] += 1
  return counts
}

export function listOrder<C extends ListedIssue>(rows: readonly ListRow<C>[]): string[] {
  return rows.flatMap((row) => (row.kind === "issue" ? [row.card.issueId] : []))
}
